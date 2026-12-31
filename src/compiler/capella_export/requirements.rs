//! Requirements, as Capella's Requirements viewpoint holds them: a module
//! in the system analysis, the requirement types, attribute definitions and
//! relation types in a types folder, each requirement with its ReqIF
//! fields and attribute values, and the relations: an element satisfying a
//! requirement owns an outgoing relation to it, a requirement refining
//! another owns an internal relation.

use super::context::{derived, text, Context};
use super::xml::El;
use crate::compiler::ast::{AttributeValue, Model, Requirement};
use std::collections::BTreeMap;

/// Requirement attributes written as ReqIF fields, not as attribute values.
const FIELDS: &[(&str, &str)] = &[("reqif_name", "ReqIFName"), ("chapter", "ReqIFChapterName"), ("prefix", "ReqIFPrefix"), ("foreign_id", "ReqIFForeignID")];
const HEADER: &[&str] = &["id", "capella_id", "title", "description", "requirement_type", "reqif_name", "chapter", "prefix", "foreign_id"];

/// The requirements of the model, but the STPA system constraints.
pub(super) fn all(model: &Model) -> Vec<&Requirement> {
    let stpa: Vec<*const Requirement> = super::stpa::constraints(model).into_iter().map(|r| r as *const Requirement).collect();
    model.system_analysis.iter().flat_map(|sa| sa.requirements.iter()).filter(|r| !stpa.contains(&(*r as *const Requirement))).collect()
}

/// The identifier a requirement is referenced by: its `id` attribute when
/// it has one (`requirement "Hover endurance" { id: "REQ-ENDURANCE" }`),
/// else its name. Capella keeps it as the ReqIF identifier.
fn identifier(r: &Requirement) -> &str {
    text(&r.attributes, "id").unwrap_or(&r.id)
}

fn capella_id(r: &Requirement) -> String {
    text(&r.attributes, "capella_id").map(str::to_string).unwrap_or_else(|| derived(&format!("requirement:{}", r.id)))
}

pub(super) fn register(context: &mut Context, model: &Model) {
    for r in all(model) {
        let id = capella_id(r);
        context.register(&r.id, &id);
        context.register(identifier(r), &id);
        context.register(&id, &id);
        context.requirements.insert(id);
    }
}

fn enum_value_id(folder: &str, key: &str, value: &str) -> String {
    derived(&format!("{folder}:enumeration:{key}:{value}"))
}

/// The kind of value attribute an attribute value is written with.
fn value_kind(value: &AttributeValue) -> (&'static str, &'static str, String) {
    match value {
        AttributeValue::Boolean(b) => ("Requirements:BooleanValueAttribute", "Boolean", b.to_string()),
        AttributeValue::Integer(i) => ("Requirements:IntegerValueAttribute", "Integer", i.to_string()),
        AttributeValue::Number(n) => ("Requirements:RealValueAttribute", "Real", super::super::ast::decimal_literal(*n)),
        AttributeValue::String(s) if s == "true" || s == "false" => ("Requirements:BooleanValueAttribute", "Boolean", s.clone()),
        // Several values: an enumeration attribute naming its literals.
        AttributeValue::List(_) => ("Requirements:EnumerationValueAttribute", "Enumeration", String::new()),
        other => ("Requirements:StringValueAttribute", "String", other.as_string().map(str::to_string).unwrap_or_else(|| other.display())),
    }
}

/// The module and the types folder, for the system analysis' `ownedExtensions`.
pub(super) fn write(context: &Context, model: &Model, level: &str) -> Vec<El> {
    let requirements = all(model);
    if requirements.is_empty() {
        return Vec::new();
    }
    let folder_id = derived(&format!("{level}:requirement-types"));
    // Types, attribute definitions (by key, with their data type) and relation types.
    let mut types: BTreeMap<String, String> = BTreeMap::new();
    let mut definitions: BTreeMap<String, (String, &'static str)> = BTreeMap::new();
    for r in &requirements {
        if let Some(kind) = text(&r.attributes, "requirement_type") {
            types.entry(kind.to_string()).or_insert_with(|| derived(&format!("{folder_id}:type:{kind}")));
        }
        for (key, value) in &r.attributes {
            if HEADER.contains(&key.as_str()) {
                continue;
            }
            let (_, data, _) = value_kind(value);
            definitions.entry(key.clone()).or_insert_with(|| (derived(&format!("{folder_id}:definition:{key}")), data));
        }
    }
    // Relation types: the `relation:` names of the requirement traces, and
    // the kind of a trace that names none (Capella's REQ_Relation_01 wants one).
    let mut relation_types: Vec<String> = model.traces.iter().filter_map(relation_name).collect();
    relation_types.sort();
    relation_types.dedup();
    let mut folder = El::new("ownedExtensions", "CapellaRequirements:CapellaTypesFolder", &folder_id).attr("ReqIFLongName", "Types");
    let data_types: Vec<&str> = {
        let mut kinds: Vec<&str> = definitions.values().map(|(_, k)| *k).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    };
    // The literals of each enumeration attribute, by key.
    let mut literals: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in &requirements {
        for (key, value) in &r.attributes {
            if let AttributeValue::List(items) = value {
                let known = literals.entry(key.clone()).or_default();
                for item in items.iter().map(|i| i.display()) {
                    if !known.contains(&item) {
                        known.push(item);
                    }
                }
            }
        }
    }
    for kind in &data_types {
        if *kind == "Enumeration" {
            continue;
        }
        folder.push(El::new("ownedDefinitionTypes", "Requirements:DataTypeDefinition", &derived(&format!("{folder_id}:data:{kind}"))).attr("ReqIFLongName", kind));
    }
    for (key, values) in &literals {
        let mut enumeration = El::new("ownedDefinitionTypes", "Requirements:EnumerationDataTypeDefinition", &derived(&format!("{folder_id}:enumeration:{key}"))).attr("ReqIFLongName", key);
        for value in values {
            enumeration.push(El::new("specifiedValues", "Requirements:EnumValue", &enum_value_id(&folder_id, key, value)).attr("ReqIFLongName", value));
        }
        folder.push(enumeration);
    }
    // Each requirement type defines the attributes; a requirement's values
    // name the definitions of its own type.
    let untyped = derived(&format!("{folder_id}:type:Requirement"));
    let definition_of = |type_id: &str, key: &str| derived(&format!("{type_id}:definition:{key}"));
    let mut all_types: Vec<(String, String)> = types.iter().map(|(n, i)| (n.clone(), i.clone())).collect();
    if requirements.iter().any(|r| text(&r.attributes, "requirement_type").is_none()) && !definitions.is_empty() {
        all_types.push(("Requirement".to_string(), untyped.clone()));
    }
    for (name, id) in &all_types {
        let mut t = El::new("ownedTypes", "Requirements:RequirementType", id).attr("ReqIFLongName", name);
        for (key, (_, kind)) in &definitions {
            let el = if *kind == "Enumeration" {
                El::new("ownedAttributes", "Requirements:AttributeDefinitionEnumeration", &definition_of(id, key))
                    .attr("ReqIFLongName", key)
                    .attr("definitionType", &format!("#{}", derived(&format!("{folder_id}:enumeration:{key}"))))
                    .attr("multiValued", "true")
            } else {
                El::new("ownedAttributes", "Requirements:AttributeDefinition", &definition_of(id, key)).attr("ReqIFLongName", key).attr("definitionType", &format!("#{}", derived(&format!("{folder_id}:data:{kind}"))))
            };
            t.push(el);
        }
        folder.push(t);
    }
    for name in &relation_types {
        folder.push(El::new("ownedTypes", "Requirements:RelationType", &relation_type_id(level, name)).attr("ReqIFLongName", name));
    }

    let mut module = El::new("ownedExtensions", "CapellaRequirements:CapellaModule", &derived(&format!("{level}:requirements"))).attr("ReqIFLongName", "Requirements");
    for r in &requirements {
        let id = capella_id(r);
        let title = text(&r.attributes, "title").unwrap_or(&r.id);
        let mut el = El::new("ownedRequirements", "Requirements:Requirement", &id).attr("ReqIFIdentifier", identifier(r)).attr("ReqIFLongName", title);
        if let Some(description) = text(&r.attributes, "description").filter(|d| *d != title) {
            el.set("ReqIFText", &super::linked_text(description));
        }
        for (key, field) in FIELDS {
            if let Some(value) = text(&r.attributes, key) {
                el.set(field, value);
            }
        }
        if let Some(kind) = text(&r.attributes, "requirement_type").and_then(|k| types.get(k)) {
            el.set("requirementType", &format!("#{kind}"));
        }
        let type_id = text(&r.attributes, "requirement_type").and_then(|k| types.get(k)).cloned().unwrap_or_else(|| untyped.clone());
        let mut keys: Vec<&String> = r.attributes.keys().filter(|k| !HEADER.contains(&k.as_str())).collect();
        keys.sort();
        for key in keys {
            let (kind, _, value) = value_kind(&r.attributes[key]);
            let definition = definition_of(&type_id, key);
            if let AttributeValue::List(items) = &r.attributes[key] {
                let values: Vec<String> = items.iter().map(|i| format!("#{}", enum_value_id(&folder_id, key, &i.display()))).collect();
                el.push(El::new("ownedAttributes", kind, &derived(&format!("{id}:attribute:{key}"))).attr("definition", &format!("#{definition}")).attr("values", &values.join(" ")));
                continue;
            }
            el.push(El::new("ownedAttributes", kind, &derived(&format!("{id}:attribute:{key}"))).attr("definition", &format!("#{definition}")).attr("value", &value));
        }
        // A requirement refining another owns the relation.
        for trace in model.traces.iter().filter(|t| BETWEEN_REQUIREMENTS.contains(&t.trace_type.as_str())) {
            let (Some(from), Some(to)) = (context.resolve(&trace.from), context.resolve(&trace.to)) else { continue };
            if from == id && context.requirements.contains(to) {
                let relation_type = relation_name(trace).map(|r| format!("#{}", relation_type_id(level, &r)));
                el.push(El::new("ownedRelations", "Requirements:InternalRelation", &derived(&format!("{from}->{to}:{}", trace.trace_type))).opt("relationType", relation_type.as_deref()).attr("source", &format!("#{from}")).attr("target", &format!("#{to}")));
            }
        }
        module.push(el);
    }
    vec![module, folder]
}

/// The type of the relation a requirement trace gives: its `relation:`,
/// else its kind (`satisfies`, `refines`); the import leaves the kind out.
fn relation_name(trace: &crate::compiler::ast::Trace) -> Option<String> {
    match text(&trace.attributes, "relation") {
        Some(relation) => Some(relation.to_string()),
        None if is_requirement_kind(&trace.trace_type) => Some(trace.trace_type.clone()),
        None => None,
    }
}

/// Trace kinds from an element of the model to a requirement: a Capella
/// requirement relation typed by the kind (`satisfies`, `elicits`...).
pub(super) const TO_REQUIREMENT: [&str; 4] = ["satisfies", "implements", "elicits", "validates"];
/// Trace kinds between two requirements: an internal relation of the module.
pub(super) const BETWEEN_REQUIREMENTS: [&str; 2] = ["refines", "derives"];

pub(super) fn is_requirement_kind(kind: &str) -> bool {
    TO_REQUIREMENT.contains(&kind) || BETWEEN_REQUIREMENTS.contains(&kind)
}

/// The id of a relation type, by name.
fn relation_type_id(level: &str, name: &str) -> String {
    derived(&format!("{level}:requirement-types:relation:{name}"))
}

/// Outgoing relations of the elements satisfying a requirement.
pub(super) fn relations(context: &mut Context, engineering: &mut El, model: &Model, level: &str) {
    for trace in model.traces.iter().filter(|t| TO_REQUIREMENT.contains(&t.trace_type.as_str())) {
        let (Some(from), Some(to)) = (context.resolve(&trace.from).map(str::to_string), context.resolve(&trace.to).map(str::to_string)) else { continue };
        let (element, requirement) = match (context.requirements.contains(&from), context.requirements.contains(&to)) {
            (false, true) => (from, to),
            (true, false) => (to, from),
            _ => continue,
        };
        // A relation of no type is of the kind of its trace.
        let relation_type = relation_name(trace).map(|r| format!("#{}", relation_type_id(level, &r)));
        if let Some(owner) = engineering.find_mut(&element) {
            owner.push(
                // `satisfies` keeps the id it always had; another kind between the same two gets its own.
                El::new("ownedExtensions", "CapellaRequirements:CapellaOutgoingRelation", &derived(&if trace.trace_type == "satisfies" { format!("{element}->{requirement}:relation") } else { format!("{element}->{requirement}:relation:{}", trace.trace_type) }))
                    .opt("relationType", relation_type.as_deref())
                    .attr("source", &format!("#{element}"))
                    .attr("target", &format!("#{requirement}")),
            );
        }
    }
}
