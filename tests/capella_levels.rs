//! A Capella project holds the architecture levels it was given: one
//! without an operational or a system analysis comes back without them,
//! while an ArcLang model gets the five levels of a new Capella project.

use arclang::compiler::capella_export::export;
use arclang::compiler::capella_xmi::import_strings;
use arclang::compiler::{Compiler, CompilerConfig};

const ONLY_LOGICAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<org.polarsys.capella.core.data.capellamodeller:Project xmlns:xmi="http://www.omg.org/XMI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:org.polarsys.capella.core.data.capellamodeller="http://www.polarsys.org/capella/core/modeller/7.0.0" xmlns:org.polarsys.capella.core.data.la="http://www.polarsys.org/capella/core/la/7.0.0" xmlns:org.polarsys.capella.core.data.pa="http://www.polarsys.org/capella/core/pa/7.0.0" id="p1" name="Partial">
  <ownedModelRoots xsi:type="org.polarsys.capella.core.data.capellamodeller:SystemEngineering" id="se1" name="Partial">
    <ownedArchitectures xsi:type="org.polarsys.capella.core.data.la:LogicalArchitecture" id="la1" name="Logical Architecture"/>
    <ownedArchitectures xsi:type="org.polarsys.capella.core.data.pa:PhysicalArchitecture" id="pa1" name="Physical Architecture"/>
  </ownedModelRoots>
</org.polarsys.capella.core.data.capellamodeller:Project>
"#;

fn compile(source: &str) -> arclang::compiler::ast::Model {
    Compiler::new(CompilerConfig::default()).compile_string(source).unwrap_or_else(|e| panic!("{e}\n{source}")).ast
}

#[test]
fn a_project_without_some_levels_comes_back_without_them() {
    let first = import_strings(ONLY_LOGICAL, None, "Partial.capella").unwrap_or_else(|f| panic!("{}", f.message));
    let capella = export(&compile(&first.source), "Partial").capella;
    assert!(!capella.contains("oa:OperationalAnalysis") && !capella.contains("ctx:SystemAnalysis"), "{capella}");
    assert!(capella.contains("id=\"la1\"") && capella.contains("id=\"pa1\""), "{capella}");
    assert!(!capella.contains("SystemAnalysisRealization"), "no realization of a missing level: {capella}");
    let second = import_strings(&capella, None, "Partial.capella").unwrap_or_else(|f| panic!("{}", f.message));
    let levels = |s: &str| s.lines().filter(|l| l.ends_with('{') && !l.starts_with(' ')).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(levels(&first.source), levels(&second.source));
}

#[test]
fn an_arclang_model_gets_the_five_levels_of_a_new_project() {
    let capella = export(&compile("model M { name: \"m\" }\nlogical_architecture \"LA\" { component A { id: \"LC-A\" } }\n"), "m").capella;
    for kind in ["oa:OperationalAnalysis", "ctx:SystemAnalysis", "la:LogicalArchitecture", "pa:PhysicalArchitecture", "epbs:EPBSArchitecture"] {
        assert!(capella.contains(kind), "{kind}");
    }
}

// Capella 7.1's rule DWF_DC_38 wants one root component per level, and
// crashes on a level with none (#307, #308): the export adds the root of
// Capella's own skeleton where the model has none or several, and the import
// leaves it out again.

fn levels_of(source: &str) -> String {
    let capella = export(&compile(source), "m").capella;
    let back = import_strings(&capella, None, "m.capella").unwrap_or_else(|f| panic!("{}", f.message)).source;
    format!("{capella}\n=====\n{back}")
}

#[test]
fn several_top_level_logical_components_are_the_parts_of_one_logical_system() {
    let both = levels_of("model M { name: \"m\" }\nlogical_architecture \"LA\" {\n  component \"A\" { id: \"LC-A\" }\n  component \"B\" { id: \"LC-B\" }\n  component \"User\" { id: \"LC-U\" actor: true }\n}\n");
    let (capella, back) = both.split_once("\n=====\n").unwrap();
    let root = capella.find("name=\"Logical System\"").expect("a root is added");
    let a = capella.find("id=\"LC-A\"").unwrap();
    let end_of_root = root + capella[root..].find("</ownedLogicalComponents>\n        <ownedLogicalComponents").unwrap_or(capella.len() - root);
    assert!(root < a && a < end_of_root, "A is inside the root: {capella}");
    assert_eq!(capella.matches("name=\"Logical System\"").count(), 2, "the root and its part: {capella}");
    // The import gives back the model's own components, at the top.
    assert!(!back.contains("Logical System"), "{back}");
    for name in ["component \"A\"", "component \"B\"", "component \"User\""] {
        assert!(back.lines().any(|l| l.trim_start() == format!("{name} {{") && l.starts_with("    ") && !l.starts_with("      ")), "{name} at the top: {back}");
    }
}

#[test]
fn every_level_has_one_root_component_and_the_import_drops_the_added_ones() {
    let both = levels_of("model M { name: \"m\" }\nlogical_architecture \"LA\" { component \"A\" { id: \"LC-A\" } }\n");
    let (capella, back) = both.split_once("\n=====\n").unwrap();
    // The levels the model does not declare: the roots of Capella's skeleton.
    for root in ["name=\"System\" kind=\"SystemCI\"", "name=\"Physical System\"", "ctx:SystemComponent"] {
        assert!(capella.contains(root), "{root}: {capella}");
    }
    assert!(capella.contains("epbs:PhysicalArtifactRealization"), "the EPBS root realizes the physical one: {capella}");
    // A single top-level component is the root itself.
    assert!(!capella.contains("Logical System"), "{capella}");
    for added in ["Physical System", "item \"System\"", "system_component \"System\""] {
        assert!(!back.contains(added), "{added}: {back}");
    }
}

#[test]
fn a_declared_level_without_components_gets_its_root_too() {
    let both = levels_of("model M { name: \"m\" }\nlogical_architecture \"LA\" { id: \"LA-1\" }\nphysical_architecture \"PA\" { id: \"PA-1\" }\n");
    let (capella, back) = both.split_once("\n=====\n").unwrap();
    assert!(capella.contains("name=\"Logical System\"") && capella.contains("name=\"Physical System\""), "{capella}");
    assert!(!back.contains("Logical System") && !back.contains("Physical System"), "{back}");
}
