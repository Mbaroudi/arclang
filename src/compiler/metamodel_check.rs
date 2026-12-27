//! Validation of a parsed model against the metamodel.
//!
//! Walks every element of the AST, looks up its kind in [`Metamodel`], and
//! checks each *declared* attribute against its type: quantities must have
//! the right dimension, enumeration values must be valid, references must
//! resolve, lists must be lists. Attributes the metamodel does not declare
//! are free (ArcLang models carry project-specific metadata); only typed
//! attributes are checked.
//!
//! Severity policy (semver MINOR: no previously valid model stops
//! compiling):
//! - `Error` — a type violation (`latency: 135 MHz`, `asil: "High"`). The
//!   compiler reports it as a warning; the production gate makes it a
//!   blocker.
//! - `Warning` — advisory (a bare number where a quantity is expected: the
//!   unit is assumed, the model should state it).

use super::ast::*;
use super::metamodel::{AttrType, Metamodel};
use super::quantity::QuantityError;
use super::semantic::SemanticModel;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Diagnostic {
    pub level: Level,
    pub kind: &'static str,
    pub element: String,
    pub attribute: Option<String>,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "metamodel: {} '{}'", self.kind, self.element)?;
        if let Some(attribute) = &self.attribute {
            write!(f, ".{}", attribute)?;
        }
        write!(f, ": {}", self.message)
    }
}

struct Checker<'a> {
    metamodel: &'a Metamodel,
    semantic: &'a SemanticModel,
    ast: &'a Model,
    /// The resources a function consumes or produces, by id.
    used_resources: std::collections::HashSet<&'a str>,
    requirement_keys: Vec<&'a str>,
    /// Attributes the model's own types declare: never a misspelling.
    own_keys: std::collections::HashSet<&'a str>,
    out: Vec<Diagnostic>,
}

/// Check `ast` against the current metamodel.
pub fn check_model(ast: &Model, semantic: &SemanticModel) -> Vec<Diagnostic> {
    let metamodel = Metamodel::current();
    check_model_with(&metamodel, ast, semantic)
}

pub fn check_model_with(metamodel: &Metamodel, ast: &Model, semantic: &SemanticModel) -> Vec<Diagnostic> {
    let mut requirement_keys: Vec<&str> = semantic.requirements.iter().map(|r| r.id.as_str()).collect();
    requirement_keys.extend(
        semantic
            .all_elements
            .values()
            .filter(|e| e.element_type == "Requirement")
            .map(|e| e.name.as_str()),
    );
    // A requirement is also named by the name of its block, as the readers of `verifies:` resolve it.
    requirement_keys.extend(ast.system_analysis.iter().flat_map(|sa| sa.requirements.iter()).map(|r| r.id.as_str()));
    let own_keys = ast
        .types
        .iter()
        .flat_map(|t| t.attributes.keys().chain(t.required.iter()))
        .map(String::as_str)
        .collect();
    let mut checker = Checker { metamodel, semantic, ast, used_resources: Default::default(), requirement_keys, own_keys, out: Vec::new() };
    checker.walk(ast);
    for resource in ast.resources.iter().filter(|r| !checker.used_resources.contains(r.id.as_str())) {
        checker.out.push(Diagnostic { level: Level::Warning, kind: "Resource", element: resource.id.clone(), attribute: None, message: "no function consumes or produces it (consumes: [...], produces: [...] on a function)".to_string() });
    }
    // What the geometry contradicts: errors, the production gate blocks on them.
    checker.out.extend(super::spatial::checks::check(ast).into_iter().map(|f| Diagnostic {
        level: Level::Error,
        kind: f.kind,
        element: f.element,
        attribute: Some(f.attribute.to_string()),
        message: f.message,
    }));
    checker.out
}

impl<'a> Checker<'a> {
    fn walk(&mut self, ast: &Model) {
        for oa in &ast.operational_analysis {
            for actor in &oa.actors {
                self.check_attrs("Actor", &actor.name, &actor.attributes);
            }
            for entity in &oa.entities {
                self.check_attrs("OperationalEntity", &entity.id, &entity.attributes);
                for activity in &entity.activities {
                    self.walk_activity(activity);
                }
            }
            for capability in &oa.capabilities {
                self.check_attrs("OperationalCapability", &capability.id, &capability.attributes);
            }
            for activity in &oa.activities {
                self.walk_activity(activity);
            }
            for exchange in oa.exchanges.iter().chain(oa.communication_means.iter()) {
                let label = exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from, exchange.to));
                self.check_attrs("OperationalExchange", &label, &exchange.attributes);
            }
            for process in &oa.processes {
                self.check_attrs("OperationalProcess", &process.id, &process.attributes);
            }
        }

        for sa in &ast.system_analysis {
            for requirement in &sa.requirements {
                self.check_attrs("Requirement", &requirement.id, &requirement.attributes);
            }
            for concern in &sa.concerns {
                self.check_attrs("Concern", &concern.id, &concern.attributes);
            }
            for stakeholder in &sa.stakeholders {
                self.check_attrs("Stakeholder", &stakeholder.id, &stakeholder.attributes);
            }
            for function in &sa.functions {
                self.walk_system_function(function);
            }
            for component in &sa.components {
                self.check_attrs("SystemComponent", &component.name, &component.attributes);
            }
            for actor in &sa.external_actors {
                self.check_attrs("SystemActor", &actor.id, &actor.attributes);
            }
            for mission in &sa.missions {
                self.check_attrs("Mission", &mission.id, &mission.attributes);
            }
            for capability in &sa.capabilities {
                self.check_attrs("Capability", &capability.id, &capability.attributes);
            }
            for chain in &sa.functional_chains {
                self.check_attrs("FunctionalChain", &chain.id, &chain.attributes);
            }
        }

        for la in &ast.logical_architecture {
            for component in &la.components {
                self.walk_logical_component(component);
            }
            for function in &la.functions {
                self.walk_level_function("LogicalFunction", function);
            }
            for interface in &la.interfaces {
                self.check_attrs("LogicalInterface", &interface.name, &interface.attributes);
            }
            for capability in &la.capability_realizations {
                self.check_attrs("CapabilityRealization", &capability.id, &capability.attributes);
            }
            for chain in &la.functional_chains {
                self.check_attrs("FunctionalChain", &chain.id, &chain.attributes);
            }
        }

        for pa in &ast.physical_architecture {
            for function in &pa.functions {
                self.walk_level_function("PhysicalFunction", function);
            }
            for chain in &pa.functional_chains {
                self.check_attrs("FunctionalChain", &chain.id, &chain.attributes);
            }
            for capability in &pa.capability_realizations {
                self.check_attrs("CapabilityRealization", &capability.id, &capability.attributes);
            }
            for node in &pa.nodes {
                self.check_attrs("PhysicalNode", &node.id, &node.attributes);
                for port in &node.ports {
                    self.check_attrs("PhysicalPort", &format!("{}.{}", node.id, port.name), &port.attributes);
                }
                for function in &node.functions {
                    self.walk_level_function("PhysicalFunction", function);
                }
                for behavior in &node.behavior_components {
                    self.check_attrs("BehaviorComponent", &behavior.id, &behavior.attributes);
                    for port in &behavior.ports {
                        self.check_attrs("ComponentPort", &format!("{}.{}", behavior.id, port.name), &HashMap::new());
                    }
                    for function in &behavior.functions {
                        self.walk_level_function("PhysicalFunction", function);
                    }
                }
                for deployment in &node.deployments {
                    self.check_attrs("Deployment", &deployment.component, &deployment.attributes);
                }
            }
            for link in &pa.links {
                self.check_attrs("PhysicalLink", &link.name, &link.attributes);
                if let Some(bandwidth) = &link.bandwidth {
                    if !link.attributes.contains_key("bandwidth") {
                        self.check_value("PhysicalLink", &link.name, "bandwidth",
                            &AttrType::Quantity(super::quantity::Dimension::DataRate),
                            &AttributeValue::String(bandwidth.clone()));
                    }
                }
            }
            for exchange in &pa.physical_exchanges {
                let label = exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from, exchange.to));
                if let Some(frequency) = &exchange.frequency {
                    self.check_value("PhysicalExchange", &label, "frequency",
                        &AttrType::Quantity(super::quantity::Dimension::Frequency),
                        &AttributeValue::String(frequency.clone()));
                }
            }
            for path in &pa.paths {
                self.check_attrs("PhysicalPath", &path.name, &path.attributes);
            }
        }

        for epbs in &ast.epbs {
            for system in &epbs.systems {
                self.check_attrs("EpbsSystem", &system.name, &system.attributes);
                for subsystem in &system.subsystems {
                    self.check_attrs("EpbsSubsystem", &subsystem.name, &subsystem.attributes);
                    for item in &subsystem.items {
                        self.check_attrs("EpbsItem", &item.name, &item.attributes);
                    }
                }
            }
        }

        for safety in &ast.safety_analysis {
            for hazard in &safety.hazards {
                self.check_attrs("Hazard", &hazard.name, &hazard.attributes);
            }
            for entry in &safety.fmea {
                self.check_attrs("FmeaEntry", &entry.name, &entry.attributes);
            }
        }
        for analysis in &ast.security_analysis {
            for threat in &analysis.threats {
                self.check_attrs("Threat", &threat.name, &threat.attributes);
            }
            for asset in &analysis.assets {
                self.check_attrs("PrimaryAsset", &asset.name, &asset.attributes);
            }
        }

        for class in &ast.classes {
            self.check_attrs("Class", &class.name, &class.attributes);
        }
        for association in &ast.associations {
            self.check_attrs("Association", &association.name, &association.attributes);
        }
        let chains = ast
            .system_analysis
            .iter()
            .flat_map(|sa| sa.functional_chains.iter())
            .chain(ast.logical_architecture.iter().flat_map(|la| la.functional_chains.iter()))
            .chain(ast.physical_architecture.iter().flat_map(|pa| pa.functional_chains.iter()));
        for chain in chains {
            for control in &chain.controls {
                self.check_attrs("ControlNode", &control.name, &control.attributes);
            }
            for link in &chain.sequences {
                self.check_attrs("SequenceLink", &format!("{} -> {}", link.from, link.to), &link.attributes);
            }
        }
        for scenario in &ast.scenarios {
            for invariant in &scenario.invariants {
                self.check_attrs("StateFragment", &invariant.name, &invariant.attributes);
            }
        }
        for data_type in &ast.data_types {
            if let Some(unit) = &data_type.unit {
                self.check_value("DataType", &data_type.name, "unit", &AttrType::Enum("Unit"), &AttributeValue::String(unit.clone()));
            }
        }
        for organization in &ast.organizations {
            self.check_attrs("Organization", &organization.id, &organization.attributes);
        }
        for document in &ast.documents {
            self.check_attrs("Document", &document.id, &document.attributes);
        }
        for risk in &ast.risks {
            self.check_attrs("Risk", &risk.id, &risk.attributes);
        }
        for resource in &ast.resources {
            self.check_attrs("Resource", &resource.id, &resource.attributes);
        }
        for test_case in &ast.test_cases {
            self.check_attrs("TestCase", &test_case.name, &test_case.attributes);
        }
        for machine in &ast.state_machines {
            for transition in &machine.transitions {
                if let Some(timing) = &transition.timing {
                    let label = format!("{}: {} -> {}", machine.name, transition.from, transition.to);
                    self.check_value("Transition", &label, "timing",
                        &AttrType::Quantity(super::quantity::Dimension::Time),
                        &AttributeValue::String(timing.clone()));
                }
            }
        }

        self.check_traces(ast);
        self.check_exchange_ports(ast);
    }

    /// An exchange endpoint written `Owner.port` must name a port or
    /// interface that `Owner` declares. (Owners themselves are resolved by
    /// the semantic analyzer.)
    fn check_exchange_ports(&mut self, ast: &Model) {
        let mut component_ports: HashMap<String, Vec<String>> = HashMap::new();
        for la in &ast.logical_architecture {
            for component in &la.components {
                collect_component_ports(component, &mut component_ports);
            }
        }
        let mut function_ports: HashMap<String, Vec<String>> = HashMap::new();
        for sa in &ast.system_analysis {
            for function in &sa.functions {
                collect_function_ports(function, &mut function_ports);
            }
        }
        for la in &ast.logical_architecture {
            for exchange in &la.component_exchanges {
                let label = exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port));
                for (key, endpoint) in [("from_port", &exchange.from_port), ("to_port", &exchange.to_port)] {
                    self.check_port_endpoint("ComponentExchange", &label, key, endpoint, &component_ports, "port or interface");
                }
                for end in exchange_ends(exchange).iter().skip(2) {
                    self.check_port_endpoint("ComponentExchange", &label, "ends", end, &component_ports, "port or interface");
                }
            }
        }
        for sa in &ast.system_analysis {
            for exchange in &sa.functional_exchanges {
                let label = exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port));
                for (key, endpoint) in [("from", &exchange.from_port), ("to", &exchange.to_port)] {
                    self.check_port_endpoint("FunctionalExchange", &label, key, endpoint, &function_ports, "port");
                }
            }
        }
    }

    fn check_port_endpoint(
        &mut self,
        kind: &'static str,
        element: &str,
        key: &str,
        endpoint: &str,
        ports: &HashMap<String, Vec<String>>,
        what: &str,
    ) {
        let Some((owner, port)) = endpoint.rsplit_once('.') else { return };
        let Some(declared) = ports.get(owner) else { return };
        if !declared.iter().any(|p| p == port) {
            let available = if declared.is_empty() { "none".to_string() } else { declared.join(", ") };
            self.push(Level::Error, kind, element, Some(key),
                format!("'{}' declares no {} named '{}' (declared: {})", owner, what, port, available));
        }
    }

    fn walk_activity(&mut self, activity: &OperationalActivity) {
        self.check_attrs("OperationalActivity", &activity.id, &activity.attributes);
        for sub in &activity.sub_activities {
            self.walk_activity(sub);
        }
    }

    fn walk_system_function(&mut self, function: &SystemFunction) {
        self.check_attrs("SystemFunction", &function.id, &function.attributes);
        for sub in &function.sub_functions {
            self.walk_system_function(sub);
        }
    }

    fn walk_logical_component(&mut self, component: &LogicalComponent) {
        self.check_attrs("LogicalComponent", &component.id, &component.attributes);
        for function in &component.functions {
            self.walk_level_function("LogicalFunction", function);
        }
        for sub in &component.sub_components {
            self.walk_logical_component(sub);
        }
    }

    pub(crate) fn walk_level_function(&mut self, kind: &'static str, function: &LogicalFunction) {
        self.check_attrs(kind, &function.id, &function.attributes);
        for sub in &function.sub_functions {
            self.walk_level_function(kind, sub);
        }
    }

    /// Trace kind rules: the target of `satisfies`/`verifies`/`validates`
    /// must be a requirement; `refines` links requirements.
    fn check_traces(&mut self, ast: &Model) {
        let traces = ast
            .traces
            .iter()
            .chain(ast.operational_analysis.iter().flat_map(|oa| oa.traces.iter()));
        for trace in traces {
            let label = format!("{} {} {}", trace.from, trace.trace_type, trace.to);
            let target_kind = self.kind_of(&trace.to);
            let source_kind = self.kind_of(&trace.from);
            match trace.trace_type.as_str() {
                "satisfies" | "verifies" | "validates" => {
                    if let Some(kind) = target_kind {
                        if kind != "Requirement" && !(trace.trace_type == "validates" && kind.contains("Capability")) {
                            self.push(Level::Warning, "Trace", &label, None,
                                format!("'{}' targets a {} — `{}` links must point at a requirement", trace.trace_type, kind, trace.trace_type));
                        }
                    }
                }
                "elicits" => {
                    if target_kind.is_some_and(|kind| kind != "Requirement") {
                        self.push(Level::Warning, "Trace", &label, None, "`elicits` links what gives rise to a requirement to that requirement".to_string());
                    }
                }
                "refines" | "derives" => {
                    if let (Some(source), Some(target)) = (source_kind, target_kind) {
                        if source != "Requirement" || target != "Requirement" {
                            let what = if trace.trace_type == "refines" { "refines" } else { "is derived from" };
                            self.push(Level::Warning, "Trace", &label, None,
                                format!("`{}` links a requirement to the requirement it {what}", trace.trace_type));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn kind_of(&self, reference: &str) -> Option<&'a str> {
        self.semantic.all_elements.get(reference).map(|e| metamodel_kind(&e.element_type))
    }

    fn check_attrs(&mut self, kind: &'static str, element: &str, attributes: &HashMap<String, AttributeValue>) {
        let Some(spec) = self.metamodel.kind(kind) else { return };
        // Deterministic order: diagnostics must not depend on hash iteration.
        let mut typed: Vec<(&str, &AttrType)> = spec
            .attributes
            .iter()
            // `is:` (one type or a list) is resolved by `types::resolve`.
            .filter(|a| a.key != "is" && attributes.contains_key(a.key))
            .map(|a| (a.key, &a.ty))
            .collect();
        typed.sort_by(|a, b| a.0.cmp(b.0));
        for (key, ty) in typed {
            self.check_value(kind, element, key, ty, &attributes[key]);
        }
        // An attribute the kind does not declare is the model's own, unless it
        // is spelled almost like one the compiler reads: `verdit: "fail"`
        // would be kept as a note and the failure read as no verdict at all.
        let declared: Vec<&str> = spec.attributes.iter().map(|a| a.key).collect();
        let mut written: Vec<&str> = attributes
            .keys()
            .map(String::as_str)
            .filter(|key| !declared.contains(key) && !self.own_keys.contains(key))
            .collect();
        written.sort_unstable();
        for key in written {
            if let Some(meant) = nearest_key(key, declared.iter().copied()) {
                self.push(Level::Warning, kind, element, Some(key),
                    format!("not an attribute the compiler reads: did you mean '{meant}'?"));
            }
        }
    }

    fn check_value(&mut self, kind: &'static str, element: &str, key: &str, ty: &AttrType, value: &AttributeValue) {
        match ty {
            AttrType::Text | AttrType::Identifier => {
                if matches!(value, AttributeValue::Map(_)) {
                    self.push(Level::Error, kind, element, Some(key), "expected text, got a nested block".to_string());
                }
            }
            AttrType::Number => match value {
                AttributeValue::Number(_) | AttributeValue::Integer(_) => {}
                AttributeValue::String(s) if s.trim().parse::<f64>().is_ok() => {}
                other => self.push(Level::Error, kind, element, Some(key), format!("expected a number, got '{}'", other.display())),
            },
            AttrType::Boolean => match value {
                AttributeValue::Boolean(_) => {}
                AttributeValue::String(s) if matches!(s.to_ascii_lowercase().as_str(), "true" | "false" | "yes" | "no") => {}
                other => self.push(Level::Error, kind, element, Some(key), format!("expected true/false, got '{}'", other.display())),
            },
            AttrType::Quantity(dimension) => match value.as_quantity() {
                None => self.push(Level::Error, kind, element, Some(key),
                    format!("expected a {} quantity, got '{}'", dimension.label(), value.display())),
                Some(Ok(quantity)) => {
                    if quantity.dimension() != *dimension {
                        self.push(Level::Error, kind, element, Some(key),
                            format!("'{}' is a {}, expected a {} (e.g. `{}: 1 {}`)",
                                quantity, quantity.dimension().label(), dimension.label(), key, dimension.canonical_unit()));
                    }
                }
                Some(Err(QuantityError::MissingUnit(number))) => self.push(Level::Warning, kind, element, Some(key),
                    format!("{} has no unit — write `{}: {} <unit>` (a {} such as {})",
                        value.display(), key, number, dimension.label(), dimension.canonical_unit())),
                Some(Err(error)) => self.push(Level::Error, kind, element, Some(key),
                    format!("{} — expected a {} quantity", error, dimension.label())),
            },
            AttrType::Enum(name) => match value {
                AttributeValue::String(_) | AttributeValue::Number(_) | AttributeValue::Integer(_) => {
                    let raw = value.display();
                    if self.metamodel.normalize_enum(name, &raw).is_none() {
                        let values = self
                            .metamodel
                            .enumeration(name)
                            .map(|e| e.values.join(", "))
                            .unwrap_or_default();
                        let hint = if values.is_empty() { String::new() } else { format!(" (expected one of: {})", values) };
                        self.push(Level::Error, kind, element, Some(key), format!("'{}' is not a valid {}{}", raw, name, hint));
                    }
                }
                other => self.push(Level::Error, kind, element, Some(key),
                    format!("expected a {} value, got '{}'", name, other.display())),
            },
            AttrType::Multiplicity => {
                if let Err(reason) = super::multiplicity::Multiplicity::from_value(value) {
                    self.push(Level::Error, kind, element, Some(key), reason.to_string());
                }
            }
            AttrType::Reference(target_kind) => match value {
                AttributeValue::String(reference) => self.check_reference(kind, element, key, target_kind, reference),
                other => self.push(Level::Error, kind, element, Some(key),
                    format!("expected a reference to a {}, got '{}'", target_kind, other.display())),
            },
            AttrType::Location => self.spatial(kind, element, key, super::spatial::location(value).map(|_| ())),
            AttrType::Position => self.spatial(kind, element, key, super::spatial::position(value).map(|_| ())),
            AttrType::Orientation => self.spatial(kind, element, key, super::spatial::orientation(value).map(|_| ())),
            AttrType::Shape => self.spatial(kind, element, key, super::spatial::shape(value).map(|_| ())),
            AttrType::Record(keys) => match value {
                AttributeValue::Map(map) => {
                    let mut written: Vec<&String> = map.keys().collect();
                    written.sort();
                    for key_written in written.into_iter().filter(|k| !keys.contains(&k.as_str())) {
                        self.push(Level::Error, kind, element, Some(key), format!("'{key_written}' is not one of {}", keys.join(", ")));
                    }
                }
                other => self.push(Level::Error, kind, element, Some(key), format!("expected a block `{{ ... }}`, got '{}'", other.display())),
            },
            AttrType::List(inner) => match value {
                AttributeValue::List(items) => {
                    for item in items {
                        self.check_value(kind, element, key, inner, item);
                    }
                }
                scalar => {
                    self.push(Level::Warning, kind, element, Some(key),
                        format!("expected a list (`{}: [...]`), got a single value", key));
                    self.check_value(kind, element, key, inner, scalar);
                }
            },
        }
    }

    /// A spatial value the compiler cannot read is an error, with the reason.
    fn spatial(&mut self, kind: &'static str, element: &str, key: &str, outcome: Result<(), String>) {
        if let Err(reason) = outcome {
            self.push(Level::Error, kind, element, Some(key), reason);
        }
    }

    fn check_reference(&mut self, kind: &'static str, element: &str, key: &str, target_kind: &str, reference: &str) {
        if target_kind == "Requirement" {
            if !self.requirement_keys.contains(&reference) {
                self.push(Level::Error, kind, element, Some(key),
                    format!("references unknown requirement '{}'", reference));
            }
            return;
        }
        // Who answers for the element, what documents it: by id or by name.
        // A text naming nothing declared is the model's own, and is said.
        if matches!(target_kind, "Organization" | "Document" | "Resource") && key != "parent" {
            let (word, known) = match target_kind {
                "Organization" => ("organization", super::accountability::organization(self.ast, reference).is_some()),
                "Document" => ("document", super::accountability::document(self.ast, reference).is_some()),
                _ => {
                    let found = super::risks::resource(self.ast, reference);
                    self.used_resources.extend(found);
                    ("resource", found.is_some())
                }
            };
            if !known {
                self.push(Level::Warning, kind, element, Some(key),
                    format!("'{reference}' names no {word} the model declares: kept as text, it ties the element to nothing — declare `{word} \"{reference}\" {{ }}`"));
            }
            return;
        }
        // Other references are resolved (and made fatal when dangling) by
        // the semantic analyzer; here only the KIND is checked when known.
        if target_kind == "Element" {
            return;
        }
        if let Some(actual) = self.kind_of(reference) {
            if !actual.contains(target_kind) && !target_kind.contains(actual) {
                self.push(Level::Warning, kind, element, Some(key),
                    format!("'{}' is a {}, expected a {}", reference, actual, target_kind));
            }
        }
    }

    fn push(&mut self, level: Level, kind: &'static str, element: &str, attribute: Option<&str>, message: String) {
        self.out.push(Diagnostic {
            level,
            kind,
            element: element.to_string(),
            attribute: attribute.map(str::to_string),
            message,
        });
    }
}

/// A key shorter than this has too many neighbours to call one a misspelling.
const NEAR_MISS_MIN_LENGTH: usize = 4;
/// From this length on, two slips still read as the same word.
const TWO_SLIPS_MIN_LENGTH: usize = 8;

/// The declared key `written` is a slip away from (a letter dropped, added,
/// changed, or two swapped): the closest one, the first in the alphabet at
/// equal distance.
fn nearest_key<'k>(written: &str, declared: impl Iterator<Item = &'k str>) -> Option<&'k str> {
    let length = written.chars().count();
    if length < NEAR_MISS_MIN_LENGTH {
        return None;
    }
    let allowed = if length >= TWO_SLIPS_MIN_LENGTH { 2 } else { 1 };
    declared
        .filter(|known| known.chars().count() >= NEAR_MISS_MIN_LENGTH)
        .map(|known| (slips(written, known), known))
        .filter(|(distance, _)| *distance <= allowed)
        .min()
        .map(|(_, known)| known)
}

/// The number of slips between two words: letters dropped, added or changed,
/// and neighbours swapped (optimal string alignment).
fn slips(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        rows[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let changed = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + changed);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

fn collect_component_ports(component: &LogicalComponent, out: &mut HashMap<String, Vec<String>>) {
    let mut ports: Vec<String> = component.ports.iter().map(|p| p.name.clone()).collect();
    ports.extend(component.interfaces_in.iter().map(|i| i.name.clone()));
    ports.extend(component.interfaces_out.iter().map(|i| i.name.clone()));
    out.insert(component.name.clone(), ports.clone());
    let id = component.attributes.get("id").and_then(|v| v.as_string());
    if let Some(id) = id {
        out.insert(id.to_string(), ports);
    }
    // A port holding ports is the owner of those: `wheel.nuts.lugNut`.
    for owner in std::iter::once(component.name.as_str()).chain(id) {
        collect_sub_ports(owner, &component.ports, out);
    }
    for sub in &component.sub_components {
        collect_component_ports(sub, out);
    }
}

/// The ends of an exchange written with `ends: [...]`; empty otherwise.
pub fn exchange_ends(exchange: &ComponentExchange) -> Vec<String> {
    match exchange.attributes.get("ends") {
        Some(AttributeValue::List(items)) => items.iter().filter_map(|v| v.as_string()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn collect_sub_ports(owner: &str, ports: &[ComponentPort], out: &mut HashMap<String, Vec<String>>) {
    for port in ports.iter().filter(|p| !p.ports.is_empty()) {
        let path = format!("{owner}.{}", port.name);
        out.insert(path.clone(), port.ports.iter().map(|p| p.name.clone()).collect());
        collect_sub_ports(&path, &port.ports, out);
    }
}

fn collect_function_ports(function: &SystemFunction, out: &mut HashMap<String, Vec<String>>) {
    let ports: Vec<String> = function.ports.iter().map(|p| p.name.clone()).collect();
    out.insert(function.name.clone(), ports.clone());
    let id = function.attributes.get("id").and_then(|v| v.as_string()).unwrap_or(&function.id);
    out.insert(id.to_string(), ports);
    for sub in &function.sub_functions {
        collect_function_ports(sub, out);
    }
}

/// The metamodel's name for an element type of the semantic model. Logical
/// and physical capability realizations are registered by level
/// (`RealizationCapability`, `PhysicalRealizationCapability`), but the
/// metamodel and the author know one kind, `CapabilityRealization` (#297).
fn metamodel_kind(element_type: &str) -> &str {
    match element_type {
        "RealizationCapability" | "PhysicalRealizationCapability" => "CapabilityRealization",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{Compiler, CompilerConfig};

    fn diagnostics(source: &str) -> Vec<Diagnostic> {
        let result = Compiler::new(CompilerConfig::default()).compile_string(source).expect("compiles");
        check_model(&result.ast, &result.semantic_model)
    }

    // Issue #297: a realization including another realization of the same
    // level is well typed; the internal type name must not leak.
    #[test]
    fn realization_including_a_realization_is_well_typed() {
        let out = diagnostics(
            r#"
model T {}
system_analysis "SA" {
    capability "Play" { id: "CAP-PLAY" }
    capability "Turn" { id: "CAP-TURN" }
}
architecture logical {
    component "LC" { id: "LC-1" }
    capability_realization "Turn" { id: "CR-TURN" realizes: "CAP-TURN" involves: ["LC-1"] }
    capability_realization "Play" { id: "CR-PLAY" realizes: "CAP-PLAY" includes: ["CR-TURN"] extends: ["CR-TURN"] involves: ["LC-1"] }
}
architecture physical {
    component "PC" { id: "PC-1" }
    capability_realization "Turn" { id: "PR-TURN" realizes: "CR-TURN" involves: ["PC-1"] }
    capability_realization "Play" { id: "PR-PLAY" realizes: "CR-PLAY" includes: ["PR-TURN"] involves: ["PC-1"] }
}
"#,
        );
        let wrong: Vec<_> = out.iter().filter(|d| d.message.contains("expected a")).collect();
        assert!(wrong.is_empty(), "{:#?}", wrong);
    }

    #[test]
    fn realizations_of_every_level_are_one_metamodel_kind() {
        assert_eq!(metamodel_kind("RealizationCapability"), "CapabilityRealization");
        assert_eq!(metamodel_kind("PhysicalRealizationCapability"), "CapabilityRealization");
        assert_eq!(metamodel_kind("SystemCapability"), "SystemCapability");
        assert_eq!(metamodel_kind("LogicalComponent"), "LogicalComponent");
    }

    #[test]
    fn well_typed_model_has_no_diagnostics() {
        let out = diagnostics(
            r#"
model T {}
system_analysis "SA" {
    requirement "REQ-1" { description: "x" priority: "High" safety_level: ASIL_D }
    function "F" { id: "F-1" latency: 25 ms frequency: "100 Hz" }
    functional_chain "C" { id: "FC-1" involves: ["F-1"] latency_budget: 0.1 s }
}
architecture logical {
    component "LC" { id: "LC-1" asil: "ASIL-D" ram: 512 MB }
}
safety_analysis {
    hazard "H1" { severity: "S3" exposure: "E4" controllability: C3 asil: ASIL_D mitigated_by: ["REQ-1"] }
}
test_case "TC-1" { verifies: ["REQ-1"] method: "test" }
trace "LC-1" satisfies "REQ-1"
"#,
        );
        assert!(out.is_empty(), "{:#?}", out);
    }

    #[test]
    fn wrong_dimension_invalid_enum_and_bad_reference_are_errors() {
        let out = diagnostics(
            r#"
model T {}
system_analysis "SA" {
    requirement "REQ-1" { description: "x" priority: "Urgent" }
    function "F" { id: "F-1" latency: 135 MHz frequency: "Continuous" }
}
architecture logical {
    component "LC" { id: "LC-1" safety_level: "High" }
}
safety_analysis {
    hazard "H1" { severity: "S3" exposure: "E4" controllability: C3 mitigated_by: ["REQ-404"] }
}
"#,
        );
        let errors: Vec<String> = out.iter().filter(|d| d.level == Level::Error).map(|d| d.to_string()).collect();
        assert!(errors.iter().any(|m| m.contains("SystemFunction 'F-1'.latency") && m.contains("frequency, expected a time")), "{:#?}", errors);
        assert!(errors.iter().any(|m| m.contains("'F-1'.frequency") && m.contains("not a quantity")), "{:#?}", errors);
        assert!(errors.iter().any(|m| m.contains("Requirement 'REQ-1'.priority") && m.contains("not a valid Priority")), "{:#?}", errors);
        assert!(errors.iter().any(|m| m.contains("LogicalComponent 'LC-1'.safety_level") && m.contains("'High' is not a valid SafetyLevel")), "{:#?}", errors);
        assert!(errors.iter().any(|m| m.contains("Hazard 'H1'.mitigated_by") && m.contains("unknown requirement 'REQ-404'")), "{:#?}", errors);
        assert_eq!(errors.len(), 5, "{:#?}", errors);
    }

    #[test]
    fn unitless_quantity_is_only_a_warning() {
        let out = diagnostics(
            r#"
model T {}
system_analysis "SA" {
    function "F" { id: "F-1" latency: 5 }
}
"#,
        );
        assert_eq!(out.len(), 1, "{:#?}", out);
        assert_eq!(out[0].level, Level::Warning);
        assert!(out[0].message.contains("has no unit"), "{}", out[0]);
    }

    #[test]
    fn satisfies_pointing_at_a_component_is_flagged() {
        let out = diagnostics(
            r#"
model T {}
architecture logical {
    component "A" { id: "LC-A" }
    component "B" { id: "LC-B" }
}
trace "LC-A" satisfies "LC-B"
"#,
        );
        assert!(out.iter().any(|d| d.kind == "Trace" && d.message.contains("targets a Component")), "{:#?}", out);
    }

    #[test]
    fn exchange_endpoint_must_name_a_declared_port() {
        let out = diagnostics(
            r#"
model T {}
architecture logical {
    component "Camera" { id: "LC-1" interface_out CameraData { protocol: "CSI" } }
    component "Fusion" { id: "LC-2" interface_in CameraIn { protocol: "CSI" } }
    component_exchange "CameraFlow" { from_port: "Camera.CameraData" to_port: "Fusion.FusedIn" }
}
"#,
        );
        let errors: Vec<String> = out.iter().filter(|d| d.level == Level::Error).map(|d| d.to_string()).collect();
        assert_eq!(errors.len(), 1, "{:#?}", out);
        assert!(errors[0].contains("ComponentExchange 'CameraFlow'.to_port") && errors[0].contains("no port or interface named 'FusedIn'") && errors[0].contains("declared: CameraIn"), "{}", errors[0]);
    }

    #[test]
    fn diagnostics_are_ordered_deterministically() {
        let source = r#"
model T {}
architecture logical {
    component "LC" { id: "LC-1" safety_level: "High" asil: "Nope" ram: "lots" power: 3 }
}
"#;
        let first: Vec<String> = diagnostics(source).iter().map(|d| d.to_string()).collect();
        for _ in 0..5 {
            let again: Vec<String> = diagnostics(source).iter().map(|d| d.to_string()).collect();
            assert_eq!(first, again);
        }
        assert_eq!(first.len(), 4);
    }
}
