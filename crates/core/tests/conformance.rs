//! Checks the shared fixtures in `conformance/`.
//!
//! Set `IUI_BLESS=1` to rewrite expected output after an intended change.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use interactive_ui_core::{compile, to_text, Catalog, Document, Instance, Limits};
use std::path::{Path, PathBuf};

fn fixtures(kind: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance")
        .join(kind);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "iui"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    files
}

fn check(path: &Path, actual: &str) {
    if std::env::var_os("IUI_BLESS").is_some() {
        std::fs::write(path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(actual, expected, "{} differs", path.display());
}

#[test]
fn valid_fixtures_match_their_canonical_form_and_text() {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    for path in fixtures("valid") {
        let source = std::fs::read_to_string(&path).unwrap();
        let document = compile(&source, &catalog, &limits)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let json = document.to_json().to_pretty();
        check(&path.with_extension("json"), &json);

        // Canonical JSON is a complete interchange form and a fixed point.
        let reread = Document::from_json(&json, &catalog, &limits)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(reread, document, "{}", path.display());
        assert_eq!(reread.to_json().to_pretty(), json);

        let ui = Instance::new(document, catalog.clone(), limits.clone(), "fixture", 1);
        check(&path.with_extension("txt"), &to_text(&ui.render()));
    }
}

#[test]
fn invalid_fixtures_report_the_expected_problem() {
    let mut wrong = Vec::new();
    for path in fixtures("invalid") {
        let source = std::fs::read_to_string(&path).unwrap();
        let expected = source
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("// expect: "))
            .unwrap_or_else(|| panic!("{} has no expectation", path.display()));
        let actual = match compile(&source, &Catalog::standard(), &Limits::default()) {
            Ok(_) => "accepted".to_owned(),
            Err(d) => format!(
                "{} {}:{}",
                d.code.as_str(),
                d.position.line,
                d.position.column
            ),
        };
        if actual != expected {
            wrong.push(format!(
                "{}: expected {expected}, got {actual}",
                path.display()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
