//! What the SysML v2 import reads of the Arcadia profile: ports with ids,
//! exchanges between whole components, logical interfaces, ArcLang types,
//! quantities, lists and constraints. On text in the profile, and on the
//! export of the examples that carry each construct.

use arclang::compiler::{sysml_import, sysmlv2_generator, Compiler, CompilerConfig};
use std::path::Path;

fn imported(text: &str) -> String {
    sysml_import::import_text(text).unwrap_or_else(|f| panic!("{}\n{}", f.message, f.rejected.unwrap_or_default())).source
}

fn exported_example(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    let source = std::fs::read_to_string(&path).unwrap();
    let result = Compiler::new(CompilerConfig::default()).compile_string(&source).expect("the example compiles");
    sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast)
}

fn assert_has(source: &str, expected: &str) {
    assert!(source.contains(expected), "expected `{expected}` in:\n{source}");
}

const PROFILE: &str = "library package ArcadiaProfile { metadata def OA; metadata def SA; metadata def LA; metadata def PA; metadata def Interface; metadata def Link; metadata def Chain; }\n    private import ArcadiaProfile::*;";

#[test]
fn ports_keep_their_ids_and_exchanges_join_ports_or_whole_components() {
    let text = format!(
        "package <'M'> 'Model' {{\n    {PROFILE}\n    #LA package 'Logical Architecture' {{\n        port def 'Data port' {{ inout item carried; }}\n        part <'LC-1'> Sensor {{ out port <'0ad613f5'> 'CP 1' : 'Data port'; }}\n        part <'LC-2'> Fusion {{ in port <'585a7588'> 'CP 2' : 'Data port'; }}\n        connection 'Radar Data' connect 'LC-1'.'CP 1' to 'LC-2'.'CP 2';\n        connection Whole connect 'LC-1' to 'LC-2';\n        #Interface connection <'LI-1'> 'Command Interface' connect 'LC-1' to 'LC-2' {{\n            attribute interface_type : String = \"Data\";\n        }}\n    }}\n}}\n"
    );
    let source = imported(&text);
    assert_has(&source, "model \"M\" {\n    name: \"Model\"");
    assert_has(&source, "port out \"CP 1\" { id: \"0ad613f5\" }");
    assert_has(&source, "port in \"CP 2\" { id: \"585a7588\" }");
    assert_has(&source, "component_exchange \"Radar Data\" {\n        id: \"Radar Data\"\n        from_port: \"LC-1.CP 1\"\n        to_port: \"LC-2.CP 2\"");
    assert_has(&source, "component_exchange \"Whole\" {\n        id: \"Whole\"\n        from_port: \"LC-1\"\n        to_port: \"LC-2\"");
    assert_has(&source, "interface \"Command Interface\" {\n        id: \"LI-1\"\n        from: \"LC-1\"\n        to: \"LC-2\"\n        interface_type: \"Data\"");
}

#[test]
fn the_timing_example_comes_back_with_its_types_quantities_and_constraints() {
    let source = imported(&exported_example("examples/features/timing-constraints/timing_constraints.arc"));
    // Types of the `Types` package, their required attributes and defaults.
    assert_has(&source, "type \"ECU\" {\n    required: [\"ram\"]\n    voltage: 12 V\n}");
    assert_has(&source, "type \"Safety ECU\" extends \"ECU\" {\n    safety_level: \"ASIL-B\"\n}");
    assert_has(&source, "type \"Periodic task\" {\n    required: [\"wcet\", \"latency\"]\n    period: 20 ms\n}");
    // Quantities on elements, redefinitions named by what they redefine.
    assert_has(&source, "latency: 30 ms");
    assert_has(&source, "period: 33 ms");
    assert_has(&source, "wcet: 0.035 s");
    assert_has(&source, "is: \"Periodic task\"");
    // A link typed by a type, with its attributes.
    assert_has(&source, "is: \"CAN FD bus\"\n        load: 600 kbps");
    // Constraints come back as written: an aggregate over a chain still
    // follows the chain, and nothing is parenthesised that was not.
    assert_has(&source, "assert: sum(\"FC-LKA\", latency) <= \"FC-LKA\".latency_budget * 0.8");
    assert_has(&source, "assert: sum(\"FC-LKA\", wcet) <= \"FC-LKA\".latency_budget");
    assert_has(&source, "assert: max(\"FC-LKA\", wcet) <= \"Capture frame\".frame_period * 1.1");
    assert_has(&source, "assert: ChassisCAN.load / ChassisCAN.bandwidth <= 0.4");
    assert_has(&source, "assert: \"SF-DET\".wcet <= \"SF-DET\".period * 1.1");
    // The chain involves its steps.
    assert_has(&source, "involves: [\"SF-DET\", \"SF-EST\", \"SF-CMD\"]");
}

#[test]
fn the_flight_control_example_comes_back_with_its_interfaces_and_lists() {
    let source = imported(&exported_example("examples/aerospace/flight-control/flight_control_system.arc"));
    assert_has(&source, "interface \"Command Interface\" {\n        id: \"LI-001\"\n        from: \"LC-001\"\n        to: \"LC-003\"\n        interface_type: \"Data\"");
    assert_has(&source, "phases: [\"takeoff\", \"cruise\", \"landing\"]");
}

#[test]
fn associations_come_back() {
    let text = format!(
        "package <'M'> 'Model' {{\n    {PROFILE}\n    library package More {{ metadata def Association; }}\n    private import More::*;\n    package Data {{\n        #Class item def <'C-1'> Seat {{ attribute number : String; attribute screen : String; }}\n        #Class item def <'C-2'> Screen {{ attribute size : String; }}\n        #Association connection def <'A-1'> has {{\n            end source : 'C-1';\n            end target : 'C-2';\n            attribute role : String = \"screen\";\n            attribute kind : String = \"composition\";\n            attribute multiplicity : String = \"1..*\";\n        }}\n    }}\n}}\n"
    );
    let source = imported(&text);
    assert_has(&source, "association \"has\" {\n    id: \"A-1\"\n    from: \"C-1\"\n    to: \"C-2\"\n    role: \"screen\"\n    kind: \"composition\"\n    multiplicity: \"1..*\"\n}");
}

#[test]
fn chain_controls_come_back() {
    let text = format!(
        "package <'M'> 'Model' {{\n    {PROFILE}\n    library package More {{ metadata def Iterate; }}\n    private import More::*;\n    #SA package 'System Analysis' {{\n        action <'SF-1'> Detect;\n        action <'SF-2'> Warn;\n        action <'SF-3'> Brake;\n        #Chain action <'FC-1'> Reaction {{\n            action step1 :> 'SF-1';\n            action step2 :> 'SF-2';\n            action step3 :> 'SF-3';\n            fork <'N-1'> 'AND 1';\n            succession <'L-1'> first step1 then 'N-1';\n            succession <'L-2'> first 'N-1' then step2 {{ attribute condition : String = \"Condition A\"; }}\n            succession <'L-3'> first 'N-1' then step3;\n        }}\n    }}\n}}\n"
    );
    let source = imported(&text);
    assert_has(&source, "involves: [\"SF-1\", \"SF-2\", \"SF-3\"]");
    assert_has(&source, "control and \"AND 1\" { id: \"N-1\" }");
    assert_has(&source, "sequence \"SF-1\" -> \"AND 1\" { id: \"L-1\" }");
    assert_has(&source, "sequence \"AND 1\" -> \"SF-2\" { id: \"L-2\" condition: \"Condition A\" }");
}

#[test]
fn the_cybersecurity_analysis_comes_back_with_its_scales_assets_and_threats() {
    let source = imported(&exported_example("examples/defense/isr-drone/isr_drone.arc"));
    assert_has(&source, "security_scales {\n    id: \"SEC-SCALES\"");
    assert_has(&source, "threat_kinds: [\"Jamming\", \"Spoofing\", \"Hijack\", \"Exfiltration\", \"Tampering\"]");
    assert_has(&source, "security_analysis {\n    id: \"SEC-SA\"\n    level: \"sa\"");
    assert_has(&source, "asset \"Command and control of the air vehicle\" {\n        id: \"AS-C2\"");
    assert_has(&source, "members: [\"SF-CMD\", \"SF-AUTH\", \"SF-LMON\", \"EI-C2\", \"CL-C2\"]");
    assert_has(&source, "threat \"Jamming of the C2 channel\" {\n        id: \"TH-JAM\"");
    assert_has(&source, "applies_to: [\"AS-C2\"]");
    assert_has(&source, "involves: [\"SA-ACT-PILOT\", \"SA-ACT-GNSS\"]");
}

// Issue #294: a relation is `#involves dependency from a to b`; a file
// exported before, with the kind as the dependency's name, still imports.
#[test]
fn a_relation_reads_from_its_metadata_and_from_its_old_name() {
    let model = |relation: &str, extra: &str| format!(
        "package M {{\n    library package ArcadiaProfile {{ metadata def OA; metadata def Capability; metadata def Actor; {extra} }}\n    private import ArcadiaProfile::*;\n    #OA package OA {{\n        #Actor part <'OA-P'> Player;\n        #Capability use case <'OC-1'> Play;\n        {relation}\n    }}\n}}\n"
    );
    for (relation, extra) in [
        ("#involves dependency from 'OC-1' to 'OA-P';", "metadata def involves;"),
        ("dependency involves from 'OC-1' to 'OA-P';", ""),
    ] {
        let source = imported(&model(relation, extra));
        assert_has(&source, "involves: [\"OA-P\"]");
    }
}

// A name the export made distinct by the id comes back as it was written.
#[test]
fn a_name_made_distinct_by_its_id_comes_back_as_written() {
    let model = "system_analysis \"SA\" {\n  function \"Withdraw a link\" { id: \"SF-W\" }\n  capability \"Withdraw a link\" { id: \"CAP-W\" }\n}\n";
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let text = sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast);
    assert!(text.contains("'Withdraw a link (CAP-W)'"), "{text}");
    let source = imported(&text);
    assert!(source.contains("capability \"Withdraw a link\""), "{source}");
    assert!(!source.contains("(CAP-W)"), "{source}");
}

// #305: a level or a class named like a marker of the profile (`LA`,
// `Class`) hides it; the export writes that marker qualified and the import
// reads it back as the same kind.
#[test]
fn a_marker_hidden_by_a_name_of_the_model_is_written_qualified_and_read_back() {
    let model = "model \"Mini\" {}\nlogical_architecture \"LA\" {\n    component \"A\" { id: \"LC-A\" }\n}\nclass \"Class\" { id: \"CL-POS\" }\n";
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let text = sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast);
    assert!(text.contains("#ArcadiaProfile::LA package LA {"), "{text}");
    assert!(text.contains("#ArcadiaProfile::Class item def <'CL-POS'> Class"), "{text}");
    // A marker no name hides keeps its short form.
    assert!(!text.contains("ArcadiaProfile::SA") && !text.contains("ArcadiaProfile::Component"), "{text}");
    let source = imported(&text);
    // The level is read back as a logical architecture holding its component.
    let level = source.find("logical_architecture ").expect(&source);
    assert!(source[level..].contains("component \"A\""), "{source}");
    assert!(source.contains("class \"Class\""), "{source}");
}

// A level comes back with the name and the id of its package, not the
// default title of its kind.
#[test]
fn a_level_keeps_its_name_and_id() {
    let model = "model \"Mini\" {}\nlogical_architecture \"Logic\" {\n    id: \"LA-1\"\n    component \"A\" { id: \"LC-A\" }\n}\nphysical_architecture \"Hardware\" {\n    node \"N\" { id: \"PN-1\" }\n}\n";
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let source = imported(&sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast));
    assert!(source.contains("logical_architecture \"Logic\" {\n    id: \"LA-1\""), "{source}");
    assert!(source.contains("physical_architecture \"Hardware\" {"), "{source}");
    assert!(!source.contains("Logical Architecture") && !source.contains("Physical Architecture"), "{source}");
}

// #305: the other markers (`Node`, `Link`) are qualified the same way.
#[test]
fn nodes_and_links_named_like_their_marker_are_marked_qualified() {
    let model = "model \"Mini\" {}\nphysical_architecture \"Physical\" {\n    node \"Node\" { id: \"PN-1\" }\n    node \"Other\" { id: \"PN-2\" }\n    physical_link \"Link\" { id: \"PL-1\" from: \"PN-1\" to: \"PN-2\" }\n}\n";
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let text = sysmlv2_generator::generate_sysmlv2(&result.semantic_model, &result.ast);
    assert!(text.contains("#ArcadiaProfile::Node part <'PN-1'> Node;") && text.contains("#ArcadiaProfile::Link connection"), "{text}");
    let source = imported(&text);
    assert!(source.contains("node \"Node\"") && source.contains("node \"Other\""), "{source}");
}
