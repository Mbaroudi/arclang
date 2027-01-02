//! The Arcadia levels as packages: `#OA package 'Operational Analysis'`,
//! `#SA`, `#LA`, `#PA`, `#EPBS`. Every element is a usage where it sits
//! (definitions are kept for types): a function is an `action` with its
//! ports as directed item parameters and its sub-functions nested, a
//! `perform action` inside the part that holds it, a `perform` of the level's
//! action in the part it is allocated to; a component is a `part` with its
//! ports and the components it holds; exchanges are flows and connections
//! between feature chains (`'SF-1'.raw`, `'LC-1'.'LC-2'.radar`).

use super::{data, id_of, text, Exporter};
use crate::compiler::ast::*;
use std::collections::HashMap;

/// What the three function trees of ArcLang have in common.
pub(super) trait Function {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn ports(&self) -> &[FunctionPort];
    fn subs(&self) -> Vec<&Self>;
    fn attributes(&self) -> &HashMap<String, AttributeValue>;
    /// The written id, as the element graph knows it.
    fn written(&self) -> &str {
        let id = id_of(self.attributes(), self.id());
        if id.is_empty() { self.name() } else { id }
    }
}

impl Function for OperationalActivity {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn ports(&self) -> &[FunctionPort] { &self.ports }
    fn subs(&self) -> Vec<&Self> { self.sub_activities.iter().collect() }
    fn attributes(&self) -> &HashMap<String, AttributeValue> { &self.attributes }
}

impl Function for SystemFunction {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn ports(&self) -> &[FunctionPort] { &self.ports }
    fn subs(&self) -> Vec<&Self> { self.sub_functions.iter().collect() }
    fn attributes(&self) -> &HashMap<String, AttributeValue> { &self.attributes }
}

impl Function for LogicalFunction {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn ports(&self) -> &[FunctionPort] { &self.ports }
    fn subs(&self) -> Vec<&Self> { self.sub_functions.iter().collect() }
    fn attributes(&self) -> &HashMap<String, AttributeValue> { &self.attributes }
}

pub(super) fn visit_function_tree<F: Function>(f: &F, visit: &mut impl FnMut(&F)) {
    visit(f);
    for sub in f.subs() {
        visit_function_tree(sub, visit);
    }
}

pub(super) fn visit_system_functions(functions: &[SystemFunction], visit: &mut impl FnMut(&SystemFunction)) {
    for f in functions {
        visit_function_tree(f, visit);
    }
}

/// Every activity of an operational analysis, those its entities hold included.
pub(super) fn visit_activities(oa: &OperationalAnalysis, visit: &mut impl FnMut(&OperationalActivity)) {
    for activity in oa.activities.iter().chain(oa.entities.iter().flat_map(|e| e.activities.iter())) {
        visit_function_tree(activity, visit);
    }
}

/// Every logical function: the level's and those its components hold.
pub(super) fn visit_logical_functions(la: &LogicalArchitecture, visit: &mut impl FnMut(&LogicalFunction)) {
    fn components(list: &[LogicalComponent], visit: &mut impl FnMut(&LogicalFunction)) {
        for c in list {
            for f in &c.functions {
                visit_function_tree(f, visit);
            }
            components(&c.sub_components, visit);
        }
    }
    for f in &la.functions {
        visit_function_tree(f, visit);
    }
    components(&la.components, visit);
}

/// A level package: its metadata, name and qualified name.
pub(super) struct Level {
    pub metadata: &'static str,
    pub id: String,
    pub name: String,
}

impl Level {
    pub fn new(metadata: &'static str, id: &str, name: &str, default: &str) -> Level {
        Level { metadata, id: id.to_string(), name: if name.is_empty() { default.to_string() } else { name.to_string() } }
    }
    pub fn qualified(&self) -> String {
        text::name(&self.name)
    }
    pub fn head(&self) -> String {
        // Not made distinct: a level is referred to by its name (`qualified`).
        format!("#{} package {}", self.metadata, text::declared(&self.id, &self.name))
    }
}

pub(super) fn oa_level(oa: &OperationalAnalysis) -> Level {
    Level::new("OA", &oa.id, &oa.name, "Operational Analysis")
}
pub(super) fn sa_level(sa: &SystemAnalysis) -> Level {
    Level::new("SA", &sa.id, &sa.name, "System Analysis")
}
pub(super) fn la_level(la: &LogicalArchitecture) -> Level {
    Level::new("LA", &la.id, &la.name, "Logical Architecture")
}
pub(super) fn pa_level(pa: &PhysicalArchitecture) -> Level {
    Level::new("PA", &pa.id, &pa.name, "Physical Architecture")
}
pub(super) fn epbs_level(epbs: &Epbs) -> Level {
    Level::new("EPBS", &epbs.id, &epbs.name, "EPBS")
}

// --- registration ---------------------------------------------------------

/// Register a function tree under `base`: each function by id and name,
/// its ports as `Owner.port`, its sub-functions under it.
pub(super) fn register_function<F: Function>(e: &mut Exporter<'_>, package: &str, base: &[String], f: &F) {
    let id = f.written().to_string();
    let mut segments = base.to_vec();
    segments.push(text::name(&id));
    e.register_at(package, segments.clone(), &id, &[f.id(), f.name()]);
    for port in f.ports() {
        let mut path = segments.clone();
        path.push(text::name(&port.name));
        let keys: Vec<String> = [id.as_str(), f.id(), f.name()].iter().filter(|o| !o.is_empty()).map(|o| format!("{o}.{}", port.name)).collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        e.register_at(package, path, &port.id, &keys);
    }
    for sub in f.subs() {
        register_function(e, package, &segments, sub);
    }
}

/// Let `Owner.function` name each function a part holds.
pub(super) fn alias_held<F: Function>(e: &mut Exporter<'_>, owners: &[&str], functions: &[F]) {
    for f in functions {
        for owner in owners.iter().filter(|o| !o.is_empty()) {
            for name in [f.name(), f.written()] {
                e.alias(&format!("{owner}.{name}"), f.written());
            }
        }
    }
}

/// Register a part under `base` and its ports; the segments that lead to it.
pub(super) fn register_part(e: &mut Exporter<'_>, package: &str, base: &[String], id: &str, name: &str, ports: &[(&str, &str)]) -> Vec<String> {
    let mut segments = base.to_vec();
    segments.push(text::name(id));
    e.register_at(package, segments.clone(), id, &[name]);
    for (port_id, port) in ports {
        let mut path = segments.clone();
        path.push(text::name(port));
        let keys: Vec<String> = [id, name].iter().filter(|o| !o.is_empty()).map(|o| format!("{o}.{port}")).collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        e.register_at(package, path, port_id, &keys);
    }
    segments
}

/// The id of the entity or actor of the level that performs an activity
/// of the level (`performed_by:`, by id or name); none when none does.
fn performer(oa: &OperationalAnalysis, activity: &OperationalActivity) -> Option<String> {
    let by = activity.performed_by.as_str();
    if by.is_empty() {
        return None;
    }
    let entities = oa.entities.iter().map(|en| (id_of(&en.attributes, &en.id).to_string(), en.name.as_str()));
    let actors = oa.actors.iter().map(|a| (id_of(&a.attributes, &operational_actor_id(a)).to_string(), a.name.as_str()));
    entities.chain(actors).find(|(id, name)| id == by || *name == by).map(|(id, _)| id)
}

/// The id of an operational actor: written, else `ACT-<name>`, as the element graph has it.
fn operational_actor_id(actor: &Actor) -> String {
    actor.id.clone().unwrap_or_else(|| format!("ACT-{}", actor.name.replace(' ', "-")))
}

pub(super) fn ports_of(ports: &[ComponentPort]) -> Vec<(&str, &str)> {
    ports.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect()
}

pub(super) fn register(e: &mut Exporter<'_>) {
    let model = e.model;
    for oa in &model.operational_analysis {
        let package = oa_level(oa).qualified();
        // An activity of the level performed by an entity or an actor is
        // written in that part (`perform action`), as the entity's own: its
        // interactions are then flows between the parts' features.
        for activity in oa.activities.iter().filter(|a| performer(oa, a).is_none()) {
            register_function(e, &package, &[], activity);
        }
        for entity in &oa.entities {
            let id = id_of(&entity.attributes, &entity.id);
            let at = register_part(e, &package, &[], id, &entity.name, &[]);
            let performed: Vec<&OperationalActivity> = entity.activities.iter().chain(oa.activities.iter().filter(|a| performer(oa, a).as_deref() == Some(id))).collect();
            for activity in &performed {
                register_function(e, &package, &at, *activity);
            }
            for activity in &performed {
                for name in [activity.name.as_str(), activity.written()] {
                    e.alias(&format!("{id}.{name}"), activity.written());
                    e.alias(&format!("{}.{name}", entity.name), activity.written());
                }
            }
        }
        for actor in &oa.actors {
            let fallback = operational_actor_id(actor);
            let id = id_of(&actor.attributes, &fallback);
            let at = register_part(e, &package, &[], id, &actor.name, &[]);
            let performed: Vec<&OperationalActivity> = oa.activities.iter().filter(|a| performer(oa, a).as_deref() == Some(id)).collect();
            for activity in &performed {
                register_function(e, &package, &at, *activity);
            }
            for activity in &performed {
                for name in [activity.name.as_str(), activity.written()] {
                    e.alias(&format!("{id}.{name}"), activity.written());
                    e.alias(&format!("{}.{name}", actor.name), activity.written());
                }
            }
        }
        register_capabilities(e, &package, &oa.capabilities);
        for process in &oa.processes {
            e.register(&package, &process.id, &[&process.name]);
        }
        // An interaction between two whole parts is a connection: what it
        // carries is a dependency from it, which needs it named.
        for exchange in &oa.exchanges {
            e.register(&package, id_of(&exchange.attributes, ""), &[]);
        }
    }
    for sa in &model.system_analysis {
        let package = sa_level(sa).qualified();
        for f in &sa.functions {
            register_function(e, &package, &[], f);
        }
        for component in &sa.components {
            let id = id_of(&component.attributes, &component.name);
            register_part(e, &package, &[], id, &component.name, &ports_of(&component.ports));
        }
        for actor in &sa.external_actors {
            let id = id_of(&actor.attributes, &actor.id);
            register_part(e, &package, &[], id, &actor.name, &ports_of(&actor.ports));
        }
        for mission in &sa.missions {
            e.register(&package, id_of(&mission.attributes, &mission.id), &[&mission.name]);
        }
        for capability in &sa.capabilities {
            e.register(&package, id_of(&capability.attributes, &capability.id), &[&capability.name]);
        }
        for chain in &sa.functional_chains {
            e.register(&package, &chain.id, &[&chain.name]);
        }
        for exchange in &sa.functional_exchanges {
            e.register(&package, &exchange.id, &[]);
        }
        for exchange in &sa.component_exchanges {
            e.register(&package, &exchange.id, &[]);
        }
        for requirement in &sa.requirements {
            let id = id_of(&requirement.attributes, &requirement.id);
            e.register(&package, id, &[&requirement.id]);
        }
        for concern in &sa.concerns {
            e.register(&package, id_of(&concern.attributes, &concern.id), &[&concern.id]);
        }
        for stakeholder in &sa.stakeholders {
            e.register(&package, id_of(&stakeholder.attributes, &stakeholder.id), &[&stakeholder.id]);
        }
    }
    super::architecture::register(e);
}

fn register_capabilities(e: &mut Exporter<'_>, package: &str, capabilities: &[OperationalCapability]) {
    for capability in capabilities {
        e.register(package, id_of(&capability.attributes, &capability.id), &[&capability.name]);
        register_capabilities(e, package, &capability.children);
    }
}

// --- writing --------------------------------------------------------------

pub(super) fn write(e: &mut Exporter<'_>) {
    let model = e.model;
    for group in grouped(&model.operational_analysis, oa_level) {
        in_package(e, oa_level(group[0]), |e| group.iter().for_each(|oa| operational(e, oa)));
    }
    for group in grouped(&model.system_analysis, sa_level) {
        in_package(e, sa_level(group[0]), |e| group.iter().for_each(|sa| system(e, sa)));
    }
    super::architecture::write(e);
}

/// Blocks of a level written under the same name are one level: one package.
pub(super) fn grouped<T>(blocks: &[T], level: impl Fn(&T) -> Level) -> Vec<Vec<&T>> {
    let mut groups: Vec<(String, Vec<&T>)> = Vec::new();
    for block in blocks {
        let name = level(block).name;
        match groups.iter_mut().find(|(n, _)| *n == name) {
            Some((_, group)) => group.push(block),
            None => groups.push((name, vec![block])),
        }
    }
    groups.into_iter().map(|(_, g)| g).collect()
}

/// The package of a level, its blocks written by `body`.
pub(super) fn in_package(e: &mut Exporter<'_>, level: Level, body: impl FnOnce(&mut Exporter<'_>)) {
    e.package(&level.head(), &level.qualified(), body);
}

/// A function as an action usage (`keyword` is `action`, or `perform
/// action` inside the part that holds it): its ports as directed items,
/// its sub-functions nested.
pub(super) fn function<F: Function>(e: &mut Exporter<'_>, kind: &str, f: &F, keyword: &str) {
    function_in(e, kind, f, keyword, false);
}

/// The function it realizes at the level above, and the one it is part of
/// when it is not written inside it: a dependency each, after the action.
fn function_in<F: Function>(e: &mut Exporter<'_>, kind: &str, f: &F, keyword: &str, is_nested: bool) {
    let typing = e.typing(f.attributes());
    e.block(&format!("{keyword} {}{typing}", e.declared(f.written(), f.name())), |e| {
        e.header(kind, f.attributes(), &["inputs", "outputs"]);
        for port in f.ports() {
            let ty = data::type_reference(e, &port.data_type);
            let short = if port.id.is_empty() { String::new() } else { format!("{} ", text::short(&port.id)) };
            e.line(&format!("{} item {short}{} : {ty};", data::direction(&port.direction), text::name(&port.name)));
        }
        for sub in f.subs() {
            function_in(e, kind, sub, "action", true);
        }
    });
    let keys: &[&str] = if is_nested { &["realizes"] } else { &["realizes", "parent"] };
    for key in keys {
        for target in super::relations::list(f.attributes(), key) {
            super::relations::dependency(e, key, f.written(), &target);
        }
    }
}

/// `perform` of each function a part is allocated, by reference.
pub(super) fn performs(e: &mut Exporter<'_>, functions: &[String]) {
    for f in functions {
        match e.feature(f) {
            Some(action) => e.line(&format!("perform {action};")),
            None => e.line(&format!("// performs {f}: not exported")),
        }
    }
}

/// Ports of a part: `in port 'radar' : 'Frame port';`, typed by the port
/// definition of what it carries.
pub(super) fn component_ports(e: &mut Exporter<'_>, ports: &[ComponentPort]) {
    for port in ports {
        let short = if port.id.is_empty() { String::new() } else { format!("{} ", text::short(&port.id)) };
        // A port typed by a port definition (`is:`) is a usage of it, and
        // holds the ports the definition gives without writing them again.
        let typing = e.typing(&port.attributes);
        let given: Vec<String> = e.inherited(&port.attributes).map(|i| i.ports.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
        let def = if typing.is_empty() { format!(" : {}", port_def(&port.interface_type)) } else { typing };
        let (bounds, _) = super::multiplicity("ComponentPort", &port.attributes);
        let head = format!("{} port {short}{}{def}{bounds}", data::direction(&port.direction), text::name(&port.name));
        let own: Vec<ComponentPort> = port.ports.iter().filter(|p| !given.contains(&p.name)).cloned().collect();
        if own.is_empty() {
            e.line(&format!("{head};"));
        } else {
            e.block(&head, |e| component_ports(e, &own));
        }
    }
}

/// The ports held by ports, known as `Owner.port.sub`, reached through the port.
pub(super) fn register_sub_ports(e: &mut Exporter<'_>, package: &str, at: &[String], owners: &[&str], ports: &[ComponentPort]) {
    for port in ports.iter().filter(|p| !p.ports.is_empty()) {
        let mut path = at.to_vec();
        path.push(text::name(&port.name));
        let holders: Vec<String> = owners.iter().filter(|o| !o.is_empty()).map(|o| format!("{o}.{}", port.name)).collect();
        for sub in &port.ports {
            let mut sub_path = path.clone();
            sub_path.push(text::name(&sub.name));
            let keys: Vec<String> = holders.iter().map(|h| format!("{h}.{}", sub.name)).collect();
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            e.register_at(package, sub_path, &sub.id, &keys);
        }
        let holders: Vec<&str> = holders.iter().map(String::as_str).collect();
        register_sub_ports(e, package, &path, &holders, &port.ports);
    }
}

/// The ports of an element that its types do not give it already.
pub(super) fn owned_ports(e: &mut Exporter<'_>, ports: &[ComponentPort], attributes: &HashMap<String, AttributeValue>) {
    let inherited: Vec<String> = e.inherited(attributes).map(|i| i.ports.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    let own: Vec<ComponentPort> = ports.iter().filter(|p| !inherited.contains(&p.name)).cloned().collect();
    component_ports(e, &own);
}

/// The port definition of a port carrying `interface`: one per interface, in the level.
/// A port that carries nothing is of `'Untyped port'`: plain `Port` would
/// hide the `Port` every port definition inherits from the library (#317).
pub(super) fn port_def(interface: &str) -> String {
    text::name(&if interface.is_empty() { "Untyped port".to_string() } else { format!("{interface} port") })
}

/// The port definitions a level's ports use: the types of its ports.
pub(super) fn port_defs(e: &mut Exporter<'_>, interfaces: impl IntoIterator<Item = String>) {
    let mut seen: Vec<String> = interfaces.into_iter().collect();
    seen.sort();
    seen.dedup();
    for interface in seen {
        let head = format!("port def {}", port_def(&interface));
        if interface.is_empty() {
            e.line(&format!("{head};"));
        } else {
            let ty = data::type_reference(e, &interface);
            e.block(&head, |e| e.line(&format!("inout item carried : {ty};")));
        }
    }
}

fn connector_head(e: &Exporter<'_>, id: &str, label: &str, ends: [&str; 2]) -> String {
    // An exchange of the first syntax (`connection "LC-3" -> "LC-2"`) takes
    // the name of its source end as its id: that is the end's name, not one
    // of its own, and a member of the same namespace already holds it.
    let id = if ends.contains(&id) { "" } else { id };
    let label = if ends.contains(&label) { "" } else { label };
    match (id.is_empty(), label.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("{} ", e.declared("", label)),
        (false, _) => format!("{} ", e.declared(id, if label.is_empty() { id } else { label })),
    }
}

/// A flow between two features (`'SF-1'.raw`); between two whole functions,
/// which a flow cannot end on, a connection.
pub(super) fn flow(e: &mut Exporter<'_>, id: &str, label: &str, item: &str, from: &str, to: &str) {
    flow_marked(e, "", id, label, item, from, to);
}

/// A flow; as a connection, it is marked with `metadata` (`#Interaction `), which tells an
/// interaction between two entities from the means they communicate by.
fn flow_marked(e: &mut Exporter<'_>, metadata: &str, id: &str, label: &str, item: &str, from: &str, to: &str) {
    let (Some(source), Some(target)) = (e.feature(from), e.feature(to)) else {
        e.line(&format!("// flow {} from {from} to {to}: an end is not exported", text::name(label)));
        return;
    };
    let declared = connector_head(e, id, label, [from, to]);
    if !source.contains('.') || !target.contains('.') {
        e.line(&format!("{metadata}connection {declared}connect {source} to {target};"));
        if !item.is_empty() && !id.is_empty() {
            super::relations::dependency(e, "exchange_item", id, item);
        }
        return;
    }
    let of = if item.is_empty() { String::new() } else { format!("of {} ", data::type_reference(e, item)) };
    e.line(&format!("flow {declared}{of}from {source} to {target};"));
}

/// A connection between two parts or their ports.
pub(super) fn connection(e: &mut Exporter<'_>, metadata: &str, id: &str, label: &str, from: &str, to: &str, attributes: &HashMap<String, AttributeValue>, kind: &str) {
    // `ends: [a, b, c]`: a connection of every end, `connect (a, b, c)`.
    let ends: Vec<String> = match attributes.get("ends") {
        Some(AttributeValue::List(items)) => items.iter().filter_map(|v| v.as_string()).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let connected = if ends.len() > 2 {
        let features: Option<Vec<String>> = ends.iter().map(|end| e.feature(end)).collect();
        features.map(|f| format!("({})", f.join(", ")))
    } else {
        e.feature(from).zip(e.feature(to)).map(|(source, target)| format!("{source} to {target}"))
    };
    let Some(connected) = connected else {
        e.line(&format!("// connection {} from {from} to {to}: an end is not exported", text::name(label)));
        return;
    };
    let typing = e.typing(attributes);
    let declared = format!("{}{typing}", connector_head(e, id, label, [from, to]).trim_end());
    let declared = if declared.is_empty() { String::new() } else { format!("{} ", declared.trim_start()) };
    let head = format!("{metadata}connection {declared}connect {connected}");
    e.block(&head, |e| e.header(kind, attributes, &["from_port", "to_port", "exchange_item", "via", "ends"]));
}

/// A functional chain as an action of steps in sequence, each step a
/// subset of the function it involves; what it involves that is not a
/// function (an exchange) is a dependency.
pub(super) fn chain(e: &mut Exporter<'_>, kind: &str, chain: &FunctionalChain, functions: &[String]) {
    let mut others: Vec<String> = Vec::new();
    e.block(&format!("#Chain action {}", e.declared(&chain.id, &chain.name)), |e| {
        e.header(kind, &chain.attributes, &[]);
        // With sequence links, the order is theirs, not that of the steps.
        let mut first = true;
        let ordered = chain.sequences.is_empty();
        for (n, step) in chain.involves.iter().enumerate() {
            match e.feature(step).filter(|_| functions.iter().any(|f| f == step)) {
                Some(function) => {
                    let then = if first || !ordered { "" } else { "then " };
                    e.line(&format!("{then}action step{} :> {function};", n + 1));
                    first = false;
                }
                None => others.push(step.clone()),
            }
        }
        chain_graph(e, chain, functions);
    });
    for other in others {
        super::relations::dependency(e, "involves", &chain.id, &other);
    }
}

/// The control nodes of a chain and its sequence links. An AND node is a
/// `fork` when it branches, else a `join`; an OR node a `decide` or a
/// `merge`; an ITERATE node a `#Iterate decide` when it branches, else a `#Iterate merge`. A link is a `succession`,
/// its condition an attribute.
fn chain_graph(e: &mut Exporter<'_>, chain: &FunctionalChain, functions: &[String]) {
    // An end names a control node by id, else a step, else a control node by name.
    let control_of = |reference: &str| -> Option<&ControlNode> {
        let by_id = chain.controls.iter().find(|c| !c.id.is_empty() && c.id == reference);
        let is_step = chain.involves.iter().any(|s| s == reference);
        by_id.or_else(|| if is_step { None } else { chain.controls.iter().find(|c| c.name == reference) })
    };
    let outgoing = |control: &ControlNode| chain.sequences.iter().filter(|l| control_of(&l.from).is_some_and(|c| std::ptr::eq(c, control))).count();
    // The name each control node is declared by: a succession names it so,
    // as SysML tools resolve the end of a succession by name (not short name).
    let mut declared_names: Vec<String> = Vec::with_capacity(chain.controls.len());
    for control in &chain.controls {
        let branches = outgoing(control) > 1;
        let keyword = match (control.kind, branches) {
            (ControlKind::And, true) => "fork",
            (ControlKind::And, false) => "join",
            (ControlKind::Or, true) => "decide",
            (ControlKind::Or, false) => "merge",
            // A merge has one way out: the iteration that loops back and
            // leaves is a decision (SysML: merge-outgoing-successions).
            (ControlKind::Iterate, true) => "#Iterate decide",
            (ControlKind::Iterate, false) => "#Iterate merge",
        };
        let (declared, name) = e.declared_as(&control.id, &control.name);
        declared_names.push(name);
        if control.attributes.keys().any(|k| k != "id") {
            e.block(&format!("{keyword} {declared}"), |e| e.header("ControlNode", &control.attributes, &[]));
        } else {
            e.line(&format!("{keyword} {declared};"));
        }
    }
    let end = |e: &Exporter<'_>, reference: &str| -> Option<String> {
        if let Some(control) = control_of(reference) {
            let at = chain.controls.iter().position(|c| std::ptr::eq(c, control)).expect("a control of the chain");
            let name = &declared_names[at];
            return Some(text::name(if name.is_empty() { &control.id } else { name }));
        }
        match chain.involves.iter().position(|s| s == reference).filter(|_| functions.iter().any(|f| f == reference)) {
            Some(n) => Some(format!("step{}", n + 1)),
            None => e.feature(reference),
        }
    };
    for link in &chain.sequences {
        let (Some(source), Some(target)) = (end(e, &link.from), end(e, &link.to)) else {
            e.line(&format!("// sequence {} -> {}: an end is not exported", link.from, link.to));
            continue;
        };
        let short = if link.id.is_empty() { String::new() } else { format!("{} ", text::short(&link.id)) };
        // A function twice in the chain: its links go to its first step.
        let head = format!("succession {short}first {source} then {target}");
        let attributes = link.attributes.keys().any(|k| k != "id" && k != "condition");
        if link.condition.is_none() && !attributes {
            e.line(&format!("{head};"));
            continue;
        }
        e.block(&head, |e| {
            e.header("SequenceLink", &link.attributes, &["condition"]);
            if let Some(condition) = &link.condition {
                e.line(&format!("attribute condition : String = {};", text::string(condition)));
            }
        });
    }
}

/// The ids and names of every function of a tree, what a chain's steps name.
pub(super) fn function_keys<F: Function>(list: &[&F]) -> Vec<String> {
    let mut keys = Vec::new();
    for f in list {
        visit_function_tree(*f, &mut |f: &F| keys.extend([f.written().to_string(), f.id().to_string(), f.name().to_string()]));
    }
    keys
}

/// Missions and capabilities as use cases with their kind; what a
/// capability specializes, includes, extends or exploits, a dependency.
pub(super) fn use_case(e: &mut Exporter<'_>, metadata: &str, kind: &str, id: &str, name: &str, attributes: &HashMap<String, AttributeValue>) {
    e.block(&format!("{metadata} use case {}", e.declared(id, name)), |e| e.header(kind, attributes, &[]));
    for key in ["specializes", "includes", "extends", "exploits"] {
        for target in super::relations::list(attributes, key) {
            super::relations::dependency(e, key, id, &target);
        }
    }
}

fn operational(e: &mut Exporter<'_>, oa: &OperationalAnalysis) {
    {
        let e = &mut *e;
        e.header("OperationalAnalysis", &oa.attributes, &[]);
        for activity in oa.activities.iter().filter(|a| performer(oa, a).is_none()) {
            function(e, "OperationalActivity", activity, "action");
        }
        for entity in &oa.entities {
            let id = id_of(&entity.attributes, &entity.id).to_string();
            let typing = e.typing(&entity.attributes);
            e.block(&format!("#Entity part {}{typing}", e.declared(&id, &entity.name)), |e| {
                e.header("OperationalEntity", &entity.attributes, &[]);
                for activity in entity.activities.iter().chain(oa.activities.iter().filter(|a| performer(oa, a).as_deref() == Some(id.as_str()))) {
                    function(e, "OperationalActivity", activity, "perform action");
                }
            });
        }
        for actor in &oa.actors {
            let id = id_of(&actor.attributes, &operational_actor_id(actor)).to_string();
            let typing = e.typing(&actor.attributes);
            e.block(&format!("#Actor part {}{typing}", e.declared(&id, &actor.name)), |e| {
                e.header("Actor", &actor.attributes, &[]);
                for activity in oa.activities.iter().filter(|a| performer(oa, a).as_deref() == Some(id.as_str())) {
                    function(e, "OperationalActivity", activity, "perform action");
                }
            });
        }
        capabilities(e, &oa.capabilities);
        for exchange in &oa.exchanges {
            let id = id_of(&exchange.attributes, "").to_string();
            // The parser's "Data" stands for no data type written: no item flows then.
            let item = if exchange.attributes.contains_key("data_type") { exchange.data_type.as_str() } else { "" };
            flow_marked(e, "#Interaction ", &id, exchange.label.as_deref().unwrap_or(""), item, &exchange.from, &exchange.to);
        }
        for mean in &oa.communication_means {
            let id = id_of(&mean.attributes, "").to_string();
            connection(e, "", &id, mean.label.as_deref().unwrap_or(""), &mean.from, &mean.to, &mean.attributes, "CommunicationMean");
        }
        let mut activities: Vec<&OperationalActivity> = oa.activities.iter().collect();
        activities.extend(oa.entities.iter().flat_map(|en| en.activities.iter()));
        let keys = function_keys(&activities);
        for process in &oa.processes {
            chain(e, "OperationalProcess", process, &keys);
        }
    }
}

fn capabilities(e: &mut Exporter<'_>, list: &[OperationalCapability]) {
    for capability in list {
        let id = id_of(&capability.attributes, &capability.id).to_string();
        use_case(e, "#Capability", "OperationalCapability", &id, &capability.name, &capability.attributes);
        for involved in &capability.involves {
            super::relations::dependency(e, "involves", &id, involved);
        }
        if let Some(parent) = &capability.parent {
            super::relations::dependency(e, "parent", &id, parent);
        }
        capabilities(e, &capability.children);
    }
}

fn system(e: &mut Exporter<'_>, sa: &SystemAnalysis) {
    {
        let e = &mut *e;
        e.header("SystemAnalysis", &sa.attributes, &[]);
        let interfaces = sa.components.iter().flat_map(|c| c.ports.iter()).chain(sa.external_actors.iter().flat_map(|a| a.ports.iter())).map(|p| p.interface_type.clone());
        port_defs(e, interfaces.collect::<Vec<_>>());
        for f in &sa.functions {
            function(e, "SystemFunction", f, "action");
        }
        for component in &sa.components {
            let id = id_of(&component.attributes, &component.name).to_string();
            let allocated = super::relations::list(&component.attributes, "allocated_functions");
            let typing = e.typing(&component.attributes);
            e.block(&format!("part {}{typing}", e.declared(&id, &component.name)), |e| {
                e.header("SystemComponent", &component.attributes, &[]);
                owned_ports(e, &component.ports, &component.attributes);
                performs(e, &allocated);
            });
        }
        for actor in &sa.external_actors {
            let id = id_of(&actor.attributes, &actor.id).to_string();
            let allocated = super::relations::list(&actor.attributes, "allocated_functions");
            let typing = e.typing(&actor.attributes);
            e.block(&format!("#Actor part {}{typing}", e.declared(&id, &actor.name)), |e| {
                e.header("SystemActor", &actor.attributes, &[]);
                owned_ports(e, &actor.ports, &actor.attributes);
                performs(e, &allocated);
            });
        }
        for exchange in &sa.functional_exchanges {
            flow(e, &exchange.id, exchange.label.as_deref().unwrap_or(""), &exchange.data_type, &exchange.from_port, &exchange.to_port);
        }
        for exchange in &sa.component_exchanges {
            connection(e, "", &exchange.id, exchange.label.as_deref().unwrap_or(""), &exchange.from_port, &exchange.to_port, &exchange.attributes, "ComponentExchange");
        }
        for mission in &sa.missions {
            use_case(e, "#Mission", "Mission", id_of(&mission.attributes, &mission.id), &mission.name, &mission.attributes);
        }
        for capability in &sa.capabilities {
            let id = id_of(&capability.attributes, &capability.id).to_string();
            use_case(e, "#Capability", "Capability", &id, &capability.name, &capability.attributes);
            for involved in &capability.involves {
                super::relations::dependency(e, "involves", &id, involved);
            }
            for (key, target) in [("realizes", &capability.realizes), ("mission", &capability.mission), ("parent", &capability.parent)] {
                if let Some(target) = target {
                    super::relations::dependency(e, key, &id, target);
                }
            }
        }
        let keys = function_keys(&sa.functions.iter().collect::<Vec<_>>());
        for chain_ in &sa.functional_chains {
            chain(e, "FunctionalChain", chain_, &keys);
        }
        for stakeholder in &sa.stakeholders {
            super::relations::stakeholder(e, stakeholder);
        }
        for concern in &sa.concerns {
            super::relations::concern(e, concern);
        }
        for requirement in &sa.requirements {
            super::relations::requirement(e, requirement);
        }
    }
}
