//! Streamed input must behave exactly like complete input.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use interactive_ui_core::{
    compile, Catalog, Code, Compiler, Diagnostic, Document, Event, EventError, Instance, Limits,
    Recovery, Update,
};
use support::{sources, Random};

fn compiler() -> Compiler {
    Compiler::new(Catalog::standard(), Limits::default(), Recovery::Strict)
}

fn in_pieces<'a>(
    pieces: impl Iterator<Item = &'a [u8]>,
) -> (Result<Document, Diagnostic>, Vec<Update>) {
    let mut compiler = compiler();
    let mut updates = Vec::new();
    let mut result = Ok(());
    for piece in pieces {
        result = result.and_then(|()| compiler.push_bytes(piece));
        updates.extend(compiler.take_updates());
    }
    result = result.and_then(|()| compiler.end());
    updates.extend(compiler.take_updates());
    (result.map(|()| compiler.document().clone()), updates)
}

#[test]
fn every_split_gives_the_same_result() {
    let mut random = Random(0x5eed);
    for (name, source) in sources() {
        let bytes = source.as_bytes();
        let whole = in_pieces(std::iter::once(bytes));
        assert_eq!(
            in_pieces(bytes.chunks(1)),
            whole,
            "{name}, one byte at a time"
        );
        for _ in 0..40 {
            let mut cuts: Vec<usize> = (0..random.below(12))
                .map(|_| random.below(bytes.len() + 1))
                .collect();
            cuts.extend([0, bytes.len()]);
            cuts.sort_unstable();
            let pieces = cuts.windows(2).map(|w| &bytes[w[0]..w[1]]);
            assert_eq!(in_pieces(pieces), whole, "{name}, cut at {cuts:?}");
        }
    }
}

#[test]
fn components_appear_as_soon_as_they_are_complete() {
    let mut compiler = compiler();
    compiler
        .push(r#"interface A version "1" { view { Heading("Title")"#)
        .unwrap();
    assert_eq!(
        compiler.take_updates(),
        [
            Update::Started,
            Update::Node {
                id: "$0".into(),
                parent: None
            }
        ]
    );
    compiler.push(r#" Row { Metric("Half"#).unwrap();
    assert_eq!(compiler.take_updates().len(), 1);
    assert_eq!(compiler.document().view().len(), 2);
    assert!(compiler.document().view()[1].children.is_empty());
    compiler.push(r#"", 1)"#).unwrap();
    assert_eq!(
        compiler.take_updates(),
        [Update::Node {
            id: "$1.0".into(),
            parent: Some("$1".into())
        }]
    );
}

#[test]
fn partial_interfaces_render_but_refuse_events() {
    let mut compiler = compiler();
    let source = r#"interface A version "1" { state { n: integer = 1 }
        view { Button("Go", id: "go", action: go) Slider("N", bind: n, min: 0, max: 9) }"#;
    compiler.push(source).unwrap();
    let mut ui = Instance::new(
        compiler.document().clone(),
        Catalog::standard(),
        Limits::default(),
        "test",
        1,
    );
    let view = ui.render();
    assert_eq!(view.len(), 2);
    assert!(view.iter().all(|n| !n.enabled));
    assert_eq!(
        ui.dispatch(&Event::Press { node: "go".into() }),
        Err(EventError::Incomplete)
    );
}

#[test]
fn a_failure_keeps_the_last_valid_interface_and_is_final() {
    let mut compiler = compiler();
    compiler
        .push(r#"interface A version "1" { view { Heading("Kept") Row { Text("Too")"#)
        .unwrap();
    let error = compiler.push(r#" Text("Last") Script("x") }"#).unwrap_err();
    assert_eq!(error.code, Code::UnknownComponent);
    let kept = compiler.document().clone();
    assert_eq!(kept.view()[1].children.len(), 2);
    // Updates made before the problem are still reported.
    assert_eq!(compiler.take_updates().len(), 5);
    assert!(!kept.is_complete());
    assert_eq!(compiler.push(r#" Text("Later") } } }"#), Err(error.clone()));
    assert_eq!(compiler.end(), Err(error));
    assert_eq!(compiler.document(), &kept);
}

#[test]
fn invalid_utf8_is_reported() {
    let mut compiler = compiler();
    assert!(compiler.push_bytes(b"interface A \xff").is_err());
    let mut compiler = compiler_with_open_character();
    assert_eq!(compiler.end().unwrap_err().code, Code::Syntax);
}

fn compiler_with_open_character() -> Compiler {
    let mut compiler = compiler();
    compiler.push_bytes(b"interface A \xe2\x82").unwrap();
    compiler
}

/// Guards against re-reading a long item from its start for every token.
#[test]
fn a_long_streamed_table_takes_linear_work() {
    let rows: String = (0..4_000).map(|i| format!("[{i}, \"r\"],")).collect();
    let source = format!(
        r#"interface A version "1" {{ view {{ Table("T", columns: ["a", "b"], rows: [{rows}]) }} }}"#
    );
    let started = std::time::Instant::now();
    let (streamed, _) = in_pieces(source.as_bytes().chunks(4));
    // Quadratic behaviour takes minutes in a debug build; allow slow runners.
    assert!(started.elapsed().as_secs() < 20);
    assert_eq!(
        streamed,
        compile(&source, &Catalog::standard(), &Limits::default())
    );
}
