//! SysML v2 export in the Arcadia profile (`spec/SYSML_PROFILE.md`): one
//! package per Arcadia level carrying the level's metadata, every element
//! with its id as short name and its name as written, kinds SysML cannot
//! tell by metadata of the `ArcadiaProfile` library, references as
//! relationships. The text is what `sysml_records` reads back and what the
//! OMG pilot validates; `sysml_import` reads it into the same ArcLang model.

mod architecture;
mod attributes;
mod behavior;
mod cesam_views;
mod constraints;
mod data;
pub(crate) mod declarations;
mod levels;
mod relations;
mod security;
mod views;
mod tables; // tables hook
pub(crate) mod text;
mod types;

use crate::compiler::ast::{AttributeValue, Model};
use crate::compiler::metamodel::Metamodel;
use std::collections::{BTreeSet, HashMap};

/// The metadata definitions of the profile: the levels, then the kinds
/// SysML cannot tell by itself.
pub const PROFILE: &[&str] = &[
    "OA", "SA", "LA", "PA", "EPBS", "Actor", "Entity", "Node", "Behavior", "Hardware", "Mission", "Capability", "Chain", "Link", "Hazard", "Security", "PrimaryAsset", "Threat", "SecurityScales", "Configuration",
    "Mode", "Class", "PhysicalPort", "ExchangeItem", "Path", "Fmea", "Interface", "Trace", "Association", "Iterate", "Invariant", "IoBinding", "Twin", "Rule", "Correspondence", "Stakeholder", "Region", "Beside", "Named", "Interaction", "Organization", "Document", "Risk", "Resource", "Return", "Exception",
];

/// The scalar types a data type, a class or an exchange item of the model is
/// named like.
fn shadowed_scalars(model: &Model) -> Vec<&'static str> {
    let names: BTreeSet<&str> = model
        .data_types
        .iter()
        .map(|t| t.name.as_str())
        .chain(model.classes.iter().map(|c| c.name.as_str()))
        .chain(model.exchange_items.iter().map(|i| i.name.as_str()))
        .collect();
    SCALARS.into_iter().filter(|scalar| names.contains(scalar)).collect()
}

/// A line with each typing or specialization by a shadowed scalar
/// (`: String`, `:> String`) written by its qualified name.
fn qualify_scalars(line: &str, shadowed: &[&str]) -> String {
    let mut out = line.to_string();
    if shadowed.is_empty() {
        return out;
    }
    // A comment or a documentation says what it says.
    let trimmed = line.trim_start();
    if ["doc", "*", "/*", "//", "comment"].iter().any(|start| trimmed.starts_with(start)) {
        return out;
    }
    for scalar in shadowed {
        for mark in [": ", ":> "] {
            let written = format!("{mark}{scalar}");
            let qualified = format!("{mark}ScalarValues::{scalar}");
            let mut at = 0;
            while let Some(found) = out[at..].find(&written) {
                let start = at + found;
                let end = start + written.len();
                // The whole name only: not `: StringBuffer` nor `: String_t`.
                let whole = out[end..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '\''));
                // Not in a string: an odd number of quotes before it opens one.
                let in_string = out[..start].matches('"').count() - out[..start].matches("\\\"").count();
                if whole && in_string % 2 == 0 {
                    out.replace_range(start..end, &qualified);
                    at = start + qualified.len();
                } else {
                    at = end;
                }
            }
        }
    }
    out
}

/// `#ArcadiaProfile::LA` for each marker (`#LA`, `@Trace`) of `hidden` on a
/// line, outside its strings and comments.
fn qualify_markers(line: &str, hidden: &[String]) -> String {
    let trimmed = line.trim_start();
    if ["doc", "*", "/*", "//", "comment"].iter().any(|start| trimmed.starts_with(start)) {
        return line.to_string();
    }
    let mut out = line.to_string();
    for name in hidden {
        for sigil in ['#', '@'] {
            let written = format!("{sigil}{name}");
            let qualified = format!("{sigil}ArcadiaProfile::{name}");
            let mut at = 0;
            while let Some(found) = out[at..].find(&written) {
                let start = at + found;
                let end = start + written.len();
                let whole = out[end..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '\'' || c == ':'));
                let in_string = (out[..start].matches('"').count() - out[..start].matches("\\\"").count()) % 2 == 1;
                if whole && !in_string {
                    out.replace_range(start..end, &qualified);
                    at = start + qualified.len();
                } else {
                    at = end;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod marker_tests {
    use super::qualify_markers;

    #[test]
    fn a_hidden_marker_is_qualified_and_nothing_else() {
        let hidden = ["LA".to_string(), "Class".to_string()];
        assert_eq!(qualify_markers("#LA package LA {", &hidden), "#ArcadiaProfile::LA package LA {");
        assert_eq!(qualify_markers("#Class item def <'CL-POS'> Class;", &hidden), "#ArcadiaProfile::Class item def <'CL-POS'> Class;");
        assert_eq!(qualify_markers("#LAB part x;", &hidden), "#LAB part x;");
        assert_eq!(qualify_markers("#SA package SA {", &hidden), "#SA package SA {");
        assert_eq!(qualify_markers("attribute d : String = \"#LA\";", &hidden), "attribute d : String = \"#LA\";");
        assert_eq!(qualify_markers("doc /* see #LA */", &hidden), "doc /* see #LA */");
    }
}

#[cfg(test)]
mod scalar_tests {
    use super::qualify_scalars;

    #[test]
    fn a_shadowed_scalar_is_qualified_where_it_types_and_nowhere_else() {
        let shadowed = ["String"];
        assert_eq!(qualify_scalars("attribute def <'T'> String :> String {", &shadowed), "attribute def <'T'> String :> ScalarValues::String {");
        assert_eq!(qualify_scalars("attribute name : String;", &shadowed), "attribute name : ScalarValues::String;");
        assert_eq!(qualify_scalars("attribute s : StringBuffer;", &shadowed), "attribute s : StringBuffer;");
        assert_eq!(qualify_scalars("attribute d : String = \"type: String\";", &shadowed), "attribute d : ScalarValues::String = \"type: String\";");
        assert_eq!(qualify_scalars("doc /* a: String */", &shadowed), "doc /* a: String */");
        assert_eq!(qualify_scalars("attribute name : String;", &[]), "attribute name : String;");
    }
}

/// The SysML v2 text of a model.
pub fn export(model: &Model) -> String {
    let mut exporter = Exporter::new(model);
    exporter.run();
    exporter.finish()
}

/// Where an element is declared: its package, and the names that lead to
/// it from there (`'LC-1'`, then `'LC-2'` for a component it holds, then
/// `radar` for a port), as written in the text.
#[derive(Clone)]
struct Target {
    package: String,
    segments: Vec<String>,
}

pub(crate) struct Exporter<'m> {
    model: &'m Model,
    metamodel: Metamodel,
    out: String,
    depth: usize,
    units: BTreeSet<&'static str>,
    /// Reference (id, name, `Owner.port`) -> where it is declared.
    targets: HashMap<String, Target>,
    /// The package being written.
    package: String,
    /// Types ports and exchanges name that the model does not declare.
    undeclared: Vec<String>,
    /// The ArcLang types, their inheritance folded in.
    types: std::collections::BTreeMap<String, crate::compiler::types::EffectiveType>,
    /// Segments naming a variant: no feature chain goes through one, a
    /// variant is a choice of its variation, not a feature of it.
    variants: std::collections::HashSet<String>,
    /// The kinds of the relations written as dependencies (`involves`,
    /// `realizes`...): each is a metadata definition of the profile, so that
    /// the dependencies of a package carry no name and never clash (#294).
    relation_kinds: BTreeSet<String>,
    /// Where the profile ends in the text, and its depth: the definitions of
    /// the relation kinds are put there once the whole model is written.
    relations_at: Option<(usize, usize)>,
    /// The names and short names declared in each namespace being written,
    /// the innermost last: SysML v2 wants the owned members of a namespace
    /// to have distinct names, where ArcLang tells elements apart by id.
    names: std::cell::RefCell<Vec<std::collections::HashSet<String>>>,
    /// The scalar types of the library (`String`, `Real`...) a type of the
    /// model is named like: written `ScalarValues::String`, or they would
    /// name the model's type.
    shadowed: Vec<&'static str>,
    /// Every name declared, to tell the markers a name of the model hides.
    declared_names: std::cell::RefCell<std::collections::HashSet<String>>,
}

/// The scalar types of `ScalarValues` the export writes by their name.
const SCALARS: [&str; 5] = ["String", "Real", "Integer", "Boolean", "Natural"];

impl<'m> Exporter<'m> {
    fn new(model: &'m Model) -> Self {
        Exporter { model, metamodel: Metamodel::current(), out: String::new(), depth: 0, units: BTreeSet::new(), targets: HashMap::new(), package: String::new(), undeclared: Vec::new(), types: crate::compiler::types::effective_types(&model.types).unwrap_or_default(), variants: crate::compiler::variability::variations(model).iter().flat_map(|v| v.variants.iter().map(|(id, _)| text::name(id))).collect(), relation_kinds: BTreeSet::new(), relations_at: None, names: std::cell::RefCell::new(vec![std::collections::HashSet::new()]), shadowed: shadowed_scalars(model), declared_names: Default::default() }
    }

    fn line(&mut self, text: &str) {
        let text = qualify_scalars(text, &self.shadowed);
        // A block of nested attributes spans several lines: each is indented.
        for line in text.split('\n') {
            for _ in 0..self.depth {
                self.out.push_str("    ");
            }
            self.out.push_str(line);
            self.out.push('\n');
        }
    }

    /// `head {`, the body written by `body`, then `}`; `head;` when the body is empty.
    fn block(&mut self, head: &str, body: impl FnOnce(&mut Self)) {
        let mark = self.out.len();
        self.line(&format!("{head} {{"));
        let opened = self.out.len();
        self.depth += 1;
        self.names.borrow_mut().push(std::collections::HashSet::new());
        body(self);
        self.names.borrow_mut().pop();
        self.depth -= 1;
        if self.out.len() == opened {
            self.out.truncate(mark);
            self.line(&format!("{head};"));
        } else {
            self.line("}");
        }
    }

    /// A package of the model, its declarations resolved unqualified inside it.
    fn package(&mut self, head: &str, qualified: &str, body: impl FnOnce(&mut Self)) {
        self.declared_names.borrow_mut().insert(qualified.trim_matches('\'').to_string());
        let outer = std::mem::replace(&mut self.package, qualified.to_string());
        self.block(head, body);
        self.package = outer;
    }

    /// The element's documentation and typed attributes.
    fn header(&mut self, kind: &str, attributes: &HashMap<String, AttributeValue>, skip: &[&str]) {
        if let Some(description) = attributes.get("description").and_then(|d| d.as_string()) {
            self.line(&text::doc(description));
        }
        // Tags are metadata: `@Safety;` annotates the element.
        for tag in crate::compiler::diagram::tags::tags_of(attributes) {
            self.line(&format!("@{};", text::name(&tag)));
        }
        let skip: Vec<&str> = skip.iter().copied().chain(["tags"]).collect();
        let skip = skip.as_slice();
        let inherited = self.inherited(attributes).map(|i| i.attributes);
        for line in attributes::lines(&self.metamodel, kind, attributes, skip, inherited.as_ref(), &mut self.units) {
            self.line(&line);
        }
    }

    /// Declare a top-level element of `package`, known by its short name `id`.
    fn register(&mut self, package: &str, id: &str, references: &[&str]) {
        self.register_at(package, vec![text::name(id)], id, references);
    }

    /// Declare an element reached from `package` by `segments`, known as
    /// `id` and by every one of `references`.
    fn register_at(&mut self, package: &str, segments: Vec<String>, id: &str, references: &[&str]) {
        let target = Target { package: package.to_string(), segments };
        for reference in references.iter().filter(|r| !r.is_empty()) {
            self.targets.entry(reference.to_string()).or_insert_with(|| target.clone());
        }
        if !id.is_empty() {
            self.targets.entry(id.to_string()).or_insert(target);
        }
    }

    /// Let `alias` name what `existing` names (`Owner.function`).
    fn alias(&mut self, alias: &str, existing: &str) {
        if let Some(target) = self.targets.get(existing).cloned() {
            self.targets.entry(alias.to_string()).or_insert(target);
        }
    }

    fn qualify(&self, target: &Target, separator: &str) -> String {
        let path = target.segments.join(separator);
        if target.package == self.package || target.package.is_empty() {
            path
        } else {
            match separator {
                "::" => format!("{}::{path}", target.package),
                // A feature chain starts from a qualified name.
                _ => format!("{}::{}", target.package, path),
            }
        }
    }

    /// How the package being written names the element `reference` names
    /// (`'LC-1'::'LC-2'`, qualified by its package when it is another's).
    fn reference(&self, reference: &str) -> Option<String> {
        self.targets.get(reference).map(|t| self.qualify(t, "::"))
    }

    /// The feature chain to the element `reference` names, the end of a
    /// connector: `'LC-1'.'LC-2'.radar`.
    fn feature(&self, reference: &str) -> Option<String> {
        self.targets.get(reference).filter(|t| !t.segments.iter().any(|s| self.variants.contains(s))).map(|t| self.qualify(t, "."))
    }

    fn run(&mut self) {
        // The root package is the model: its header id as short name, its
        // name (else the header, else `Model`, as the element graph names it).
        let model = self.model;
        let header = model.id.clone();
        let model_name = model.attributes.get("name").and_then(|n| n.as_string()).map(str::to_string).filter(|n| !n.is_empty());
        let model_name = model_name.unwrap_or_else(|| if header.is_empty() { "Model".to_string() } else { header.clone() });
        self.register_all();
        self.line("// Generated by ArcLang: SysML v2 in the Arcadia profile (spec/SYSML_PROFILE.md)");
        self.block(&format!("package {}", self.declared(&header, &model_name)), |e| {
            for import in ["ScalarValues", "MeasurementReferences", "ISQ", "SI"] {
                e.line(&format!("private import {import}::*;"));
            }
            e.profile();
            e.line("private import ArcadiaProfile::*;");
            views::tags(e);
            let model = e.model;
            e.header("Model", &model.attributes, &["name"]);
            data::write(e);
            levels::write(e);
            behavior::write(e);
            types::write(e);
            relations::write(e);
            security::write(e);
            views::write(e);
            cesam_views::write(e);
            declarations::write(e);
            tables::write(e); // tables hook
            e.units();
        });
    }

    /// The `ArcadiaProfile` library: one metadata definition per level and kind.
    /// That of a trace has an attribute for each thing the traces of the model say.
    fn profile(&mut self) {
        let said = relations::said_by_traces(self.model);
        self.block("library package ArcadiaProfile", |e| {
            for name in PROFILE {
                if *name == "Trace" && !said.is_empty() {
                    e.block("metadata def Trace", |e| {
                        for (key, ty) in &said {
                            let bounds = if ty.ends_with("[*]") { "" } else { " [0..1]" };
                            e.line(&format!("attribute {} : {ty}{bounds};", text::name(key)));
                        }
                    });
                    continue;
                }
                e.line(&format!("metadata def {name};"));
            }
            e.relations_at = Some((e.out.len(), e.depth));
        });
    }

    /// A short name and a name, as a declaration of the namespace being
    /// written: `<'CAP-2'> 'Withdraw a link'`. A name another member of the
    /// namespace already has is followed by the id, `'Withdraw a link
    /// (CAP-2)'`, which the import takes off again; an element without an
    /// id of its own keeps its name.
    fn declared(&self, id: &str, display: &str) -> String {
        self.declared_as(id, display).0
    }

    /// The declaration, as [`Exporter::declared`], and the name it gives.
    fn declared_as(&self, id: &str, display: &str) -> (String, String) {
        let mut stack = self.names.borrow_mut();
        let used = stack.last_mut().expect("the root namespace is never left");
        let has_id = !id.is_empty() && id != display;
        let shown = if has_id && used.contains(display) { text::disambiguated(display, id) } else { display.to_string() };
        if has_id {
            used.insert(id.to_string());
        }
        used.insert(shown.clone());
        self.declared_names.borrow_mut().insert(shown.clone());
        (text::declared(id, &shown), shown)
    }

    /// The metadata a dependency of this kind carries: `#involves`.
    fn relation_kind(&mut self, kind: &str) -> String {
        self.relation_kinds.insert(kind.to_string());
        format!("#{}", text::name(kind))
    }

    fn register_all(&mut self) {
        data::register(self);
        types::register(self);
        levels::register(self);
        behavior::register(self);
        security::register(self);
    }

    /// Units the SI library does not declare, declared locally as the
    /// library declares its own.
    fn units(&mut self) {
        let declarations: Vec<&'static str> = self.units.iter().filter_map(|u| local_unit(u)).collect();
        if declarations.is_empty() {
            return;
        }
        self.block("package ArcLangUnits", |e| {
            for import in ["MeasurementReferences", "ISQ", "SI"] {
                e.line(&format!("private import {import}::*;"));
            }
            for declaration in declarations {
                e.line(declaration);
            }
        });
        self.line("private import ArcLangUnits::*;");
    }

    fn finish(mut self) -> String {
        if let Some((at, depth)) = self.relations_at {
            let indent = "    ".repeat(depth);
            let definitions: String = self
                .relation_kinds
                .iter()
                .filter(|kind| !PROFILE.contains(&kind.as_str()))
                .map(|kind| format!("{indent}metadata def {};\n", text::name(kind)))
                .collect();
            self.out.insert_str(at, &definitions);
        }
        // A marker named like an element of the model would name that
        // element (`#LA` in `package LA`): it is written qualified.
        let declared = self.declared_names.into_inner();
        let hidden: Vec<String> = PROFILE.iter().map(|n| n.to_string()).chain(self.relation_kinds.iter().map(|k| text::name(k))).filter(|n| declared.contains(n.trim_matches('\''))).collect();
        if hidden.is_empty() {
            return self.out;
        }
        let mut out: String = self.out.lines().map(|line| qualify_markers(line, &hidden) + "\n").collect();
        if !self.out.ends_with('\n') {
            out.pop();
        }
        out
    }
}

/// ` [2]`, ` [1..*]`: the multiplicity of a usage when its element states a
/// valid one (then it is not an attribute); nothing otherwise.
pub(crate) fn multiplicity(kind: &str, attributes: &HashMap<String, AttributeValue>) -> (String, Option<&'static str>) {
    match crate::compiler::multiplicity::Multiplicity::of(kind, attributes) {
        Some(m) => (format!(" [{}]", m.canonical()), Some("multiplicity")),
        None => (String::new(), None),
    }
}

/// Whether a flag attribute is set (`actor: true`).
pub(crate) fn flag(attributes: &HashMap<String, AttributeValue>, key: &str) -> bool {
    matches!(attributes.get(key), Some(AttributeValue::Boolean(true))) || attributes.get(key).and_then(|v| v.as_string()) == Some("true")
}

/// The written id of an element: its `id:` attribute, else `fallback`.
pub(crate) fn id_of<'a>(attributes: &'a HashMap<String, AttributeValue>, fallback: &'a str) -> &'a str {
    attributes.get("id").and_then(|v| v.as_string()).filter(|s| !s.is_empty()).unwrap_or(fallback)
}

pub(crate) fn local_unit(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "ns" => "attribute <ns> nanosecond : DurationUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = nano; :>> referenceUnit = s; } }",
        "us" => "attribute <us> microsecond : DurationUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = micro; :>> referenceUnit = s; } }",
        "ms" => "attribute <ms> millisecond : DurationUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = milli; :>> referenceUnit = s; } }",
        "kHz" => "attribute <kHz> kilohertz : FrequencyUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = Hz; } }",
        "MHz" => "attribute <MHz> megahertz : FrequencyUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = mega; :>> referenceUnit = Hz; } }",
        "GHz" => "attribute <GHz> gigahertz : FrequencyUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = giga; :>> referenceUnit = Hz; } }",
        "'kbit/s'" => "attribute <'kbit/s'> 'kilobit per second' : BinaryDigitRateUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = 'bit/s'; } }",
        "'Mbit/s'" => "attribute <'Mbit/s'> 'megabit per second' : BinaryDigitRateUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = mega; :>> referenceUnit = 'bit/s'; } }",
        "'Gbit/s'" => "attribute <'Gbit/s'> 'gigabit per second' : BinaryDigitRateUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = giga; :>> referenceUnit = 'bit/s'; } }",
        "'Tbit/s'" => "attribute <'Tbit/s'> 'terabit per second' : BinaryDigitRateUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = tera; :>> referenceUnit = 'bit/s'; } }",
        "kB" => "attribute <kB> kilobyte : StorageCapacityUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = B; } }",
        "MB" => "attribute <MB> megabyte : StorageCapacityUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = mega; :>> referenceUnit = B; } }",
        "GB" => "attribute <GB> gigabyte : StorageCapacityUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = giga; :>> referenceUnit = B; } }",
        "TB" => "attribute <TB> terabyte : StorageCapacityUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = tera; :>> referenceUnit = B; } }",
        "KiB" => "attribute <KiB> kibibyte : StorageCapacityUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = B; :>> conversionFactor = 1024; } }",
        "MiB" => "attribute <MiB> mebibyte : StorageCapacityUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = B; :>> conversionFactor = 1048576; } }",
        "GiB" => "attribute <GiB> gibibyte : StorageCapacityUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = B; :>> conversionFactor = 1073741824; } }",
        "t" => "attribute <t> tonne : MassUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = kg; :>> conversionFactor = 1000; } }",
        "kN" => "attribute <kN> kilonewton : ForceUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = N; } }",
        "mV" => "attribute <mV> millivolt : ElectricPotentialUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = milli; :>> referenceUnit = V; } }",
        "kV" => "attribute <kV> kilovolt : ElectricPotentialUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = V; } }",
        "mA" => "attribute <mA> milliampere : ElectricCurrentUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = milli; :>> referenceUnit = A; } }",
        "mW" => "attribute <mW> milliwatt : PowerUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = milli; :>> referenceUnit = W; } }",
        "'W*h'" => "attribute <'W*h'> 'watt hour' : EnergyUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = J; :>> conversionFactor = 3600; } }",
        "'kW*h'" => "attribute <'kW*h'> 'kilowatt hour' : EnergyUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = J; :>> conversionFactor = 3600000; } }",
        "kPa" => "attribute <kPa> kilopascal : PressureUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = Pa; } }",
        "MPa" => "attribute <MPa> megapascal : PressureUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = mega; :>> referenceUnit = Pa; } }",
        "GPa" => "attribute <GPa> gigapascal : PressureUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = giga; :>> referenceUnit = Pa; } }",
        "bar" => "attribute <bar> bar : PressureUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = Pa; :>> conversionFactor = 100000; } }",
        "'%'" => "attribute <'%'> percent : DimensionOneUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = one; :>> conversionFactor = 0.01; } }",
        "'A*h'" => "attribute <'A*h'> 'ampere hour' : ElectricChargeUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = C; :>> conversionFactor = 3600; } }",
        "'mA*h'" => "attribute <'mA*h'> 'milliampere hour' : ElectricChargeUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = C; :>> conversionFactor = 3.6; } }",
        "'mΩ'" => "attribute <'mΩ'> milliohm : ResistanceUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = milli; :>> referenceUnit = 'Ω'; } }",
        "'kΩ'" => "attribute <'kΩ'> kiloohm : ResistanceUnit { :>> unitConversion: ConversionByPrefix { :>> prefix = kilo; :>> referenceUnit = 'Ω'; } }",
        "'kW/K'" => "attribute <'kW/K'> 'kilowatt per kelvin' : ThermalConductanceUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = 'W/K'; :>> conversionFactor = 1000; } }",
        "'kJ/K'" => "attribute <'kJ/K'> 'kilojoule per kelvin' : HeatCapacityUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = 'J/K'; :>> conversionFactor = 1000; } }",
        "'MJ/K'" => "attribute <'MJ/K'> 'megajoule per kelvin' : HeatCapacityUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = 'J/K'; :>> conversionFactor = 1000000; } }",
        "'g/s'" => "attribute <'g/s'> 'gram per second' : MassFlowRateUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = 'kg⋅s⁻¹'; :>> conversionFactor = 0.001; } }",
        "'cm²'" => "attribute <'cm²'> 'square centimetre' : AreaUnit { :>> unitConversion: ConversionByConvention { :>> referenceUnit = 'm²'; :>> conversionFactor = 0.0001; } }",
        _ => return None,
    })
}
