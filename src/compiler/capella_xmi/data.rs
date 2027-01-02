//! The transverse content of a Capella model: the data model (types,
//! enumerations, classes, exchange items), the interfaces, the requirements
//! with their attributes and relations, and what Capella attaches to any
//! element: property values (PVMT) and constraints.

use super::{display_name, first_ref, header_attributes, key_of, list_literal, plain, refs, text_attr, Node, PropertyValue, Writer};
use crate::compiler::source_edit::string_literal;
use std::collections::{HashMap, HashSet};

// --- property values and constraints -------------------------------------------

/// Read every property value group and value of the project, resolved to
/// the literal ArcLang will carry.
pub(super) fn collect_property_values(writer: &mut Writer, project: &Node) {
    let literals: HashMap<String, String> = project
        .find_all("capellacore:EnumerationPropertyLiteral")
        .into_iter()
        .map(|literal| (literal.id().to_string(), display_name(literal)))
        .collect();
    let literal_of = |value: &Node| -> Option<String> {
        let key = key_of(value.name());
        let literal = match value.kind.as_str() {
            // A text that reads as a quantity (`2 kg`, `20 °C`, `85 %`) comes back as one.
            "capellacore:StringPropertyValue" => quantity_or_string(value.attr("value").unwrap_or("")),
            "capellacore:IntegerPropertyValue" => integer_literal(value.attr("value").unwrap_or("0")),
            "capellacore:FloatPropertyValue" => float_literal(value.attr("value").unwrap_or("0")),
            "capellacore:BooleanPropertyValue" => if value.attr("value") == Some("true") { "true".to_string() } else { "false".to_string() },
            "capellacore:EnumerationPropertyValue" => {
                let name = first_ref(value.attr("value")).and_then(|id| literals.get(&id).cloned()).unwrap_or_default();
                string_literal(&name)
            }
            _ => return None,
        };
        let _ = key;
        Some(literal)
    };
    for group in project.find_all("capellacore:PropertyValueGroup") {
        let prefix = key_of(group.name());
        let mut values = Vec::new();
        for value in group.tagged("ownedPropertyValues") {
            if let Some(literal) = literal_of(value) {
                values.push(PropertyValue { key: format!("{prefix}_{}", key_of(value.name())), literal });
            }
        }
        writer.value_groups.insert(group.id().to_string(), values);
    }
    for value in project.descendants().into_iter().filter(|n| n.kind.ends_with("PropertyValue")) {
        if let Some(literal) = literal_of(value) {
            writer.values.insert(value.id().to_string(), PropertyValue { key: key_of(value.name()), literal });
        }
    }
}

/// The property values applied to (or owned by) `node`.
fn values_of(writer: &mut Writer, node: &Node) -> Vec<PropertyValue> {
    let mut lines: Vec<PropertyValue> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let groups: Vec<String> = refs(node.attr("appliedPropertyValueGroups"))
        .into_iter()
        .chain(node.tagged("ownedPropertyValueGroups").map(|g| g.id().to_string()))
        .collect();
    for group in groups {
        if seen.insert(format!("g:{group}")) {
            if let Some(values) = writer.value_groups.get(&group) {
                lines.extend(values.iter().cloned());
            }
        }
    }
    let values: Vec<String> = refs(node.attr("appliedPropertyValues"))
        .into_iter()
        .chain(node.tagged("ownedPropertyValues").map(|v| v.id().to_string()))
        .collect();
    for value in values {
        if seen.insert(format!("v:{value}")) {
            if let Some(found) = writer.values.get(&value) {
                lines.push(found.clone());
            }
        }
    }
    // What an add-on viewpoint says about this element, as attributes too.
    if let Some(extensions) = writer.extension_values.get(node.id()).cloned() {
        writer.count_by("viewpoint attributes of the elements they extend", extensions.len());
        lines.extend(extensions);
    }
    lines
}

/// The attributes the property values of an element of `kind` become, by
/// key. An attribute ArcLang types takes a quantity as written, and any
/// value when it is free text; any other value keeps the pv_ prefix.
fn keyed_values(writer: &mut Writer, lines: Vec<PropertyValue>, kind: &str) -> Vec<(String, String)> {
    let mut used: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for value in lines {
        let quantity = is_quantity_literal(&value.literal);
        let fits = quantity || writer.is_text(kind, &value.key);
        let reserved = matches!(value.key.as_str(), "id" | "name" | "description" | "summary" | "is" | "type" | "kind") || (writer.is_typed(kind, &value.key) && !fits);
        let mut key = if reserved { format!("pv_{}", value.key) } else { value.key.clone() };
        while !used.insert(key.clone()) {
            key.push('_');
        }
        writer.count("property values");
        out.push((key, value.literal));
    }
    out
}

/// The property values applied to (or owned by) `node`, as attributes.
pub(super) fn applied_values(writer: &mut Writer, depth: usize, node: &Node, kind: &str) {
    let lines = values_of(writer, node);
    if lines.is_empty() {
        return;
    }
    if kind == "Class" {
        // Every attribute of a class is a field: the values would become fields.
        writer.count_by("property values on classes (left out: a class attribute is a field)", lines.len());
        return;
    }
    for (key, literal) in keyed_values(writer, lines, kind) {
        writer.line(depth, &format!("{key}: {literal}"));
    }
}

/// The property values of an element written on one line (a link, an
/// exchange), as ` key: value` pairs, in key order: the order the export
/// writes them in, so a round trip keeps the line as it is.
pub(super) fn inline_values(writer: &mut Writer, node: &Node, kind: &str) -> String {
    let lines = values_of(writer, node);
    let mut pairs = keyed_values(writer, lines, kind);
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    pairs.into_iter().map(|(key, literal)| format!(" {key}: {literal}")).collect()
}

/// A property value's text: a quantity literal when it reads as one (a
/// number and a unit ArcLang knows), else a string literal.
fn quantity_or_string(text: &str) -> String {
    let t = text.trim();
    if crate::compiler::quantity::Quantity::parse(t).is_ok() {
        t.to_string()
    } else {
        string_literal(text)
    }
}

fn is_quantity_literal(literal: &str) -> bool {
    !literal.starts_with('"') && crate::compiler::quantity::Quantity::parse(literal).is_ok()
}

/// The constraints owned by `node`: their expression bodies, as text. The
/// one a capability names as what holds before it, or after it, is its
/// `precondition` or `postcondition`.
pub(super) fn constraints_of(writer: &mut Writer, depth: usize, node: &Node) {
    let capability = node.is("oa:OperationalCapability") || node.is("ctx:Capability") || node.is("la:CapabilityRealization");
    let named = |reference: &str| text_attr(node, reference).filter(|_| capability).map(|r| r.trim_start_matches('#').to_string());
    let (before, after) = (named("preCondition"), named("postCondition"));
    let mut bodies: Vec<String> = Vec::new();
    let mut conditions: Vec<(&str, String)> = Vec::new();
    for constraint in node.tagged("ownedConstraints").filter(|c| c.is("capellacore:Constraint")) {
        let text = constraint_text(constraint);
        if text.is_empty() {
            continue;
        }
        if before.as_deref() == Some(constraint.id()) {
            conditions.push(("precondition", text));
        } else if after.as_deref() == Some(constraint.id()) {
            conditions.push(("postcondition", text));
        } else {
            bodies.push(text);
        }
    }
    for (key, text) in &conditions {
        writer.count("constraints");
        writer.line(depth, &format!("{key}: {}", string_literal(text)));
    }
    if !bodies.is_empty() {
        writer.count_by("constraints", bodies.len());
        writer.line(depth, &format!("constraints: {}", list_literal(&bodies)));
    }
}

/// The text of a Capella constraint: its opaque expression's bodies, else its name.
pub(super) fn constraint_text(constraint: &Node) -> String {
    let mut bodies: Vec<String> = Vec::new();
    for specification in constraint.tagged("ownedSpecification") {
        for body in specification.tagged("bodies") {
            let text = body.text.trim();
            if !text.is_empty() {
                bodies.push(plain(text));
            }
        }
        if bodies.is_empty() {
            if let Some(name) = text_attr(specification, "name") {
                bodies.push(name);
            }
        }
    }
    if bodies.is_empty() {
        return constraint.name().trim().to_string();
    }
    bodies.join(" | ")
}

// --- the data model ---------------------------------------------------------------

/// A name for a declaration, unique among those already written in `scope`.
pub(super) fn unique_name(taken: &mut HashSet<String>, name: &str) -> String {
    if taken.insert(name.to_string()) {
        return name.to_string();
    }
    let mut n = 2;
    loop {
        let candidate = format!("{name} ({n})");
        if taken.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

/// Types, enumerations, classes and exchange items of every level. The
/// predefined types Capella repeats at each level are declared once: the
/// copies answer to the first declaration.
pub(super) fn data_model(writer: &mut Writer, engineering: &Node) {
    let mut taken: HashSet<String> = HashSet::new();
    let mut type_names: HashMap<String, String> = HashMap::new();
    let mut first_of_name: HashMap<String, String> = HashMap::new();
    // Capella id -> the name written for the type (unique in the file): what
    // a field, a base or a collection references.
    let mut written_names: HashMap<String, String> = HashMap::new();
    let units: HashMap<String, String> = engineering.find_all("information:Unit").into_iter().map(|u| (u.id().to_string(), display_name(u))).collect();

    // Data types and enumerations.
    for node in engineering.descendants() {
        let (keyword, base) = match node.kind.as_str() {
            "datatype:NumericType" => ("data_type", if node.attr("kind") == Some("FLOAT") { "Real" } else { "Integer" }),
            "datatype:StringType" => ("data_type", "String"),
            "datatype:BooleanType" => ("data_type", "Boolean"),
            "datatype:PhysicalQuantity" => ("data_type", "Real"),
            "datatype:Enumeration" => ("enumeration", ""),
            _ => continue,
        };
        let name = display_name(node);
        if let Some(first) = first_of_name.get(&format!("{keyword}:{name}")) {
            // A copy of a type declared already (Capella's predefined types).
            writer.ids.insert(node.id().to_string(), first.clone());
            type_names.insert(node.id().to_string(), name);
            if let Some(written) = written_names.get(first).cloned() {
                written_names.insert(node.id().to_string(), written);
            }
            continue;
        }
        first_of_name.insert(format!("{keyword}:{name}"), node.id().to_string());
        type_names.insert(node.id().to_string(), name.clone());
        let written = unique_name(&mut taken, &name);
        written_names.insert(node.id().to_string(), written.clone());
        if keyword == "enumeration" {
            writer.count("enumerations");
            writer.remember(node, "Enumeration");
            let values: Vec<String> = node.tagged("ownedLiterals").map(display_name).collect();
            writer.line(0, &format!("enumeration {} {{", string_literal(&written)));
            header_attributes(writer, 1, node, "Enumeration");
            writer.line(1, &format!("values: {}", list_literal(&values)));
            writer.line(0, "}");
        } else {
            writer.count("data types");
            writer.remember(node, "DataType");
            writer.line(0, &format!("data_type {} {{", string_literal(&written)));
            header_attributes(writer, 1, node, "DataType");
            writer.line(1, &format!("base: {}", string_literal(base)));
            if let Some(unit) = first_ref(node.attr("unit")).and_then(|id| units.get(&id)) {
                let key = if KNOWN_UNITS.contains(&unit.as_str()) { "unit" } else { "unit_name" };
                writer.line(1, &format!("{key}: {}", string_literal(unit)));
            }
            writer.line(0, "}");
        }
    }

    // Classes, unions and collections: their fields name their types.
    let classes: Vec<&Node> = engineering
        .descendants()
        .into_iter()
        .filter(|n| matches!(n.kind.as_str(), "information:Class" | "information:Union" | "information:Collection"))
        .collect();
    for class in &classes {
        type_names.insert(class.id().to_string(), display_name(class));
    }
    // Property id -> (class id, field key written): an association names
    // its navigable end so.
    let mut field_keys: HashMap<String, (String, String)> = HashMap::new();
    // Classes get their written names first: a field may name a class
    // declared further down. The written names are unique in the file, so
    // a reference by written name is exact and survives an export.
    let class_names: Vec<String> = classes.iter().map(|class| unique_name(&mut taken, &display_name(class))).collect();
    for (class, name) in classes.iter().zip(&class_names) {
        written_names.insert(class.id().to_string(), name.clone());
    }
    let reference = |id: &str| -> Option<String> { written_names.get(id).cloned() };
    let mut generalizations = 0;
    for (class, name) in classes.iter().zip(&class_names) {
        let name = name.clone();
        writer.count(match class.kind.as_str() {
            "information:Union" => "unions (as classes)",
            "information:Collection" => "collections (as classes)",
            _ => "classes",
        });
        writer.remember(class, "Class");
        writer.line(0, &format!("class {} {{", string_literal(&name)));
        header_attributes(writer, 1, class, "Class");
        // The first generalization is `extends:`; a class specializes one class here.
        let supers: Vec<String> = class.tagged("ownedGeneralizations").filter_map(|g| first_ref(g.attr("super"))).collect();
        if let Some(base) = supers.first().and_then(|id| reference(id)) {
            writer.count("class generalizations");
            writer.line(1, &format!("extends: {}", string_literal(&base)));
        }
        if supers.len() > 1 {
            writer.count_by("class generalizations beyond the first (left out: a class extends one class)", supers.len() - 1);
        }
        let mut fields: HashSet<String> = HashSet::new();
        let mut index = 0;
        for property in class.children.iter().filter(|c| matches!(c.kind.as_str(), "information:Property" | "information:UnionProperty")) {
            index += 1;
            let raw = property.name().trim();
            let mut key = if raw.is_empty() { format!("field_{index}") } else { key_of(raw) };
            if matches!(key.as_str(), "id" | "description") {
                key = format!("{key}_field");
            }
            while !fields.insert(key.clone()) {
                key.push('_');
            }
            let type_name = first_ref(property.attr("abstractType")).and_then(|id| reference(&id)).unwrap_or_else(|| "Data".to_string());
            writer.count("class fields");
            field_keys.insert(property.id().to_string(), (class.id().to_string(), key.clone()));
            writer.line(1, &format!("{key}: {}", string_literal(&type_name)));
        }
        if class.is("information:Collection") {
            if let Some(items) = first_ref(class.attr("type")).and_then(|id| reference(&id)) {
                writer.line(1, &format!("items: {}", string_literal(&items)));
            }
        }
        writer.line(0, "}");
        for realization in class.tagged("ownedInformationRealizations") {
            if let Some(target) = first_ref(realization.attr("targetElement")) {
                writer.traces.push((class.id().to_string(), "realizes", target));
            }
        }
        generalizations += 0;
    }
    let _ = generalizations;
    associations(writer, engineering, &field_keys);

    // Exchange items, with the types of their elements.
    let type_names: HashMap<String, String> = engineering.descendants().into_iter().filter(|n| !n.id().is_empty()).map(|n| (n.id().to_string(), display_name(n))).collect();
    for item in engineering.find_all("information:ExchangeItem") {
        let name = unique_name(&mut taken, &display_name(item));
        writer.count("exchange items");
        writer.remember(item, "ExchangeItem");
        let mechanism = match item.attr("exchangeMechanism") {
            Some("EVENT") => "EVENT",
            Some("OPERATION") => "OPERATION",
            Some("SHARED_DATA") => "SHARED_DATA",
            Some("UNSET") | Some("FLOW") | None => "FLOW",
            Some(other) => other,
        };
        writer.line(0, &format!("exchange_item {} {{", string_literal(&name)));
        header_attributes(writer, 1, item, "ExchangeItem");
        writer.line(1, &format!("mechanism: {}", string_literal(mechanism)));
        let typed: Vec<(&Node, String)> = item
            .tagged("ownedElements")
            .filter_map(|element| first_ref(element.attr("abstractType")).map(|id| (element, id)))
            .filter(|(_, id)| writer.written(id))
            .collect();
        let parameters: Vec<Parameter> = typed.iter().map(|(element, id)| parameter(element, id, &type_names)).collect();
        if mechanism == "OPERATION" && parameters.iter().any(|p| !p.is_plain()) {
            writer.count_by("operation parameters", parameters.len());
            let mut names: HashSet<String> = HashSet::new();
            for p in &parameters {
                let name = unique_name(&mut names, &p.name);
                writer.line(1, &format!("parameter {} {{", string_literal(&name)));
                writer.line(2, &format!("type: {}", string_literal(&writer.ids[&p.type_id].clone())));
                if p.direction != "IN" {
                    writer.line(2, &format!("direction: {}", string_literal(&p.direction)));
                }
                if let Some(m) = &p.multiplicity {
                    writer.line(2, &format!("multiplicity: {}", string_literal(m)));
                }
                writer.line(1, "}");
            }
        } else if !typed.is_empty() {
            let elements: Vec<String> = typed.iter().map(|(_, id)| writer.ids[id].clone()).collect();
            writer.count_by("exchange item elements", elements.len());
            writer.line(1, &format!("elements: {}", list_literal(&elements)));
        }
        writer.line(0, "}");
    }
    writer.line(0, "");
}

/// The associations between classes, as `association` declarations: the
/// class owning the navigable end is `from`, its field is the `role`.
fn associations(writer: &mut Writer, engineering: &Node, field_keys: &HashMap<String, (String, String)>) {
    let by_id: HashMap<&str, &Node> = engineering.descendants().into_iter().filter(|n| !n.id().is_empty()).map(|n| (n.id(), n)).collect();
    let card = |end: &Node, tag: &str| end.tagged(tag).next().and_then(|v| v.attr("value").map(str::to_string));
    for association in engineering.find_all("information:Association") {
        let navigable: Option<&Node> = refs(association.attr("navigableMembers")).first().and_then(|id| by_id.get(id.as_str()).copied());
        let members: Vec<&Node> = association.tagged("ownedMembers").collect();
        let (from, to, role, end) = match navigable {
            Some(property) => match (field_keys.get(property.id()), first_ref(property.attr("abstractType"))) {
                (Some((owner, key)), Some(target)) => (owner.clone(), target, Some(key.clone()), property),
                _ => { writer.count("associations whose navigable end is not a written field (left out)"); continue }
            },
            None => match members.as_slice() {
                [first, second, ..] => match (first_ref(first.attr("abstractType")), first_ref(second.attr("abstractType"))) {
                    (Some(from), Some(to)) => (from, to, None, *second),
                    _ => { writer.count("associations without typed ends (left out)"); continue }
                },
                _ => { writer.count("associations without a navigable end (left out)"); continue }
            },
        };
        if !writer.written(&from) || !writer.written(&to) {
            writer.count("associations of a class not written (left out)");
            continue;
        }
        let name = association.name().trim();
        let name = if name.is_empty() { "association" } else { name };
        writer.count("associations");
        writer.remember(association, "Association");
        writer.line(0, &format!("association {} {{", string_literal(name)));
        header_attributes(writer, 1, association, "Association");
        writer.line(1, &format!("from: {}", string_literal(&writer.ids[&from].clone())));
        writer.line(1, &format!("to: {}", string_literal(&writer.ids[&to].clone())));
        if let Some(role) = role {
            writer.line(1, &format!("role: {}", string_literal(&role)));
        }
        match end.attr("aggregationKind") {
            Some("COMPOSITION") => writer.line(1, "kind: \"composition\""),
            Some("AGGREGATION") => writer.line(1, "kind: \"aggregation\""),
            _ => {}
        }
        if let (Some(min), Some(max)) = (card(end, "ownedMinCard"), card(end, "ownedMaxCard")) {
            let max = if max == "-1" { "*".to_string() } else { max };
            let multiplicity = if min == max { min } else { format!("{min}..{max}") };
            writer.line(1, &format!("multiplicity: {}", string_literal(&multiplicity)));
        }
        writer.line(0, "}");
    }
}

/// Unit symbols the compiler's unit table knows: others are kept as a name.
const KNOWN_UNITS: [&str; 24] = ["s", "ms", "us", "ns", "min", "h", "m", "km", "mm", "cm", "kg", "g", "Hz", "kHz", "MHz", "V", "A", "W", "kW", "J", "N", "K", "C", "%"];

// --- interfaces -----------------------------------------------------------------

/// The interfaces declared under `holder`, written at `depth` in a logical
/// architecture: an interface carries the exchange items allocated to it.
pub(super) fn interfaces(writer: &mut Writer, depth: usize, holder: &Node, level: &str, taken: &mut HashSet<String>) {
    for interface in holder.find_all("cs:Interface") {
        let name = unique_name(taken, &display_name(interface));
        writer.count(match level {
            "logical" => "interfaces",
            "system" => "interfaces of the system level (declared in the logical architecture)",
            _ => "interfaces of the physical level (declared in the logical architecture)",
        });
        writer.remember(interface, "LogicalInterface");
        writer.names.insert(interface.id().to_string(), name.clone());
        writer.line(depth, &format!("interface {} {{", string_literal(&name)));
        header_attributes(writer, depth + 1, interface, "LogicalInterface");
        if level != "logical" {
            writer.line(depth + 1, &format!("level: {}", string_literal(level)));
        }
        let items: Vec<String> = interface
            .tagged("ownedExchangeItemAllocations")
            .filter_map(|allocation| first_ref(allocation.attr("allocatedItem")))
            .filter(|id| writer.written(id))
            .map(|id| writer.ids[&id].clone())
            .collect();
        if !items.is_empty() {
            writer.line(depth + 1, &format!("exchange_items: {}", list_literal(&items)));
        }
        writer.line(depth, "}");
    }
}

/// What a component provides and requires: its interface implementations and uses.
pub(super) fn component_interfaces(writer: &mut Writer, depth: usize, component: &Node) {
    let provided: Vec<String> = component.tagged("ownedInterfaceImplementations").filter_map(|i| first_ref(i.attr("implementedInterface"))).collect();
    let required: Vec<String> = component.tagged("ownedInterfaceUses").filter_map(|u| first_ref(u.attr("usedInterface"))).collect();
    for (keyword, list) in [("provides", provided), ("requires", required)] {
        for id in list {
            let Some(name) = writer.names.get(&id).cloned().filter(|_| writer.kinds.get(&id) == Some(&"LogicalInterface")) else {
                writer.count("interface uses of interfaces not written (left out)");
                continue;
            };
            writer.count("interface uses");
            writer.line(depth, &format!("{keyword} interface {} {{}}", string_literal(&name)));
        }
    }
}

// --- requirements -----------------------------------------------------------------

pub(super) fn requirements(writer: &mut Writer, project: &Node) {
    let requirements: Vec<&Node> = project.find_all("Requirements:Requirement");
    if requirements.is_empty() {
        return;
    }
    let definitions: HashMap<String, String> = project
        .descendants()
        .into_iter()
        .filter(|n| n.kind.starts_with("Requirements:AttributeDefinition"))
        .map(|d| (d.id().to_string(), text_attr(d, "ReqIFLongName").or_else(|| text_attr(d, "ReqIFName")).unwrap_or_else(|| "attribute".to_string())))
        .collect();
    let enum_values: HashMap<String, String> = project.find_all("Requirements:EnumValue").into_iter().map(|v| (v.id().to_string(), text_attr(v, "ReqIFLongName").unwrap_or_else(|| display_name(v)))).collect();
    let types: HashMap<String, String> = project.find_all("Requirements:RequirementType").into_iter().map(|t| (t.id().to_string(), text_attr(t, "ReqIFLongName").unwrap_or_else(|| display_name(t)))).collect();
    let mut taken: HashSet<String> = HashSet::new();
    writer.line(0, "requirements system {");
    for requirement in requirements {
        writer.count("requirements");
        let id = requirement.id().to_string();
        let preferred = text_attr(requirement, "ReqIFIdentifier").unwrap_or_else(|| id.clone());
        let short = if taken.insert(preferred.clone()) { preferred } else { id.clone() };
        let title = text_attr(requirement, "ReqIFLongName").or_else(|| text_attr(requirement, "ReqIFName")).unwrap_or_else(|| short.clone());
        writer.ids.insert(id.clone(), short.clone());
        writer.kinds.insert(id.clone(), "Requirement");
        writer.names.insert(id.clone(), title.clone());
        writer.line(1, &format!("req {} {} {{", string_literal(&short), string_literal(&title)));
        writer.line(2, &format!("id: {}", string_literal(&short)));
        writer.line(2, &format!("capella_id: {}", string_literal(&id)));
        let text = text_attr(requirement, "ReqIFText").map(|t| plain(&t)).or_else(|| text_attr(requirement, "ReqIFDescription")).unwrap_or_else(|| title.clone());
        writer.line(2, &format!("description: {}", string_literal(&text)));
        for (attr, key) in [("ReqIFName", "reqif_name"), ("ReqIFChapterName", "chapter"), ("ReqIFPrefix", "prefix"), ("ReqIFForeignID", "foreign_id")] {
            if let Some(value) = text_attr(requirement, attr) {
                writer.line(2, &format!("{key}: {}", string_literal(&value)));
            }
        }
        if let Some(kind) = first_ref(requirement.attr("requirementType")).and_then(|t| types.get(&t)) {
            writer.line(2, &format!("requirement_type: {}", string_literal(kind)));
        }
        let mut used: HashSet<String> = HashSet::new();
        for attribute in requirement.tagged("ownedAttributes") {
            let Some(definition) = first_ref(attribute.attr("definition")).and_then(|d| definitions.get(&d).cloned()) else { continue };
            let literal = match attribute.kind.as_str() {
                "Requirements:EnumerationValueAttribute" => {
                    let names: Vec<String> = refs(attribute.attr("values")).into_iter().filter_map(|v| enum_values.get(&v).cloned()).collect();
                    if names.len() == 1 { string_literal(&names[0]) } else { list_literal(&names) }
                }
                "Requirements:BooleanValueAttribute" => if attribute.attr("value") == Some("true") { "true".to_string() } else { "false".to_string() },
                "Requirements:IntegerValueAttribute" => integer_literal(attribute.attr("value").unwrap_or("0")),
                "Requirements:RealValueAttribute" => float_literal(attribute.attr("value").unwrap_or("0")),
                _ => string_literal(attribute.attr("value").unwrap_or("")),
            };
            let base = key_of(&definition);
            let reserved = matches!(base.as_str(), "id" | "description" | "capella_id") || writer.is_typed("Requirement", &base);
            let mut key = if reserved { format!("attr_{base}") } else { base };
            while !used.insert(key.clone()) {
                key.push('_');
            }
            writer.count("requirement attributes");
            writer.line(2, &format!("{key}: {literal}"));
        }
        applied_values(writer, 2, requirement, "Requirement");
        writer.line(1, "}");
    }
    writer.line(0, "}");
    writer.line(0, "");
}

/// The relations between requirements and elements, as traces: an element
/// satisfies the requirement it is related to; a requirement refines another.
pub(super) fn requirement_relations(writer: &mut Writer, project: &Node) {
    let relation_types: HashMap<String, String> = project.find_all("Requirements:RelationType").into_iter().map(|t| (t.id().to_string(), text_attr(t, "ReqIFLongName").unwrap_or_else(|| display_name(t)))).collect();
    let mut seen: HashSet<(String, String, &str)> = HashSet::new();
    for relation in project.descendants().into_iter().filter(|n| n.kind.ends_with("Relation") && (n.kind.starts_with("CapellaRequirements:") || n.kind.starts_with("Requirements:"))) {
        let (Some(source), Some(target)) = (first_ref(relation.attr("source")), first_ref(relation.attr("target"))) else { continue };
        if !writer.written(&source) || !writer.written(&target) {
            writer.count("requirement relations to elements not written (left out)");
            continue;
        }
        let is_requirement = |id: &str| writer.kinds.get(id) == Some(&"Requirement");
        let (element, requirement, between) = match (is_requirement(&source), is_requirement(&target)) {
            (true, true) => (source.clone(), target.clone(), true),
            (true, false) => (target.clone(), source.clone(), false),
            (false, true) => (source.clone(), target.clone(), false),
            (false, false) => continue,
        };
        let type_name = first_ref(relation.attr("relationType")).and_then(|t| relation_types.get(&t).cloned()).or_else(|| text_attr(relation, "ReqIFLongName"));
        // A relation typed by a trace kind of ArcLang is a trace of that kind (the export writes them so).
        let kinds: &[&str] = if between { &["refines", "derives"] } else { &["satisfies", "implements", "elicits", "validates"] };
        let kind = type_name.as_deref().and_then(|name| kinds.iter().find(|k| **k == name)).copied().unwrap_or(kinds[0]);
        if !seen.insert((element.clone(), requirement.clone(), kind)) {
            continue;
        }
        writer.count("requirement relations");
        let (from, to) = (writer.ids[&element].clone(), writer.ids[&requirement].clone());
        // A type named after the kind of the trace says nothing more (the export writes it).
        let relation_name = type_name.filter(|name| name != kind);
        match relation_name {
            Some(name) => writer.line(0, &format!("trace {} {kind} {} {{ relation: {} }}", string_literal(&from), string_literal(&to), string_literal(&name))),
            None => writer.line(0, &format!("trace {} {kind} {}", string_literal(&from), string_literal(&to))),
        }
    }
}

/// An integer value as a model literal: as written when it is one, else a string.
fn integer_literal(raw: &str) -> String {
    let raw = raw.trim();
    if raw.parse::<i64>().is_ok() { raw.to_string() } else { string_literal(raw) }
}

/// A real value as a model literal that stays a decimal when read back:
/// `800` becomes `800.0`, `1.5E3` becomes `1500.0`, anything else a string.
fn float_literal(raw: &str) -> String {
    let raw = raw.trim();
    match raw.parse::<f64>() {
        Ok(n) if n.is_finite() => super::super::ast::decimal_literal(n),
        _ => string_literal(raw),
    }
}

/// An element of an exchange item, as a parameter of an operation.
struct Parameter {
    name: String,
    type_id: String,
    direction: String,
    multiplicity: Option<String>,
    /// The name of its type, which an unnamed element takes.
    type_name: String,
}

impl Parameter {
    /// What `elements:` writes: named after its type, IN, exactly one.
    fn is_plain(&self) -> bool {
        self.name == self.type_name && self.direction == "IN" && self.multiplicity.is_none()
    }
}

fn parameter(element: &Node, type_id: &str, type_names: &HashMap<String, String>) -> Parameter {
    let type_name = type_names.get(type_id).cloned().unwrap_or_else(|| type_id.to_string());
    let name = element.attr("name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| type_name.clone());
    let direction = match element.attr("direction") {
        Some(d @ ("OUT" | "INOUT" | "RETURN" | "EXCEPTION")) => d.to_string(),
        _ => "IN".to_string(),
    };
    let bound = |tag: &str| {
        let value = element.tagged(tag).next().and_then(|v| v.attr("value")).unwrap_or("1").trim().to_string();
        if value == "-1" || value == "*" { "*".to_string() } else { value }
    };
    let (min, max) = (bound("ownedMinCard"), bound("ownedMaxCard"));
    let multiplicity = match (min.as_str(), max.as_str()) {
        ("1", "1") => None,
        (a, b) if a == b => Some(a.to_string()),
        (a, b) => Some(format!("{a}..{b}")),
    };
    Parameter { name, type_id: type_id.to_string(), direction, multiplicity, type_name }
}
