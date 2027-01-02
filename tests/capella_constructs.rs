//! The constructs Capella has that the language lacked: state and function
//! invariants on the lifelines of a scenario, control nodes and sequence
//! links of a functional chain, a chain involving another chain, and
//! associations between classes as elements of their own.

use arclang::compiler::diagram::build_diagrams;
use arclang::compiler::elements;
use arclang::compiler::{Compiler, CompilerConfig};

const MODEL: &str = r#"model T { name: "t" }
class "Seat" { id: "CL-Seat" passenger: "Passenger" }
class "Passenger" { id: "CL-Pax" label: "String" }
association "has" { id: "AS-1" from: "CL-Seat" to: "CL-Pax" role: "passenger" kind: "composition" multiplicity: "0..1" }
operational_analysis "OA" {
    entity "Crew" {
        id: "OE-Crew"
        activity "Serve" { id: "OA-Serve" }
        activity "Clean" { id: "OA-Clean" }
    }
    interaction "meal done" { id: "OI-1" from: "OA-Serve" to: "OA-Clean" }
}
system_analysis "SA" {
    id: "ARCH-SA"
    function "Sense" { id: "SF-Sense" port out "targets" { id: "PORT-1" } }
    function "Decide" { id: "SF-Decide" port in "targets" port out "order" }
    function "Brake" { id: "SF-Brake" }
    function "Warn" { id: "SF-Warn" }
    functional_exchange "targets" { id: "SA-targets" from: "SF-Sense.targets" to: "SF-Decide.targets" }
    actor "Driver" { id: "SA-Driver" }
    functional_chain "Warn path" { id: "SFC-Warn" involves: ["SF-Warn"] }
    functional_chain "Brake path" {
        id: "SFC-1"
        involves: ["SF-Sense", "SA-targets", "SF-Decide", "SF-Brake", "SFC-Warn"]
        control and "Split" { id: "CN-1" }
        control and "Join"
        sequence "SF-Decide" -> "Split" { id: "SL-1" }
        sequence "Split" -> "SF-Brake" { condition: "obstacle close" }
        sequence "Split" -> "SFC-Warn" { condition: "obstacle far" }
        sequence "SF-Brake" -> "Join"
        sequence "SFC-Warn" -> "Join"
    }
}
state_machine "Modes" {
    id: "SM-1"
    initial: "Off"
    state "Off" { id: "ST-Off" }
    state "Armed" { id: "ST-Armed" }
    transition "Off" -> "Armed" { trigger: "" }
}
scenario "Emergency braking" {
    id: "SC-1"
    participants: ["SA-Driver", "SF-Sense", "SF-Decide"]
    message "SA-Driver" -> "SF-Sense" "drive" { id: "MSG-1" }
    state "SF-Decide" "Armed" { id: "SI-1" }
    function "SF-Sense" "Sense" {
        id: "SI-2"
        message "SF-Sense" -> "SF-Decide" "targets"
        message "SF-Decide" -> "SF-Sense" "ack"
    }
    message "SF-Decide" -> "SA-Driver" "brake"
}
trace "SA-targets" realizes "OI-1"
"#;

fn compile(source: &str) -> arclang::CompilationResult {
    Compiler::new(CompilerConfig::default()).compile_string(source).expect("compiles")
}

fn fails(source: &str) -> String {
    match Compiler::new(CompilerConfig::default()).compile_string(source) {
        Ok(_) => panic!("expected a compile error"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn scenario_lifelines_carry_state_and_function_invariants() {
    let result = compile(MODEL);
    let scenario = &result.ast.scenarios[0];
    assert_eq!(scenario.messages.len(), 4);
    let [armed, sensing] = scenario.invariants.as_slice() else { panic!("{:?}", scenario.invariants) };
    assert_eq!((armed.id.as_str(), armed.lifeline.as_str(), armed.name.as_str()), ("SI-1", "SF-Decide", "Armed"));
    assert!(armed.end < armed.start, "an invariant without a message is an instant");
    assert_eq!((sensing.start, sensing.end), (1, 2));
    assert_eq!(sensing.kind, arclang::compiler::ast::InvariantKind::Function);

    let diagrams = build_diagrams(&result.ast);
    let es = diagrams.diagrams.iter().find(|d| d.id == "es:Emergency braking").expect("scenario view");
    assert_eq!(es.invariants.len(), 2, "{:?}", es.invariants);
    assert_eq!(es.invariants[1].lifeline, "Emergency braking.SF-Sense");
    assert_eq!(es.invariants[1].label, "Sense");
    assert_eq!((es.invariants[1].start, es.invariants[1].end), (1, 2));

    let graph = elements::build(&result.ast, &result.semantic_model);
    assert!(graph.elements.iter().any(|e| e.kind == "StateFragment" && e.id == "SI-1"));
}

#[test]
fn an_invariant_must_name_a_participant_and_a_known_state_or_function() {
    let unknown_state = MODEL.replace(r#"state "SF-Decide" "Armed""#, r#"state "SF-Decide" "Asleep""#);
    assert!(fails(&unknown_state).contains("Asleep"));
    let stranger = MODEL.replace(r#"state "SF-Decide" "Armed""#, r#"state "SF-Brake" "Armed""#);
    assert!(fails(&stranger).contains("SF-Brake"));
}

#[test]
fn functional_chains_branch_through_control_nodes_and_involve_chains() {
    let result = compile(MODEL);
    let chain = &result.ast.system_analysis[0].functional_chains[1];
    assert_eq!(chain.controls.len(), 2);
    assert_eq!(chain.controls[0].id, "CN-1");
    assert_eq!(chain.controls[1].id, "SFC-1.Join");
    assert_eq!(chain.sequences.len(), 5);
    assert_eq!(chain.sequences[1].condition.as_deref(), Some("obstacle close"));
    assert!(result.semantic_model.functional_chains.iter().any(|c| c.id == "SFC-1" && c.involves.contains(&"SFC-Warn".to_string())));

    let diagrams = build_diagrams(&result.ast);
    let sab = diagrams.diagrams.iter().find(|d| d.id == "sab").expect("sab");
    let drawn = sab.chains.iter().find(|c| c.id == "SFC-1").expect("chain drawn");
    assert_eq!(drawn.controls.len(), 2);
    assert_eq!(drawn.sequences.len(), 5);
    assert_eq!((drawn.sequences[0].source.as_str(), drawn.sequences[0].target.as_str()), ("SF-Decide", "CN-1"));
    assert_eq!(drawn.sequences[2].target, "SFC-Warn");

    let graph = elements::build(&result.ast, &result.semantic_model);
    assert!(graph.elements.iter().any(|e| e.kind == "ControlNode" && e.id == "CN-1"));
    assert!(graph.relationships.iter().filter(|r| r.kind == "SequenceLink").count() == 5, "{:?}", graph.unresolved);
}

#[test]
fn a_sequence_link_must_join_steps_or_control_nodes_of_its_chain() {
    let elsewhere = MODEL.replace(r#"sequence "SF-Brake" -> "Join""#, r#"sequence "SF-Sense" -> "Nowhere""#);
    assert!(fails(&elsewhere).contains("Nowhere"));
    let outside = MODEL.replace(r#"sequence "SF-Brake" -> "Join""#, r#"sequence "SA-Driver" -> "Join""#);
    assert!(fails(&outside).contains("SA-Driver"));
}

#[test]
fn associations_are_elements_between_classes() {
    let result = compile(MODEL);
    let association = &result.ast.associations[0];
    assert_eq!((association.id.as_str(), association.from.as_str(), association.to.as_str()), ("AS-1", "CL-Seat", "CL-Pax"));
    assert_eq!(association.kind, arclang::compiler::ast::AssociationKind::Composition);

    let diagrams = build_diagrams(&result.ast);
    let cdb = diagrams.diagrams.iter().find(|d| d.id == "cdb").expect("cdb");
    let edges: Vec<_> = cdb.edges.iter().filter(|e| e.source == "CL-Seat" && e.target == "CL-Pax").collect();
    assert_eq!(edges.len(), 1, "the association stands for the field it names: {edges:?}");
    assert!(edges[0].id.ends_with("AS-1"), "{}", edges[0].id);
    assert_eq!(edges[0].label, "has");
    assert_eq!(edges[0].properties.get("kind").map(String::as_str), Some("composition"));
    assert_eq!(edges[0].properties.get("multiplicity").map(String::as_str), Some("0..1"));

    let graph = elements::build(&result.ast, &result.semantic_model);
    let relation = graph.relationships.iter().find(|r| r.kind == "Association").expect("association relationship");
    assert_eq!(relation.name.as_deref(), Some("has"));
}

#[test]
fn an_association_must_join_two_classes() {
    let unknown = MODEL.replace(r#"to: "CL-Pax""#, r#"to: "CL-Ghost""#);
    assert!(fails(&unknown).contains("CL-Ghost"));
    let no_such_field = MODEL.replace(r#"role: "passenger""#, r#"role: "pilot""#);
    assert!(fails(&no_such_field).contains("pilot"));
}

#[test]
fn operational_interactions_are_trace_endpoints() {
    let result = compile(MODEL);
    assert!(result.semantic_model.traces.iter().any(|t| t.from == "SA-targets" && t.to == "OI-1"), "{:?}", result.semantic_model.traces);
}

#[test]
fn written_ids_reach_the_model_on_ports_messages_scenarios_machines_and_levels() {
    let result = compile(MODEL);
    let sa = &result.ast.system_analysis[0];
    assert_eq!(sa.id, "ARCH-SA");
    assert_eq!(sa.functions[0].ports[0].id, "PORT-1");
    assert_eq!(result.ast.scenarios[0].id, "SC-1");
    assert_eq!(result.ast.scenarios[0].messages[0].id, "MSG-1");
    assert_eq!(result.ast.state_machines[0].id, "SM-1");
    let graph = elements::build(&result.ast, &result.semantic_model);
    assert!(graph.elements.iter().any(|e| e.kind == "FunctionPort" && e.id == "PORT-1"), "a port keeps its written id");
    assert!(graph.elements.iter().any(|e| e.kind == "Scenario" && e.id == "SC-1"));
    assert!(graph.elements.iter().any(|e| e.kind == "StateMachine" && e.id == "SM-1"));
}

#[test]
fn a_chain_without_involvement_is_a_warning_not_an_error() {
    let empty = MODEL.replace(r#"functional_chain "Warn path" { id: "SFC-Warn" involves: ["SF-Warn"] }"#, r#"functional_chain "Warn path" { id: "SFC-Warn" }"#);
    let result = compile(&empty);
    assert!(result.warnings.iter().any(|w| w.contains("Warn path") && w.contains("involves nothing")), "{:?}", result.warnings);
}

/// A link or an exchange may designate a port by its id, which the compiler
/// accepts: the export must keep it, not leave it out with a note.
#[test]
fn a_link_and_an_exchange_designating_ports_by_their_ids_are_exported() {
    let source = r#"model "M" {}
physical_architecture "PA" {
    node "Cabin" {
        id: "PN-CABIN"
        port "bus" { id: "PN-CABIN.bus" }
        behavior_component "Sensor" { id: "BC-S" port out "height" { id: "p-height" } }
    }
    node "Controller" {
        id: "PN-CTRL"
        port "sensor bus" { id: "PN-CTRL.sensor" }
        port "spare bus" { id: "9b2f0c1e-0000-4000-8000-000000000001" }
        behavior_component "Hold" { id: "BC-H" port in "height" { id: "p-in" } }
    }
    node "Logger" { id: "PN-LOG" port "tap" { id: "PN-LOG.tap" } }
    physical_link "Sensor bus" { id: "PL-SENS" from: "PN-CABIN.bus" to: "PN-CTRL.sensor" }
    physical_link "Spare bus" { id: "PL-SPARE" from: "PN-LOG.tap" to: "9b2f0c1e-0000-4000-8000-000000000001" }
    physical_exchange "Height" { id: "PX-H" from: "p-height" to: "p-in" via: "Sensor bus" }
}
"#;
    let result = Compiler::new(CompilerConfig::default()).compile_string(source).expect("the compiler accepts ports designated by id");
    let exported = arclang::compiler::capella_export::export(&result.ast, "m");
    let left_out: Vec<&String> = exported.notes.iter().filter(|n| n.contains("left out")).collect();
    assert!(left_out.is_empty(), "{left_out:?}");
    let capella = &exported.capella;
    assert!(capella.contains(r##"id="PL-SENS" name="Sensor bus" linkEnds="#PN-CABIN.bus #PN-CTRL.sensor""##), "the link ends on the ports, by their ids");
    assert!(capella.contains(r##"id="PL-SPARE" name="Spare bus" linkEnds="#PN-LOG.tap #9b2f0c1e-0000-4000-8000-000000000001""##), "a port id without a dot is a port too, not a node");
    assert!(capella.contains(r#"id="PX-H""#), "the exchange between behavior ports given by id");
}

/// Capella needs a root system: the export adds one to a system analysis that
/// declares no component. Read back, that added root is not a component of
/// the model, so the round trip changes nothing; one the model declares stays.
#[test]
fn the_root_system_the_export_adds_is_not_read_back_as_a_component() {
    let round_trip = |source: &str| -> String {
        let result = Compiler::new(CompilerConfig::default()).compile_string(source).expect("compiles");
        let exported = arclang::compiler::capella_export::export(&result.ast, "m");
        arclang::compiler::capella_xmi::import_strings(&exported.capella, Some(&exported.aird), "m.capella").expect("imports").source
    };
    let bare = round_trip("model \"M\" {}\nsystem_analysis \"Needs\" { id: \"SA-1\" function \"Command\" { id: \"SF-CMD\" } }\n");
    assert!(!bare.contains("system_component"), "the added root is not read back:\n{bare}");
    let declared = round_trip("model \"M\" {}\nsystem_analysis \"Needs\" { id: \"SA-1\" system_component \"System\" { id: \"SC-1\" } }\n");
    assert!(declared.contains("system_component \"System\""), "a declared system stays:\n{declared}");
}

/// A link's property values come back in the order the export writes them
/// (by key), whatever their order in the Capella file: a round trip of a
/// project whose values are grouped otherwise (PVMT) changes nothing.
#[test]
fn the_property_values_of_a_link_are_read_in_key_order() {
    let source = "model \"M\" {}\nphysical_architecture \"PA\" {\n    node \"A\" { id: \"PN-A\" port \"p\" { id: \"PN-A.p\" } }\n    node \"B\" { id: \"PN-B\" port \"p\" { id: \"PN-B.p\" } }\n    physical_link \"Cable\" { id: \"PL-1\" from: \"PN-A.p\" to: \"PN-B.p\" alpha: 1 zeta: \"z\" }\n}\n";
    let result = Compiler::new(CompilerConfig::default()).compile_string(source).expect("compiles");
    let exported = arclang::compiler::capella_export::export(&result.ast, "m");
    assert!(exported.capella.contains(r#"name="alpha""#));
    // In the file, the first value is now one whose key sorts last.
    let capella = exported.capella.replace(r#"name="alpha""#, r#"name="zzz""#);
    let imported = arclang::compiler::capella_xmi::import_strings(&capella, Some(&exported.aird), "m.capella").expect("imports").source;
    let line = imported.lines().find(|l| l.contains("physical_link \"Cable\"")).expect("the link");
    let (zeta, zzz) = (line.find("zeta:").expect("zeta"), line.find("zzz:").expect("zzz"));
    assert!(zeta < zzz, "in key order: {line}");
}

// Capella 7.1 (#309, #306): a literal is typed by its enumeration, and the
// elements of an OPERATION exchange item are its parameters.
#[test]
fn enumeration_literals_are_typed_and_operation_parameters_have_a_direction() {
    let source = "model M { name: \"m\" }\nlogical_architecture \"LA\" { component \"A\" { id: \"LC-A\" } }\nenumeration \"Color\" { id: \"EN-COLOR\" values: [\"WHITE\", \"BLACK\"] }\nclass \"Position\" { id: \"CL-POS\" }\nexchange_item \"move\" { id: \"EI-MOVE\" mechanism: \"OPERATION\" elements: [\"CL-POS\"] }\nexchange_item \"state\" { id: \"EI-STATE\" mechanism: \"FLOW\" elements: [\"CL-POS\"] }\n";
    let model = Compiler::new(CompilerConfig::default()).compile_string(source).unwrap().ast;
    let capella = arclang::compiler::capella_export::export(&model, "m").capella;
    assert_eq!(capella.matches("EnumerationLiteral\"").count(), capella.matches("abstractType=\"#EN-COLOR\"").count(), "{capella}");
    assert_eq!(capella.matches("abstractType=\"#EN-COLOR\"").count(), 2, "{capella}");
    let parameter = capella.lines().find(|l| l.contains("ExchangeItemElement") && l.contains("kind=\"MEMBER\"")).expect("a parameter");
    assert!(parameter.contains("name=\"Position\"") && parameter.contains("direction=\"IN\""), "{parameter}");
    assert_eq!(capella.matches("kind=\"MEMBER\"").count(), 1, "a FLOW item keeps its elements as they were: {capella}");
}

fn capella_of(source: &str) -> arclang::compiler::capella_export::Exported {
    let model = Compiler::new(CompilerConfig::default()).compile_string(source).unwrap_or_else(|e| panic!("{e}\n{source}")).ast;
    arclang::compiler::capella_export::export(&model, "m")
}

fn reimported(capella: &str) -> String {
    arclang::compiler::capella_xmi::import_strings(capella, None, "m.capella").unwrap_or_else(|f| panic!("{}", f.message)).source
}

// Capella 7.1 (REQ_Relation_01): a requirement relation has a type. A trace
// naming none gets the type of its kind, which the import leaves out again.
#[test]
fn a_requirement_relation_of_no_named_type_is_of_the_kind_of_its_trace() {
    let source = "model M { name: \"m\" }\nrequirements {\n    requirement \"REQ-1\" { description: \"Fast\" }\n}\nlogical_architecture \"LA\" { component \"A\" { id: \"LC-A\" } }\ntrace \"LC-A\" satisfies \"REQ-1\"\n";
    let capella = capella_of(source).capella;
    let relation = capella.lines().find(|l| l.contains("CapellaOutgoingRelation")).expect(&capella);
    assert!(relation.contains("relationType=\"#"), "{relation}");
    assert!(capella.contains("ReqIFLongName=\"satisfies\""), "{capella}");
    let back = reimported(&capella);
    assert!(back.contains("satisfies") && !back.contains("relation: \"satisfies\""), "{back}");
}

// Capella 7.1 (DWF_DC_26): the root physical component has no physical port.
// A first node with links is a node of an added "Physical System".
#[test]
fn a_first_node_with_links_is_a_node_of_an_added_physical_system() {
    let source = "model M { name: \"m\" }\nphysical_architecture \"PA\" {\n    node \"Edge\" { id: \"PN-1\" }\n    node \"Core\" { id: \"PN-2\" }\n    physical_link \"Cable\" { id: \"PL-1\" from: \"PN-1\" to: \"PN-2\" }\n}\n";
    let capella = capella_of(source).capella;
    let root = capella.find("name=\"Physical System\"").expect(&capella);
    let edge = capella.find("id=\"PN-1\"").unwrap();
    assert!(root < edge, "Edge inside the root: {capella}");
    assert!(capella[edge..].lines().next().unwrap().contains("nature=\"NODE\""), "{capella}");
    let back = reimported(&capella);
    assert!(!back.contains("Physical System"), "{back}");
    let (e, c) = (back.find("node \"Edge\"").expect(&back), back.find("node \"Core\"").expect(&back));
    assert!(e < c, "the nodes in their order: {back}");
}

// Capella 7.1 reports a component exchange ending on a node (DWF_DC_31,
// DWF_DC_32), but the exchange is the model's: it is kept, and the note says so.
#[test]
fn a_physical_exchange_between_nodes_is_kept_with_a_note() {
    let source = "model M { name: \"m\" }\nphysical_architecture \"PA\" {\n    node \"A\" { id: \"PN-1\" }\n    node \"B\" { id: \"PN-2\" }\n    physical_link \"Bus\" { id: \"PL-1\" from: \"PN-1\" to: \"PN-2\" }\n    physical_exchange \"Requests\" { from: \"PN-1\" to: \"PN-2\" via: \"Bus\" }\n}\n";
    let exported = capella_of(source);
    assert!(exported.capella.contains("name=\"Requests\""), "{}", exported.capella);
    assert!(exported.notes.iter().any(|n| n.contains("'Requests' ends on a node") && n.contains("DWF_DC_31")), "{:?}", exported.notes);
    assert!(reimported(&exported.capella).contains("physical_exchange \"Requests\""));
}

// A scenario of a given kind (as read from Capella) keeps its messages as
// written: no exchange is guessed for them.
#[test]
fn a_scenario_of_a_given_kind_gets_no_guessed_exchange() {
    let source = "model M { name: \"m\" }\nlogical_architecture \"LA\" {\n    component \"Sensor\" { id: \"LC-1\" port out \"tracks\" { } }\n    component \"Planner\" { id: \"LC-2\" port in \"tracks\" { } }\n    component_exchange \"Object tracks\" { from_port: \"LC-1.tracks\" to_port: \"LC-2.tracks\" }\n}\nscenario \"Detection\" {\n    kind: \"DATA_FLOW\"\n    participants: [\"LC-1\", \"LC-2\"]\n    message \"LC-1\" -> \"LC-2\" \"object tracks\"\n}\n";
    let capella = capella_of(source).capella;
    assert!(!capella.lines().any(|l| l.contains("EventSentOperation") && l.contains("operation=")), "{capella}");
}

// Capella 7.1 (DWF_DS_10, DWF_DS_07): a scenario of components is an exchange
// scenario of their level, whose messages carry the exchange between their lifelines.
#[test]
fn a_scenario_of_components_is_an_exchange_scenario_of_their_level() {
    let source = "model M { name: \"m\" }\noperational_analysis \"OA\" {\n    operational_capability \"Drive\" { id: \"OC-1\" }\n}\nlogical_architecture \"LA\" {\n    component \"Sensor\" { id: \"LC-1\" port out \"tracks\" { } }\n    component \"Planner\" { id: \"LC-2\" port in \"tracks\" { } }\n    component_exchange \"Object tracks\" { from_port: \"LC-1.tracks\" to_port: \"LC-2.tracks\" }\n}\nscenario \"Detection\" {\n    participants: [\"LC-1\", \"LC-2\"]\n    message \"LC-1\" -> \"LC-2\" \"object tracks\"\n}\n";
    let capella = capella_of(source).capella;
    let scenario = capella.lines().find(|l| l.contains("interaction:Scenario")).expect(&capella);
    assert!(scenario.contains("kind=\"DATA_FLOW\""), "{scenario}");
    // Held by a capability realization of the logical level, not by the operational capability.
    let la = capella.find("la:LogicalArchitecture").unwrap();
    assert!(capella.find("name=\"Detection\"").unwrap() > la, "{capella}");
    assert!(capella.lines().any(|l| l.contains("EventSentOperation") && l.contains("operation=\"#")), "the message carries its exchange: {capella}");
    let back = reimported(&capella);
    assert!(!back.contains("capability_realization \"Capability Realization\""), "{back}");
    assert!(!back.lines().any(|l| l.trim_start().starts_with("owner:")), "{back}");
}

// Capella refuses to load a communication mean ending on an activity: an
// interaction from an actor to an activity joins the actor and the performer.
#[test]
fn an_interaction_from_an_actor_to_an_activity_joins_its_performer() {
    let source = "model M { name: \"m\" }\noperational_analysis \"OA\" {\n    actor \"Driver\" { id: \"ACT-1\" }\n    entity \"Car\" {\n        id: \"ENT-1\"\n        activity \"Adjust speed\" { id: \"OA-1\" }\n    }\n    interaction \"Set speed\" { from: \"ACT-1\" to: \"OA-1\" }\n}\n";
    let capella = capella_of(source).capella;
    let mean = capella.lines().find(|l| l.contains("oa:CommunicationMean")).expect(&capella);
    assert!(mean.contains("source=\"#ACT-1\"") && mean.contains("target=\"#ENT-1\""), "{mean}");
}

// What Capella would report of a scenario and the model alone can supply is said, not guessed.
#[test]
fn a_scenario_message_without_exchange_and_a_state_of_another_machine_are_reported() {
    let source = "model M { name: \"m\" }\nlogical_architecture \"LA\" {\n    component \"Sensor\" { id: \"LC-1\" }\n    component \"Planner\" { id: \"LC-2\" }\n}\nstate_machine \"Modes\" {\n    initial: \"Idle\"\n    mode Idle { }\n    mode Busy { }\n    transition Idle -> Busy { }\n}\nscenario \"Detection\" {\n    participants: [\"LC-1\", \"LC-2\"]\n    state \"LC-2\" \"Busy\"\n    message \"LC-1\" -> \"LC-2\" \"tracks\"\n}\n";
    let exported = capella_of(source);
    let notes = exported.notes.join("\n");
    assert!(notes.contains("message 'tracks' of scenario 'Detection' carries no exchange: no exchange goes from 'LC-1' to 'LC-2'") && notes.contains("add one between them"), "{notes}");
    assert!(notes.contains("state 'Busy' on 'LC-2' in scenario 'Detection' belongs to a machine that 'LC-2' does not own") && notes.contains("owner: \"LC-2\""), "{notes}");
    assert!(exported.capella.contains("name=\"tracks\""), "the message is still exported");
}

// #313: an `elicits` trace (like `implements` and `validates`) is a
// requirement relation typed by its kind, read back as that kind.
#[test]
fn an_elicits_trace_is_a_requirement_relation_of_that_type_and_comes_back() {
    let source = "model \"Mini\" {}\noperational_analysis \"Operational\" {\n    operational_capability \"Play\" { id: \"OC-PLAY\" description: \"Play a game\" }\n}\nrequirements stakeholder {\n    req \"REQ-START\" { description: \"A game shall start from the initial position\" }\n    req \"REQ-BOARD\" { description: \"The board has 64 cells\" }\n}\ntrace \"OC-PLAY\" elicits \"REQ-START\" {}\ntrace \"REQ-BOARD\" derives \"REQ-START\" {}\n";
    let exported = capella_of(source);
    let capella = &exported.capella;
    assert!(!exported.notes.iter().any(|n| n.contains("left out")), "{:?}", exported.notes);
    let relation = capella.lines().find(|l| l.contains("CapellaOutgoingRelation")).expect(capella);
    assert!(relation.contains("source=\"#OC-PLAY\"") && relation.contains("relationType=\"#"), "{relation}");
    assert!(capella.contains("ReqIFLongName=\"elicits\"") && capella.contains("ReqIFLongName=\"derives\""), "{capella}");
    let back = reimported(capella);
    assert!(back.contains("trace \"OC-PLAY\" elicits \"REQ-START\""), "{back}");
    assert!(back.contains("derives") && !back.contains("relation: \"elicits\""), "{back}");
}

// #314: Capella has no test case: the export says each one is left out.
#[test]
fn a_test_case_left_out_of_the_capella_export_is_reported() {
    let source = "model \"Mini\" {}\nrequirements stakeholder {\n    req \"REQ-START\" { description: \"A game shall start from the initial position\" }\n}\ntest_case \"Start position\" {\n    id: \"TC-START\"\n    method: \"test\"\n    verifies: [\"REQ-START\"]\n    procedure: \"Start a game\"\n    expected: \"The pieces stand on their initial cells\"\n}\n";
    let exported = capella_of(source);
    assert!(exported.notes.iter().any(|n| n.contains("test case 'Start position' not exported") && n.contains("Capella has no test case")), "{:?}", exported.notes);
}

// #306: the parameters of an operation, with a name, a direction and a
// multiplicity, are Capella members and come back as written.
const OPERATION: &str = "model \"Mini\" {}\nlogical_architecture \"Logical\" { component \"A\" { id: \"LC-A\" } }\nclass \"Position\" { id: \"CL-POS\" }\nclass \"Piece\" { id: \"CL-PIECE\" }\nexchange_item \"move\" {\n    id: \"EI-MOVE\"\n    mechanism: \"OPERATION\"\n    parameter \"source\" { type: \"CL-POS\" }\n    parameter \"destination\" { type: \"CL-POS\" }\n    parameter \"captured\" { type: \"CL-PIECE\" direction: \"RETURN\" multiplicity: \"0..1\" }\n    parameter \"history\" { type: \"CL-POS\" direction: \"INOUT\" multiplicity: \"0..*\" }\n}\nexchange_item \"plain\" { id: \"EI-PLAIN\" mechanism: \"OPERATION\" elements: [\"CL-POS\"] }\n";

#[test]
fn the_parameters_of_an_operation_are_named_members_and_come_back() {
    let capella = capella_of(OPERATION).capella;
    let captured = capella.lines().find(|l| l.contains("ExchangeItemElement") && l.contains("name=\"captured\"")).expect(&capella);
    assert!(captured.contains("kind=\"MEMBER\"") && captured.contains("direction=\"RETURN\""), "{captured}");
    assert!(capella.contains("name=\"destination\""), "two parameters of one type keep their names");
    let back = reimported(&capella);
    for expected in ["parameter \"source\" {\n        type: \"CL-POS\"\n    }", "parameter \"captured\" {\n        type: \"CL-PIECE\"\n        direction: \"RETURN\"\n        multiplicity: \"0..1\"\n    }", "direction: \"INOUT\"\n        multiplicity: \"0..*\""] {
        assert!(back.contains(expected), "{expected}\n{back}");
    }
    assert!(back.contains("elements: [\"CL-POS\"]"), "an item of plain elements keeps them: {back}");
}

#[test]
fn a_parameter_is_checked() {
    let item = |body: &str, mechanism: &str| format!("class \"Position\" {{ id: \"CL-POS\" }}\nexchange_item \"move\" {{ mechanism: \"{mechanism}\" {body} }}\n");
    for (body, mechanism, expected) in [
        ("parameter \"p\" { type: \"CL-POS\" direction: \"UP\" }", "OPERATION", "direction 'UP' is not one of"),
        ("parameter \"p\" { direction: \"IN\" }", "OPERATION", "has no `type:`"),
        ("parameter \"p\" { type: \"CL-POS\" } parameter \"p\" { type: \"CL-POS\" }", "OPERATION", "parameter 'p' is written twice"),
        ("parameter \"p\" { type: \"CL-POS\" multiplicity: \"2..1\" }", "OPERATION", "multiplicity '2..1'"),
        ("parameter \"p\" { type: \"CL-POS\" }", "FLOW", "parameters belong to an OPERATION item"),
        ("parameter \"p\" { type: \"CL-NONE\" }", "OPERATION", "parameter 'p' is of 'CL-NONE'"),
    ] {
        let error = fails(&item(body, mechanism));
        assert!(error.contains(expected), "{body}: {error}");
    }
}
