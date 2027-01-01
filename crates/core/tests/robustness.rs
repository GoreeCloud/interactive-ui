//! Hostile and damaged input must be rejected or handled, never crash.
//!
//! `IUI_FUZZ_CASES` raises the number of generated cases per test.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use interactive_ui_core::{
    compile, to_text, Catalog, Compiler, Document, Event, Instance, Limits, Recovery, RenderNode,
    Value,
};
use support::{sources, Random};

fn cases() -> usize {
    std::env::var("IUI_FUZZ_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(3_000)
}

fn collect(nodes: &[RenderNode], out: &mut Vec<String>) {
    for node in nodes {
        out.push(node.id.clone());
        collect(&node.children, out);
    }
}

/// Use an accepted document in every way a host would.
fn exercise(document: Document, random: &mut Random) {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    if document.is_complete() {
        let json = document.to_json().to_compact();
        let reread = Document::from_json(&json, &catalog, &limits)
            .unwrap_or_else(|e| panic!("canonical form was rejected: {e}\n{json}"));
        assert_eq!(reread, document, "{json}");
    }
    let mut ui = Instance::new(document, catalog, limits, "fuzz", 1);
    for _ in 0..8 {
        let view = ui.render();
        let _ = to_text(&view);
        let mut ids = Vec::new();
        collect(&view, &mut ids);
        if ids.is_empty() {
            return;
        }
        let node = ids[random.below(ids.len())].clone();
        let value = match random.below(6) {
            0 => Value::Int(random.next() as i64),
            1 => Value::Int(random.below(100) as i64),
            2 => Value::Num(f64::from_bits(random.next())),
            3 => Value::Bool(random.below(2) == 0),
            4 => Value::Str("notes".into()),
            _ => Value::List(vec![Value::Int(1)]),
        };
        let _ = ui.dispatch(&Event::Input {
            node: node.clone(),
            value,
        });
        let _ = ui.dispatch(&Event::Press { node });
    }
    save_and_restore(&ui, random);
}

/// Saved input gives back the same interface, and damage never half applies.
fn save_and_restore(ui: &Instance, random: &mut Random) {
    let start = || {
        let (catalog, limits) = (Catalog::standard(), Limits::default());
        Instance::new(ui.document().clone(), catalog, limits, "again", 1)
    };
    let saved = match ui.save_input() {
        Ok(saved) => saved,
        Err(error) => {
            let expected = ["incomplete", "too-large"];
            assert!(expected.contains(&error.code()), "{error}");
            return;
        }
    };
    let mut again = start();
    again
        .restore_input(&saved)
        .unwrap_or_else(|e| panic!("saved input was refused: {e}\n{saved}"));
    assert_eq!(again.render(), ui.render(), "{saved}");
    assert_eq!(again.save_input().as_ref(), Ok(&saved));

    let damaged = damage(&saved, random);
    let mut other = start();
    if other.restore_input(&damaged).is_err() {
        assert_eq!(other.render(), start().render(), "{damaged}");
    } else {
        let _ = to_text(&other.render());
        assert!(other.save_input().is_ok(), "{damaged}");
    }
}

const FRAGMENTS: [&str; 44] = [
    "interface",
    "A",
    "version",
    "\"1\"",
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    ",",
    ":",
    ";",
    "=",
    "==",
    "+",
    "-",
    "*",
    "/",
    "%",
    "!",
    "?",
    ".",
    "&&",
    "||",
    "<",
    "state",
    "computed",
    "view",
    "action",
    "When",
    "Else",
    "Text",
    "Slider",
    "bind",
    "n",
    "integer",
    "1",
    "0",
    "1.5",
    "\"x\"",
    "sum",
    "request",
    "\u{202e}",
];

fn damage(text: &str, random: &mut Random) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..=random.below(4) {
        let at = random.below(chars.len() + 1);
        let end = (at + random.below(12)).min(chars.len());
        match random.below(5) {
            0 => drop(chars.drain(at..end)),
            1 => drop(chars.splice(at..at, FRAGMENTS[random.below(44)].chars())),
            2 => {
                let copy: Vec<char> = chars[at..end].to_vec();
                let to = random.below(chars.len() + 1);
                drop(chars.splice(to..to, copy));
            }
            3 => drop(chars.splice(at..end, FRAGMENTS[random.below(44)].chars())),
            _ => chars.truncate(chars.len() - random.below(chars.len() / 4 + 1)),
        }
    }
    chars.into_iter().collect()
}

#[test]
fn damaged_sources_are_handled() {
    let sources = sources();
    let mut random = Random(1);
    let mut accepted = 0;
    for _ in 0..cases() {
        let source = damage(&sources[random.below(sources.len())].1, &mut random);
        let recovery = if random.below(2) == 0 {
            Recovery::Strict
        } else {
            Recovery::Substitute
        };
        let mut compiler = Compiler::new(Catalog::standard(), Limits::default(), recovery);
        let done = compiler.push(&source).is_ok() && compiler.end().is_ok();
        assert_eq!(compiler.document().is_complete(), done);
        accepted += usize::from(done);
        // The part accepted before a failure must be just as usable.
        exercise(compiler.document().clone(), &mut random);
    }
    // The generator is only useful if it also gets past the parser.
    assert!(accepted > cases() / 100, "only {accepted} accepted");
}

#[test]
fn damaged_canonical_json_is_handled() {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let documents: Vec<String> = sources()
        .iter()
        .filter_map(|(_, s)| compile(s, &catalog, &limits).ok())
        .map(|d| d.to_json().to_compact())
        .collect();
    let mut random = Random(2);
    for _ in 0..cases() {
        let mut text = documents[random.below(documents.len())].clone();
        // Swap whole tokens so that most cases stay well-formed JSON.
        for _ in 0..=random.below(3) {
            let quoted: Vec<&str> = text.split('"').collect();
            let (a, b) = (random.below(quoted.len()), random.below(quoted.len()));
            let mut parts: Vec<String> = quoted.iter().map(|s| (*s).to_owned()).collect();
            if a % 2 == b % 2 {
                parts.swap(a, b);
            }
            text = parts.join("\"");
        }
        if random.below(3) == 0 {
            text = damage(&text, &mut random);
        }
        if let Ok(document) = Document::from_json(&text, &catalog, &limits) {
            exercise(document, &mut random);
        }
    }
}

#[test]
fn random_fragments_are_handled() {
    let mut random = Random(3);
    for _ in 0..cases() {
        let mut source =
            String::from("interface A version \"1\" { state { n: integer = 1 } view { ");
        for _ in 0..random.below(60) {
            source.push_str(FRAGMENTS[random.below(44)]);
            source.push(' ');
        }
        let _ = compile(&source, &Catalog::standard(), &Limits::default());
    }
}

#[test]
fn extreme_nesting_and_repetition_are_refused_quickly() {
    let limits = Limits::default();
    let open = "interface A version \"1\" { view { ";
    for body in [
        "Row { ".repeat(40_000),
        format!("Text({}", "(".repeat(200_000)),
        format!("Text({}1)", "-".repeat(200_000)),
        format!("Text({}true)", "!".repeat(200_000)),
        format!("Text(1{})", "+1".repeat(100_000)),
        format!("Text({}1", "true?1:".repeat(30_000)),
        format!("Text(\"{}\")", "a".repeat(200_000)),
        format!("Text(sum([{}]))", "1,".repeat(100_000)),
        "Text(1) ".repeat(30_000),
        "[".repeat(200_000),
        " ".repeat(300_000),
        format!("//{}", "/".repeat(300_000)),
    ] {
        let started = std::time::Instant::now();
        assert!(compile(&format!("{open}{body}"), &Catalog::standard(), &limits).is_err());
        assert!(started.elapsed().as_secs() < 5);
    }
    let deep = format!(
        r#"{{"interactiveui":"0.1","name":"A","version":"1","state":[],"computed":[],"view":{}{}"#,
        r#"[{"component":"Row","props":{},"children":"#.repeat(5_000),
        "]"
    );
    assert!(Document::from_json(&deep, &Catalog::standard(), &limits).is_err());
}
