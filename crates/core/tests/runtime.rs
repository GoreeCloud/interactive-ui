//! Behaviour of live interfaces.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use interactive_ui_core::{
    compile, Catalog, Code, Compiler, ComponentDef, Document, EvalError, Event, EventError,
    Instance, Limits, PropType, Recovery, RenderNode, Update, Value,
};

fn start(source: &str) -> Instance {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let document = compile(source, &catalog, &limits).unwrap();
    Instance::new(document, catalog, limits, "test", 3)
}

fn fixture(name: &str) -> Instance {
    let path = format!(
        "{}/../../conformance/valid/{name}.iui",
        env!("CARGO_MANIFEST_DIR")
    );
    start(&std::fs::read_to_string(path).unwrap())
}

fn input(node: &str, value: Value) -> Event {
    Event::Input {
        node: node.into(),
        value,
    }
}

fn press(node: &str) -> Event {
    Event::Press { node: node.into() }
}

fn find<'a>(nodes: &'a [RenderNode], id: &str) -> Option<&'a RenderNode> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

fn shows(ui: &Instance, component: &str) -> bool {
    fn any(nodes: &[RenderNode], component: &str) -> bool {
        nodes
            .iter()
            .any(|n| n.component == component || any(&n.children, component))
    }
    any(&ui.render(), component)
}

#[test]
fn input_recalculates_and_switches_branches() {
    let mut ui = fixture("memory-calculator");
    assert_eq!(ui.computed("required"), Some(&Ok(Value::Num(6.5))));
    assert!(shows(&ui, "Status") && !shows(&ui, "Warning"));

    let outcome = ui.dispatch(&input("$0.2", Value::Int(40)));
    // Ids are positions within the view, so the services slider is `$2`.
    assert_eq!(outcome, Err(EventError::UnknownNode));
    let outcome = ui.dispatch(&input("$2", Value::Int(40))).unwrap();
    assert_eq!(outcome.changed, ["services"]);
    assert!(outcome.requests.is_empty());
    assert_eq!(ui.computed("required"), Some(&Ok(Value::Num(17.0))));
    assert!(!shows(&ui, "Status") && shows(&ui, "Warning"));

    ui.dispatch(&press("reset")).unwrap();
    assert_eq!(ui.state("services"), Some(&Value::Int(12)));
    assert!(shows(&ui, "Status"));
}

#[test]
fn refused_input_changes_nothing() {
    let mut ui = fixture("memory-calculator");
    for (node, value) in [
        ("$2", Value::Int(0)),
        ("$2", Value::Int(81)),
        ("$2", Value::Num(1.5)),
        ("$2", Value::Str("5".into())),
        ("$0", Value::Int(5)),
        ("reset", Value::Int(5)),
        ("missing", Value::Int(5)),
    ] {
        let before = ui.render();
        assert!(ui.dispatch(&input(node, value)).is_err());
        assert_eq!(ui.render(), before);
    }
    assert_eq!(ui.dispatch(&press("$2")), Err(EventError::NotSupported));
}

#[test]
fn non_finite_numbers_cannot_enter_state() {
    let mut ui = start(
        r#"interface A version "1" { state { n: number = 1 } view { NumberInput("N", bind: n) } }"#,
    );
    for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(ui.dispatch(&input("$0", Value::Num(n))).is_err());
    }
    let mut ui = start(
        r#"interface A version "1" { state { n: integer = 1 } view { NumberInput("N", bind: n) } }"#,
    );
    assert!(ui.dispatch(&input("$0", Value::Int(i64::MIN))).is_err());
    assert!(ui.dispatch(&input("$0", Value::Int(i64::MAX))).is_err());
}

#[test]
fn text_and_options_are_checked() {
    let mut ui = fixture("external-action");
    let text = |s: &str| Value::Str(s.into());
    ui.dispatch(&input("$0.0", text("notes"))).unwrap();
    assert_eq!(
        ui.dispatch(&input("$0.0", text("database"))),
        Err(EventError::InvalidValue("not one of the options"))
    );
    assert!(ui.dispatch(&input("$0.1", text(&"é".repeat(80)))).is_ok());
    assert!(ui.dispatch(&input("$0.1", text(&"é".repeat(81)))).is_err());
    assert!(ui.dispatch(&input("$0.1", text("a\u{202e}b"))).is_err());
    assert!(ui.dispatch(&input("$0.1", text("a\u{1b}[2J"))).is_err());
}

#[test]
fn disabled_and_hidden_components_refuse_events() {
    let mut ui = fixture("external-action");
    assert_eq!(ui.dispatch(&press("restart")), Err(EventError::Disabled));

    let mut ui = start(
        r#"interface A version "1" {
             state { n: integer = 0; divisor: integer = 0 }
             view {
               When(n > 0) { Button("Hidden", id: "hidden", action: add) }
               When(1 / divisor > 0) { Text("yes") } Else { Text("no") }
               Button("Broken", id: "broken", action: add, disabled: 1 / divisor > 0)
             }
             action add { n = n + 1 }
           }"#,
    );
    assert_eq!(ui.dispatch(&press("hidden")), Err(EventError::UnknownNode));
    // A condition that cannot be calculated shows neither branch, and a
    // `disabled` rule that cannot be calculated disables.
    assert!(!shows(&ui, "Text"));
    assert_eq!(ui.dispatch(&press("broken")), Err(EventError::Disabled));
}

#[test]
fn a_failing_action_has_no_partial_effect() {
    let mut ui = start(
        r#"interface A version "1" {
             state { a: integer = 1; b: number = 0 }
             view { Button("Go", id: "go", action: go) }
             action go { a = 2; request("x.y", a: a); b = 1 / b }
           }"#,
    );
    assert_eq!(
        ui.dispatch(&press("go")),
        Err(EventError::Failed(EvalError::DivisionByZero))
    );
    assert_eq!(ui.state("a"), Some(&Value::Int(1)));
}

#[test]
fn statements_see_earlier_ones_and_fresh_computed_values() {
    let mut ui = start(
        r#"interface A version "1" {
             state { a: integer = 1; b: integer = 0 }
             computed { double = a * 2 }
             view { Button("Go", id: "go", action: go) }
             action go { a = 10; b = double; state.reset(a) }
           }"#,
    );
    assert_eq!(ui.dispatch(&press("go")).unwrap().changed, ["b"]);
    assert_eq!(ui.state("b"), Some(&Value::Int(20)));
    assert_eq!(ui.state("a"), Some(&Value::Int(1)));
}

#[test]
fn missing_values_are_explained_and_do_not_spread_to_other_parts() {
    let mut ui = start(
        r#"interface A version "1" {
             state { total: integer = 10; people: integer = 2 }
             computed { each = total / people; rounded = round(each) }
             view {
               Metric("Each", rounded)
               Metric("Total", total)
               NumberInput("People", bind: people)
             }
           }"#,
    );
    ui.dispatch(&input("$2", Value::Int(0))).unwrap();
    assert_eq!(ui.computed("each"), Some(&Err(EvalError::DivisionByZero)));
    let view = ui.render();
    let each = find(&view, "$0").unwrap();
    assert_eq!(each.unavailable["value"], EvalError::DivisionByZero);
    assert_eq!(find(&view, "$1").unwrap().props["value"], Value::Int(10));
    ui.dispatch(&input("$2", Value::Int(5))).unwrap();
    assert_eq!(ui.computed("rounded"), Some(&Ok(Value::Int(2))));
}

#[test]
fn integer_overflow_is_an_error_not_a_wrong_answer() {
    let mut ui = start(
        r#"interface A version "1" {
             state { n: integer = 9007199254740991 }
             view { Button("Go", id: "go", action: go) }
             action go { n = n + 1 }
           }"#,
    );
    assert_eq!(
        ui.dispatch(&press("go")),
        Err(EventError::Failed(EvalError::OutOfRange))
    );
}

#[test]
fn evaluation_work_is_bounded() {
    // Each value reads a long list many times over.
    let list = vec!["1"; 5_000].join(",");
    let sums = ["sum(big)"; 12].join("+");
    let computed: String = (0..200).map(|i| format!("c{i} = {sums}\n")).collect();
    let ui = start(&format!(
        r#"interface A version "1" {{ state {{ big: list = [{list}] }} computed {{ {computed} }}
           view {{ Text("still here") Metric("Last", c199) }} }}"#
    ));
    assert_eq!(ui.computed("c0"), Some(&Ok(Value::Num(60_000.0))));
    assert_eq!(ui.computed("c199"), Some(&Err(EvalError::BudgetExhausted)));
    assert!(shows(&ui, "Text"));
}

#[test]
fn text_growth_is_bounded() {
    let mut ui = start(
        r#"interface A version "1" {
             state { t: string = "0123456789abcdef" }
             view { Button("Go", id: "go", action: go) }
             action go { t = concat(t, t, t, t) }
           }"#,
    );
    let last = (0..20)
        .map(|_| ui.dispatch(&press("go")))
        .find(|r| r.is_err());
    assert_eq!(last, Some(Err(EventError::Failed(EvalError::TextTooLong))));
}

#[test]
fn hosts_can_add_and_withdraw_components() {
    let mut catalog = Catalog::standard();
    catalog.register(
        ComponentDef::new("ServiceStatus", "status")
            .required("service", PropType::Text)
            .positional(1),
    );
    assert!(catalog.remove("Chart"));
    assert!(!catalog.remove("When"));
    let limits = Limits::default();
    let ok = r#"interface A version "1" { view { ServiceStatus("photos") } }"#;
    assert!(compile(ok, &catalog, &limits).is_ok());
    assert!(compile(ok, &Catalog::standard(), &limits).is_err());
    let chart =
        r#"interface A version "1" { view { Chart("C", kind: "bar", labels: [], values: []) } }"#;
    assert_eq!(
        compile(chart, &catalog, &limits).unwrap_err().code,
        Code::UnknownComponent
    );
}

#[test]
fn substitution_keeps_the_rest_of_a_flawed_interface() {
    let source = r#"interface A version "1" {
        view {
          Heading("Kept")
          Hologram("Sales", detail: "Up 4%") { Text("Inside") }
          Metric("No value")
          Text("Also kept")
        }
      }"#;
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let mut compiler = Compiler::new(catalog.clone(), limits.clone(), Recovery::Substitute);
    compiler.push(source).unwrap();
    compiler.end().unwrap();
    let codes: Vec<Code> = compiler.warnings().iter().map(|w| w.code).collect();
    assert_eq!(codes, [Code::UnknownComponent, Code::MissingProperty]);
    let document = compiler.document().clone();
    // The stand-ins are ordinary components, so the result is portable.
    let json = document.to_json().to_compact();
    assert_eq!(
        Document::from_json(&json, &catalog, &limits).unwrap(),
        document
    );
    let ui = Instance::new(document, catalog, limits, "test", 1);
    assert_eq!(
        interactive_ui_core::to_text(&ui.render()),
        "# Kept\n[Hologram is not available here] Sales — Up 4%\nInside\n\
         [Metric is not available here] No value\nAlso kept\n"
    );
}

#[test]
fn a_button_without_its_action_does_not_disable_the_rest() {
    let source = r#"interface A version "1" {
        state { n: integer = 1 }
        view {
          Row { Button("Buy now", id: "buy", action: buy) Button("More", id: "more", action: more) }
        }
        action more { n = n + 1 }
      }"#;
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    assert_eq!(
        compile(source, &catalog, &limits).unwrap_err().code,
        Code::UnknownAction
    );
    let mut compiler = Compiler::new(catalog.clone(), limits.clone(), Recovery::Substitute);
    compiler.push(source).unwrap();
    compiler.end().unwrap();
    assert_eq!(compiler.warnings()[0].code, Code::UnknownAction);
    let updates = compiler.take_updates();
    assert!(updates.contains(&Update::Replaced("buy".into())));
    let document = compiler.document().clone();
    let json = document.to_json().to_compact();
    assert_eq!(
        Document::from_json(&json, &catalog, &limits).unwrap(),
        document
    );
    let mut ui = Instance::new(document, catalog, limits, "test", 1);
    assert_eq!(
        interactive_ui_core::to_text(&ui.render()),
        "[Button is not available here] Buy now\n[More]\n"
    );
    assert_eq!(ui.dispatch(&press("buy")), Err(EventError::NotSupported));
    assert!(ui.dispatch(&press("more")).is_ok());
}

#[test]
fn substitution_never_hides_unsafe_or_oversized_input() {
    let limits = Limits {
        nodes: 2,
        ..Limits::default()
    };
    let mut compiler = Compiler::new(Catalog::standard(), limits, Recovery::Substitute);
    let many = r#"interface A version "1" { view { X("1") X("2") X("3") } }"#;
    assert_eq!(compiler.push(many).unwrap_err().code, Code::LimitExceeded);
    assert_eq!(compiler.document().view().len(), 2);
}

#[test]
fn canonical_json_is_checked_as_strictly_as_source() {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let wrap = |view: &str, actions: &str| {
        format!(
            r#"{{"interactiveui":"0.1","name":"A","version":"1","state":[{{"name":"n","type":"integer","initial":1}}],"computed":[],"view":[{view}],"actions":[{actions}]}}"#
        )
    };
    let text = r#"{"component":"Text","props":{"text":{"value":"a"}}}"#;
    assert!(Document::from_json(&wrap(text, ""), &catalog, &limits).is_ok());
    for (view, actions, code) in [
        (
            r#"{"component":"Script","props":{}}"#,
            "",
            Code::UnknownComponent,
        ),
        (
            r#"{"component":"Text","props":{"text":{"value":"a"}},"onclick":"x"}"#,
            "",
            Code::InvalidStructure,
        ),
        (
            r#"{"component":"Text","props":{"text":{"value":"a"},"href":{"value":"javascript:x"}}}"#,
            "",
            Code::UnknownProperty,
        ),
        (
            r#"{"id":"$5","component":"Text","props":{"text":{"value":"a"}}}"#,
            "",
            Code::InvalidStructure,
        ),
        (
            r#"{"component":"Text","props":{"text":{"value":"\u202e"}}}"#,
            "",
            Code::UnsafeText,
        ),
        (
            r#"{"component":"Text","props":{"text":{"call":"eval","args":[]}}}"#,
            "",
            Code::UnknownFunction,
        ),
        (
            text,
            r#"{"name":"a","do":[{"set":"n","to":{"value":1},"with":{}}]}"#,
            Code::InvalidStructure,
        ),
        (
            text,
            r#"{"name":"a","do":[{"reset":["x"]}]}"#,
            Code::UnknownReference,
        ),
        (
            r#"{"component":"Text","component":"Text","props":{}}"#,
            "",
            Code::InvalidJson,
        ),
    ] {
        let error = Document::from_json(&wrap(view, actions), &catalog, &limits).unwrap_err();
        assert_eq!(error.code, code, "{view} {actions}: {error}");
    }
    let newer = wrap(text, "").replace("\"0.1\"", "\"9.0\"");
    assert_eq!(
        Document::from_json(&newer, &catalog, &limits)
            .unwrap_err()
            .code,
        Code::UnsupportedVersion
    );
}

#[test]
fn diagnostics_cannot_carry_terminal_escapes() {
    let json = r#"{"\u001b[2J":1}"#;
    let error = Document::from_json(json, &Catalog::standard(), &Limits::default()).unwrap_err();
    assert!(!error.to_string().contains('\u{1b}'), "{error:?}");
}
