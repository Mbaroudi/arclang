//! The ArcLang metamodel — declared in code, independent of Capella.
//!
//! This module is the single machine-readable description of what an
//! ArcLang model *is*: the element kinds of each Arcadia layer, the typed
//! attributes each kind carries, the enumerations those attributes draw
//! from, the unit table, and the rules governing traceability links.
//!
//! Everything downstream derives from it:
//! - the compiler validates attribute values against it
//!   (`metamodel_check`), so `latency: 135 MHz` is a type error and
//!   `asil: "High"` is an invalid enumeration value, not a string nobody reads;
//! - `arclang metamodel` prints it (JSON or Markdown) and
//!   `spec/METAMODEL.md` is generated from it — a golden test fails when the
//!   document and the code disagree. The spec cannot lie about the compiler.
//! - the SysML v2 exporter uses its mapping column to choose target
//!   constructs and ISQ value types.
//!
//! Versioned with the language (see `docs/VERSIONING.md`): adding kinds,
//! attributes or enum values is MINOR; removing or retyping is MAJOR.

use super::quantity::{Dimension, UnitSpec, UNITS};
use serde::Serialize;

/// Version of the language this metamodel describes.
pub const LANGUAGE_VERSION: &str = "4.0.0";

/// Arcadia layer (plus the transverse concerns) an element kind belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Layer {
    Operational,
    System,
    Logical,
    Physical,
    Epbs,
    Data,
    Transverse,
}

impl Layer {
    pub fn label(self) -> &'static str {
        match self {
            Layer::Operational => "Operational Analysis",
            Layer::System => "System Analysis",
            Layer::Logical => "Logical Architecture",
            Layer::Physical => "Physical Architecture",
            Layer::Epbs => "EPBS",
            Layer::Data => "Data model",
            Layer::Transverse => "Transverse",
        }
    }
}

/// Type of an attribute value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", content = "of")]
pub enum AttrType {
    /// Free text.
    Text,
    /// A stable identifier (`id:`); unique across the model.
    Identifier,
    Number,
    Boolean,
    /// A number with a unit of the given dimension (`latency: 25 ms`).
    Quantity(Dimension),
    /// One value of a named enumeration (see [`Metamodel::enums`]).
    Enum(&'static str),
    /// How many of the element its owner has: a count (`4`) or a range
    /// (`"0..1"`, `"1..*"`, `"*"`).
    Multiplicity,
    /// A reference to another element, by id or unambiguous name. The
    /// string names the expected kind, or `"Element"` for any kind.
    Reference(&'static str),
    List(Box<AttrType>),
    /// A point on the Earth, WGS 84: `{ lat: 48.85 deg lon: 2.35 deg alt: 35 m }`.
    Location,
    /// An offset in the owner's frame: `{ x: 1.2 m y: 0 m z: 0.4 m }`.
    Position,
    /// A rotation: `{ yaw: 90 deg pitch: 0 deg roll: 0 deg }`.
    Orientation,
    /// An envelope: `{ box: [l, w, h] }` or `{ cylinder: [diameter, height] }`.
    Shape,
    /// A nested block of the given keys (`simulate: { model: "P.M" ... }`).
    Record(&'static [&'static str]),
}

impl AttrType {
    /// Short notation used in the Markdown spec.
    pub fn notation(&self) -> String {
        match self {
            AttrType::Text => "text".into(),
            AttrType::Identifier => "identifier".into(),
            AttrType::Number => "number".into(),
            AttrType::Boolean => "boolean".into(),
            AttrType::Multiplicity => "multiplicity".into(),
            AttrType::Quantity(d) => format!("quantity<{}>", d.label()),
            AttrType::Enum(name) => format!("enum {}", name),
            AttrType::Reference(kind) => format!("ref<{}>", kind),
            AttrType::List(inner) => format!("list<{}>", inner.notation()),
            AttrType::Location => "location {lat, lon[, alt]}".into(),
            AttrType::Position => "position {x, y, z}".into(),
            AttrType::Orientation => "orientation {yaw, pitch, roll}".into(),
            AttrType::Shape => "shape {box | cylinder}".into(),
            AttrType::Record(keys) => format!("{{{}}}", keys.join(", ")),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AttrSpec {
    pub key: &'static str,
    #[serde(rename = "type")]
    pub ty: AttrType,
    pub doc: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct KindSpec {
    /// Name used in diagnostics and in `SemanticModel::all_elements`.
    pub name: &'static str,
    pub layer: Layer,
    /// Arcadia / Capella metaclass this kind corresponds to.
    pub arcadia: &'static str,
    /// SysML v2 construct the exporter maps this kind to.
    pub sysml: &'static str,
    /// The CESAM view the kind sits in (vision and aspect), when CESAM
    /// places it (`compiler::cesam`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cesam: Option<String>,
    pub doc: &'static str,
    pub attributes: Vec<AttrSpec>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnumSpec {
    pub name: &'static str,
    /// Canonical spellings. Values are matched ignoring case and the
    /// separators `-`, `_` and space (`ASIL_D`, `asil d` → `ASIL-D`).
    pub values: &'static [&'static str],
    pub doc: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraceRule {
    pub kind: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub doc: &'static str,
}

/// A relationship type of the element graph (`compiler::elements`), as
/// served by the Systems Modeling API.
#[derive(Debug, Clone, Serialize)]
pub struct RelationshipSpec {
    pub name: &'static str,
    pub source: &'static str,
    pub target: &'static str,
    pub doc: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metamodel {
    pub version: &'static str,
    pub kinds: Vec<KindSpec>,
    pub relationships: Vec<RelationshipSpec>,
    pub enums: Vec<EnumSpec>,
    pub trace_rules: Vec<TraceRule>,
    pub units: &'static [UnitSpec],
}

fn attr(key: &'static str, ty: AttrType, doc: &'static str) -> AttrSpec {
    AttrSpec { key, ty, doc }
}

fn list(inner: AttrType) -> AttrType {
    AttrType::List(Box::new(inner))
}

fn common() -> Vec<AttrSpec> {
    vec![
        attr("id", AttrType::Identifier, "Stable identity; drives the UUIDv5. Defaults to the name."),
        attr("name", AttrType::Text, "Display name; overrides the block name."),
        attr("description", AttrType::Text, "Free-text description."),
        attr("is", AttrType::Reference("Type"), "User-defined type of the element, or a list of types; their attributes (and ports, for components) are inherited."),
        attr("responsible", AttrType::Reference("Organization"), "The organization that answers for the element (`organization \"Powertrain team\" { id: \"ORG-PT\" }`), by id or by name. A text that names no declared organization is kept as the model's own and makes no relationship."),
        attr("documented_by", list(AttrType::Reference("Document")), "The documents that describe the element (`document \"Interface control document\" { id: \"DOC-ICD\" }`), by id or by name. A text that names no declared document is kept as the model's own and makes no relationship."),
        attr("tags", list(AttrType::Text), "Tags the element carries (`[\"Safety\"]`): a declared diagram draws what carries one with `tagged:`. In SysML v2, metadata usages of definitions in a `Tags` package."),
    ]
}

fn executable_model() -> AttrSpec {
    attr("model", AttrType::Text, "The executable model of the element: a Modelica class extending the class `arclang export -f modelica` generates for it, with modifiers if needed (`\"DronePhysics.Rotors(rho=airframe.rho)\"`). The export rolls these up into `Executable.<Configuration>`, the model a simulated case without `model:` runs. Often written in a `refine` of an element imported from another tool.")
}

fn multiplicity() -> AttrSpec {
    attr(
        "multiplicity",
        AttrType::Multiplicity,
        "How many of the element its owner has: a count (`4`) or a range as text (`\"0..1\"`, `\"1..*\"`, `\"*\"`). One when absent.",
    )
}

/// What a port carries for the Modelica export (`compiler::modelica`).
fn physics() -> Vec<AttrSpec> {
    vec![
        attr("physics", AttrType::Enum("Physics"), "What the port carries, for `arclang export -f modelica`: the Modelica Standard Library connector it becomes (a signal by its direction). A port saying none is not exported."),
        attr("pole", AttrType::Enum("Pole"), "For an electrical port: the pin it is (positive when absent)."),
        attr("flange", AttrType::Enum("Flange"), "For a mechanical or thermal port: the flange it is (`b` for an out port, `a` otherwise, when absent)."),
    ]
}

fn safety() -> Vec<AttrSpec> {
    vec![
        attr("safety_level", AttrType::Enum("SafetyLevel"), "ASIL, DAL or SIL assigned to the element."),
        attr("asil", AttrType::Enum("Asil"), "ISO 26262 ASIL (QM, ASIL-A..D)."),
        attr("dal", AttrType::Enum("Dal"), "DO-178C design assurance level (DAL-A..E)."),
    ]
}

fn timing() -> Vec<AttrSpec> {
    vec![
        attr("latency", AttrType::Quantity(Dimension::Time), "Execution latency; summed along functional chains by the gate."),
        attr("execution_time", AttrType::Quantity(Dimension::Time), "Alias of latency."),
        attr("wcet", AttrType::Quantity(Dimension::Time), "Worst-case execution time."),
        attr("period", AttrType::Quantity(Dimension::Time), "Activation period."),
        attr("deadline", AttrType::Quantity(Dimension::Time), "Completion deadline."),
        attr("frequency", AttrType::Quantity(Dimension::Frequency), "Activation frequency."),
    ]
}

fn communication() -> Vec<AttrSpec> {
    vec![
        attr("protocol", AttrType::Text, "Transport protocol (CAN FD, Ethernet, ARINC 429...)."),
        attr("bandwidth", AttrType::Quantity(Dimension::DataRate), "Available or required data rate."),
        attr("latency", AttrType::Quantity(Dimension::Time), "Transport latency."),
        attr("frequency", AttrType::Quantity(Dimension::Frequency), "Message rate."),
        attr("period", AttrType::Quantity(Dimension::Time), "Message period."),
        attr("size", AttrType::Quantity(Dimension::Information), "Payload size."),
        attr("data_type", AttrType::Text, "Exchanged data type."),
    ]
}

/// Where an element stands on the Earth.
fn located() -> AttrSpec {
    attr("location", AttrType::Location, "Where it stands on the Earth, WGS 84: `{ lat: 48.8566 deg lon: 2.3522 deg alt: 35 m }` (`alt` optional). Drawn on maps (`arclang export -f geojson`).")
}

/// Where an element stands in its owner, how it is turned and how big it is.
fn spatial() -> Vec<AttrSpec> {
    vec![
        located(),
        attr("position", AttrType::Position, "Where it stands in its owner (the model at the top), in lengths: `{ x: 1.2 m y: 0 m z: 0.4 m }`, a missing axis being 0. Placed so in CAD (`arclang export -f step`)."),
        attr("orientation", AttrType::Orientation, "How it is turned in its owner: `{ yaw: 90 deg pitch: 0 deg roll: 0 deg }`, about z, then y, then x."),
        attr("shape", AttrType::Shape, "Its envelope: `{ box: [length, width, height] }` or `{ cylinder: [diameter, height] }`. Exported as a solid to CAD (`arclang export -f step`)."),
    ]
}

/// What a physical link covers on the ground.
fn routed() -> Vec<AttrSpec> {
    vec![
        attr("route", list(AttrType::Location), "The way the link takes on the Earth, at least two points: `[{ lat: .. lon: .. }, { lat: .. lon: .. }]`. Its length is measured; a declared `length` may not be shorter."),
        attr("length", AttrType::Quantity(Dimension::Length), "Length of the medium. Not shorter than its route, nor than the distance between located ends; with `latency`, light must cover it in that time."),
        attr("max_length", AttrType::Quantity(Dimension::Length), "Longest the medium may be (a cable or bus limit): the route and the length must keep within it."),
    ]
}

fn resources() -> Vec<AttrSpec> {
    vec![
        attr("memory", AttrType::Text, "Memory configuration, descriptive (`\"2 GB DDR4, 64 GB eMMC\"`). Use `ram`/`flash`/`storage` for typed sizes."),
        attr("ram", AttrType::Quantity(Dimension::Information), "RAM capacity."),
        attr("flash", AttrType::Quantity(Dimension::Information), "Flash capacity."),
        attr("storage", AttrType::Quantity(Dimension::Information), "Mass storage capacity."),
        attr("power", AttrType::Quantity(Dimension::Power), "Power consumption."),
        attr("voltage", AttrType::Quantity(Dimension::Voltage), "Supply voltage."),
        attr("mass", AttrType::Quantity(Dimension::Mass), "Mass."),
        attr("weight", AttrType::Quantity(Dimension::Mass), "Alias of mass."),
    ]
}

/// Extend / include / generalization towards capabilities of the same
/// level, for the capability kind `kind`.
fn capability_relations(kind: &'static str) -> Vec<AttrSpec> {
    vec![
        attr("extends", list(AttrType::Reference(kind)), "Capabilities of the same level this one extends."),
        attr("includes", list(AttrType::Reference(kind)), "Capabilities of the same level this one includes."),
        attr("specializes", list(AttrType::Reference(kind)), "Capabilities of the same level this one is a special case of."),
    ]
}

fn concat(parts: Vec<Vec<AttrSpec>>) -> Vec<AttrSpec> {
    parts.into_iter().flatten().collect()
}

fn kind(
    name: &'static str,
    layer: Layer,
    arcadia: &'static str,
    sysml: &'static str,
    doc: &'static str,
    attributes: Vec<AttrSpec>,
) -> KindSpec {
    KindSpec { name, layer, arcadia, sysml, cesam: super::cesam::kind_note(name), doc, attributes }
}

impl Metamodel {
    /// The metamodel of the current language version.
    pub fn current() -> Metamodel {
        let component_attrs = || {
            concat(vec![
                common(),
                vec![
                    attr("type", AttrType::Text, "Component category (free text)."),
                    attr("layer", AttrType::Text, "Overrides the architectural layer label."),
                ],
                safety(),
                resources(),
            ])
        };
        let function_attrs = || {
            concat(vec![
                common(),
                vec![
                    attr("category", AttrType::Text, "Functional category (free text)."),
                    attr("inputs", list(AttrType::Text), "Input data names."),
                    attr("outputs", list(AttrType::Text), "Output data names."),
                    attr("consumes", list(AttrType::Reference("Resource")), "The resources the function consumes (`resource \"28 V bus power\" { id: \"RES-PWR\" }`), by id or by name. A text that names no declared resource is kept as the model's own and makes no relationship."),
                    attr("produces", list(AttrType::Reference("Resource")), "The resources the function produces, by id or by name."),
                ],
                timing(),
                safety(),
            ])
        };
        let exchange_attrs = || {
            concat(vec![
                common(),
                vec![
                    attr("from", AttrType::Reference("Element"), "Source element or port."),
                    attr("to", AttrType::Reference("Element"), "Target element or port."),
                ],
                communication(),
            ])
        };
        let chain_attrs = || {
            concat(vec![
                common(),
                vec![
                    attr("involves", list(AttrType::Reference("Element")), "Ordered functions, exchanges and chains of the chain."),
                    attr("latency_budget", AttrType::Quantity(Dimension::Time), "End-to-end budget checked by the gate."),
                    attr("capability", AttrType::Reference("Capability"), "Capability this chain exemplifies."),
                ],
            ])
        };

        let kinds = vec![
            // ---- Operational Analysis ----
            kind("Actor", Layer::Operational, "OperationalActor", "part def (actor)", "Human or external system interacting with the system.",
                concat(vec![common(), vec![attr("category", AttrType::Text, "Actor category.")], safety(), vec![located()]])),
            kind("OperationalEntity", Layer::Operational, "Entity", "part def", "Organization or system of the operational world.", concat(vec![component_attrs(), vec![located()]])),
            kind("OperationalCapability", Layer::Operational, "OperationalCapability", "use case def", "Expected ability of the operational world. May be declared inside another operational capability.",
                concat(vec![common(), vec![
                    attr("involves", list(AttrType::Reference("Element")), "Actors, entities, activities and processes involved."),
                ], capability_relations("OperationalCapability")])),
            kind("OperationalActivity", Layer::Operational, "OperationalActivity", "action def", "Activity performed by an entity or actor.", function_attrs()),
            kind("OperationalExchange", Layer::Operational, "CommunicationMean / OperationalExchange", "connect", "Interaction between operational entities.", exchange_attrs()),
            kind("OperationalProcess", Layer::Operational, "OperationalProcess", "action def (sequence)", "Ordered path of activities fulfilling a capability.", chain_attrs()),
            // ---- System Analysis ----
            kind("Requirement", Layer::System, "Requirement", "requirement", "Stakeholder, system or safety requirement.",
                concat(vec![common(), vec![
                    attr("priority", AttrType::Enum("Priority"), "Business priority."),
                    attr("category", AttrType::Text, "Requirement category (functional, performance, safety...)."),
                    attr("rationale", AttrType::Text, "Why the requirement exists."),
                    attr("source", AttrType::Text, "Origin document or stakeholder."),
                    attr("status", AttrType::Text, "Lifecycle status."),
                    attr("verification_method", AttrType::Enum("VerificationMethod"), "Intended verification method."),
                    attr("verification_levels", list(AttrType::Enum("VerificationLevel")), "Its verification plan: the levels of the V at which it is to be verified (`[\"system\", \"validation\"]`). A case of each level must verify it (`test_case level:`); the gate blocks on a level no case verifies at. Without it, any case verifies it."),
                    attr("parent", AttrType::Reference("Requirement"), "Requirement it sits under in its document (ReqIF SPEC-HIERARCHY); structure, not refinement."),
                    attr("reqif_id", AttrType::Text, "Identifier the requirement has in the tool it came from (ReqIF IDENTIFIER), given back on export."),
                    attr("applies_to", list(AttrType::Reference("Configuration")), "The configurations of the product line the requirement holds for; every one when absent. A case verifying it runs in one of them, and the gate wants a case in each."),
                    attr("frames", list(AttrType::Reference("Concern")), "The concerns the requirement addresses (SysML v2 `frame`)."),
                    attr("vision", AttrType::Enum("Vision"), "CESAM vision the requirement is placed in, overriding its block (`requirements stakeholder|functional|technical`) and what satisfies it."),
                    attr("subject", AttrType::Reference("Element"), "What the requirement is about: a component, a node, a function (SysML v2 `subject`). The element shows it in its requirements compartment."),
                    attr("require", list(AttrType::Text), "Constraints the subject must meet, as expressions (`\"mass <= 1200 kg\"`; SysML v2 `require constraint`)."),
                    attr("assume", list(AttrType::Text), "Constraints taken for granted for the requirement to hold (`\"ambient >= -20 °C\"`; SysML v2 `assume constraint`)."),
                ], safety()])),
            kind("Concern", Layer::System, "(none: carried as a requirement)", "concern", "What a stakeholder cares about, framed by the requirements that address it. Declared in a `requirements` block: `concern \"Resists to bullets\" { stakeholders: [\"Owner\"] }`. The CESAM need (besoin) of a stakeholder.",
                concat(vec![common(), vec![
                    attr("stakeholders", list(AttrType::Text), "Who has the concern (SysML v2 `stakeholder`)."),
                    attr("rationale", AttrType::Text, "Why it matters."),
                    attr("parent", AttrType::Reference("Concern"), "Concern it sits under."),
                ]])),
            kind("Stakeholder", Layer::System, "(none: closest OperationalEntity / OperationalActor)", "part def (stakeholder)", "Someone the system matters to (CESAM stakeholder analysis): `stakeholder \"Owner\" { interest: \"...\" }` in a `requirements` block. The concerns naming it in `stakeholders:` are its needs; the requirements framing them, its stakeholder requirements.",
                concat(vec![common(), vec![
                    attr("category", AttrType::Text, "Kind of stakeholder (user, customer, operator, authority, maintainer...)."),
                    attr("interest", AttrType::Text, "What the stakeholder expects of the system."),
                    attr("influence", AttrType::Enum("Priority"), "How much the stakeholder weighs on the decisions."),
                ]])),
            kind("Mission", Layer::System, "Mission", "use case def", "High-level goal the system contributes to.", common()),
            kind("Capability", Layer::System, "Capability", "use case def", "Expected ability of the system. May be declared inside another capability.",
                concat(vec![common(), vec![
                    attr("mission", AttrType::Reference("Mission"), "Mission this capability contributes to."),
                    attr("realizes", AttrType::Reference("OperationalCapability"), "Operational capability realized."),
                    attr("involves", list(AttrType::Reference("Element")), "Functions, actors and chains involved."),
                ], capability_relations("Capability")])),
            kind("SystemFunction", Layer::System, "SystemFunction", "action def", "Function the system performs.", function_attrs()),
            kind("FunctionPort", Layer::System, "FunctionInputPort / FunctionOutputPort", "in/out item", "Oriented port of a function (strictly in XOR out).",
                vec![attr("data_type", AttrType::Text, "Exchanged data type."), attr("type", AttrType::Enum("PortKind"), "data | control | event.")]),
            kind("FunctionalExchange", Layer::System, "FunctionalExchange", "flow", "Data flow between function ports.", exchange_attrs()),
            kind("SystemActor", Layer::System, "SystemActor", "part def (actor)", "External actor at system level.", concat(vec![common(), safety(), vec![located()]])),
            kind("SystemComponent", Layer::System, "SystemComponent", "part def", "The system or one of its external components.", component_attrs()),
            kind("FunctionalChain", Layer::System, "FunctionalChain", "action def (sequence)", "Ordered functions, exchanges and chains realizing one dataflow path; `control` nodes and `sequence` links branch it.", chain_attrs()),
            kind("ControlNode", Layer::System, "ControlNode", "fork / join / decision / loop node", "Control node of a functional chain: `control and|or|iterate \"Name\"`, joined to the chain's steps by sequence links.",
                concat(vec![common(), vec![attr("kind", AttrType::Enum("ControlKind"), "and | or | iterate (from the keyword).")]])),
            kind("SequenceLink", Layer::System, "SequenceLink", "succession", "`sequence \"A\" -> \"B\" { condition: \"...\" }` inside a chain: each end a step of the chain or one of its control nodes.",
                concat(vec![common(), vec![attr("condition", AttrType::Text, "Guard of the branch.")]])),
            // ---- Logical Architecture ----
            kind("LogicalComponent", Layer::Logical, "LogicalComponent", "part def + part", "Behavioral building block, may be nested. In a product line, a component `variation: true` holds the components that are its variants (`variant: true`).",
                concat(vec![component_attrs(), vec![
                    multiplicity(),
                    attr("variation", AttrType::Boolean, "A point of variation: the components it holds marked `variant` are the choices."),
                    attr("variant", AttrType::Boolean, "One variant of the variation holding it."),
                ]])),
            kind("LogicalFunction", Layer::Logical, "LogicalFunction", "action def (perform)", "Function of the logical level, declared inside the component that performs it (or at the level, unallocated), with its ports and sub-functions; `realizes:` names the system function it realizes.", function_attrs()),
            kind("ComponentPort", Layer::Logical, "ComponentPort", "port", "Oriented port of a component (in, out, inout); it may hold ports, named `Owner.port.sub`.",
                concat(vec![vec![attr("interface", AttrType::Text, "Interface type carried."), attr("protocol", AttrType::Text, "Protocol."), multiplicity()], physics()])),
            kind("LogicalInterface", Layer::Logical, "Interface", "interface def", "Contract between two components.",
                concat(vec![common(), vec![attr("from", AttrType::Reference("LogicalComponent"), "Provider."), attr("to", AttrType::Reference("LogicalComponent"), "Consumer.")], communication()])),
            kind(
                "ComponentExchange",
                Layer::Logical,
                "ComponentExchange",
                "connect",
                "Exchange between component ports; with `ends`, between more than two.",
                concat(vec![exchange_attrs(), vec![attr("ends", list(AttrType::Reference("Element")), "Every end of an exchange joining more than two (`connect (a, b, c)`); drawn through a junction.")]]),
            ),
            kind("CapabilityRealization", Layer::Logical, "CapabilityRealization", "use case def", "Realization of a system capability by components. May be declared inside another realization.",
                concat(vec![common(), vec![attr("realizes", AttrType::Reference("Capability"), "Capability realized."), attr("involves", list(AttrType::Reference("Element")), "Components and chains involved.")], capability_relations("CapabilityRealization")])),
            // ---- Physical Architecture ----
            kind("PhysicalNode", Layer::Physical, "PhysicalComponent (NODE)", "part def + part", "Hardware node hosting behavior components.",
                concat(vec![component_attrs(), spatial(), vec![multiplicity(), attr("processor", AttrType::Text, "Processor."), attr("cpu", AttrType::Text, "CPU description."), attr("redundancy", AttrType::Text, "Redundancy scheme."), executable_model()]])),
            kind("PhysicalPort", Layer::Physical, "PhysicalPort", "port", "Unoriented physical connector.", concat(vec![vec![attr("connector", AttrType::Text, "Connector type.")], physics()])),
            kind("BehaviorComponent", Layer::Physical, "PhysicalComponent (BEHAVIOR)", "part", "Software/behavior deployed on a node; declares the physical functions it performs.", concat(vec![common(), safety(), spatial(), vec![executable_model()]])),
            kind("PhysicalFunction", Layer::Physical, "PhysicalFunction", "action def (perform)", "Function of the physical level, declared inside the behavior component that performs it (or at the level, unallocated), with its ports and sub-functions; `realizes:` names the logical function it realizes.", function_attrs()),
            kind("HardwareComponent", Layer::Physical, "PhysicalComponent (NODE, nested)", "part", "Hardware part of a node.", concat(vec![common(), resources()])),
            kind("PhysicalLink", Layer::Physical, "PhysicalLink", "connect (binding)", "Physical medium between nodes or ports.", concat(vec![exchange_attrs(), routed()])),
            kind("PhysicalExchange", Layer::Physical, "ComponentExchange (physical)", "flow", "Message routed over a link.",
                concat(vec![exchange_attrs(), vec![attr("via", AttrType::Reference("PhysicalLink"), "Carrying link."), attr("message_type", AttrType::Text, "Message/frame type.")]])),
            kind("Deployment", Layer::Physical, "ComponentDeploymentLink", "allocate", "Allocation of a logical component to a node.", common()),
            kind("PhysicalPath", Layer::Physical, "PhysicalPath", "connect (sequence)", "Ordered links routing an exchange.",
                concat(vec![common(), vec![attr("involves", list(AttrType::Reference("PhysicalLink")), "Ordered links.")]])),
            // ---- EPBS ----
            kind("EpbsSystem", Layer::Epbs, "ConfigurationItem (SYSTEM)", "part def", "Top configuration item.", concat(vec![common(), spatial()])),
            kind("EpbsSubsystem", Layer::Epbs, "ConfigurationItem (CS)", "part def", "Subsystem configuration item.", concat(vec![common(), spatial()])),
            kind("EpbsItem", Layer::Epbs, "ConfigurationItem (HW/SW)", "part def", "Leaf configuration item or assembly.",
                concat(vec![common(), vec![attr("part_number", AttrType::Text, "Part number."), attr("supplier", AttrType::Text, "Supplier.")], resources(), spatial()])),
            // ---- Data ----
            kind("Class", Layer::Data, "Class", "attribute def", "Structured data element; every attribute but `id`, `description` and `extends` is a field, kept in declared order.",
                concat(vec![common(), vec![attr("extends", AttrType::Reference("Class"), "The class this one specializes.")]])),
            kind("Association", Layer::Data, "Association", "connection def", "Association between two classes, as an element of its own; `from` owns the navigable end.",
                concat(vec![common(), vec![
                    attr("from", AttrType::Reference("Class"), "The class owning the navigable end."),
                    attr("to", AttrType::Reference("Class"), "The class at the navigable end."),
                    attr("role", AttrType::Text, "The field of `from` typed by `to` (the navigable end)."),
                    attr("kind", AttrType::Enum("AssociationKind"), "association | aggregation | composition."),
                    attr("multiplicity", AttrType::Text, "Multiplicity of the navigable end (`1`, `0..*`)."),
                ]])),
            kind("Enumeration", Layer::Data, "Enumeration", "enum def", "Enumerated data type.",
                concat(vec![common(), vec![attr("values", list(AttrType::Text), "Literals.")]])),
            kind("DataType", Layer::Data, "DataType", "attribute def", "Primitive data type.",
                concat(vec![common(), vec![attr("base", AttrType::Text, "Base type."), attr("unit", AttrType::Enum("Unit"), "Unit symbol of the values.")]])),
            kind("ExchangeItem", Layer::Data, "ExchangeItem", "item def", "Set of data elements exchanged together.",
                concat(vec![common(), vec![attr("mechanism", AttrType::Enum("ExchangeMechanism"), "Exchange mechanism."), attr("elements", list(AttrType::Reference("Class")), "Grouped data elements (for an OPERATION, unnamed IN parameters; named ones are `parameter \"n\" { type: direction: multiplicity: }` blocks).")]])),
            // ---- Transverse ----
            kind("Hazard", Layer::Transverse, "(safety extension)", "requirement (hazard)", "HARA entry: hazardous event and its classification.",
                concat(vec![common(), vec![
                    attr("severity", AttrType::Enum("HazardSeverity"), "ISO 26262 S0-S3 or DO-178C failure condition."),
                    attr("exposure", AttrType::Enum("Exposure"), "ISO 26262 E0-E4."),
                    attr("controllability", AttrType::Enum("Controllability"), "ISO 26262 C0-C3."),
                    attr("condition", AttrType::Enum("FailureCondition"), "DO-178C failure condition class."),
                    attr("asil", AttrType::Enum("Asil"), "Declared ASIL; must match S/E/C."),
                    attr("dal", AttrType::Enum("Dal"), "Declared DAL; must match the condition."),
                    attr("sil", AttrType::Enum("Sil"), "IEC 61508 SIL of the hazard (SIL-1..SIL-4); classifies it without S/E/C."),
                    attr("mitigated_by", list(AttrType::Reference("Requirement")), "Safety requirements mitigating the hazard."),
                    attr("gate", AttrType::Enum("FaultGate"), "Fault tree: `or` (default, one failure mode leading to it suffices) or `and` (all of them, a redundancy)."),
                    attr("budget_fit", AttrType::Number, "Fault tree: the most its rate may be, in FIT; else the target of its ASIL, failure condition, DAL or SIL."),
                    attr("mission_time", AttrType::Quantity(Dimension::Time), "Fault tree: the exposure the probability is computed over (1 h by default)."),
                ]])),
            kind("FmeaEntry", Layer::Transverse, "(safety extension)", "requirement (failure mode)", "FMEA line: failure mode with S/O/D rating.",
                concat(vec![common(), vec![
                    attr("failure_mode", AttrType::Text, "Failure mode."),
                    attr("effect", AttrType::Text, "Effect."),
                    attr("cause", AttrType::Text, "Cause."),
                    attr("severity", AttrType::Text, "Severity: rating, class (S3) or description — free text by design, FMEA practices differ."),
                    attr("occurrence", AttrType::Text, "Occurrence: rating, class or rate description."),
                    attr("detection", AttrType::Text, "Detection: rating, class or detection means."),
                    attr("rpn", AttrType::Number, "Risk priority number."),
                    attr("element", AttrType::Reference("Element"), "The element that fails."),
                    attr("leads_to", list(AttrType::Reference("Hazard")), "The hazards this failure mode leads to: the fault trees it is a basic event of."),
                    attr("fit", AttrType::Number, "Failure rate in FIT (failures per 10^9 hours)."),
                ]])),
            kind("Threat", Layer::Transverse, "cybersecurity:Threat (Cybersecurity viewpoint)", "requirement (threat)", "Threat of a cybersecurity analysis: what an attacker may achieve, applied to primary assets and involving components. Its security needs are the free `security_<need>` attributes, checked against `security_scales`.",
                concat(vec![common(), vec![
                    attr("kind", AttrType::Text, "Threat kind: one of `security_scales.threat_kinds` when declared."),
                    attr("level", AttrType::Number, "Criticality level of the threat (an integer)."),
                    attr("rationale", AttrType::Text, "Why the threat is assessed so."),
                    attr("applies_to", list(AttrType::Reference("PrimaryAsset")), "Primary assets the threat applies to."),
                    attr("involves", list(AttrType::Reference("Element")), "Components, entities or actors involved."),
                ]])),
            kind("PrimaryAsset", Layer::Transverse, "cybersecurity:FunctionalPrimaryAsset / InformationPrimaryAsset / EnterprisePrimaryAsset", "requirement (asset)", "Primary asset of a cybersecurity analysis: a service, information or business concern to protect, made of declared elements.",
                concat(vec![common(), vec![
                    attr("kind", AttrType::Enum("AssetKind"), "What the asset is."),
                    attr("members", list(AttrType::Reference("Element")), "Functions, exchange items or classes making up the asset."),
                ]])),
            kind("Trace", Layer::Transverse, "AbstractTrace / Realization", "satisfy / verify / allocate", "Typed link between two elements.",
                vec![attr("from", AttrType::Reference("Element"), "Source."), attr("to", AttrType::Reference("Element"), "Target."), attr("type", AttrType::Enum("TraceKind"), "Link kind."), attr("rationale", AttrType::Text, "Justification.")]),
            kind("Configuration", Layer::Transverse, "(product line)", "part (#Configuration)", "One product of a product line: the variant it selects in each variation. Two variants of one variation are an error, a variation left open a warning.",
                concat(vec![common(), vec![attr("selects", list(AttrType::Reference("LogicalComponent")), "The variants selected, one per variation.")]])),
            kind("IoBinding", Layer::Transverse, "(embedded extension)", "part (#IoBinding)", "`io_binding \"ECU\" { ... }`: the inputs and outputs of a state machine bound once to the channels of the I/O interface `arclang_io.h` (gpio, adc, dac, pwm, can, uart, with a clock and a watchdog). Checked by the compiler, against its target's channels too; `arclang export -f c` generates the glue that calls the channels, `arclang sil` runs it on the host board, `arclang pil` on the target's processor. See docs/embedded-c.md.",
                vec![
                    attr("machine", AttrType::Reference("StateMachine"), "The state machine bound (optional when the model has one)."),
                    attr("period", AttrType::Quantity(Dimension::Time), "The step period on the target, a time (`10 ms`): the glue runs one cycle per period."),
                    attr("watchdog", AttrType::Boolean, "Kick the watchdog after every cycle that read, stepped and wrote without error."),
                    attr("target", AttrType::Text, "The target package it is deployed on (`zephyr/litex_vexriscv`; `host` by default): the compiler checks that the target has every channel bound. `arclang export -f zephyr` and `arclang pil` use it. See docs/embedded-targets.md."),
                    attr("inputs", list(AttrType::Text), "`event or condition <- channel`: an event from an edge (`gpio 4 rising`), a frame (`can 0x120`) or a byte (`uart 0 0x41`); a condition from a level (`gpio 3`), a raw threshold (`adc 0 > 2048`) or the first byte of the last frame (`can 0x121`). An event bound to a level, a condition to an edge, or an input bound twice is an error; an input left unbound, a warning."),
                    attr("outputs", list(AttrType::Text), "`state or action -> channel`: a state (1 while active) or an action (times run in the step) written to `gpio 10`, `pwm 2 750` (per mille while not zero), `dac 1 4095` (while not zero), `can 0x300` (first byte, every period) or `uart 1 0x45` (each step it is not zero). A channel written twice, or a pin both read and written, is an error."),
                    attr("description", AttrType::Text, "Free-text description."),
                ]),
            kind("TestCase", Layer::Transverse, "(V&V extension)", "verification def", "Verification case covering requirements.",
                concat(vec![common(), vec![
                    attr("verifies", list(AttrType::Reference("Requirement")), "Requirements verified."),
                    attr("method", AttrType::Enum("VerificationMethod"), "Verification method."),
                    attr("level", AttrType::Enum("VerificationLevel"), "The level of the V the case belongs to: `component`, `subsystem`, `system` or `validation`. It counts for the requirements that plan that level (`verification_levels:`)."),
                    attr("procedure", AttrType::Text, "Procedure."),
                    attr("expected", AttrType::Text, "Expected result."),
                    attr("asserts", list(AttrType::Reference("Constraint")), "An analysis: the constraints whose evaluation is its verdict (pass when they all hold)."),
                    attr("verdict", AttrType::Enum("Verdict"), "Outcome of a test run elsewhere; computed, not given, when the case `asserts:` constraints or `simulate:`s. A requirement with a failing case is not verified."),
                    attr("evidence", AttrType::Text, "Verified by a tool outside the compiler (a circuit simulator, a structural solver, a test bench): the name of the evidence, for the reader. The tool records its verdict in `.arclang/evidence/<case id>.json` beside the model, with the elements (by fingerprint) and the files (by SHA-256) it was obtained on; the compiler reads it back and checks them against the model as it is. Stale, missing, or naming nothing it was obtained on, it is inconclusive: never a pass. A case that `asserts:` or `simulate:`s is judged here and takes no evidence."),
                    attr("simulate", AttrType::Record(&crate::compiler::simulation::SIMULATE_KEYS), "Verified by simulation: the `backend` (`openmodelica`, the default; `fmu` and `command` are declared, not built yet), the Modelica `model` to simulate (extending a system model of `arclang export -f modelica`; without it, the roll-up of the configuration, `Executable.<Configuration>`, when its elements carry `model:`), the `configuration` it is, a `mission` (a file of parameter values, one `\"Element\".parameter = value` a line, relative to the model file, added to the sweep), `stop_time` (and `start_time`), the hand-written Modelica `sources` (paths from the model file), `tolerance`, `intervals`, and a `sweep` (`[\"body.mass = 1800 kg, 2100 kg\", \"vcu.target_speed = 80 km/h .. 130 km/h step 10 km/h\"]`: every combination is simulated, and the expectations must hold at each). Or `uncertain` parameters (`[\"body.mass ~ normal(1850 kg, 40 kg)\", \"cell.capacity ~ uniform(58 kWh, 62 kWh)\", \"drive.efficiency ~ normal(0.9, 0.03) in [0.8, 0.97]\"]`: `normal`, `uniform` or `triangular`, kept between bounds by `in [low, high]`) drawn in `samples` (10 to 1000, default 200) from a `seed`: the case passes when the probability that the expectations hold is shown, at `confidence` (default 0.95), to reach `probability` (the Clopper-Pearson lower bound). Run by `arclang verify`; the verdict is cached, and inconclusive when stale or never run."),
                    attr("execute", AttrType::Record(&crate::compiler::embedded::case::EXECUTE_KEYS), "Verified by executing a state machine at fixed step: the `machine`, the `step` (default the binding's period, else 10 ms), `stop_time`, the `inputs` (`[\"0 s: main switch on\", \"10 ms: LF-022\", \"300 ms: main switch on = false\"]`: an event occurs in the step at its time, a condition holds or not from it on, an `in` variable takes a value from it on: `\"100 ms: speed = 50 km/h\"`), a `binding` (the run then goes through the I/O glue and the host board) and the `tolerance` of the comparison with the C (`quantisation`: of the fixed point of a machine allocated to programmable logic against the model, in `arclang hdl` and `arclang soc`). The expectations read the states (`\"Machine\".State`, 1 while active), the actions (`\"Machine\".action.close_contactors`, times run in the step) and the variables (`\"Machine\".speed`, in their unit). Compiling runs the model and reports a failing case; `arclang sil` runs the generated C against it."),
                    attr("snapshots", list(AttrType::Text), "Snapshots the simulation must reach: a snapshot, a timeslice (its snapshots) or an element (all its snapshots), by id (`[\"LC-DRONE.Takeoff.At cruise\"]`). Each value of each one, at its `at:`, is an expectation within the snapshot's tolerance (`at(40 s, \"LC-DRONE\".altitude) == 120 m within 1 %`)."),
                    attr("expects", list(AttrType::Text), "What the simulation result must show: comparisons over its variables read with `min`, `max`, `final`, `initial`, `mean` or `at(t, var)`, with units (`final(vehicle.distance) >= 300 km`); `==` and `!=` may say how far equal may be (`at(1 h, battery.soc) == 0.7 within 2 %`, or `within 0.05`). A comparison may name the requirement it checks (`\"REQ-SHED: at(40 min, cabin.drawn) <= 1 W\"`): each requirement is then judged on the comparisons naming it and those naming none."),
                    attr("configuration", AttrType::Reference("Configuration"), "The configuration a verdict recorded by hand was obtained in (a simulated case says it in `simulate:`); without it, the case stands for every configuration its requirements apply to."),
                    attr("reviewed", list(AttrType::Text), "The verifications reviewed: one entry per verified requirement, the requirement and the fingerprints of the case and of the requirement, written by `arclang trace --review`. A verification whose case or requirement changed since is suspect, and so is one the case verifies but does not name here."),
                ]])),
            kind("Model", Layer::Transverse, "Project / SystemEngineering", "package", "The model itself: root of the element graph, owner of every top-level element.", vec![
                    attr("name", AttrType::Text, "Model name."),
                    attr("version", AttrType::Text, "Model version."),
                    attr("method", AttrType::Enum("Method"), "The method the model follows: `arcadia` (by default) or `cesam`, whose methodology rules every check then reports."),
                    attr("description", AttrType::Text, "Free-text description."),
                ]),
            kind("Type", Layer::Transverse, "(extension — closest Capella notion: REC/RPL)", "abstract part / action / port / connection / allocation def, specialized with :>", "Reusable definition: `type Name extends Base { ... }`. Declares typed attributes, ports and the attributes instances must provide. Redefinitions must keep the dimension. Types have their own namespace. A type with ports typing a port is a port definition (its ports are the ports the port holds); typing an exchange, an interface definition; with `from_kind` and `to_kind`, typing an `allocates` trace, an allocation definition.",
                vec![
                    attr("required", list(AttrType::Text), "Attributes every instance must provide (declared or inherited)."),
                    attr("description", AttrType::Text, "Free-text description (not inherited)."),
                    attr("from_kind", AttrType::Text, "For an allocation definition: the kind every allocation of it goes from (`PhysicalNode`)."),
                    attr("to_kind", AttrType::Text, "For an allocation definition: the kind every allocation of it goes to (`LogicalComponent`)."),
                    attr("physics", AttrType::Enum("Physics"), "For a port definition: what the ports it types carry, for the Modelica export."),
                ]),
            kind("Organization", Layer::Transverse, "(none: closest OrganisationalUnit of a library)", "part def (#Organization)", "Who answers for elements of the model, declared at the top of a file (`organization \"Powertrain team\" { id: \"ORG-PT\" parent: \"ORG-ENG\" }`). Any element names it with `responsible:`; a change of the element reaches it, and a table shows who answers for what.",
                concat(vec![common(), vec![attr("parent", AttrType::Reference("Organization"), "The organization it is part of. One that is not declared, or the organization itself through its parents, is an error.")]])),
            kind("Document", Layer::Transverse, "(none)", "part def (#Document)", "A document outside the model that describes elements of it, declared at the top of a file (`document \"Interface control document\" { id: \"DOC-ICD\" reference: \"ICD-0042\" version: \"C\" }`). Any element names it with `documented_by:`; a change of the document reaches what it describes.",
                concat(vec![common(), vec![
                    attr("reference", AttrType::Text, "Its number or code where documents are kept (`ICD-0042`)."),
                    attr("version", AttrType::Text, "The version or revision of the document the model was written against."),
                    attr("uri", AttrType::Text, "Where the document is: a link or a path."),
                    attr("category", AttrType::Text, "What kind of document it is (specification, interface control document, plan, standard, report...)."),
                ]])),
            kind("Risk", Layer::Transverse, "(none)", "part (#Risk)", "A risk of the project, declared at the top of a file (`risk \"Cell supplier delay\" { id: \"RISK-1\" likelihood: \"medium\" severity: \"high\" bears_on: [\"LC-BAT\"] mitigated_by: [\"REQ-2\"] }`): not a hazard of the product, which is in the safety analysis. Its level is computed from its likelihood and its severity (low, medium, high), never given; a high risk left open with nothing mitigating it is a warning.",
                concat(vec![common(), vec![
                    attr("likelihood", AttrType::Enum("RiskScale"), "How likely it is."),
                    attr("severity", AttrType::Enum("RiskScale"), "How severe its consequence would be."),
                    attr("status", AttrType::Enum("RiskStatus"), "Where it stands; `open` when not said."),
                    attr("bears_on", list(AttrType::Reference("Element")), "The elements it bears on: a change of one of them reaches the risk. One the model does not declare is an error."),
                    attr("mitigated_by", list(AttrType::Reference("Element")), "What mitigates it: requirements, components, functions. One the model does not declare is an error."),
                ]])),
            kind("Resource", Layer::Transverse, "(none)", "part (#Resource)", "Something functions consume and produce, declared at the top of a file (`resource \"28 V bus power\" { id: \"RES-PWR\" capacity: \"1.2 kW\" }`). A function names it with `consumes:` or `produces:`; a change of the resource reaches what consumes it, a change of a function what it produces. One no function consumes or produces is a warning.",
                concat(vec![common(), vec![attr("capacity", AttrType::Text, "How much of it there is, as text; a budget over typed quantities is a `constraint`.")]])),
            kind("Note", Layer::Transverse, "Note (diagram annotation)", "comment about", "A text about elements, declared at the top of a file (`note \"Text\" { about: [\"LC-A\"] }`): drawn on every view that draws one of them, tied to each by a dashed line. An element it names that the model does not declare is an error.",
                concat(vec![common(), vec![attr("about", list(AttrType::Reference("Element")), "The elements the note is about.")]])),
            kind("Constraint", Layer::Transverse, "Constraint", "assert constraint", "Dimension-checked comparison over typed attributes (`assert: <expression>`). Ill-formed is a compile error; violated is a warning and a gate blocker.", common()),
            kind("Timeslice", Layer::Transverse, "(none: carried as a property)", "timeslice", "A stretch of an element's life, declared in it (`timeslice \"Takeoff\" { start: 0 s end: 40 s }`); holds the snapshots it goes through. Its other attributes are the values the element has during it.",
                concat(vec![common(), vec![
                    attr("start", AttrType::Quantity(Dimension::Time), "When it starts."),
                    attr("end", AttrType::Quantity(Dimension::Time), "When it ends; not before it starts."),
                ]])),
            kind("Snapshot", Layer::Transverse, "(none: carried as a property)", "snapshot", "One moment of an element's life, declared in it or in one of its timeslices (`snapshot \"Landed\" { at: 5 min altitude: 0 m }`). Its other attributes are the values the element has then; a value the element declares as a quantity keeps its dimension.",
                concat(vec![common(), vec![
                    attr("at", AttrType::Quantity(Dimension::Time), "When it is; within its timeslice."),
                    attr("tolerance", AttrType::Text, "How far a simulated value may be from the snapshot's and still reach it, when a test case checks it: a percentage of the value (`2 %`) or an amount (`0.5 m`). 1 % when absent."),
                ]])),
            kind("StateMachine", Layer::Transverse, "StateMachine", "state def", "Modes and states of an element.",
                concat(vec![common(), vec![
                    attr("initial", AttrType::Reference("State"), "Initial state."),
                    attr("kind", AttrType::Enum("MachineKind"), "CESAM role of the machine: `lifecycle` (its states are the lifecycle phases), `functional_modes` or `technical_configurations`. Without it, a machine named like a lifecycle or configurations is taken as one, else as functional modes."),
                    attr("vision", AttrType::Enum("Vision"), "CESAM vision the machine is placed in, overriding its `kind:`."),
                    attr("variables", list(AttrType::Text), "Typed variables (SysML v2 attributes): `[in|out|const] name: Type [unit] [range lo .. hi] [resolution r | format Qi.f] = initial`, Type Boolean, Integer (int32_t), Real (double) or Float (float), the unit from the unit table (`\"in voltage: Real [V]\"`, `\"out count: Integer = 0\"`). `in`: set by the caller every step. `range`, `resolution` and `format` say how the hardware holds a value when the machine is allocated to programmable logic (fixed point: the range gives the integer bits, a resolution the narrowest word with that step, a format `Qi.f` the word of i + f + 1 bits); the model itself does not clamp. See docs/embedded-c.md and docs/embedded-fpga.md."),
                    attr("equations", list(AttrType::Text), "Difference equations evaluated every step in the order written, before the transitions: `target = expression` over the variables, with the blocks `delay`, `integrator`, `pid` and the functions `min`, `max`, `abs`, `saturate`, `gain`. Typed and unit-checked."),
                ]])),
            kind("State", Layer::Transverse, "State / Mode", "state", "State (undergone) or mode (chosen behavior). In CESAM terms, a state of a `lifecycle` machine is a lifecycle phase, of a `functional_modes` machine a functional mode, of a `technical_configurations` machine a technical configuration.",
                concat(vec![common(), vec![
                    attr("realizes", list(AttrType::Reference("State")), "For a technical configuration: the functional modes it realizes (`Machine.Mode` or the mode's name)."),
                    attr("during", list(AttrType::Reference("State")), "For a functional mode or a technical configuration: the lifecycle phases it is available in."),
                    attr("context", list(AttrType::Reference("Element")), "For a lifecycle phase: its operational context, the actors, entities and stakeholders around the system then."),
                ]])),
            kind("Transition", Layer::Transverse, "StateTransition", "transition", "Transition between states.",
                vec![
                    attr("trigger", AttrType::Text, "Triggering event."),
                    attr("guard", AttrType::Text, "Guard condition: an expression over the machine's variables (`speed > 30 km/h and armed`), else prose (a condition the reader sets)."),
                    attr("action", AttrType::Text, "Effect: assignments to the machine's variables (`count := count + 1; on := true`), else prose (reported, not executed)."),
                    attr("timing", AttrType::Quantity(Dimension::Time), "Timing constraint: without a trigger, a timer (as `after:`); beside a trigger, a budget (as `budget:`)."),
                    attr("after", AttrType::Quantity(Dimension::Time), "A timer: the transition fires when its source has been active this long (SysML v2 `accept after`). Not with a trigger."),
                    attr("budget", AttrType::Quantity(Dimension::Time), "A budget: how long the source may stay active before the transition fires; watched every step, an overrun is an output (`\"Machine\".budget.<transition>`), never a timer."),
                    attr("priority", AttrType::Number, "Priority among concurrent transitions."),
                ]),
            kind("Diagram", Layer::Transverse, "Diagram (DiagramRepresentation)", "view", "A declared diagram: a named view cut from one Arcadia level, drawing the elements it names, what holds them and the exchanges between them. `context: true` adds the elements an exchange ties to a named one.",
                vec![
                    attr("view", AttrType::Identifier, "The view it is cut from: oab, sab, lab, pab, cap, cdb or pbs."),
                    attr("shows", list(AttrType::Reference("Element")), "Elements drawn, by id or name; their containers are drawn around them."),
                    attr("context", AttrType::Boolean, "Also draw the elements an exchange ties to a shown one."),
                    attr("under", AttrType::Reference("Element"), "Draw what is under this element (instead of `shows`)."),
                    attr("tagged", list(AttrType::Text), "Draw only the elements carrying one of these tags (`tags:`), with what holds them."),
                    attr("configuration", AttrType::Reference("Configuration"), "Draw the view of one configuration: without the variants it does not select."),
                    attr("description", AttrType::Text, "Free-text description."),
                ]),
            // tables hook
            kind("Table", Layer::Transverse, "(extension; Siemens/Cameo: generic or coverage table)", "view (render asElementTable)", "A live table or matrix, computed by the compiler on every change: `requirements_coverage` (text, satisfied by, verified by with verdicts, gate status), `traceability_matrix`, `allocation_matrix`, `interface_n2`, `icd` or `elements`. It belongs to the layer its `scope` names. `arclang table` writes it as JSON, CSV, TSV, Markdown, HTML or Excel.",
                vec![
                    attr("kind", AttrType::Identifier, "requirements_coverage, traceability_matrix, allocation_matrix, interface_n2, icd or elements."),
                    attr("scope", AttrType::Text, "What the rows are taken from: a layer (OA, SA, LA, PA, EPBS) or an element, by id or name."),
                    attr("row_type", AttrType::Text, "The kind of the rows (`elements`: any kind of this metamodel; several separated by commas)."),
                    attr("columns", list(AttrType::Text), "The columns shown, in order; for a matrix, the kinds (or layers) of its columns."),
                    attr("rows", list(AttrType::Text), "For a matrix: the kinds (or layers) of its rows."),
                    attr("kinds", list(AttrType::Text), "For a traceability matrix: the trace kinds shown and created."),
                    attr("filter", AttrType::Text, "Rows kept: words, `column:text`, `column=text`, `column!=text`, `is:gap`, `-term` (all must match)."),
                    attr("gaps_only", AttrType::Boolean, "Keep only the rows with a gap or a failure."),
                    attr("description", AttrType::Text, "Free-text description."),
                ]),
            kind("Scenario", Layer::Transverse, "Scenario", "interaction (sequence)", "Sequence of messages between participants.",
                concat(vec![common(), vec![
                    attr("participants", list(AttrType::Reference("Element")), "Lifelines."),
                    attr("capability", AttrType::Reference("Element"), "The use case (mission, capability or operational capability) the scenario illustrates."),
                    attr("vision", AttrType::Enum("Vision"), "CESAM vision the scenario is placed in, overriding its participants (functions: functional; components: constructional; else operational)."),
                ]])),
            kind("Fragment", Layer::Transverse, "CombinedFragment", "combined fragment", "A combined fragment of a scenario: `alt`, `opt`, `loop`, `par`, `seq` or `critical`, framing the messages it holds, with its operands. Fragments nest.",
                vec![attr("label", AttrType::Text, "The guard or the condition shown in the frame's tag.")]),
            kind("StateFragment", Layer::Transverse, "StateFragment", "state invariant", "A state, mode or function asserted on a lifeline: `state \"Lifeline\" \"Armed\" { ... }` / `function \"Lifeline\" \"Sense\" { ... }`, spanning the messages of its body (an instant without any).", common()),
            kind("Message", Layer::Transverse, "SequenceMessage", "message", "Message between two participants.",
                vec![attr("type", AttrType::Enum("MessageKind"), "sync | async."), attr("timing", AttrType::Quantity(Dimension::Time), "Timing constraint.")]),
        ];

        let enums = vec![
            EnumSpec { name: "ControlKind", values: &["and", "or", "iterate"], doc: "Kind of a control node of a functional chain." },
            EnumSpec { name: "AssociationKind", values: &["association", "aggregation", "composition"], doc: "Kind of an association between classes." },
            EnumSpec { name: "AssetKind", values: &["functional", "information", "enterprise"], doc: "What a primary asset is (Capella's three PrimaryAsset metaclasses)." },
            EnumSpec { name: "Asil", values: &["QM", "ASIL-A", "ASIL-B", "ASIL-C", "ASIL-D"], doc: "ISO 26262 automotive safety integrity level." },
            EnumSpec { name: "Dal", values: &["DAL-A", "DAL-B", "DAL-C", "DAL-D", "DAL-E"], doc: "DO-178C design assurance level." },
            EnumSpec { name: "Sil", values: &["SIL-1", "SIL-2", "SIL-3", "SIL-4"], doc: "IEC 61508 safety integrity level." },
            EnumSpec { name: "SafetyLevel", values: &["QM", "ASIL-A", "ASIL-B", "ASIL-C", "ASIL-D", "DAL-A", "DAL-B", "DAL-C", "DAL-D", "DAL-E", "SIL-1", "SIL-2", "SIL-3", "SIL-4"], doc: "Any integrity level: ASIL (ISO 26262), DAL (DO-178C) or SIL (IEC 61508)." },
            EnumSpec { name: "Method", values: &["arcadia", "cesam"], doc: "Systems engineering method a model follows." },
            EnumSpec { name: "Vision", values: &["operational", "functional", "constructional"], doc: "CESAM vision an element is placed in: operational (why), functional (what), constructional (how)." },
            EnumSpec { name: "MachineKind", values: &["lifecycle", "functional_modes", "technical_configurations"], doc: "CESAM role of a state machine: the lifecycle of the system (operational), its functional modes, or its technical configurations (constructional)." },
            EnumSpec { name: "Priority", values: &["Critical", "High", "Medium", "Low"], doc: "Requirement priority." },
            EnumSpec { name: "HazardSeverity", values: &["S0", "S1", "S2", "S3", "Catastrophic", "Hazardous", "Major", "Minor", "No Effect"], doc: "ISO 26262 severity class or DO-178C failure condition." },
            EnumSpec { name: "Exposure", values: &["E0", "E1", "E2", "E3", "E4"], doc: "ISO 26262 exposure class." },
            EnumSpec { name: "Controllability", values: &["C0", "C1", "C2", "C3"], doc: "ISO 26262 controllability class." },
            EnumSpec { name: "FailureCondition", values: &["Catastrophic", "Hazardous", "Major", "Minor", "No Effect"], doc: "DO-178C failure condition classification." },
            EnumSpec { name: "VerificationMethod", values: &["test", "analysis", "inspection", "demonstration"], doc: "Verification method." },
            EnumSpec { name: "VerificationLevel", values: &crate::compiler::verification::LEVELS, doc: "Level of the V, from the bottom up: `component` (a component against its detailed design), `subsystem` (components integrated, against the architecture), `system` (the system against its requirements), `validation` (the system against the operational need)." },
            EnumSpec { name: "Physics", values: &crate::compiler::modelica::connector::PHYSICS, doc: "What a port carries, for the Modelica export: the Modelica Standard Library connector it becomes (`fluid` is not exported yet)." },
            EnumSpec { name: "Pole", values: &["positive", "negative"], doc: "The pin an electrical port is (`PositivePin`, `NegativePin`)." },
            EnumSpec { name: "Flange", values: &["a", "b"], doc: "The flange (or heat port) a mechanical or thermal port is (`Flange_a`, `Flange_b`)." },
            EnumSpec { name: "FaultGate", values: &["or", "and"], doc: "How the failure modes of a hazard combine in its fault tree." },
            EnumSpec { name: "Verdict", values: &["pass", "fail", "inconclusive", "error"], doc: "Verdict of a verification case (SysML v2 `VerdictKind`)." },
            EnumSpec { name: "ExchangeMechanism", values: &["EVENT", "FLOW", "OPERATION", "DATA", "SHARED_DATA"], doc: "Arcadia exchange item mechanism." },
            EnumSpec { name: "TraceKind", values: &["satisfies", "implements", "validates", "verifies", "realizes", "refines", "derives", "allocates", "elicits"], doc: "Traceability link kinds." },
            EnumSpec { name: "RiskScale", values: &crate::compiler::risks::SCALE, doc: "How likely a risk is, how severe." },
            EnumSpec { name: "RiskStatus", values: &crate::compiler::risks::STATUSES, doc: "Where a risk stands." },
            EnumSpec { name: "PortKind", values: &["data", "control", "event"], doc: "Function port nature." },
            EnumSpec { name: "MessageKind", values: &["sync", "async"], doc: "Scenario message kind." },
            EnumSpec { name: "Unit", values: &[], doc: "Any symbol of the unit table below." },
        ];

        let trace_rules = vec![
            TraceRule { kind: "satisfies", from: "component, function, node, actor", to: "Requirement", doc: "Architecture element satisfies a requirement. Counted by the gate." },
            TraceRule { kind: "implements", from: "component, node", to: "function, Requirement", doc: "Element implements a function or requirement." },
            TraceRule { kind: "verifies", from: "TestCase", to: "Requirement", doc: "Verification case covers a requirement (also via `verifies:`)." },
            TraceRule { kind: "validates", from: "TestCase, Scenario", to: "Requirement, Capability", doc: "Validation evidence." },
            TraceRule { kind: "realizes", from: "lower-layer element", to: "upper-layer element", doc: "Inter-layer realization: SA→OA, LA→SA, PA→LA, EPBS→PA." },
            TraceRule { kind: "refines", from: "Requirement", to: "Requirement", doc: "Requirement decomposition." },
            TraceRule { kind: "derives", from: "Requirement", to: "Requirement", doc: "A requirement derived from another (SysML `derive`): `trace \"REQ-CELL-TEMP\" derives \"REQ-RANGE\"`. Drawn on the requirements view." },
            TraceRule { kind: "elicits", from: "Capability, Mission, Scenario, actor, Concern", to: "Requirement", doc: "What gives rise to a requirement: `trace \"CAP-DAY\" elicits \"REQ-RANGE\"`. A change of the source reaches the requirement." },
            TraceRule { kind: "allocates", from: "component, node", to: "function, component", doc: "Allocation (also expressed by nesting and `deployment`)." },
        ];

        let relationship = |name, source, target, doc| RelationshipSpec { name, source, target, doc };
        let relationships = vec![
            relationship("Trace", "element", "element", "A `trace` declaration; `traceKind` is one of the TraceKind values."),
            relationship("Verification", "TestCase", "Requirement", "`verifies:` of a test case."),
            relationship("Annotation", "Note", "element", "`about:` of a note."),
            relationship("RiskSubject", "Risk", "element", "`bears_on:` of a risk."),
            relationship("RiskMitigation", "element", "Risk", "`mitigated_by:` of a risk, from what mitigates it."),
            relationship("Consumption", "function", "Resource", "`consumes:` of a function naming a declared resource."),
            relationship("Production", "function", "Resource", "`produces:` of a function naming a declared resource."),
            relationship("Responsibility", "element", "Organization", "`responsible:` of an element naming a declared organization."),
            relationship("Documentation", "element", "Document", "`documented_by:` of an element naming a declared document."),
            relationship("Mitigation", "Requirement", "Hazard", "`mitigated_by:` of a hazard."),
            relationship("Stakeholding", "Concern", "Stakeholder", "`stakeholders:` of a concern naming a declared stakeholder."),
            relationship("ThreatApplication", "Threat", "PrimaryAsset", "`applies_to:` of a threat."),
            relationship("ThreatInvolvement", "Threat", "component, entity or actor", "`involves:` of a threat."),
            relationship("AssetMember", "PrimaryAsset", "element", "`members:` of a primary asset."),
            relationship("Typing", "element or PhysicalLink", "Type", "`is:` — the element is an instance of the type."),
            relationship("Specialization", "Type", "Type", "`extends` — the source type specializes the target."),
            relationship("Involvement", "chain, path, capability", "element", "`involves:`; `order` is the 1-based position."),
            relationship("SequenceLink", "step or ControlNode", "step or ControlNode", "`sequence A -> B` of a functional chain; `condition` is its guard."),
            relationship("Association", "Class", "Class", "An `association` declaration; `kind`, `role` and `multiplicity` describe the navigable end."),
            relationship("Realization", "capability", "capability", "`realizes:` across layers."),
            relationship("CapabilityExtend", "capability", "capability of the same level", "`extends:` of a capability."),
            relationship("CapabilityInclude", "capability", "capability of the same level", "`includes:` of a capability."),
            relationship("CapabilityGeneralization", "capability", "capability of the same level", "`specializes:` of a capability."),
            relationship("Contribution", "Capability", "Mission", "`mission:` of a capability."),
            relationship("Deployment", "LogicalComponent", "PhysicalNode", "`deploys` / `deployment`."),
            relationship("OperationalExchange", "operational entity", "operational entity", "Interaction or communication means."),
            relationship("FunctionalExchange", "FunctionPort or function", "FunctionPort or function", "Data flow between functions."),
            relationship("ComponentExchange", "ComponentPort or component", "ComponentPort or component", "Exchange between components."),
            relationship("LogicalInterface", "LogicalComponent", "LogicalComponent", "Interface contract between two components."),
            relationship("PhysicalLink", "PhysicalNode", "PhysicalNode", "Physical medium; carries typed attributes and may be typed."),
            relationship("PhysicalExchange", "PhysicalNode", "PhysicalNode", "Message routed over a link."),
            relationship("Transition", "State", "State", "State machine transition."),
            relationship("Message", "element", "element", "Scenario message; `order` is the 1-based position."),
        ];

        Metamodel { version: LANGUAGE_VERSION, kinds, relationships, enums, trace_rules, units: UNITS }
    }

    pub fn kind(&self, name: &str) -> Option<&KindSpec> {
        self.kinds.iter().find(|k| k.name == name)
    }

    pub fn relationship(&self, name: &str) -> Option<&RelationshipSpec> {
        self.relationships.iter().find(|r| r.name == name)
    }

    pub fn enumeration(&self, name: &str) -> Option<&EnumSpec> {
        self.enums.iter().find(|e| e.name == name)
    }

    /// Canonical spelling of `raw` in enumeration `name`, if it is a value.
    /// Matching ignores case and the separators `-`, `_` and space.
    pub fn normalize_enum(&self, name: &str, raw: &str) -> Option<&'static str> {
        if name == "Unit" {
            return super::quantity::lookup_unit(raw.trim()).map(|u| u.symbol);
        }
        let wanted = canonical_key(raw);
        self.enumeration(name)?
            .values
            .iter()
            .copied()
            .find(|value| canonical_key(value) == wanted)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("metamodel serializes")
    }

    /// Deterministic Markdown rendering: the content of `spec/METAMODEL.md`.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("# ArcLang metamodel\n\n");
        out.push_str(&format!("Language version **{}**. ", self.version));
        out.push_str("GENERATED from `src/compiler/metamodel.rs` by `arclang metamodel --format markdown`; ");
        out.push_str("a golden test fails when this file and the compiler disagree. Do not edit by hand.\n\n");
        out.push_str("The metamodel is independent of Capella: it names the Arcadia metaclass each kind corresponds to, ");
        out.push_str("and the SysML v2 construct the exporter maps it to. Attribute values are typed; the compiler reports ");
        out.push_str("type violations as `metamodel:` warnings and the production gate turns them into blockers.\n\n");

        out.push_str("## Element kinds\n\n");
        let mut current_layer: Option<Layer> = None;
        for kind in &self.kinds {
            if current_layer != Some(kind.layer) {
                current_layer = Some(kind.layer);
                out.push_str(&format!("### {}\n\n", kind.layer.label()));
            }
            out.push_str(&format!("#### {}\n\n", kind.name));
            out.push_str(&format!("{}\n\n", kind.doc));
            out.push_str(&format!("- Arcadia: `{}`\n- SysML v2: `{}`\n", kind.arcadia, kind.sysml));
            if let Some(cesam) = &kind.cesam {
                out.push_str(&format!("- CESAM: {}\n", cesam));
            }
            out.push('\n');
            out.push_str("| Attribute | Type | Meaning |\n|---|---|---|\n");
            for attribute in &kind.attributes {
                out.push_str(&format!("| `{}` | `{}` | {} |\n", attribute.key, attribute.ty.notation(), attribute.doc));
            }
            out.push('\n');
        }

        out.push_str(&super::cesam::grid_markdown());
        out.push_str("## Relationships\n\n");
        out.push_str("The element graph served by the Systems Modeling API (`/api/systems-modeling`) is made of the kinds above and of these relationship types. ");
        out.push_str("A relationship whose end does not resolve is reported in the commit, never dropped.\n\n");
        out.push_str("| Relationship | Source | Target | Meaning |\n|---|---|---|---|\n");
        for relationship in &self.relationships {
            out.push_str(&format!("| `{}` | {} | {} | {} |\n", relationship.name, relationship.source, relationship.target, relationship.doc));
        }
        out.push('\n');

        out.push_str("## Enumerations\n\n");
        out.push_str("Values match ignoring case and the separators `-`, `_` and space.\n\n");
        out.push_str("| Enumeration | Values | Meaning |\n|---|---|---|\n");
        for enumeration in &self.enums {
            let values = if enumeration.values.is_empty() {
                "(unit table)".to_string()
            } else {
                enumeration.values.iter().map(|v| format!("`{}`", v)).collect::<Vec<_>>().join(", ")
            };
            out.push_str(&format!("| {} | {} | {} |\n", enumeration.name, values, enumeration.doc));
        }
        out.push('\n');

        out.push_str("## Units\n\n");
        out.push_str("A quantity is `<number> <unit>` (`latency: 25 ms`). Symbols are case-sensitive. ");
        out.push_str("Each dimension converts to its canonical unit for arithmetic.\n\n");
        out.push_str("| Symbol | Dimension | Factor to canonical | SysML v2 (SI) |\n|---|---|---|---|\n");
        for unit in self.units {
            let factor = if unit.offset == 0.0 { unit.factor.to_string() } else { format!("{} + {}", unit.factor, unit.offset) };
            out.push_str(&format!(
                "| `{}` | {} ({}) | {} | `{}` |\n",
                unit.symbol,
                unit.dimension.label(),
                unit.dimension.canonical_unit(),
                factor,
                unit.sysml
            ));
        }
        out.push('\n');

        out.push_str("## Traceability rules\n\n");
        out.push_str("Dangling endpoints are compile errors. Kind mismatches are `metamodel:` warnings.\n\n");
        out.push_str("| Kind | From | To | Meaning |\n|---|---|---|---|\n");
        for rule in &self.trace_rules {
            out.push_str(&format!("| `{}` | {} | {} | {} |\n", rule.kind, rule.from, rule.to, rule.doc));
        }
        out
    }
}

/// Case- and separator-insensitive key used to match enumeration values.
pub fn canonical_key(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_normalization_ignores_case_and_separators() {
        let mm = Metamodel::current();
        assert_eq!(mm.normalize_enum("Asil", "ASIL_D"), Some("ASIL-D"));
        assert_eq!(mm.normalize_enum("Asil", "asil d"), Some("ASIL-D"));
        assert_eq!(mm.normalize_enum("Asil", "ASILB"), Some("ASIL-B"));
        assert_eq!(mm.normalize_enum("Asil", "High"), None);
        assert_eq!(mm.normalize_enum("HazardSeverity", "no_effect"), Some("No Effect"));
        assert_eq!(mm.normalize_enum("VerificationMethod", "Test"), Some("test"));
        assert_eq!(mm.normalize_enum("Unit", "ms"), Some("ms"));
        assert_eq!(mm.normalize_enum("Unit", "furlong"), None);
        assert_eq!(mm.normalize_enum("NoSuchEnum", "x"), None);
    }

    #[test]
    fn every_enum_attribute_names_a_declared_enumeration() {
        let mm = Metamodel::current();
        for kind in &mm.kinds {
            for attribute in &kind.attributes {
                let mut ty = &attribute.ty;
                while let AttrType::List(inner) = ty {
                    ty = inner;
                }
                if let AttrType::Enum(name) = ty {
                    assert!(mm.enumeration(name).is_some(), "{}.{} uses undeclared enum {}", kind.name, attribute.key, name);
                }
            }
        }
    }

    #[test]
    fn kind_names_and_attribute_keys_are_unique() {
        let mm = Metamodel::current();
        let mut names: Vec<_> = mm.kinds.iter().map(|k| k.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), mm.kinds.len(), "duplicate kind names");
        for kind in &mm.kinds {
            let mut keys: Vec<_> = kind.attributes.iter().map(|a| a.key).collect();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), kind.attributes.len(), "duplicate attribute in {}", kind.name);
        }
    }

    #[test]
    fn markdown_and_json_are_deterministic() {
        let a = Metamodel::current();
        let b = Metamodel::current();
        assert_eq!(a.to_markdown(), b.to_markdown());
        assert_eq!(a.to_json(), b.to_json());
        assert!(a.to_markdown().contains("#### LogicalComponent"));
        assert!(a.to_json().contains(&format!("\"version\": \"{}\"", LANGUAGE_VERSION)));
    }
}
