use super::ast::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct SemanticModel {
    /// Model name from the `model <Name>` header, when present.
    pub name: Option<String>,
    pub requirements: Vec<RequirementInfo>,
    pub components: Vec<ComponentInfo>,
    pub functions: Vec<FunctionInfo>,
    pub traces: Vec<TraceInfo>,
    pub interfaces: Vec<InterfaceInfo>,
    #[serde(default)]
    pub missions: Vec<MissionInfo>,
    #[serde(default)]
    pub capabilities: Vec<CapabilityInfo>,
    #[serde(default)]
    pub functional_chains: Vec<FunctionalChainInfo>,
    /// Evaluated constraints (filled by the compiler after analysis).
    #[serde(default)]
    pub constraints: Vec<ConstraintInfo>,
    /// User-defined types and the elements they type.
    #[serde(default)]
    pub types: Vec<TypeInfo>,
    pub all_elements: HashMap<String, ElementInfo>,
    /// The cached verdict of each simulated test case, by id (attached by
    /// `Compiler::compile_file`; empty for a model compiled from a string).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub simulations: HashMap<String, crate::compiler::simulation::Status>,
}

/// A user-defined type as seen by API consumers.
#[derive(Debug, Clone, Serialize)]
pub struct TypeInfo {
    pub name: String,
    pub extends: Option<String>,
    /// Attributes instances must provide, inherited ones included.
    pub required: Vec<String>,
    /// Ids of the elements declared `is:` this type (not its subtypes).
    pub instances: Vec<String>,
}

/// A constraint with its verdict on this model.
#[derive(Debug, Clone, Serialize)]
pub struct ConstraintInfo {
    pub id: String,
    pub name: String,
    /// Canonical source text of the asserted comparison.
    pub expression: String,
    pub satisfied: bool,
    /// Evaluated left and right sides, human-readable ("90 ms").
    pub left: String,
    pub right: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MissionInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapabilityInfo {
    pub id: String,
    pub name: String,
    /// Resolved element ids involved in this capability.
    pub involves: Vec<String>,
    /// Resolved id of the realized higher-level capability, if any.
    pub realizes: Option<String>,
    /// Resolved id of the mission fulfilled, if any.
    pub mission: Option<String>,
    /// "Operational" (OA), "System" (SA) or "Realization" (LA/PA).
    pub kind: String,
    /// Id of the capability this one is declared inside, when nested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Extend / include / generalization towards capabilities of the level.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<CapabilityRelationInfo>,
}

/// One relation of a capability to another capability of the same level.
#[derive(Debug, Clone, Serialize)]
pub struct CapabilityRelationInfo {
    /// "extends", "includes" or "specializes".
    pub kind: String,
    /// Resolved id of the target capability.
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FunctionalChainInfo {
    pub id: String,
    pub name: String,
    /// Resolved, ordered element ids (functions/exchanges) of the chain.
    pub involves: Vec<String>,
}

impl Default for SemanticModel {
    fn default() -> Self {
        Self {
            name: None,
            requirements: Vec::new(),
            components: Vec::new(),
            functions: Vec::new(),
            traces: Vec::new(),
            interfaces: Vec::new(),
            missions: Vec::new(),
            capabilities: Vec::new(),
            functional_chains: Vec::new(),
            constraints: Vec::new(),
            types: Vec::new(),
            all_elements: HashMap::new(),
            simulations: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InterfaceInfo {
    pub name: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RequirementInfo {
    pub id: String,
    pub description: String,
    pub priority: String,
    pub category: Option<String>,
    pub safety_level: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComponentInfo {
    pub id: String,
    pub name: String,
    pub component_type: String,
    pub level: String,
    pub safety_level: Option<String>,
    pub asil: Option<String>,
    pub interfaces_in: Vec<InterfacePortInfo>,
    pub interfaces_out: Vec<InterfacePortInfo>,
    pub functions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterfacePortInfo {
    pub name: String,
    pub protocol: Option<String>,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FunctionInfo {
    pub id: String,
    pub name: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraceInfo {
    pub from: String,
    pub to: String,
    pub trace_type: String,
    pub rationale: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ElementInfo {
    pub id: String,
    pub name: String,
    pub element_type: String,
    /// Deterministic stable identity (UUIDv5 of the element id in the
    /// ArcLang namespace). Same id -> same uuid, everywhere, always.
    pub uuid: String,
}

impl ElementInfo {
    pub fn new(id: impl Into<String>, name: impl Into<String>, element_type: impl Into<String>) -> Self {
        let id = id.into();
        let uuid = super::identity::element_uuid("element", &id);
        Self {
            id,
            name: name.into(),
            element_type: element_type.into(),
            uuid,
        }
    }
}

impl ComponentInfo {
    /// Stable identity; consistent with the `all_elements` registry entry.
    pub fn uuid(&self) -> String {
        super::identity::element_uuid("element", &self.id)
    }
}

impl RequirementInfo {
    pub fn uuid(&self) -> String {
        super::identity::element_uuid("element", &self.id)
    }
}

impl FunctionInfo {
    pub fn uuid(&self) -> String {
        super::identity::element_uuid("element", &self.id)
    }
}

impl TraceInfo {
    /// Stable identity of the trace link itself.
    pub fn uuid(&self) -> String {
        super::identity::element_uuid("trace", &format!("{}|{}|{}", self.from, self.trace_type, self.to))
    }
}


/// Help for a reference written against a truncated default id.
///
/// Before default ids used the whole element name they kept its first three
/// characters (`OA-Mon` for `MonitorEnvironment`). When `reference` has that
/// shape and matches elements declared without an explicit id, name them.
fn truncated_id_hint(reference: &str, elements: &HashMap<String, ElementInfo>) -> Option<String> {
    let (prefix, stem) = reference.split_once('-')?;
    if stem.chars().count() != 3 {
        return None;
    }
    let mut names: Vec<&str> = elements
        .values()
        .filter(|element| {
            element.id.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('-'))
                == Some(element.name.replace(' ', "_").as_str())
                && element.name.chars().take(3).collect::<String>() == stem
        })
        .map(|element| element.name.as_str())
        .collect();
    names.sort_unstable();
    match names.as_slice() {
        [] => None,
        [name] => Some(format!(
            "default ids are no longer truncated: reference \"{name}\" by name, or give it an explicit id"
        )),
        several => Some(format!(
            "default ids are no longer truncated, and this one was shared by {} — reference the one you mean by name",
            several.join(", ")
        )),
    }
}

/// Register a function of the logical or physical level: the function
/// itself, its ports (`Function.port`) and its sub-functions, recursively.
fn register_level_function(
    func: &LogicalFunction,
    kind: &str,
    functions: &mut Vec<FunctionInfo>,
    all_elements: &mut HashMap<String, ElementInfo>,
    duplicates: &mut Vec<String>,
) {
    let func_id = func.id.clone();
    let list = |key: &str| -> Vec<String> {
        match func.attributes.get(key) {
            Some(AttributeValue::List(list)) => list.iter().filter_map(|v| v.as_string().map(|s| s.to_string())).collect(),
            _ => Vec::new(),
        }
    };
    let mut inputs = list("inputs");
    let mut outputs = list("outputs");
    for port in &func.ports {
        match port.direction {
            PortDirection::In => inputs.push(port.name.clone()),
            _ => outputs.push(port.name.clone()),
        }
        let port_id = format!("{}.{}", func_id, port.name);
        register_element(all_elements, duplicates, port_id.clone(), ElementInfo::new(port_id, port.name.clone(), "FunctionPort"));
    }
    functions.push(FunctionInfo { id: func_id.clone(), name: func.name.clone(), inputs, outputs });
    register_element(all_elements, duplicates, func_id.clone(), ElementInfo::new(func_id, func.name.clone(), kind));
    for sub in &func.sub_functions {
        register_level_function(sub, kind, functions, all_elements, duplicates);
    }
}

/// Register an element, recording a warning when an id is reused by a
/// DIFFERENT element (identity must be unique across the whole model).
/// A `security_<need>` value names a literal of the declared scale.
fn check_security_needs(
    kind: &str,
    owner: &str,
    attributes: &HashMap<String, super::ast::AttributeValue>,
    scales: Option<&super::ast::SecurityScales>,
    warnings: &mut Vec<String>,
) {
    let Some(scales) = scales else { return };
    for need in super::ast::SecurityScales::NEEDS {
        let key = format!("security_{need}");
        let (Some(value), Some(scale)) = (attributes.get(&key), scales.scale(need)) else { continue };
        let written = value.display();
        if !scale.iter().any(|literal| *literal == written) {
            warnings.push(format!("{kind} '{owner}': {key} '{written}' is not on the {need} scale {scale:?}"));
        }
    }
}

fn register_element(
    elements: &mut HashMap<String, ElementInfo>,
    duplicates: &mut Vec<String>,
    key: String,
    info: ElementInfo,
) {
    if let Some(existing) = elements.get(&key) {
        if existing.name != info.name || existing.element_type != info.element_type {
            duplicates.push(format!(
                "duplicate element id '{}': {} '{}' and {} '{}' share the same identity — give one an explicit unique id",
                key, existing.element_type, existing.name, info.element_type, info.name
            ));
        }
    }
    elements.insert(key, info);
}

/// Arcadia methodology lints: advisory checks on how the model uses the
/// method's layers. Surfaced by `arclang check --lint`, not by every build —
/// partial models (single-layer studies) are legitimate working states.
pub fn arcadia_methodology_lints(ast: &Model) -> Vec<String> {
    let mut lints = Vec::new();

    if !ast.physical_architecture.is_empty() && ast.logical_architecture.is_empty() {
        lints.push(
            "physical architecture without a logical architecture: PA elements have nothing to realize"
                .to_string(),
        );
    }
    if !ast.logical_architecture.is_empty() && ast.system_analysis.is_empty() {
        lints.push(
            "logical architecture without a system analysis: no system functions or requirements to allocate"
                .to_string(),
        );
    }
    if !ast.system_analysis.is_empty() && ast.operational_analysis.is_empty() {
        lints.push(
            "system analysis without an operational analysis: no operational need is captured"
                .to_string(),
        );
    }

    for la in &ast.logical_architecture {
        for comp in &la.components {
            lint_functionless_components(comp, &mut lints);
        }
    }

    // Arcadia transport rule: a behavioral exchange between components
    // deployed on DIFFERENT nodes must be supported by a physical link or
    // physical path between those nodes (MetaModel p.16).
    let mut node_of_component: HashMap<&str, &str> = HashMap::new();
    let mut node_id_by_name: HashMap<&str, &str> = HashMap::new();
    for pa in &ast.physical_architecture {
        for node in &pa.nodes {
            node_id_by_name.insert(node.name.as_str(), node.id.as_str());
            node_id_by_name.insert(node.id.as_str(), node.id.as_str());
            for deployment in &node.deployments {
                node_of_component.insert(deployment.component.as_str(), node.id.as_str());
            }
            for behavior in &node.behavior_components {
                for allocated in behavior.allocated_functions.iter().chain(behavior.allocated_component.iter()) {
                    node_of_component.insert(allocated.as_str(), node.id.as_str());
                }
            }
        }
    }
    // Link endpoints may use node NAMES, or ports (`Node.port`); normalize to node ids.
    let normalize = |endpoint: &str| -> String {
        if let Some(id) = node_id_by_name.get(endpoint) {
            return id.to_string();
        }
        endpoint
            .rsplit_once('.')
            .and_then(|(owner, _)| node_id_by_name.get(owner).map(|id| id.to_string()))
            .unwrap_or_else(|| endpoint.to_string())
    };
    let mut linked_pairs: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    for pa in &ast.physical_architecture {
        for link in &pa.links {
            let mut pair = [normalize(&link.from), normalize(&link.to)];
            pair.sort();
            linked_pairs.insert((pair[0].clone(), pair[1].clone()));
        }
        for exchange in &pa.physical_exchanges {
            let mut pair = [normalize(&exchange.from), normalize(&exchange.to)];
            pair.sort();
            linked_pairs.insert((pair[0].clone(), pair[1].clone()));
        }
    }
    if !node_of_component.is_empty() {
        for la in &ast.logical_architecture {
            for exchange in &la.component_exchanges {
                let from_root = exchange.from_port.split('.').next().unwrap_or(&exchange.from_port);
                let to_root = exchange.to_port.split('.').next().unwrap_or(&exchange.to_port);
                if let (Some(node_a), Some(node_b)) =
                    (node_of_component.get(from_root), node_of_component.get(to_root))
                {
                    if node_a != node_b {
                        let mut pair = [node_a.to_string(), node_b.to_string()];
                        pair.sort();
                        if !linked_pairs.contains(&(pair[0].clone(), pair[1].clone())) {
                            lints.push(format!(
                                "component exchange '{}' crosses nodes '{}' and '{}' but no physical link or exchange connects them — behavioral exchanges must be transported (Arcadia)",
                                exchange.label.as_deref().unwrap_or(""),
                                node_a, node_b
                            ));
                        }
                    }
                }
            }
        }
    }

    lints
}

fn lint_functionless_components(comp: &LogicalComponent, lints: &mut Vec<String>) {
    if comp.functions.is_empty() && comp.sub_components.is_empty() {
        lints.push(format!(
            "logical component '{}' performs no functions — Arcadia expects logical components to realize behavior",
            comp.name
        ));
    }
    for sub in &comp.sub_components {
        lint_functionless_components(sub, lints);
    }
}

pub struct SemanticAnalyzer;

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self
    }
    
    pub fn analyze(&self, ast: &Model) -> Result<SemanticModel, String> {
        self.analyze_with_warnings(ast).map(|(model, _)| model)
    }

    /// Analyze and also return non-fatal diagnostics (unresolved exchange
    /// endpoints, ...). Dangling trace references remain hard errors.
    pub fn analyze_with_warnings(
        &self,
        ast: &Model,
    ) -> Result<(SemanticModel, Vec<String>), String> {
        let mut requirements = Vec::new();
        let mut components = Vec::new();
        let mut functions = Vec::new();
        let mut traces = Vec::new();
        let mut interfaces = Vec::new();
        let mut all_elements = HashMap::new();
        let mut duplicate_ids: Vec<String> = Vec::new();
        
        // Collect actors from operational analysis
        for oa in &ast.operational_analysis {
            for actor in &oa.actors {
                // Try actor.id first, then check attributes
                let actor_id = actor.id.as_ref().cloned()
                    .or_else(|| actor.attributes.get("id").and_then(|v| v.as_string()).map(|s| s.to_string()))
                    .unwrap_or_else(|| format!("ACT-{}", actor.name.replace(" ", "-")));
                
                let actor_type = actor.attributes.get("category")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Actor")
                    .to_string();
                
                let safety_level = actor.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let asil = actor.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                components.push(ComponentInfo {
                    id: actor_id.clone(),
                    name: actor.name.clone(),
                    component_type: actor_type,
                    level: "Operational".to_string(),
                    safety_level,
                    asil,
                    interfaces_in: Vec::new(),
                    interfaces_out: Vec::new(),
                    functions: Vec::new(),
                });
                
                register_element(&mut all_elements, &mut duplicate_ids, actor_id.clone(), ElementInfo::new(actor_id.clone(), actor.name.clone(), "Actor"));
            }
            
            // Register operational capabilities (realization targets for SA)
            for capability in &oa.capabilities {
                register_element(
                    &mut all_elements,
                    &mut duplicate_ids,
                    capability.id.clone(),
                    ElementInfo::new(capability.id.clone(), capability.name.clone(), "OperationalCapability"),
                );
            }

            // Collect traces from operational_analysis
            for trace in &oa.traces {
                traces.push(TraceInfo {
                    from: trace.from.clone(),
                    to: trace.to.clone(),
                    trace_type: trace.trace_type.clone(),
                    rationale: trace.attributes.get("rationale").and_then(|v| v.as_string()).map(|s| s.to_string()),
                });
            }
            
            // Collect operational entities with their nested activities
            for entity in &oa.entities {
                let entity_type = match entity.entity_type {
                    EntityType::Actor => "Actor",
                    EntityType::System => "System",
                    EntityType::Environment => "Environment",
                }.to_string();
                
                let safety_level = entity.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let asil = entity.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                // Collect activity IDs that belong to this entity
                let mut entity_function_ids = Vec::new();
                for activity in &entity.activities {
                    let activity_id = activity.attributes.get("id")
                        .and_then(|v| v.as_string())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| activity.id.clone());
                    entity_function_ids.push(activity_id.clone());
                    
                    // Register activity as function
                    let inputs = activity.attributes.get("inputs")
                        .and_then(|v| match v {
                            AttributeValue::List(list) => Some(list),
                            _ => None,
                        })
                        .map(|arr| arr.iter().filter_map(|v| v.as_string().map(|s| s.to_string())).collect())
                        .unwrap_or_else(Vec::new);
                    
                    let outputs = activity.attributes.get("outputs")
                        .and_then(|v| match v {
                            AttributeValue::List(list) => Some(list),
                            _ => None,
                        })
                        .map(|arr| arr.iter().filter_map(|v| v.as_string().map(|s| s.to_string())).collect())
                        .unwrap_or_else(Vec::new);
                    
                    functions.push(FunctionInfo {
                        id: activity_id.clone(),
                        name: activity.name.clone(),
                        inputs,
                        outputs,
                    });
                    
                    register_element(&mut all_elements, &mut duplicate_ids, activity_id.clone(), ElementInfo::new(activity_id, activity.name.clone(), "Activity"));
                }
                
                components.push(ComponentInfo {
                    id: entity.id.clone(),
                    name: entity.name.clone(),
                    component_type: entity_type,
                    level: "Operational".to_string(),
                    safety_level,
                    asil,
                    interfaces_in: Vec::new(),
                    interfaces_out: Vec::new(),
                    functions: entity_function_ids,
                });
                
                register_element(&mut all_elements, &mut duplicate_ids, entity.id.clone(), ElementInfo::new(entity.id.clone(), entity.name.clone(), "Entity"));
            }
            
            // Collect operational activities (recursively handle sub-activities)
            fn collect_activities_recursive(
                activity: &OperationalActivity,
                components: &mut Vec<ComponentInfo>,
                all_elements: &mut HashMap<String, ElementInfo>,
                duplicates: &mut Vec<String>,
            ) {
                // Use ID from attributes if available, otherwise use the struct id
                let activity_id = activity.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| activity.id.clone());
                
                let safety_level = activity.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let asil = activity.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                components.push(ComponentInfo {
                    id: activity_id.clone(),
                    name: activity.name.clone(),
                    component_type: "OperationalActivity".to_string(),
                    level: "Operational".to_string(),
                    safety_level,
                    asil,
                    interfaces_in: Vec::new(),
                    interfaces_out: Vec::new(),
                    functions: Vec::new(),
                });
                
                register_element(all_elements, duplicates, activity_id.clone(), ElementInfo::new(activity_id.clone(), activity.name.clone(), "OperationalActivity"));
                
                // Recursively collect sub-activities
                for sub_activity in &activity.sub_activities {
                    collect_activities_recursive(sub_activity, components, all_elements, duplicates);
                }
            }
            
            for activity in &oa.activities {
                collect_activities_recursive(activity, &mut components, &mut all_elements, &mut duplicate_ids);
            }
        }
        
        // Collect requirements from system analysis
        for sa in &ast.system_analysis {
            // Functional exchanges are data flows of the canonical model,
            // same as component and physical exchanges.
            for exchange in &sa.functional_exchanges {
                interfaces.push(InterfaceInfo {
                    name: exchange
                        .label
                        .clone()
                        .unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port)),
                    from: exchange.from_port.clone(),
                    to: exchange.to_port.clone(),
                });
            }

            for req in &sa.requirements {
                // Use ID from attributes if available, otherwise use struct id
                let req_id = req.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| req.id.clone());
                
                let description = req.attributes.get("description")
                    .and_then(|v| v.as_string())
                    .unwrap_or("")
                    .to_string();
                
                let priority = req.attributes.get("priority")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Medium")
                    .to_string();
                
                let category = req.attributes.get("category")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let safety_level = req.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                requirements.push(RequirementInfo {
                    id: req_id.clone(),
                    description,
                    priority,
                    category,
                    safety_level,
                });
                
                register_element(&mut all_elements, &mut duplicate_ids, req_id.clone(), ElementInfo::new(req_id.clone(), req_id.clone(), "Requirement"));
            }
            for concern in &sa.concerns {
                let concern_id = concern.attributes.get("id").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| concern.id.clone());
                let name = concern.attributes.get("name").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| concern.id.clone());
                register_element(&mut all_elements, &mut duplicate_ids, concern_id.clone(), ElementInfo::new(concern_id, name, "Concern"));
            }
            for stakeholder in &sa.stakeholders {
                let stakeholder_id = stakeholder.attributes.get("id").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| stakeholder.id.clone());
                let name = stakeholder.attributes.get("name").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| stakeholder.id.clone());
                register_element(&mut all_elements, &mut duplicate_ids, stakeholder_id.clone(), ElementInfo::new(stakeholder_id, name, "Stakeholder"));
            }
            
            // Collect system components
            for comp in &sa.components {
                let comp_id = comp.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .unwrap_or(&comp.name)
                    .to_string();
                
                let comp_type = comp.attributes.get("type")
                    .and_then(|v| v.as_string())
                    .unwrap_or("System")
                    .to_string();
                
                let safety_level = comp.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let asil = comp.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                components.push(ComponentInfo {
                    id: comp_id.clone(),
                    name: comp.name.clone(),
                    component_type: comp_type,
                    level: "System".to_string(),
                    safety_level,
                    asil,
                    interfaces_in: Vec::new(),
                    interfaces_out: Vec::new(),
                    functions: Vec::new(),
                });
                
                register_element(&mut all_elements, &mut duplicate_ids, comp_id.clone(), ElementInfo::new(comp_id.clone(), comp.name.clone(), "SystemComponent"));
                for port in &comp.ports {
                    let port_id = format!("{}.{}", comp_id, port.name);
                    register_element(&mut all_elements, &mut duplicate_ids, port_id.clone(), ElementInfo::new(port_id, port.name.clone(), "ComponentPort"));
                }
            }
            
            // Collect system functions (recursively handle sub-functions)
            fn collect_system_functions_recursive(
                func: &SystemFunction,
                all_elements: &mut HashMap<String, ElementInfo>,
                duplicates: &mut Vec<String>,
            ) {
                let func_id = func.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| func.id.clone());

                register_element(all_elements, duplicates, func_id.clone(), ElementInfo::new(func_id.clone(), func.name.clone(), "SystemFunction"));

                for port in &func.ports {
                    let port_id = format!("{}.{}", func_id, port.name);
                    register_element(
                        all_elements,
                        duplicates,
                        port_id.clone(),
                        ElementInfo::new(port_id, port.name.clone(), "FunctionPort"),
                    );
                }

                // Recursively collect sub-functions
                for sub_func in &func.sub_functions {
                    collect_system_functions_recursive(sub_func, all_elements, duplicates);
                }
            }

            for func in &sa.functions {
                collect_system_functions_recursive(func, &mut all_elements, &mut duplicate_ids);
            }
        }
        
        // Collect components and interfaces from logical architecture
        for la in &ast.logical_architecture {
            // Collect interfaces
            for interface in &la.interfaces {
                interfaces.push(InterfaceInfo {
                    name: interface.name.clone(),
                    from: interface.from.clone(),
                    to: interface.to.clone(),
                });
            }
            
            // Collect component_exchanges as interfaces
            for exchange in &la.component_exchanges {
                interfaces.push(InterfaceInfo {
                    name: exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port)),
                    from: exchange.from_port.clone(),
                    to: exchange.to_port.clone(),
                });
            }
            
            // Collect logical components recursively: nested sub-components are
            // model elements in their own right (identity, trace/exchange targets).
            fn collect_logical_component(
                comp: &LogicalComponent,
                components: &mut Vec<ComponentInfo>,
                functions: &mut Vec<FunctionInfo>,
                all_elements: &mut HashMap<String, ElementInfo>,
                duplicates: &mut Vec<String>,
            ) {
                let comp_id = comp.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .unwrap_or(&comp.name)
                    .to_string();

                let comp_type = comp.attributes.get("type")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Logical")
                    .to_string();

                let safety_level = comp.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());

                let asil = comp.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());

                let interfaces_in: Vec<InterfacePortInfo> = comp.interfaces_in.iter()
                    .map(|iface| InterfacePortInfo {
                        name: iface.name.clone(),
                        protocol: iface.protocol.clone(),
                        format: iface.format.clone(),
                    })
                    .collect();

                let interfaces_out: Vec<InterfacePortInfo> = comp.interfaces_out.iter()
                    .map(|iface| InterfacePortInfo {
                        name: iface.name.clone(),
                        protocol: iface.protocol.clone(),
                        format: iface.format.clone(),
                    })
                    .collect();

                let comp_functions: Vec<String> = comp.functions.iter()
                    .map(|f| f.name.clone())
                    .collect();

                let layer = comp.attributes.get("layer")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Logical")
                    .to_string();

                components.push(ComponentInfo {
                    id: comp_id.clone(),
                    name: comp.name.clone(),
                    component_type: comp_type,
                    level: layer,
                    safety_level,
                    asil,
                    interfaces_in,
                    interfaces_out,
                    functions: comp_functions,
                });

                register_element(all_elements, duplicates, comp_id.clone(), ElementInfo::new(comp_id.clone(), comp.name.clone(), "Component"));

                for interface_def in &comp.interfaces_in {
                    register_element(all_elements, duplicates, 
                        format!("{}_{}", comp_id, interface_def.name),
                        ElementInfo::new(
                            format!("{}_{}", comp_id, interface_def.name),
                            format!("{} IN", interface_def.name),
                            "InterfaceIn",
                        ),
                    );
                }

                for interface_def in &comp.interfaces_out {
                    register_element(all_elements, duplicates, 
                        format!("{}_{}", comp_id, interface_def.name),
                        ElementInfo::new(
                            format!("{}_{}", comp_id, interface_def.name),
                            format!("{} OUT", interface_def.name),
                            "InterfaceOut",
                        ),
                    );
                }

                for func in &comp.functions {
                    register_level_function(func, "Function", functions, all_elements, duplicates);
                }

                for port in &comp.ports {
                    let port_id = format!("{}.{}", comp_id, port.name);
                    register_element(
                        all_elements,
                        duplicates,
                        port_id.clone(),
                        ElementInfo::new(port_id, port.name.clone(), "ComponentPort"),
                    );
                }

                for sub in &comp.sub_components {
                    collect_logical_component(sub, components, functions, all_elements, duplicates);
                }
            }

            for comp in &la.components {
                collect_logical_component(comp, &mut components, &mut functions, &mut all_elements, &mut duplicate_ids);
            }
            for func in &la.functions {
                register_level_function(func, "Function", &mut functions, &mut all_elements, &mut duplicate_ids);
            }
            for exchange in &la.functional_exchanges {
                interfaces.push(InterfaceInfo {
                    name: exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port)),
                    from: exchange.from_port.clone(),
                    to: exchange.to_port.clone(),
                });
            }
        }
        
        // Collect components from physical architecture (nodes)
        for pa in &ast.physical_architecture {
            // Collect physical exchanges as interfaces so the canonical model
            // carries every cross-component data flow (logical and physical)
            for exchange in &pa.physical_exchanges {
                interfaces.push(InterfaceInfo {
                    name: exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from, exchange.to)),
                    from: exchange.from.clone(),
                    to: exchange.to.clone(),
                });
            }

            for node in &pa.nodes {
                let node_id = node.attributes.get("id")
                    .and_then(|v| v.as_string())
                    .unwrap_or(&node.name)
                    .to_string();
                
                let node_type = node.attributes.get("type")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Physical")
                    .to_string();
                
                let safety_level = node.attributes.get("safety_level")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let asil = node.attributes.get("asil")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string());
                
                let layer = node.attributes.get("layer")
                    .and_then(|v| v.as_string())
                    .unwrap_or("Physical")
                    .to_string();
                
                components.push(ComponentInfo {
                    id: node_id.clone(),
                    name: node.name.clone(),
                    component_type: node_type,
                    level: layer,
                    safety_level,
                    asil,
                    interfaces_in: Vec::new(),
                    interfaces_out: Vec::new(),
                    functions: Vec::new(),
                });
                
                register_element(&mut all_elements, &mut duplicate_ids, node_id.clone(), ElementInfo::new(node_id.clone(), node.name.clone(), "Component"));

                for port in &node.ports {
                    let port_id = format!("{}.{}", node_id, port.name);
                    register_element(
                        &mut all_elements,
                        &mut duplicate_ids,
                        port_id.clone(),
                        ElementInfo::new(port_id, port.name.clone(), "PhysicalPort"),
                    );
                }
                for port in &node.component_ports {
                    let port_id = format!("{}.{}", node_id, port.name);
                    register_element(&mut all_elements, &mut duplicate_ids, port_id.clone(), ElementInfo::new(port_id, port.name.clone(), "ComponentPort"));
                }
                for func in &node.functions {
                    register_level_function(func, "Function", &mut functions, &mut all_elements, &mut duplicate_ids);
                }
                // Behavior components and the physical functions they perform.
                for behavior in &node.behavior_components {
                    register_element(
                        &mut all_elements,
                        &mut duplicate_ids,
                        behavior.id.clone(),
                        ElementInfo::new(behavior.id.clone(), behavior.name.clone(), "BehaviorComponent"),
                    );
                    for func in &behavior.functions {
                        register_level_function(func, "Function", &mut functions, &mut all_elements, &mut duplicate_ids);
                    }
                    for port in &behavior.ports {
                        let port_id = format!("{}.{}", behavior.id, port.name);
                        register_element(&mut all_elements, &mut duplicate_ids, port_id.clone(), ElementInfo::new(port_id, port.name.clone(), "ComponentPort"));
                    }
                }
            }
            for func in &pa.functions {
                register_level_function(func, "Function", &mut functions, &mut all_elements, &mut duplicate_ids);
            }
            for exchange in &pa.functional_exchanges {
                interfaces.push(InterfaceInfo {
                    name: exchange.label.clone().unwrap_or_else(|| format!("{} -> {}", exchange.from_port, exchange.to_port)),
                    from: exchange.from_port.clone(),
                    to: exchange.to_port.clone(),
                });
            }
        }
        
        // Collect traces
        for trace in &ast.traces {
            let rationale = trace.attributes.get("rationale")
                .and_then(|v| v.as_string())
                .map(|s| s.to_string());
            
            traces.push(TraceInfo {
                from: trace.from.clone(),
                to: trace.to.clone(),
                trace_type: trace.trace_type.clone(),
                rationale,
            });
        }
        
        // Collect missions, capabilities, and functional chains (SA + LA),
        // registering their identities BEFORE resolving their references.
        let mut missions_info = Vec::new();
        let capabilities_info;
        let mut chains_info = Vec::new();

        for sa in &ast.system_analysis {
            for mission in &sa.missions {
                register_element(
                    &mut all_elements,
                    &mut duplicate_ids,
                    mission.id.clone(),
                    ElementInfo::new(mission.id.clone(), mission.name.clone(), "Mission"),
                );
                missions_info.push(MissionInfo { id: mission.id.clone(), name: mission.name.clone() });
            }
        }
        // System actors and operational processes can be involved in
        // capabilities: they need an identity like any other element.
        for actor in ast.system_analysis.iter().flat_map(|sa| &sa.external_actors) {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                actor.id.clone(),
                ElementInfo::new(actor.id.clone(), actor.name.clone(), "SystemActor"),
            );
            for port in &actor.ports {
                let port_id = format!("{}.{}", actor.id, port.name);
                register_element(&mut all_elements, &mut duplicate_ids, port_id.clone(), ElementInfo::new(port_id, port.name.clone(), "ComponentPort"));
            }
        }
        let mut early_reference_errors: Vec<String> = Vec::new();
        for process in ast.operational_analysis.iter().flat_map(|oa| &oa.processes) {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                process.id.clone(),
                ElementInfo::new(process.id.clone(), process.name.clone(), "OperationalProcess"),
            );
            for control in &process.controls {
                register_element(&mut all_elements, &mut duplicate_ids, control.id.clone(), ElementInfo::new(control.id.clone(), control.name.clone(), "ControlNode"));
            }
            let mut ends: std::collections::HashSet<&str> = process.involves.iter().map(String::as_str).collect();
            ends.extend(process.controls.iter().flat_map(|c| [c.name.as_str(), c.id.as_str()]));
            for link in &process.sequences {
                let name = format!("{} -> {}", link.from, link.to);
                register_element(&mut all_elements, &mut duplicate_ids, link.id.clone(), ElementInfo::new(link.id.clone(), name, "SequenceLink"));
                for end in [&link.from, &link.to] {
                    if !ends.contains(end.as_str()) {
                        early_reference_errors.push(format!(
                            "operational_process '{}': sequence '{}' -> '{}': '{end}' is neither a step of the process nor one of its control nodes",
                            process.name, link.from, link.to
                        ));
                    }
                }
            }
        }
        let capability_sources: Vec<(&Capability, &str)> = ast
            .system_analysis
            .iter()
            .flat_map(|sa| sa.capabilities.iter().map(|c| (c, "System")))
            .chain(
                ast.logical_architecture
                    .iter()
                    .flat_map(|la| la.capability_realizations.iter().map(|c| (c, "Realization"))),
            )
            .chain(
                ast.physical_architecture
                    .iter()
                    .flat_map(|pa| pa.capability_realizations.iter().map(|c| (c, "PhysicalRealization"))),
            )
            .collect();
        for (capability, kind) in &capability_sources {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                capability.id.clone(),
                ElementInfo::new(capability.id.clone(), capability.name.clone(), format!("{}Capability", kind)),
            );
        }
        // Interactions and communication means are elements a trace can
        // name: by their `id:`, else their label. Two written alike without
        // an id share one: the first keeps it.
        for oa in &ast.operational_analysis {
            let interactions = oa.exchanges.iter().map(|e| (e, "OperationalExchange"));
            let means = oa.communication_means.iter().map(|e| (e, "CommunicationMean"));
            for (exchange, kind) in interactions.chain(means) {
                let written = exchange.attributes.get("id").and_then(|v| v.as_string()).map(str::to_string);
                let Some(id) = written.or_else(|| exchange.label.clone()) else { continue };
                if all_elements.contains_key(&id) {
                    continue;
                }
                let name = exchange.label.clone().unwrap_or_else(|| id.clone());
                register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id, name, kind));
            }
        }
        let chain_sources: Vec<&FunctionalChain> = ast
            .system_analysis
            .iter()
            .flat_map(|sa| sa.functional_chains.iter())
            .chain(ast.logical_architecture.iter().flat_map(|la| la.functional_chains.iter()))
            .chain(ast.physical_architecture.iter().flat_map(|pa| pa.functional_chains.iter()))
            .collect();
        // Exchanges are elements too: a realization across levels names them.
        for sa in &ast.system_analysis {
            for exchange in &sa.functional_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "FunctionalExchange"));
            }
            for exchange in &sa.component_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "ComponentExchange"));
            }
        }
        for la in &ast.logical_architecture {
            for exchange in &la.functional_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "FunctionalExchange"));
            }
            for exchange in &la.component_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "ComponentExchange"));
            }
        }
        for pa in &ast.physical_architecture {
            for exchange in &pa.functional_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "FunctionalExchange"));
            }
            for exchange in &pa.physical_exchanges {
                register_element(&mut all_elements, &mut duplicate_ids, exchange.id.clone(), ElementInfo::new(exchange.id.clone(), exchange.label.clone().unwrap_or_else(|| exchange.id.clone()), "PhysicalExchange"));
            }
        }
        for chain in &chain_sources {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                chain.id.clone(),
                ElementInfo::new(chain.id.clone(), chain.name.clone(), "FunctionalChain"),
            );
            // Control nodes and sequence links are elements too (a trace
            // or a diagram can name them).
            for control in &chain.controls {
                register_element(&mut all_elements, &mut duplicate_ids, control.id.clone(), ElementInfo::new(control.id.clone(), control.name.clone(), "ControlNode"));
            }
            for link in &chain.sequences {
                let name = format!("{} -> {}", link.from, link.to);
                register_element(&mut all_elements, &mut duplicate_ids, link.id.clone(), ElementInfo::new(link.id.clone(), name, "SequenceLink"));
            }
        }

        // Resolve involves/realizes/mission references (dangling = error, like traces)
        let mut reference_errors = early_reference_errors;
        {
            let resolve = |reference: &str, context: String, errors: &mut Vec<String>| -> Option<String> {
                if all_elements.contains_key(reference) {
                    return Some(reference.to_string());
                }
                let matches: Vec<&ElementInfo> =
                    all_elements.values().filter(|e| e.name == reference).collect();
                match matches.as_slice() {
                    [single] => Some(single.id.clone()),
                    [] => {
                        errors.push(format!("{}: unknown element '{}'", context, reference));
                        None
                    }
                    _ => {
                        errors.push(format!("{}: ambiguous name '{}' — use an id", context, reference));
                        None
                    }
                }
            };

            capabilities_info = super::capability_semantics::resolve_capabilities(ast, &all_elements, &mut reference_errors);
            for chain in &chain_sources {
                let involves: Vec<String> = chain
                    .involves
                    .iter()
                    .filter_map(|r| resolve(r, format!("functional_chain '{}' involves", chain.name), &mut reference_errors))
                    .collect();
                // A sequence link joins steps of this chain (as written or
                // as resolved) and its control nodes; nothing else.
                let mut ends: std::collections::HashSet<&str> = involves.iter().map(String::as_str).collect();
                ends.extend(chain.involves.iter().map(String::as_str));
                ends.extend(chain.controls.iter().flat_map(|c| [c.name.as_str(), c.id.as_str()]));
                for link in &chain.sequences {
                    for end in [&link.from, &link.to] {
                        if !ends.contains(end.as_str()) {
                            reference_errors.push(format!(
                                "functional_chain '{}': sequence '{}' -> '{}': '{end}' is neither a step of the chain nor one of its control nodes",
                                chain.name, link.from, link.to
                            ));
                        }
                    }
                }
                chains_info.push(FunctionalChainInfo {
                    id: chain.id.clone(),
                    name: chain.name.clone(),
                    involves,
                });
            }
        }
        let mut deferred_warnings: Vec<String> = Vec::new();

        // Data model: classes, data types, exchange items — with identity.
        for class_def in &ast.classes {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                class_def.id.clone(),
                ElementInfo::new(class_def.id.clone(), class_def.name.clone(), "Class"),
            );
        }
        for association in &ast.associations {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                association.id.clone(),
                ElementInfo::new(association.id.clone(), association.name.clone(), "Association"),
            );
        }
        for analysis in &ast.security_analysis {
            for threat in &analysis.threats {
                register_element(
                    &mut all_elements,
                    &mut duplicate_ids,
                    threat.id.clone(),
                    ElementInfo::new(threat.id.clone(), threat.name.clone(), "Threat"),
                );
            }
            for asset in &analysis.assets {
                register_element(
                    &mut all_elements,
                    &mut duplicate_ids,
                    asset.id.clone(),
                    ElementInfo::new(asset.id.clone(), asset.name.clone(), "PrimaryAsset"),
                );
            }
        }
        // An association joins two declared classes; its role is a field of
        // the class owning the navigable end.
        for association in &ast.associations {
            let class_of = |reference: &str| -> Option<&super::ast::ClassDef> {
                ast.classes.iter().find(|c| c.id == reference).or_else(|| {
                    let named: Vec<&super::ast::ClassDef> = ast.classes.iter().filter(|c| c.name == reference).collect();
                    match named.as_slice() {
                        [single] => Some(single),
                        _ => None,
                    }
                })
            };
            for (end, role) in [(&association.from, "from"), (&association.to, "to")] {
                if class_of(end).is_none() {
                    reference_errors.push(format!("association '{}': {role} '{end}' is not a declared class (by id or unambiguous name)", association.name));
                }
            }
            if let (Some(owner), Some(role)) = (class_of(&association.from), &association.role) {
                if !owner.fields.iter().any(|field| &field.name == role) {
                    reference_errors.push(format!("association '{}': role '{role}' is not a field of class '{}'", association.name, owner.name));
                }
            }
        }
        for data_type in &ast.data_types {
            let kind = if data_type.enumeration_values.is_some() { "Enumeration" } else { "DataType" };
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                data_type.id.clone(),
                ElementInfo::new(data_type.id.clone(), data_type.name.clone(), kind),
            );
        }
        for item in &ast.exchange_items {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                item.id.clone(),
                ElementInfo::new(item.id.clone(), item.name.clone(), "ExchangeItem"),
            );
        }
        for item in &ast.exchange_items {
            for element in &item.elements {
                if !all_elements.contains_key(element)
                    && !all_elements.values().any(|e| e.name == *element)
                {
                    reference_errors.push(format!(
                        "exchange_item '{}': element '{}' does not match any declared class or data type",
                        item.name, element
                    ));
                }
            }
            for parameter in &item.parameters {
                let element = &parameter.type_ref;
                if !all_elements.contains_key(element)
                    && !all_elements.values().any(|e| e.name == *element)
                {
                    reference_errors.push(format!(
                        "exchange_item '{}': parameter '{}' is of '{}', which does not match any declared class or data type",
                        item.name, parameter.name, element
                    ));
                }
            }
        }

        // Physical links get identity by their `id:`, else by name; paths
        // reference them either way.
        for pa in &ast.physical_architecture {
            for link in &pa.links {
                if !link.name.is_empty() {
                    let key = link.attributes.get("id").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| link.name.clone());
                    register_element(
                        &mut all_elements,
                        &mut duplicate_ids,
                        key.clone(),
                        ElementInfo::new(key, link.name.clone(), "PhysicalLink"),
                    );
                }
            }
            for path in &pa.paths {
                register_element(
                    &mut all_elements,
                    &mut duplicate_ids,
                    path.id.clone(),
                    ElementInfo::new(path.id.clone(), path.name.clone(), "PhysicalPath"),
                );
                for link_ref in &path.involves {
                    let is_link = all_elements
                        .get(link_ref)
                        .map(|e| e.element_type == "PhysicalLink")
                        .unwrap_or(false)
                        || all_elements
                            .values()
                            .any(|e| e.element_type == "PhysicalLink" && e.name == *link_ref);
                    if !is_link {
                        reference_errors.push(format!(
                            "physical_path '{}': '{}' does not match any declared physical link",
                            path.name, link_ref
                        ));
                    }
                }
            }
        }

        // When exchange items are declared, exchanges referencing unknown
        // items get a warning (the data-model feature is in use).
        if !ast.exchange_items.is_empty() {
            let item_names: std::collections::HashSet<&str> = ast
                .exchange_items
                .iter()
                .flat_map(|i| [i.id.as_str(), i.name.as_str()])
                .collect();
            for sa in &ast.system_analysis {
                for exchange in &sa.functional_exchanges {
                    // Only an item the author named: the default `Data` of an
                    // exchange written without one is not a reference.
                    let named = exchange.attributes.contains_key("exchange_item") || exchange.attributes.contains_key("data_type");
                    if named && !item_names.contains(exchange.data_type.as_str()) {
                        deferred_warnings.push(format!(
                            "functional_exchange '{}': exchange item '{}' is not declared as an exchange_item",
                            exchange.label.as_deref().unwrap_or(""),
                            exchange.data_type
                        ));
                    }
                }
            }
        }

        // The level blocks are elements by their written id: a machine or a
        // scenario owned by the level names it.
        let levels = ast.operational_analysis.iter().map(|l| (&l.id, &l.name, "OperationalAnalysis"))
            .chain(ast.system_analysis.iter().map(|l| (&l.id, &l.name, "SystemAnalysis")))
            .chain(ast.logical_architecture.iter().map(|l| (&l.id, &l.name, "LogicalArchitecture")))
            .chain(ast.physical_architecture.iter().map(|l| (&l.id, &l.name, "PhysicalArchitecture")))
            .chain(ast.epbs.iter().map(|l| (&l.id, &l.name, "Epbs")));
        for (id, name, kind) in levels {
            if !id.is_empty() && !all_elements.contains_key(id) {
                register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id.clone(), name.clone(), kind));
            }
        }
        // State machines and scenarios: register identities and validate
        // their internal references (declared states, participants).
        for machine in &ast.state_machines {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                machine.name.clone(),
                ElementInfo::new(machine.name.clone(), machine.name.clone(), "StateMachine"),
            );
            // States at every depth: a region's states are the machine's.
            fn collect_states<'a>(states: &'a [super::ast::State], into: &mut std::collections::HashSet<&'a str>) {
                for state in states {
                    into.insert(state.name.as_str());
                    collect_states(&state.sub_states, into);
                }
            }
            let mut state_names: std::collections::HashSet<&str> = std::collections::HashSet::new();
            collect_states(&machine.states, &mut state_names);
            // States and transitions are elements a trace can name: by their
            // written id, else `Machine.State` / `Machine.From->To`.
            fn register_states(machine: &str, states: &[super::ast::State], all_elements: &mut HashMap<String, ElementInfo>, duplicates: &mut Vec<String>) {
                for state in states {
                    let id = if state.id.is_empty() { format!("{machine}.{}", state.name) } else { state.id.clone() };
                    register_element(all_elements, duplicates, id.clone(), ElementInfo::new(id, state.name.clone(), "State"));
                    register_states(machine, &state.sub_states, all_elements, duplicates);
                }
            }
            register_states(&machine.name, &machine.states, &mut all_elements, &mut duplicate_ids);
            if let Some(owner) = machine.attributes.get("owner").and_then(|v| v.as_string()) {
                if !all_elements.contains_key(owner) && !all_elements.values().any(|e| e.name == owner) {
                    deferred_warnings.push(format!("state_machine '{}': owner '{owner}' is not a declared element", machine.name));
                }
            }
            for transition in &machine.transitions {
                let id = if transition.id.is_empty() { format!("{}.{}->{}", machine.name, transition.from, transition.to) } else { transition.id.clone() };
                let name = format!("{} -> {}", transition.from, transition.to);
                register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id, name, "Transition"));
            }
            for region in &machine.regions {
                if !region.initial.is_empty() && !state_names.contains(region.initial.as_str()) {
                    reference_errors.push(format!(
                        "state_machine '{}': region '{}': initial state '{}' is not declared",
                        machine.name, region.name, region.initial
                    ));
                }
            }
            if !machine.initial_state.is_empty() && !state_names.contains(machine.initial_state.as_str()) {
                reference_errors.push(format!(
                    "state_machine '{}': initial state '{}' is not declared",
                    machine.name, machine.initial_state
                ));
            }
            for transition in &machine.transitions {
                for (endpoint, role) in [(&transition.from, "from"), (&transition.to, "to")] {
                    if !state_names.contains(endpoint.as_str()) {
                        reference_errors.push(format!(
                            "state_machine '{}': transition {} '{}' is not a declared state or mode",
                            machine.name, role, endpoint
                        ));
                    }
                }
                if !transition.trigger.is_empty()
                    && !all_elements.contains_key(&transition.trigger)
                    && !all_elements.values().any(|e| e.name == transition.trigger)
                {
                    deferred_warnings.push(format!(
                        "state_machine '{}': trigger '{}' does not match any declared element (Arcadia: transitions are commanded by functional dataflow)",
                        machine.name, transition.trigger
                    ));
                }
            }
        }
        // The product breakdown: systems, subsystems and items are elements
        // (a scenario's lifeline may stand for a configuration item).
        for epbs in &ast.epbs {
            let id_of = |attributes: &HashMap<String, AttributeValue>, name: &str| attributes.get("id").and_then(|v| v.as_string()).map(str::to_string).unwrap_or_else(|| name.to_string());
            for system in &epbs.systems {
                let id = id_of(&system.attributes, &system.name);
                register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id, system.name.clone(), "EpbsSystem"));
                for subsystem in &system.subsystems {
                    let id = id_of(&subsystem.attributes, &subsystem.name);
                    register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id, subsystem.name.clone(), "EpbsSubsystem"));
                    for item in &subsystem.items {
                        let id = id_of(&item.attributes, &item.name);
                        register_element(&mut all_elements, &mut duplicate_ids, id.clone(), ElementInfo::new(id, item.name.clone(), "EpbsItem"));
                    }
                }
            }
        }
        // A threat applies to declared assets, involves declared elements and
        // (checked here, once exchange items and classes are registered too)
        // has a kind of the model's threat kinds; an asset's members are
        // declared elements and its security needs are on the declared scales.
        {
            let by_name = |reference: &str, kinds: &[&str]| -> Vec<String> {
                all_elements
                    .values()
                    .filter(|e| e.name == reference && (kinds.is_empty() || kinds.contains(&e.element_type.as_str())))
                    .map(|e| e.id.clone())
                    .collect()
            };
            let check_reference = |owner_kind: &str, owner: &str, role: &str, reference: &str, kinds: &[&str], errors: &mut Vec<String>| {
                let by_id = all_elements.get(reference).filter(|e| kinds.is_empty() || kinds.contains(&e.element_type.as_str()));
                if by_id.is_some() {
                    return;
                }
                match by_name(reference, kinds).len() {
                    1 => {}
                    0 => errors.push(format!(
                        "{owner_kind} '{owner}': {role} '{reference}' is not a declared {}",
                        if kinds.is_empty() { "element".to_string() } else { kinds.join(" or ") }
                    )),
                    _ => errors.push(format!("{owner_kind} '{owner}': {role} '{reference}' is an ambiguous name, use an id")),
                }
            };
            // A requirement's concerns, subject and constraints (SysML v2 frame, subject, require, assume).
            for sa in &ast.system_analysis {
                for requirement in &sa.requirements {
                    let attrs = &requirement.attributes;
                    let id = attrs.get("id").and_then(|v| v.as_string()).unwrap_or(&requirement.id);
                    if let Some(AttributeValue::List(items)) = attrs.get("frames") {
                        for concern in items.iter().filter_map(|i| i.as_string()) {
                            check_reference("requirement", id, "frames", concern, &["Concern"], &mut reference_errors);
                        }
                    }
                    if let Some(subject) = attrs.get("subject").and_then(|v| v.as_string()) {
                        check_reference("requirement", id, "subject", subject, &[], &mut reference_errors);
                    }
                    for key in ["require", "assume"] {
                        let texts: Vec<&str> = match attrs.get(key) {
                            Some(AttributeValue::List(items)) => items.iter().filter_map(|i| i.as_string()).collect(),
                            Some(AttributeValue::String(one)) => vec![one.as_str()],
                            _ => Vec::new(),
                        };
                        for text in texts {
                            if let Err(error) = super::simulation::expects::check_constraint(text) {
                                reference_errors.push(format!("requirement '{id}': {key} \"{text}\": {error}"));
                            }
                        }
                    }
                }
            }
            reference_errors.extend(super::occurrences::check(ast));
            let scales = ast.security_scales.as_ref();
            let threat_kinds = scales.and_then(|s| s.scale("threat_kinds"));
            for analysis in &ast.security_analysis {
                for threat in &analysis.threats {
                    for asset in &threat.applies_to {
                        check_reference("threat", &threat.name, "applies_to", asset, &["PrimaryAsset"], &mut reference_errors);
                    }
                    for element in &threat.involves {
                        check_reference("threat", &threat.name, "involves", element, &[], &mut reference_errors);
                    }
                    if let (Some(kind), Some(kinds)) = (&threat.kind, &threat_kinds) {
                        if !kinds.iter().any(|k| k == kind) {
                            reference_errors.push(format!("threat '{}': kind '{kind}' is not one of the threat kinds {:?}", threat.name, kinds));
                        }
                    }
                    check_security_needs("threat", &threat.name, &threat.attributes, scales, &mut deferred_warnings);
                }
                for asset in &analysis.assets {
                    for member in &asset.members {
                        check_reference("asset", &asset.name, "members", member, &[], &mut reference_errors);
                    }
                    check_security_needs("asset", &asset.name, &asset.attributes, scales, &mut deferred_warnings);
                }
            }
        }
        // A chain or process may be declared under a capability, a capability
        // realization, a threat or a function (`owner:`), by id or name.
        {
            let known = |reference: &str| all_elements.contains_key(reference) || all_elements.values().any(|e| e.name == reference);
            let processes = ast.operational_analysis.iter().flat_map(|oa| oa.processes.iter()).map(|p| (p, "operational_process"));
            for (chain, keyword) in chain_sources.iter().copied().map(|c| (c, "functional_chain")).chain(processes) {
                if let Some(owner) = chain.attributes.get("owner").and_then(|v| v.as_string()) {
                    if !known(owner) {
                        deferred_warnings.push(format!("{keyword} '{}': owner '{owner}' is not a declared element", chain.name));
                    }
                }
            }
        }
        for scenario in &ast.scenarios {
            register_element(
                &mut all_elements,
                &mut duplicate_ids,
                scenario.name.clone(),
                ElementInfo::new(scenario.name.clone(), scenario.name.clone(), "Scenario"),
            );
            // A trace may name the scenario by its id as well.
            if !scenario.id.is_empty() && !all_elements.contains_key(&scenario.id) {
                register_element(&mut all_elements, &mut duplicate_ids, scenario.id.clone(), ElementInfo::new(scenario.id.clone(), scenario.name.clone(), "Scenario"));
            }
            let mut participant_ids: std::collections::HashSet<String> =
                std::collections::HashSet::new();
            for participant in &scenario.participants {
                let resolved = if all_elements.contains_key(&participant.id) {
                    Some(participant.id.clone())
                } else {
                    let matches: Vec<&ElementInfo> = all_elements
                        .values()
                        .filter(|e| e.name == participant.id)
                        .collect();
                    match matches.as_slice() {
                        [single] => Some(single.id.clone()),
                        _ => None,
                    }
                };
                match resolved {
                    Some(id) => {
                        participant_ids.insert(id);
                        participant_ids.insert(participant.id.clone());
                    }
                    None => reference_errors.push(format!(
                        "scenario '{}': participant '{}' does not match any declared element",
                        scenario.name, participant.id
                    )),
                }
            }
            for message in &scenario.messages {
                for (endpoint, role) in [(&message.from, "from"), (&message.to, "to")] {
                    if !participant_ids.contains(endpoint.as_str()) {
                        reference_errors.push(format!(
                            "scenario '{}': message {} '{}' is not one of the scenario participants",
                            scenario.name, role, endpoint
                        ));
                    }
                }
            }
            // What a message carries and whom a scenario belongs to are
            // references too; unknown ones are warnings (the model stands
            // without them).
            let known = |reference: &str, all: &HashMap<String, ElementInfo>| all.contains_key(reference) || all.values().any(|e| e.name == reference);
            for message in &scenario.messages {
                if let Some(exchange) = message.attributes.get("exchange").and_then(|v| v.as_string()) {
                    if !known(exchange, &all_elements) {
                        deferred_warnings.push(format!("scenario '{}': message '{}' carries exchange '{exchange}', which is not declared", scenario.name, message.label));
                    }
                }
            }
            if let Some(owner) = scenario.attributes.get("owner").and_then(|v| v.as_string()) {
                if !known(owner, &all_elements) {
                    deferred_warnings.push(format!("scenario '{}': owner '{owner}' is not a declared element", scenario.name));
                }
            }
            // An invariant sits on a participant and names a declared state
            // (or mode) or function, by id or unambiguous name.
            for invariant in &scenario.invariants {
                let what = format!("scenario '{}': {} '{}' on '{}'", scenario.name, invariant.kind.keyword(), invariant.name, invariant.lifeline);
                if !participant_ids.contains(invariant.lifeline.as_str()) {
                    reference_errors.push(format!("{what}: '{}' is not one of the scenario participants", invariant.lifeline));
                }
                let wanted: &[&str] = match invariant.kind {
                    super::ast::InvariantKind::State => &["State"],
                    super::ast::InvariantKind::Function => &["SystemFunction", "Function", "LogicalFunction", "PhysicalFunction", "OperationalActivity"],
                };
                let fits = |element: &ElementInfo| wanted.contains(&element.element_type.as_str());
                let by_id = all_elements.get(&invariant.name).filter(|e| fits(e)).is_some();
                let by_name = all_elements.values().filter(|e| e.name == invariant.name && fits(e)).count();
                if !by_id && by_name != 1 {
                    let expected = if invariant.kind == super::ast::InvariantKind::State { "state or mode" } else { "function" };
                    let why = if by_name > 1 { "is ambiguous: use an id" } else { "is not declared" };
                    reference_errors.push(format!("{what}: {expected} '{}' {why}", invariant.name));
                }
                register_element(&mut all_elements, &mut duplicate_ids, invariant.id.clone(), ElementInfo::new(invariant.id.clone(), invariant.name.clone(), "StateFragment"));
            }
        }

        if !reference_errors.is_empty() {
            return Err(format!(
                "{} unresolved reference(s):\n  {}",
                reference_errors.len(),
                reference_errors.join("\n  ")
            ));
        }

        // Resolve trace endpoints. Dangling references are compile errors:
        // a trace that points at nothing must never be silently dropped.
        let resolved_traces = Self::resolve_traces(traces, &all_elements)?;

        // Exchange endpoints are checked but only warned about for now:
        // port paths (Component.Port) are not first-class elements yet.
        let mut warnings = duplicate_ids;
        warnings.extend(deferred_warnings);
        warnings.extend(Self::check_exchange_endpoints(ast, &all_elements));
        warnings.extend(super::port_direction::check(ast));

        let name = ast
            .attributes
            .get("name")
            .and_then(|v| v.as_string())
            .map(|s| s.to_string());

        Ok((
            SemanticModel {
                name,
                requirements,
                components,
                functions,
                traces: resolved_traces,
                interfaces,
                missions: missions_info,
                capabilities: capabilities_info,
                functional_chains: chains_info,
                constraints: Vec::new(),
                types: Vec::new(),
                all_elements,
                simulations: HashMap::new(),
            },
            warnings,
        ))
    }

    /// Check that exchange/link endpoints reference known elements.
    /// A reference resolves if it matches an element id, an element name, or
    /// a dotted path whose first segment matches (Component.Port).
    fn check_exchange_endpoints(
        ast: &Model,
        elements: &HashMap<String, ElementInfo>,
    ) -> Vec<String> {
        let names: std::collections::HashSet<&str> =
            elements.values().map(|e| e.name.as_str()).collect();

        let resolves = |reference: &str| -> bool {
            if reference.is_empty() {
                return true; // absence is a parser-level concern
            }
            let root = reference.split('.').next().unwrap_or(reference);
            elements.contains_key(reference)
                || names.contains(reference)
                || elements.contains_key(root)
                || names.contains(root)
        };

        let mut warnings = Vec::new();
        let mut check = |kind: &str, label: &str, endpoint: &str, role: &str| {
            if !resolves(endpoint) {
                warnings.push(format!(
                    "{} '{}': '{}' ({}) does not match any declared element",
                    kind, label, endpoint, role
                ));
            }
        };

        for sa in &ast.system_analysis {
            for ex in &sa.functional_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("functional_exchange", label, &ex.from_port, "from");
                check("functional_exchange", label, &ex.to_port, "to");
            }
        }
        for sa in &ast.system_analysis {
            for ex in &sa.component_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("component_exchange", label, &ex.from_port, "from");
                check("component_exchange", label, &ex.to_port, "to");
            }
        }
        for la in &ast.logical_architecture {
            for ex in &la.component_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("component_exchange", label, &ex.from_port, "from");
                check("component_exchange", label, &ex.to_port, "to");
            }
            for ex in &la.functional_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("functional_exchange", label, &ex.from_port, "from");
                check("functional_exchange", label, &ex.to_port, "to");
            }
        }
        for pa in &ast.physical_architecture {
            for ex in &pa.functional_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("functional_exchange", label, &ex.from_port, "from");
                check("functional_exchange", label, &ex.to_port, "to");
            }
        }
        for pa in &ast.physical_architecture {
            for ex in &pa.physical_exchanges {
                let label = ex.label.as_deref().unwrap_or("");
                check("physical_exchange", label, &ex.from, "from");
                check("physical_exchange", label, &ex.to, "to");
            }
            for link in &pa.links {
                check("link", "", &link.from, "from");
                check("link", "", &link.to, "to");
            }
            // Arcadia allocation rules: deployments and behavior-component
            // allocations must point at declared elements.
            for node in &pa.nodes {
                for deployment in &node.deployments {
                    check("deployment", &node.name, &deployment.component, "component");
                }
                for behavior in &node.behavior_components {
                    for function in &behavior.allocated_functions {
                        check("behavior_component", &behavior.name, function, "allocated");
                    }
                    if let Some(component) = &behavior.allocated_component {
                        check("behavior_component", &behavior.name, component, "allocated_component");
                    }
                }
            }
        }

        warnings
    }

    /// Resolve each trace endpoint against the element registry, by id first
    /// and by (unambiguous) name second, normalizing endpoints to element ids.
    /// Unresolved or ambiguous references are errors.
    fn resolve_traces(
        traces: Vec<TraceInfo>,
        elements: &HashMap<String, ElementInfo>,
    ) -> Result<Vec<TraceInfo>, String> {
        // Name index: name -> ids (a name may be ambiguous)
        let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
        for element in elements.values() {
            by_name.entry(element.name.as_str()).or_default().push(element.id.as_str());
        }

        let resolve = |reference: &str, role: &str, trace: &TraceInfo| -> Result<String, String> {
            if elements.contains_key(reference) {
                return Ok(reference.to_string());
            }
            match by_name.get(reference).map(Vec::as_slice) {
                Some([single]) => Ok((*single).to_string()),
                Some(candidates) => {
                    // Sorted: the message must not depend on hash order.
                    let mut candidates = candidates.to_vec();
                    candidates.sort_unstable();
                    Err(format!(
                        "trace '{}' {} '{}': ambiguous name, matches ids {:?} — use an id",
                        trace.trace_type, role, reference, candidates
                    ))
                }
                None => Err(format!(
                    "trace '{} {} {}': unknown element '{}' ({}) — {}",
                    trace.from,
                    trace.trace_type,
                    trace.to,
                    reference,
                    role,
                    truncated_id_hint(reference, elements)
                        .unwrap_or_else(|| "declare it or fix the reference".to_string())
                )),
            }
        };

        let mut errors = Vec::new();
        let mut resolved = Vec::new();
        for mut trace in traces {
            match (
                resolve(&trace.from, "from", &trace),
                resolve(&trace.to, "to", &trace),
            ) {
                (Ok(from), Ok(to)) => {
                    trace.from = from;
                    trace.to = to;
                    resolved.push(trace);
                }
                (from_result, to_result) => {
                    errors.extend(from_result.err());
                    errors.extend(to_result.err());
                }
            }
        }

        if errors.is_empty() {
            Ok(resolved)
        } else {
            Err(format!(
                "{} unresolved trace reference(s):\n  {}",
                errors.len(),
                errors.join("\n  ")
            ))
        }
    }
}

impl SemanticModel {
    pub fn get_requirement(&self, id: &str) -> Option<&RequirementInfo> {
        self.requirements.iter().find(|r| r.id == id)
    }
    
    pub fn get_component(&self, id: &str) -> Option<&ComponentInfo> {
        self.components.iter().find(|c| c.id == id)
    }
    
    pub fn get_traces_from(&self, element_id: &str) -> Vec<&TraceInfo> {
        self.traces.iter()
            .filter(|t| t.from == element_id)
            .collect()
    }

    /// Change-impact analysis: everything transitively connected to the given
    /// element through traces (both directions), exchanges/interfaces,
    /// component-function allocations, and containment. BFS with the relation
    /// that reached each element and its distance from the change.
    pub fn impact_of(&self, element: &str) -> Option<Vec<ImpactEntry>> {
        // Resolve by id first, then by unambiguous name.
        let start_id = if self.all_elements.contains_key(element) {
            element.to_string()
        } else {
            let matches: Vec<&ElementInfo> = self
                .all_elements
                .values()
                .filter(|e| e.name == element)
                .collect();
            match matches.as_slice() {
                [single] => single.id.clone(),
                _ => return None,
            }
        };

        // Adjacency: element id -> [(neighbor id, relation description)]
        let mut graph: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let link = |graph: &mut HashMap<String, Vec<(String, String)>>,
                        a: &str,
                        b: &str,
                        forward: &str,
                        backward: &str| {
            graph.entry(a.to_string()).or_default().push((b.to_string(), forward.to_string()));
            graph.entry(b.to_string()).or_default().push((a.to_string(), backward.to_string()));
        };

        for trace in &self.traces {
            link(
                &mut graph,
                &trace.from,
                &trace.to,
                &format!("{} (trace)", trace.trace_type),
                &format!("is {}d by (trace)", trace.trace_type.trim_end_matches('s')),
            );
        }
        let resolve_endpoint = |endpoint: &str| -> Option<String> {
            if self.all_elements.contains_key(endpoint) {
                return Some(endpoint.to_string());
            }
            let root = endpoint.split('.').next().unwrap_or(endpoint);
            if self.all_elements.contains_key(root) {
                return Some(root.to_string());
            }
            self.all_elements
                .values()
                .find(|e| e.name == endpoint || e.name == root)
                .map(|e| e.id.clone())
        };
        for interface in &self.interfaces {
            if let (Some(from), Some(to)) =
                (resolve_endpoint(&interface.from), resolve_endpoint(&interface.to))
            {
                let label = format!("exchange '{}'", interface.name);
                link(&mut graph, &from, &to, &label, &label);
            }
        }
        for component in &self.components {
            for function_ref in &component.functions {
                if let Some(function_id) = resolve_endpoint(function_ref) {
                    link(
                        &mut graph,
                        &component.id,
                        &function_id,
                        "performs (allocation)",
                        "is performed by (allocation)",
                    );
                }
            }
        }
        for chain in &self.functional_chains {
            for involved in &chain.involves {
                link(
                    &mut graph,
                    &chain.id,
                    involved,
                    "involves (functional chain)",
                    "is involved in (functional chain)",
                );
            }
        }
        for capability in &self.capabilities {
            for involved in &capability.involves {
                link(
                    &mut graph,
                    &capability.id,
                    involved,
                    "involves (capability)",
                    "is involved in (capability)",
                );
            }
            if let Some(realized) = &capability.realizes {
                link(&mut graph, &capability.id, realized, "realizes (capability)", "is realized by (capability)");
            }
            if let Some(mission) = &capability.mission {
                link(&mut graph, &capability.id, mission, "fulfills (mission)", "requires (capability)");
            }
            if let Some(parent) = &capability.parent {
                link(&mut graph, &capability.id, parent, "is part of (capability)", "contains (capability)");
            }
            for relation in &capability.relations {
                let (forward, backward) = match relation.kind.as_str() {
                    "extends" => ("extends (capability)", "is extended by (capability)"),
                    "includes" => ("includes (capability)", "is included in (capability)"),
                    _ => ("specializes (capability)", "is specialized by (capability)"),
                };
                link(&mut graph, &capability.id, &relation.target, forward, backward);
            }
        }

        // BFS
        let mut visited: HashMap<String, (u32, String, String)> = HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((start_id.clone(), 0u32));
        visited.insert(start_id.clone(), (0, String::new(), String::new()));
        while let Some((current, depth)) = queue.pop_front() {
            if let Some(neighbors) = graph.get(&current) {
                for (neighbor, relation) in neighbors {
                    if !visited.contains_key(neighbor) {
                        visited.insert(
                            neighbor.clone(),
                            (depth + 1, relation.clone(), current.clone()),
                        );
                        queue.push_back((neighbor.clone(), depth + 1));
                    }
                }
            }
        }

        let mut entries: Vec<ImpactEntry> = visited
            .into_iter()
            .filter(|(id, _)| *id != start_id)
            .map(|(id, (depth, via, from))| {
                let element = self.all_elements.get(&id);
                ImpactEntry {
                    name: element.map(|e| e.name.clone()).unwrap_or_else(|| id.clone()),
                    element_type: element
                        .map(|e| e.element_type.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    id,
                    via,
                    via_element: from,
                    depth,
                }
            })
            .collect();
        entries.sort_by(|a, b| a.depth.cmp(&b.depth).then(a.name.cmp(&b.name)));
        Some(entries)
    }
    
    pub fn get_traces_to(&self, element_id: &str) -> Vec<&TraceInfo> {
        self.traces.iter()
            .filter(|t| t.to == element_id)
            .collect()
    }
    
    /// Requirements and architecture components that no trace touches.
    ///
    /// A trace counts in either direction: "component satisfies requirement"
    /// has the requirement as its TARGET. A component is also covered by a
    /// trace on one of its functions. Operational elements (actors, entities,
    /// activities) and physical nodes are stored with the components but are
    /// not reported: the former express the need, the latter host components
    /// that carry the traces.
    pub fn validate_traceability(&self) -> Vec<String> {
        let touched: HashSet<&str> = self
            .traces
            .iter()
            .flat_map(|trace| [trace.from.as_str(), trace.to.as_str()])
            .collect();

        // A component lists its functions by name; a trace names them by id.
        let function_touched = |name: &String| {
            touched.contains(name.as_str())
                || self.functions.iter().any(|function| &function.name == name && touched.contains(function.id.as_str()))
        };

        let requirements = self
            .requirements
            .iter()
            .filter(|requirement| !touched.contains(requirement.id.as_str()))
            .map(|requirement| format!("Requirement {} has no trace", requirement.id));

        let components = self
            .components
            .iter()
            .filter(|component| !matches!(component.level.as_str(), "Operational" | "Physical"))
            .filter(|component| {
                !touched.contains(component.id.as_str()) && !component.functions.iter().any(function_touched)
            })
            .map(|component| format!("Component {} has no trace", component.id));

        requirements.chain(components).collect()
    }
    
    pub fn compute_metrics(&self) -> ModelMetrics {
        let total_elements = self.requirements.len() + self.components.len() + self.functions.len();
        
        // A requirement is covered when any trace touches it — usually as the
        // TARGET ("component satisfies requirement"), sometimes as the source.
        let traced_requirements = self.requirements.iter()
            .filter(|r| self.traces.iter().any(|t| t.to == r.id || t.from == r.id))
            .count();
        
        let traceability_coverage = if !self.requirements.is_empty() {
            (traced_requirements as f64 / self.requirements.len() as f64) * 100.0
        } else {
            0.0
        };
        
        ModelMetrics {
            total_elements,
            requirements_count: self.requirements.len(),
            components_count: self.components.len(),
            functions_count: self.functions.len(),
            traces_count: self.traces.len(),
            traceability_coverage,
        }
    }
}

/// One element reached by change-impact analysis.
#[derive(Debug, Clone, Serialize)]
pub struct ImpactEntry {
    pub id: String,
    pub name: String,
    pub element_type: String,
    /// The relation through which the impact propagates.
    pub via: String,
    /// The already-impacted element this one was reached from.
    pub via_element: String,
    /// Distance from the changed element (1 = directly related).
    pub depth: u32,
}

#[derive(Debug, Clone)]
pub struct ModelMetrics {
    pub total_elements: usize,
    pub requirements_count: usize,
    pub components_count: usize,
    pub functions_count: usize,
    pub traces_count: usize,
    pub traceability_coverage: f64,
}
