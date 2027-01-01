//! Smoke tests for the `iui` command.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn iui(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_iui"))
        .args(args)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command may exit without reading its input.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn compiled_output_previews_like_its_source() {
    let source = iui(&["preview", "valid/what-if.iui"], "");
    let compiled = iui(&["compile", "valid/what-if.iui", "--compact"], "");
    let again = iui(&["preview", "-"], &text(&compiled.stdout));
    assert!(source.status.success() && again.status.success());
    assert_eq!(source.stdout, again.stdout);
}

#[test]
fn preview_applies_input_locally() {
    let args = [
        "preview",
        "valid/memory-calculator.iui",
        "--set",
        "services=60",
    ];
    let output = iui(&args, "");
    assert!(text(&output.stdout).contains("Required memory: 24.5 GiB"));
    let args = [
        "preview",
        "valid/memory-calculator.iui",
        "--set",
        "services=900",
    ];
    assert_eq!(iui(&args, "").status.code(), Some(1));
}

#[test]
fn external_actions_are_shown_and_not_executed() {
    let output = iui(
        &[
            "preview",
            "valid/external-action.iui",
            "--set",
            "reason=slow",
            "--press",
            "restart",
        ],
        "",
    );
    let shown = text(&output.stdout);
    assert!(shown.contains("Would request service.restart"), "{shown}");
    assert!(shown.contains("(not executed)"), "{shown}");
}

#[test]
fn problems_are_reported_for_people_and_programs() {
    let file = "invalid/unknown-function.iui";
    let output = iui(&["validate", file], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("[unknown-function]"));
    let output = iui(&["validate", file, "--json"], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output.stdout).starts_with(r#"{"valid":false,"error":{"code":"unknown-function""#)
    );
}

#[test]
fn incorrect_use_has_its_own_exit_status() {
    for args in [
        &["validate"][..],
        &["validate", "missing.iui"],
        &["validate", "a", "b"],
        &["preview", "-", "--set", "novalue"],
        &["nonsense"],
        &["validate", "--nonsense"],
    ] {
        assert_eq!(iui(args, "").status.code(), Some(2), "{args:?}");
    }
    assert_eq!(iui(&["--version"], "").status.code(), Some(0));
}

#[test]
fn oversized_input_is_refused() {
    let output = iui(&["validate", "-"], &" ".repeat(300_000));
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("[limit-exceeded]"));
}

#[test]
fn saved_input_is_printed_and_restored() {
    let file = "valid/memory-calculator.iui";
    let saved = iui(&["preview", file, "--set", "services=60", "--save"], "");
    assert_eq!(
        text(&saved.stdout),
        "{\"interactiveui\":\"0.1\",\"name\":\"MemoryCalculator\",\"version\":\"0.1\",\"input\":{\"services\":60}}\n"
    );
    let again = iui(&["preview", file, "--restore", "-"], &text(&saved.stdout));
    assert!(text(&again.stdout).contains("Required memory: 24.5 GiB"));
    // Input of another interface, and a mistake in the command.
    let other = iui(
        &["preview", "valid/what-if.iui", "--restore", "-"],
        &text(&saved.stdout),
    );
    assert_eq!(other.status.code(), Some(1));
    assert!(text(&other.stderr).contains("another interface"));
    assert_eq!(
        iui(&["preview", file, "--save", "--json"], "")
            .status
            .code(),
        Some(2)
    );
}
