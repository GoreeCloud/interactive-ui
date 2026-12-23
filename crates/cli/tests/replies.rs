//! Checks the example replies in `conformance/replies` through `iui reply`.
//!
//! Set `IUI_BLESS=1` to rewrite expected output after an intended change.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::Command;

#[test]
fn replies_give_the_expected_parts() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/replies");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    assert!(files.len() >= 10);
    for path in files {
        let output = Command::new(env!("CARGO_BIN_EXE_iui"))
            .args(["reply", "--json"])
            .arg(&path)
            .output()
            .unwrap();
        let actual = String::from_utf8(output.stdout).unwrap();
        let name = path.file_stem().unwrap().to_str().unwrap();
        // A sample that only shows source is written correctly.
        let good = !name.starts_with("mistake-") || name == "mistake-example-in-markdown";
        assert_eq!(output.status.success(), good, "{name}: {actual}");
        let expected = path.with_extension("json");
        if std::env::var_os("IUI_BLESS").is_some() {
            std::fs::write(&expected, &actual).unwrap();
        }
        assert_eq!(
            actual,
            std::fs::read_to_string(&expected).unwrap_or_default(),
            "{name} differs"
        );
    }
}

#[test]
fn the_guide_is_printed_with_every_component() {
    let output = Command::new(env!("CARGO_BIN_EXE_iui"))
        .arg("guide")
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(text.contains("- `Slider(label, min: number"));
}
