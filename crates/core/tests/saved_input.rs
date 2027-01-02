//! Keeping what a user entered and putting it back.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use interactive_ui_core::json::Json;
use interactive_ui_core::{
    compile, Catalog, Compiler, Event, Instance, Limits, Recovery, SavedInputError, Value,
};

fn start(source: &str, limits: Limits) -> Instance {
    let catalog = Catalog::standard();
    let document = compile(source, &catalog, &limits).unwrap();
    Instance::new(document, catalog, limits, "test", 1)
}

fn fixture(path: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance");
    std::fs::read_to_string(format!("{root}/{path}")).unwrap()
}

fn input(node: &str, value: Value) -> Event {
    let node = node.into();
    Event::Input { node, value }
}

/// Every binding runs these cases too.
#[test]
fn shared_cases_are_restored_or_refused() {
    let cases = Json::parse(&fixture("saved-input.json"), 8).unwrap();
    let cases = cases.as_arr().unwrap();
    assert!(cases.len() > 20);
    for case in cases {
        let text = |key: &str| case.get(key).and_then(Json::as_str);
        let (name, saved) = (text("name").unwrap(), text("saved").unwrap());
        let source = fixture(&format!("valid/{}.iui", text("interface").unwrap()));
        let mut ui = start(&source, Limits::default());
        let before = ui.render();
        match ui.restore_input(saved) {
            Ok(changed) => {
                let expected = case.get("restored").and_then(Json::as_arr);
                let expected: Vec<_> = expected
                    .unwrap_or_else(|| panic!("{name}: must be refused"))
                    .iter()
                    .filter_map(Json::as_str)
                    .collect();
                assert_eq!(changed, expected, "{name}");
                // The same meaning is always written as the same text.
                let again = ui.save_input().unwrap();
                let parse = |s: &str| {
                    let json = Json::parse(s, 8).unwrap();
                    let input = json.get("input").unwrap().as_obj().unwrap().to_vec();
                    input
                        .into_iter()
                        .collect::<std::collections::HashMap<_, _>>()
                };
                assert_eq!(parse(&again), parse(saved), "{name}");
            }
            Err(error) => {
                assert_eq!(Some(error.code()), text("refused"), "{name}: {error}");
                assert_eq!(ui.render(), before, "{name}: nothing may change");
            }
        }
    }
}

#[test]
fn restoring_recalculates_and_forgets_the_rest() {
    let mut ui = start(&fixture("valid/memory-calculator.iui"), Limits::default());
    ui.dispatch(&input("$2", Value::Int(40))).unwrap();
    let saved = ui.save_input().unwrap();
    let shown = ui.render();

    let mut again = start(&fixture("valid/memory-calculator.iui"), Limits::default());
    assert_eq!(again.restore_input(&saved).unwrap(), ["services"]);
    assert_eq!(again.computed("required"), Some(&Ok(Value::Num(17.0))));
    assert_eq!(again.render(), shown);
    // Saved while nothing was entered: everything is at its start again.
    let fresh = start(&fixture("valid/memory-calculator.iui"), Limits::default());
    again.restore_input(&fresh.save_input().unwrap()).unwrap();
    assert_eq!(again.render(), fresh.render());
}

#[test]
fn nothing_outside_the_interface_is_saved_or_repeated() {
    let source = r#"interface A version "1" {
      state { n: integer = 0 }
      view { Button("Go", id: "go", action: go) }
      action go { n = n + 1 request("svc.run", count: n) }
    }"#;
    let press = Event::Press { node: "go".into() };
    let mut ui = start(source, Limits::default());
    ui.dispatch(&press).unwrap();
    let saved = ui.save_input().unwrap();
    assert!(!saved.contains("svc") && !saved.contains("test"), "{saved}");

    // The sequence of an instance goes on, so a request can never look like
    // one that was already carried out.
    ui.restore_input(&saved).unwrap();
    let outcome = ui.dispatch(&press).unwrap();
    assert_eq!(outcome.requests[0].sequence, 2);
    assert_eq!(outcome.requests[0].params["count"], Value::Int(2));
}

#[test]
fn an_unfinished_interface_has_no_input_to_save() {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let mut compiler = Compiler::new(catalog.clone(), limits.clone(), Recovery::Strict);
    compiler
        .push("interface A version \"1\" { state { n: integer = 1 } view { Text(n)")
        .unwrap();
    let mut ui = Instance::new(compiler.document().clone(), catalog, limits, "test", 1);
    assert_eq!(ui.save_input(), Err(SavedInputError::Incomplete));
    assert_eq!(ui.restore_input("{}"), Err(SavedInputError::Incomplete));
}

#[test]
fn size_and_depth_are_limited_both_ways() {
    let source = r#"interface A version "1" {
      state { t: string = ""; l: list = [] }
      view { TextInput("T", id: "t", bind: t) Button("Go", id: "go", action: go) }
      action go { l = [t, t, t, t, [t, t]] }
    }"#;
    let limits = Limits {
        source_bytes: 1_000,
        ..Limits::default()
    };
    let mut ui = start(source, limits);
    ui.dispatch(&input("t", Value::Str("x".repeat(100))))
        .unwrap();
    ui.dispatch(&Event::Press { node: "go".into() }).unwrap();
    let saved = ui.save_input().unwrap();
    ui.restore_input(&saved).unwrap();

    ui.dispatch(&input("t", Value::Str("x".repeat(400))))
        .unwrap();
    ui.dispatch(&Event::Press { node: "go".into() }).unwrap();
    assert_eq!(ui.save_input(), Err(SavedInputError::TooLarge));
    assert_eq!(
        ui.restore_input(&" ".repeat(1_001)),
        Err(SavedInputError::TooLarge)
    );

    let list = |value: &str| {
        format!(r#"{{"interactiveui":"0.1","name":"A","version":"1","input":{{"l":{value}}}}}"#)
    };
    assert!(ui.restore_input(&list("[1,[2,3]]")).is_ok());
    for deep in ["[[[1]]]".to_owned(), "[".repeat(400)] {
        let error = ui.restore_input(&list(&deep)).unwrap_err();
        assert_eq!(error.code(), "unreadable", "{deep}");
    }
}
