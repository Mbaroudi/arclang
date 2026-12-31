//! The layout file: folds, the open container and manual placement, kept
//! next to the model (`model.layout.json`) so an arranged diagram is shared
//! and versioned like the model. It never changes what the model means: it
//! only says how to show it, and what it names must exist.

use arclang::compiler::diagram::layout_file::{sidecar_path, LayoutFile};
use arclang::compiler::diagram::{build_diagrams, html, DiagramSet};
use arclang::compiler::{Compiler, CompilerConfig};
use std::path::Path;

const MODEL: &str = r#"
logical_architecture "LA" {
    component "Perception" {
        id: "LC-1"
        function "Detect" { id: "LF-1" }
    }
    component "Decision" {
        id: "LC-2"
        function "Decide" { id: "LF-2" }
    }
}
"#;

fn diagrams() -> DiagramSet {
    let result = Compiler::new(CompilerConfig::default())
        .compile_string(MODEL)
        .expect("compiles");
    build_diagrams(&result.ast)
}

const LAYOUT: &str = r#"{
  "arclang_layout": "1",
  "views": { "lab": { "folded": ["LC-2"], "open": null } },
  "arrangements": [
    { "view": "lab", "open": null, "folded": ["LC-2"], "places": { "LC-1": { "dx": 40, "dy": -12.5 } } }
  ]
}"#;

#[test]
fn layout_file_sits_next_to_the_model() {
    assert_eq!(
        sidecar_path(Path::new("models/braking.arc")),
        Path::new("models/braking.layout.json")
    );
}

#[test]
fn layout_file_round_trips_byte_for_byte() {
    let layout = LayoutFile::parse(LAYOUT).expect("parses");
    let written = layout.to_json();
    assert_eq!(LayoutFile::parse(&written).expect("parses again"), layout);
    assert_eq!(LayoutFile::parse(&written).unwrap().to_json(), written, "deterministic");
    assert!(written.ends_with("}\n"));
}

#[test]
fn layout_that_names_what_the_model_draws_is_applied_whole() {
    let mut set = diagrams();
    let warnings = set.apply_layout(LayoutFile::parse(LAYOUT).unwrap());

    assert!(warnings.is_empty(), "got {warnings:?}");
    let layout = set.layout.as_ref().expect("kept");
    assert_eq!(layout.views["lab"].folded, vec!["LC-2"]);
    assert_eq!(layout.arrangements[0].places["LC-1"].dx, 40.0);
}

#[test]
fn layout_naming_something_the_model_no_longer_draws_is_reported_and_left_out() {
    let stale = r#"{
      "arclang_layout": "1",
      "views": {
        "lab": { "folded": ["LC-2", "LC-9", "LF-1"], "open": "LC-8" },
        "pab": { "folded": [], "open": null }
      },
      "arrangements": [
        { "view": "lab", "open": null, "folded": [], "places": { "LC-1": { "dx": 1, "dy": 2 }, "Gone": { "dx": 3, "dy": 4 } } },
        { "view": "lab", "open": "LC-8", "folded": [], "places": { "LC-1": { "dx": 1, "dy": 2 } } }
      ]
    }"#;
    let mut set = diagrams();
    let warnings = set.apply_layout(LayoutFile::parse(stale).unwrap());

    let layout = set.layout.as_ref().unwrap();
    assert_eq!(layout.views["lab"].folded, vec!["LC-2"]);
    assert_eq!(layout.views["lab"].open, None);
    assert!(!layout.views.contains_key("pab"));
    assert_eq!(layout.arrangements.len(), 1);
    assert_eq!(layout.arrangements[0].places.keys().collect::<Vec<_>>(), vec!["LC-1"]);
    for expected in [
        "[layout] view 'pab' is not drawn by this model",
        "[lab] layout file: folded 'LC-9' is not a container of this view",
        "[lab] layout file: folded 'LF-1' is not a container of this view",
        "[lab] layout file: open 'LC-8' is not a container of this view",
        "[lab] layout file: placed 'Gone' is not drawn in this view",
        "[lab] layout file: an arrangement is for the open container 'LC-8', which is not a container of this view",
    ] {
        assert!(warnings.iter().any(|w| w == expected), "missing `{expected}` in {warnings:?}");
    }
}

#[test]
fn layout_file_that_is_not_one_is_refused_with_a_reason() {
    for (text, reason) in [
        ("not json", "is not valid JSON"),
        (r#"{"views":{}}"#, "arclang_layout"),
        (r#"{"arclang_layout":"7","views":{}}"#, "version '7' is not supported"),
        (r#"{"arclang_layout":"1","views":{},"extra":1}"#, "unknown field"),
        (
            r#"{"arclang_layout":"1","arrangements":[{"view":"lab","open":null,"folded":[],"places":{"A":{"dx":1e300,"dy":0}}}]}"#,
            "'A' is placed farther than a sheet can be",
        ),
    ] {
        let error = LayoutFile::parse(text).expect_err(text);
        assert!(error.contains(reason), "`{text}` gave `{error}`, expected `{reason}`");
    }
}

#[test]
fn layout_file_too_large_for_a_layout_is_refused() {
    use arclang::compiler::diagram::layout_file::{MAX_ARRANGEMENTS, MAX_BENDS, MAX_ENTRIES};
    let places: Vec<String> = (0..=MAX_ENTRIES).map(|i| format!(r#""N{i}":{{"dx":1,"dy":0}}"#)).collect();
    let many_places = format!(
        r#"{{"arclang_layout":"1","arrangements":[{{"view":"lab","places":{{{}}}}}]}}"#,
        places.join(",")
    );
    let error = LayoutFile::parse(&many_places).expect_err("too many places");
    assert!(error.contains("placed boxes"), "{error}");
    let arrangements: Vec<String> = (0..=MAX_ARRANGEMENTS)
        .map(|i| format!(r#"{{"view":"v{i}","places":{{"A":{{"dx":1,"dy":0}}}}}}"#))
        .collect();
    let many = format!(r#"{{"arclang_layout":"1","arrangements":[{}]}}"#, arrangements.join(","));
    assert!(LayoutFile::parse(&many).expect_err("too many arrangements").contains("arrangements"));
    let points: Vec<&str> = (0..=MAX_BENDS).map(|_| r#"{"x":1,"y":2}"#).collect();
    let bent = format!(
        r#"{{"arclang_layout":"1","arrangements":[{{"view":"lab","edges":{{"ce:F":{{"points":[{}]}}}}}}]}}"#,
        points.join(",")
    );
    assert!(LayoutFile::parse(&bent).expect_err("too many bends").contains("bends through"));
    LayoutFile::parse(LAYOUT).expect("a layout of normal size still reads");
}

#[test]
fn viewer_receives_the_layout_and_the_name_to_save_it_under() {
    let mut set = diagrams();
    set.apply_layout(LayoutFile::parse(LAYOUT).unwrap());
    set.layout_name = Some("braking.layout.json".to_string());
    let page = html::standalone_html(&set, "Braking");

    assert!(page.contains(r#""layout":{"arclang_layout":"1""#), "layout embedded");
    assert!(page.contains(r#""layout_name":"braking.layout.json""#));

    let plain = html::standalone_html(&diagrams(), "Braking");
    assert!(plain.contains(r#""layout":null"#), "no layout file, no layout");
}

#[test]
fn diagram_model_export_is_unchanged_by_a_missing_layout() {
    let json = serde_json::to_value(diagrams()).unwrap();
    assert!(json.get("layout").is_none());
    assert!(json.get("layout_name").is_none());
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("arclang-layout-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

#[test]
fn layout_next_to_the_model_is_picked_up_without_being_asked_for() {
    use arclang::compiler::diagram::layout_file::arrange;
    let dir = scratch("sidecar");
    let model = dir.join("braking.arc");
    std::fs::write(dir.join("braking.layout.json"), LAYOUT).unwrap();

    let mut set = diagrams();
    let warnings = arrange(&mut set, &model, None).expect("reads the sidecar");

    assert!(warnings.is_empty(), "got {warnings:?}");
    assert_eq!(set.layout.as_ref().unwrap().views["lab"].folded, vec!["LC-2"]);
    assert_eq!(set.layout_name.as_deref(), Some("braking.layout.json"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn model_without_a_layout_still_names_the_file_to_save() {
    use arclang::compiler::diagram::layout_file::arrange;
    let dir = scratch("none");

    let mut set = diagrams();
    let warnings = arrange(&mut set, &dir.join("braking.arc"), None).expect("nothing to read");

    assert!(warnings.is_empty());
    assert!(set.layout.is_none());
    assert_eq!(set.layout_name.as_deref(), Some("braking.layout.json"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn layout_asked_for_by_name_must_exist_and_be_a_layout() {
    use arclang::compiler::diagram::layout_file::arrange;
    let dir = scratch("explicit");
    let model = dir.join("braking.arc");

    let missing = arrange(&mut diagrams(), &model, Some(&dir.join("other.json")))
        .expect_err("a file named on the command line must exist");
    assert!(missing.contains("cannot read layout file"), "got: {missing}");

    std::fs::write(dir.join("other.json"), "{}").unwrap();
    let broken = arrange(&mut diagrams(), &model, Some(&dir.join("other.json")))
        .expect_err("not a layout");
    assert!(broken.contains("other.json") && broken.contains("arclang_layout"), "got: {broken}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn everything_left_out_of_a_layout_reaches_the_viewer() {
    let stale = r#"{ "arclang_layout": "1", "views": { "pab": { "folded": [], "open": null }, "lab": { "folded": ["LC-9"], "open": null } } }"#;
    let mut set = diagrams();
    let warnings = set.apply_layout(LayoutFile::parse(stale).unwrap());

    for warning in &warnings {
        assert!(set.diagnostics.contains(warning), "`{warning}` is only on the command line");
    }
    assert!(set.diagnostics.iter().any(|d| d.starts_with("[layout] ")));
}

#[test]
fn two_arrangements_for_one_layout_are_reported_and_one_is_kept() {
    // LF-1 is not a container: once it is left out, both arrangements are
    // for the same layout.
    let twice = r#"{
      "arclang_layout": "1",
      "arrangements": [
        { "view": "lab", "open": null, "folded": ["LC-2", "LF-1"], "places": { "LC-1": { "dx": 40, "dy": 0 } } },
        { "view": "lab", "open": null, "folded": ["LC-2"], "places": { "LC-1": { "dx": 99, "dy": 0 } } }
      ]
    }"#;
    let mut set = diagrams();
    let warnings = set.apply_layout(LayoutFile::parse(twice).unwrap());

    assert_eq!(set.layout.as_ref().unwrap().arrangements.len(), 1);
    assert!(
        warnings
            .iter()
            .any(|w| w == "[lab] layout file: two arrangements are for the same layout — only the first is kept"),
        "got {warnings:?}"
    );
}

#[test]
fn the_open_container_is_not_part_of_what_is_folded_around_it() {
    let layout = r#"{
      "arclang_layout": "1",
      "arrangements": [
        { "view": "lab", "open": "LC-1", "folded": ["LC-1", "LC-2"], "places": { "LF-1": { "dx": 5, "dy": 5 } } }
      ]
    }"#;
    let mut set = diagrams();
    let warnings = set.apply_layout(LayoutFile::parse(layout).unwrap());

    assert!(warnings.is_empty(), "got {warnings:?}");
    assert_eq!(set.layout.as_ref().unwrap().arrangements[0].folded, vec!["LC-2"]);
}

#[test]
fn a_resized_box_keeps_its_size_in_the_file_and_an_absurd_size_is_refused() {
    let resized = r#"{ "arclang_layout": "1", "arrangements": [ { "view": "lab", "places": { "LC-1": { "dx": 0, "dy": 0, "dw": 60, "dh": 24.5 } } } ] }"#;
    let layout = LayoutFile::parse(resized).expect("a resize is part of a placement");
    let text = layout.to_json();
    assert!(text.contains("\"dw\": 60.0") && text.contains("\"dh\": 24.5"), "{text}");
    // A placement without a resize writes no size.
    assert!(!LayoutFile::parse(LAYOUT).unwrap().to_json().contains("\"dw\""));
    let absurd = resized.replace("\"dw\": 60", "\"dw\": 1e9");
    assert!(LayoutFile::parse(&absurd).unwrap_err().contains("resized beyond"));
}

#[test]
fn a_bent_exchange_keeps_its_waypoints_and_a_stale_one_is_reported() {
    let model = r#"
logical_architecture "LA" {
    component "A" { id: "LC-A" port out "p" }
    component "B" { id: "LC-B" port in "q" }
    component_exchange "Flow" { from_port: "LC-A.p" to_port: "LC-B.q" }
}
"#;
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let mut set = build_diagrams(&result.ast);
    let layout = r#"{
  "arclang_layout": "1",
  "arrangements": [
    { "view": "lab", "edges": { "ce:Flow": { "points": [{ "x": 120, "y": 40 }] }, "ce:Gone": { "points": [{ "x": 1, "y": 2 }] } } }
  ]
}"#;
    let parsed = LayoutFile::parse(layout).expect("parses");
    assert_eq!(LayoutFile::parse(&parsed.to_json()).expect("round trip"), parsed);
    let warnings = set.apply_layout(parsed);
    assert!(warnings.iter().any(|w| w.contains("ce:Gone")), "{warnings:?}");
    let kept = set.layout.as_ref().expect("kept");
    assert_eq!(kept.arrangements[0].edges["ce:Flow"].points.len(), 1);
    assert!(!kept.arrangements[0].edges.contains_key("ce:Gone"));
    let absurd = layout.replace("120", "1e9");
    assert!(LayoutFile::parse(&absurd).unwrap_err().contains("bends farther"));
}

#[test]
fn line_styles_names_ports_and_stacking_are_kept_and_what_is_stale_is_reported() {
    let model = r#"
logical_architecture "LA" {
    component "A" { id: "LC-A" port out "p" }
    component "B" { id: "LC-B" port in "q" }
    component_exchange "Flow" { from_port: "LC-A.p" to_port: "LC-B.q" }
}
"#;
    let result = Compiler::new(CompilerConfig::default()).compile_string(model).expect("compiles");
    let mut set = build_diagrams(&result.ast);
    let lab = set.diagrams.iter().find(|d| d.id == "lab").expect("logical view");
    let port = lab.nodes.iter().find(|n| n.id == "LC-A").expect("A").ports[0].id.clone();
    let layout = format!(
        r#"{{
  "arclang_layout": "1",
  "arrangements": [
    {{ "view": "lab",
       "edges": {{ "ce:Flow": {{ "style": "curved", "label": {{ "dx": 12, "dy": -8 }} }}, "ce:Odd": {{ "style": "zigzag" }} }},
       "ports": {{ "{port}": {{ "dx": 0, "dy": 24 }}, "LC-A::gone": {{ "dx": 1, "dy": 1 }} }},
       "order": {{ "LC-B": 1, "LC-A": -1, "LC-Gone": 2 }} }}
  ]
}}"#
    );
    let parsed = LayoutFile::parse(&layout).expect("parses");
    let text = parsed.to_json();
    assert_eq!(LayoutFile::parse(&text).expect("round trip"), parsed);
    assert!(!text.contains("\"points\""), "an exchange that is not bent writes no points: {text}");
    let warnings = set.apply_layout(parsed);
    for stale in ["ce:Odd", "LC-A::gone", "LC-Gone"] {
        assert!(warnings.iter().any(|w| w.contains(stale)), "{stale} reported: {warnings:?}");
    }
    let kept = &set.layout.as_ref().expect("kept").arrangements[0];
    assert_eq!(kept.edges["ce:Flow"].style.as_deref(), Some("curved"));
    assert_eq!(kept.edges["ce:Flow"].label.map(|l| (l.dx, l.dy)), Some((12.0, -8.0)));
    assert_eq!(kept.ports.keys().collect::<Vec<_>>(), vec![&port]);
    assert_eq!(kept.order.get("LC-B"), Some(&1));
    assert_eq!(kept.order.get("LC-A"), Some(&-1));
    assert!(!kept.order.contains_key("LC-Gone"));
    // The standalone page receives all of it.
    let page = html::standalone_html(&set, "LA");
    assert!(page.contains("\"style\":\"curved\"") && page.contains("\"order\""), "the page carries the arrangement");
    // Absurd values are refused with the reason.
    let far = layout.replace("\"dy\": 24", "\"dy\": 1e9");
    assert!(LayoutFile::parse(&far).unwrap_err().contains("moved farther"));
    let deep = layout.replace("\"LC-B\": 1", "\"LC-B\": 1000000");
    assert!(LayoutFile::parse(&deep).unwrap_err().contains("stacked deeper"));
}

#[test]
fn a_file_without_the_new_arrangements_is_written_as_before() {
    // Styles, names, ports and stacking are written only when used: a file
    // made without them keeps the shape earlier builds read.
    let text = LayoutFile::parse(LAYOUT).unwrap().to_json();
    for key in ["\"ports\"", "\"order\"", "\"style\"", "\"label\""] {
        assert!(!text.contains(key), "{key} in {text}");
    }
}

// zorder: layers, groups and locks (draw.io's Arrange), kept beside the placement.
const ARRANGED: &str = r#"{
  "arclang_layout": "1",
  "views": {},
  "arrangements": [],
  "layers": { "order": ["Safety", "", "Safety"], "hidden": ["Comms"], "locked": ["Safety"] },
  "groups": {
    "lab": [
      { "id": "g1", "members": ["LC-1", "LC-2", "LC-9"], "label": "Pair", "collapsed": true },
      { "id": "g2", "members": ["group:g1", "group:g7"] },
      { "id": "g1", "members": ["LC-1"] },
      { "id": "g3", "members": ["group:g4"] },
      { "id": "g4", "members": ["group:g3"] }
    ],
    "nope": [{ "id": "g1", "members": ["LC-1"] }]
  },
  "locked": ["LC-1", "LF-2", "GONE"]
}"#;

#[test]
fn layers_groups_and_locks_are_kept_and_what_is_stale_is_reported() {
    let layout = LayoutFile::parse(ARRANGED).expect("parses");
    assert_eq!(layout.layers.order, vec!["Safety".to_string(), String::new()], "the first place of a layer stays");
    let mut set = diagrams();
    let warnings = set.apply_layout(layout);
    let kept = set.layout.as_ref().unwrap();
    assert_eq!(kept.layers.hidden, vec!["Comms".to_string()]);
    let groups = &kept.groups["lab"];
    assert_eq!(groups.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), vec!["g1", "g2"]);
    assert_eq!(groups[0].members, vec!["LC-1".to_string(), "LC-2".to_string()]);
    assert!(groups[0].collapsed);
    assert_eq!(groups[1].members, vec!["group:g1".to_string()]);
    assert_eq!(kept.locked, vec!["LC-1".to_string(), "LF-2".to_string()]);
    for said in ["'LC-9' of group 'g1'", "'group:g7' of group 'g2'", "two groups are named 'g1'", "group 'g3' is inside itself", "groups of view 'nope'", "locked 'GONE'"] {
        assert!(warnings.iter().any(|w| w.contains(said)), "{said} in {warnings:?}");
    }
    let again = LayoutFile::parse(&kept.to_json()).expect("written as read");
    assert_eq!(&again, kept);
}

#[test]
fn an_arrange_section_past_its_bounds_is_refused() {
    let many = (0..1001).map(|n| format!("\"t{n}\"")).collect::<Vec<_>>().join(",");
    let error = LayoutFile::parse(&format!(r#"{{ "arclang_layout": "1", "layers": {{ "hidden": [{many}] }} }}"#)).unwrap_err();
    assert!(error.contains("1001 hidden layers"), "{error}");
    let error = LayoutFile::parse(r#"{ "arclang_layout": "1", "groups": { "lab": [{ "id": "", "members": ["LC-1"] }] } }"#).unwrap_err();
    assert!(error.contains("empty or too long id"), "{error}");
    assert!(LayoutFile::parse(r#"{ "arclang_layout": "1", "layers": { "shown": [] } }"#).is_err(), "unknown fields are refused");
}

#[test]
fn a_file_without_layers_groups_or_locks_writes_none_of_them() {
    let written = LayoutFile::parse(LAYOUT).unwrap().to_json();
    for key in ["\"layers\"", "\"groups\"", "\"locked\""] {
        assert!(!written.contains(key), "{key} in {written}");
    }
}

// #295: what a view greys out or hides is kept with it in the layout file.
#[test]
fn what_a_view_greys_out_or_hides_is_kept_and_what_it_does_not_draw_is_reported() {
    let file = r#"{
      "arclang_layout": "1",
      "views": {
        "lab": { "folded": [], "open": null, "filters": {
          "greyed": ["LA/function"],
          "hidden": ["PA/physical_node"],
          "hidden_lines": ["component_exchange", "<script>"]
        } }
      },
      "arrangements": []
    }"#;
    let parsed = LayoutFile::parse(file).unwrap();
    // As the export and the editors build them: each box knows its level.
    let result = Compiler::new(CompilerConfig::default()).compile_string(MODEL).expect("compiles");
    let mut set = arclang::compiler::diagram::build_linked_diagrams(&result);
    let warnings = set.apply_layout(parsed);

    let layout = set.layout.as_ref().unwrap();
    let filters = &layout.views["lab"].filters;
    assert_eq!(filters.greyed, vec!["LA/function"]);
    assert!(filters.hidden.is_empty());
    assert!(filters.hidden_lines.is_empty(), "the view draws no exchange: {filters:?}");
    for expected in [
        "[lab] layout file: hidden 'PA/physical_node' is not a kind this view draws",
        "[lab] layout file: hidden_lines 'component_exchange' is not a kind this view draws",
        "[lab] layout file: hidden_lines '<script>' is not a kind this view draws",
    ] {
        assert!(warnings.iter().any(|w| w == expected), "missing `{expected}` in {warnings:?}");
    }
    // Written back as read, and not at all when a view filters nothing.
    let json = layout.to_json();
    assert!(json.contains("\"greyed\": [\n") || json.contains("\"greyed\":["), "{json}");
    let plain = LayoutFile::parse(r#"{ "arclang_layout": "1", "views": { "lab": { "folded": ["LC-2"], "open": null } }, "arrangements": [] }"#).unwrap();
    assert!(!plain.to_json().contains("filters"));
}

#[test]
fn a_filter_list_out_of_bounds_is_refused() {
    let many: Vec<String> = (0..600).map(|i| format!("\"k{i}\"")).collect();
    let file = format!(r#"{{ "arclang_layout": "1", "views": {{ "lab": {{ "filters": {{ "hidden": [{}] }} }} }}, "arrangements": [] }}"#, many.join(","));
    assert!(LayoutFile::parse(&file).unwrap_err().contains("filters"));
    assert!(LayoutFile::parse(r#"{ "arclang_layout": "1", "views": { "lab": { "filters": { "shown": [] } } }, "arrangements": [] }"#).is_err(), "unknown field");
}

// Filters merge like the rest of the layout: each side's change is kept.
#[test]
fn filters_of_two_branches_are_merged() {
    use arclang::compiler::semgit::merge::layout::merge_layout;
    let file = |filters: &str| format!(r#"{{ "arclang_layout": "1", "views": {{ "lab": {{ "folded": [], "open": null, "filters": {{ {filters} }} }} }}, "arrangements": [] }}"#);
    let base = file(r#""greyed": ["LA/function"]"#);
    let ours = file(r#""greyed": ["LA/function"], "hidden": ["LA/logical_component"]"#);
    let theirs = file(r#""hidden_lines": ["component_exchange"]"#);
    let merged = merge_layout(&base, &ours, &theirs).unwrap();
    let text: String = merged.text.split_whitespace().collect();
    assert!(text.contains(r#""hidden":["LA/logical_component"]"#), "{text}");
    assert!(text.contains(r#""hidden_lines":["component_exchange"]"#), "{text}");
    assert!(!text.contains("\"greyed\""), "theirs showed the logical functions again: {text}");
}
