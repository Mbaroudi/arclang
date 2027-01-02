//! What the SysML v2 export writes of the Arcadia profile beyond the golden
//! file: the root package is the model, traces carry their metadata, and an
//! attribute is written once.

use arclang::compiler::{sysmlv2_generator, Compiler, CompilerConfig};
use std::path::Path;

fn exported(source: &str) -> String {
    let result = Compiler::new(CompilerConfig::default()).compile_string(source).expect("the model compiles");
    sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast)
}

fn flagship() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/automotive/emergency-braking/complete_emergency_braking_simple.arc");
    exported(&std::fs::read_to_string(path).unwrap())
}

#[test]
fn the_root_package_has_the_header_id_as_short_name() {
    assert!(flagship().contains("package <EmergencyBrakingSystem> 'Automotive Emergency Braking System (AEB)' {"));
}

#[test]
fn a_model_without_header_or_name_is_the_package_model() {
    let text = exported("system_analysis \"SA\" {\n  requirement \"REQ-1\" { description: \"x\" }\n}\n");
    assert!(text.contains("\npackage Model {"), "{text}");
}

#[test]
fn a_trace_is_a_dependency_with_the_trace_metadata() {
    let text = flagship();
    // A trace that says something carries the metadata in its body, with what it says.
    assert!(text.contains("    #realizes dependency from 'AEB System - Functional View'::'SF-AcquireSensorData' to 'Emergency Braking - Operational View'::'OE-Vehicle'::'OA-MonitorEnvironment' { @Trace { rationale = "), "trace realizes: {text}");
    // One that says nothing but its ends is told by the prefix.
    let bare = exported("system_analysis \"SA\" {\n  requirement \"REQ-1\" { description: \"x\" }\n  function \"F\" { id: \"SF-1\" }\n}\ntrace \"SF-1\" implements \"REQ-1\" { }\n");
    assert!(bare.lines().any(|l| l.trim_start().starts_with("#Trace #implements dependency from ")), "{bare}");
    assert!(!text.lines().any(|l| l.trim_start().starts_with("#realizes dependency from 'SF-")), "a realizes trace is not an attribute");
}

// Issue #294: the kind of a dependency is its metadata, not its name, or two
// dependencies of one kind in a package are a name conflict in SysML v2.
#[test]
fn dependencies_of_one_kind_carry_no_name() {
    let text = exported(
        "operational_analysis \"OA\" {\n  actor \"Player\" { id: \"OA-P\" }\n  entity \"Game\" { id: \"OE-G\" }\n  operational_capability \"Play\" { id: \"OC-1\" involves: [\"OA-P\", \"OE-G\"] }\n}\n",
    );
    let involves: Vec<&str> = text.lines().map(str::trim_start).filter(|l| l.contains("dependency") && l.contains("'OC-1'")).collect();
    assert_eq!(involves.len(), 2, "{text}");
    assert!(involves.iter().all(|l| l.starts_with("#involves dependency from 'OC-1' to ")), "{involves:?}");
    // The kind is a metadata definition of the profile, declared once.
    assert_eq!(text.matches("metadata def involves;").count(), 1, "{text}");
}

#[test]
fn a_test_method_is_written_once() {
    let text = flagship();
    let block = &text[text.find("verification <'TC-001'>").unwrap()..];
    let block = &block[..block.find("objective").unwrap()];
    assert_eq!(block.matches("attribute method").count(), 1, "{block}");
}

#[test]
fn a_class_association_is_a_connection_def_with_its_role() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/capella/in-flight-entertainment/in_flight_entertainment.arc");
    let text = exported(&std::fs::read_to_string(path).unwrap());
    let at = text.find("#Association connection def <'0945715c-8c26-495b-ab84-8dd5f86ce7cb'> has {").expect("association exported");
    let block = &text[at..at + text[at..].find("\n    }").unwrap()];
    for expected in ["end source : '8a3c3a57", "end target : '4bb53659", "attribute role : ScalarValues::String = \"field_3\";", "attribute kind : ScalarValues::String = \"composition\";", "attribute multiplicity : ScalarValues::String = \"1..*\";"] {
        assert!(block.contains(expected), "`{expected}` in {block}");
    }
}

#[test]
fn a_trace_can_name_a_scenario_by_its_id() {
    let source = "scenario \"FS\" {\n  id: \"SC-1\"\n}\nscenario \"ES\" {\n  id: \"SC-2\"\n}\ntrace \"SC-2\" realizes \"SC-1\"\n";
    Compiler::new(CompilerConfig::default()).compile_string(source).expect("a scenario is known by its id");
}

fn ife() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/capella/in-flight-entertainment/in_flight_entertainment.arc");
    exported(&std::fs::read_to_string(path).unwrap())
}

#[test]
fn a_chain_with_sequence_links_has_its_control_nodes_and_successions() {
    let text = ife();
    for expected in [
        "fork <'f99cae18-4781-46b0-b6c1-307c24b0679e'> 'AND 1';",
        "join <'800e54fc-f4d1-438d-ac58-2321d92c7b17'> 'AND 2';",
        // An iteration that loops back and leaves branches: a decision.
        "#Iterate decide <'3ed2161f-c41d-4298-8f35-3cf3391e4461'> 'ITERATE 1';",
        // A succession names a control node by its name, which SysML tools resolve.
        "succession <'8784bebf-d0a9-4952-bc51-00085d10d15d'> first step2 then 'AND 1';",
        "succession <'e88f1849-7afe-41f1-b4aa-da09f06d8d2a'> first 'AND 1' then step5 {\n                attribute condition : ScalarValues::String = \"Condition A\";",
    ] {
        assert!(text.contains(expected), "`{expected}`");
    }
    assert!(!text.contains("then action step2 :> '5158c762-8f3c-4947-98f4-4cf085492bf5'.'95ea7294-402d-4783-b6e5-2e405c9f4ccb'.'fd6de739"), "the links order the steps");
}

#[test]
fn a_state_fragment_is_an_invariant_on_its_lifeline() {
    let text = ife();
    let expected = "#Invariant state 'f91174fd-7900-492c-ae4d-f62f7a4f31e3' :> '3e1b1f3a-e2b0-48fa-b669-7f61f0369e14'.'39eb29ec-2085-47fe-b3ea-55027fc82faf' {\n                    attribute start : Integer = 0;\n                }";
    assert!(text.contains(expected), "an instant on its state");
    assert!(!text.contains("attribute target : String"), "every fragment names a declared state or function");
}

#[test]
fn a_transition_into_a_nested_state_names_it_by_its_path() {
    let text = ife();
    assert!(text.contains("transition '217b9f27-b9c3-41aa-8c70-4a08cf65938e' first 'ed01d361-f9cb-4c26-a0aa-e9338d4066ff' then 'e1589350-78e9-43b7-b87d-926def3fdddf'.'7104c85d-4fb0-48c6-a16b-2c162fd57a0f' {"));
    assert!(!text.contains("a state is not in this region"), "every transition is exported");
}

#[test]
fn a_type_of_physical_ports_is_a_port_definition() {
    // The OMG pilot refuses a port typed by anything but a port definition.
    let text = exported("model T { name: \"t\" }\ntype \"Signal\" { physics: signal }\nphysical_architecture \"P\" {\n    node \"VCU\" {\n        id: \"PN-VCU\"\n        port in \"speed\" { is: \"Signal\" }\n        behavior_component \"Controller\" { id: \"BC-1\" port out \"cmd\" { is: \"Signal\" } }\n    }\n}\n");
    assert!(text.contains("abstract port def Signal"), "{text}");
    assert!(!text.contains("part def Signal"), "{text}");
}

// Strict SysML v2 (follow-up of #294): the owned members of a namespace have
// distinct names, and scalar types are not taken for the model's own.
#[test]
fn a_name_taken_in_its_namespace_is_followed_by_the_id() {
    let text = exported(
        "system_analysis \"SA\" {\n  function \"Withdraw a link\" { id: \"SF-W\" }\n  capability \"Withdraw a link\" { id: \"CAP-W\" }\n}\n",
    );
    assert!(text.contains("<'SF-W'> 'Withdraw a link'"), "{text}");
    assert!(text.contains("<'CAP-W'> 'Withdraw a link (CAP-W)'"), "{text}");
}

#[test]
fn an_exchange_named_after_its_end_has_no_name_of_its_own() {
    let text = exported(
        "logical_architecture \"LA\" {\n  component \"A\" { id: \"LC-A\" }\n  component \"B\" { id: \"LC-B\" }\n  connection \"LC-A\" -> \"LC-B\" { }\n}\n",
    );
    assert!(text.lines().any(|l| l.trim_start().starts_with("connection connect 'LC-A' to 'LC-B'")), "{text}");
}

#[test]
fn a_scalar_named_like_a_type_of_the_model_is_qualified() {
    let text = exported("data_type \"String\" { base: \"String\" }\nsystem_analysis \"SA\" {\n  function \"F\" { id: \"SF-1\" note: \"x\" }\n}\n");
    assert!(!text.lines().any(|l| l.contains(": String") && !l.trim_start().starts_with("doc")), "{text}");
    assert!(text.contains("ScalarValues::String"), "{text}");
}

// #306: the parameters of an operation are directed features of its item;
// the import reads them back, and the elements of an item too.
#[test]
fn the_parameters_of_an_operation_are_directed_features_and_come_back() {
    let source = "class \"Position\" { id: \"CL-POS\" }\ndata_type \"Flag\" { id: \"DT-FLAG\" base: \"Boolean\" }\nexchange_item \"move\" {\n    id: \"EI-MOVE\"\n    mechanism: \"OPERATION\"\n    parameter \"source\" { type: \"CL-POS\" }\n    parameter \"captured\" { type: \"CL-POS\" direction: \"RETURN\" multiplicity: \"0..1\" }\n    parameter \"illegal\" { type: \"DT-FLAG\" direction: \"EXCEPTION\" }\n    parameter \"history\" { type: \"CL-POS\" direction: \"INOUT\" multiplicity: \"0..*\" }\n}\nexchange_item \"plain\" { id: \"EI-PLAIN\" mechanism: \"OPERATION\" elements: [\"CL-POS\"] }\n";
    let text = exported(source);
    for line in ["in ref item source : 'CL-POS';", "out ref #Return item captured : 'CL-POS' [0..1];", "out #Exception attribute illegal : 'DT-FLAG';", "inout ref item history : 'CL-POS' [0..*];"] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    let back = arclang::compiler::sysml_import::import_text(&text).unwrap_or_else(|f| panic!("{}", f.message)).source;
    for expected in ["parameter \"source\" {\n        type: \"CL-POS\"\n    }", "type: \"CL-POS\"\n        direction: \"RETURN\"\n        multiplicity: \"0..1\"", "type: \"DT-FLAG\"\n        direction: \"EXCEPTION\"", "direction: \"INOUT\"\n        multiplicity: \"0..*\"", "elements: [\"CL-POS\"]"] {
        assert!(back.contains(expected), "{expected}\n{back}");
    }
}
