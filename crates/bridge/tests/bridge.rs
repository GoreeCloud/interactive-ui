//! The command interface shared by every language binding.

#![allow(clippy::unwrap_used, clippy::panic)]

use interactive_ui_bridge::Bridge;
use interactive_ui_core::json::Json;

fn call(bridge: &mut Bridge, command: &str) -> Json {
    Json::parse(&bridge.call(command.as_bytes()), 64).unwrap()
}

fn ok(bridge: &mut Bridge, command: &str) -> Json {
    let reply = call(bridge, command);
    reply
        .get("ok")
        .unwrap_or_else(|| panic!("{command}: {}", reply.to_compact()))
        .clone()
}

fn code(bridge: &mut Bridge, command: &str) -> String {
    let reply = call(bridge, command);
    let error = reply
        .get("error")
        .unwrap_or_else(|| panic!("{command}: {}", reply.to_compact()));
    error.get("code").unwrap().as_str().unwrap().to_owned()
}

fn quote(text: &str) -> String {
    Json::Str(text.into()).to_compact()
}

const SOURCE: &str = r#"interface A version "1" {
  state { n: integer = 1 }
  view { Slider("N", id: "n", bind: n, min: 0, max: 9) Button("Go", id: "go", action: go) }
  action go { request("svc.run", count: n) }
}"#;

fn ready(bridge: &mut Bridge) {
    ok(bridge, r#"{"op":"open","id":"i","revision":1}"#);
    let push = format!(r#"{{"op":"push","handle":1,"text":{}}}"#, quote(SOURCE));
    let state = ok(bridge, &push);
    assert_eq!(state.get("status").unwrap().as_str(), Some("loading"));
    let state = ok(bridge, r#"{"op":"end","handle":1}"#);
    assert_eq!(state.get("status").unwrap().as_str(), Some("ready"));
}

#[test]
fn an_interface_runs_from_stream_to_event() {
    let bridge = &mut Bridge::default();
    ready(bridge);
    let changed = ok(bridge, r#"{"op":"input","handle":1,"node":"n","value":5}"#);
    assert_eq!(changed.to_compact(), r#"{"changed":["n"],"requests":[]}"#);
    assert_eq!(
        code(bridge, r#"{"op":"input","handle":1,"node":"n","value":50}"#),
        "invalid-value"
    );
    assert_eq!(
        code(bridge, r#"{"op":"press","handle":1,"node":"x"}"#),
        "unknown-node"
    );
    let outcome = ok(bridge, r#"{"op":"press","handle":1,"node":"go"}"#);
    assert_eq!(
        outcome.to_compact(),
        r#"{"changed":[],"requests":[{"action":"svc.run","params":{"count":5},"instance":"i","revision":1,"node":"go","sequence":1}]}"#
    );
}

#[test]
fn a_stored_document_opens_ready_and_accepts_no_more_input() {
    let bridge = &mut Bridge::default();
    ready(bridge);
    let document = ok(bridge, r#"{"op":"document","handle":1}"#);
    let open = format!(
        r#"{{"op":"open","id":"j","revision":1,"document":{}}}"#,
        document.to_compact()
    );
    let opened = ok(bridge, &open);
    let status = opened.get("state").unwrap().get("status").unwrap();
    assert_eq!(status.as_str(), Some("ready"));
    let first = ok(bridge, r#"{"op":"view","handle":1}"#);
    ok(bridge, r#"{"op":"push","handle":2,"text":"view { }"}"#);
    assert_eq!(ok(bridge, r#"{"op":"view","handle":2}"#), first);
}

#[test]
fn input_is_saved_and_restored() {
    let bridge = &mut Bridge::default();
    ok(bridge, r#"{"op":"open","id":"early","revision":1}"#);
    for command in [
        r#"{"op":"saveInput","handle":1}"#,
        r#"{"op":"restoreInput","handle":1,"saved":""}"#,
    ] {
        assert_eq!(code(bridge, command), "incomplete");
    }

    let bridge = &mut Bridge::default();
    ready(bridge);
    ok(bridge, r#"{"op":"input","handle":1,"node":"n","value":7}"#);
    let saved = ok(bridge, r#"{"op":"saveInput","handle":1}"#);
    ok(bridge, r#"{"op":"input","handle":1,"node":"n","value":3}"#);
    let restore = format!(
        r#"{{"op":"restoreInput","handle":1,"saved":{}}}"#,
        saved.to_compact()
    );
    assert_eq!(ok(bridge, &restore).to_compact(), r#"["n"]"#);
    assert_eq!(ok(bridge, &restore).to_compact(), "[]");
    assert_eq!(ok(bridge, r#"{"op":"saveInput","handle":1}"#), saved);
    let wrong = r#"{"op":"restoreInput","handle":1,"saved":"{}"}"#;
    assert_eq!(code(bridge, wrong), "unreadable");
    let missing = r#"{"op":"restoreInput","handle":1}"#;
    assert_eq!(code(bridge, missing), "invalid-command");
}

#[test]
fn a_failed_stream_keeps_its_last_valid_view() {
    let bridge = &mut Bridge::default();
    ok(
        bridge,
        r#"{"op":"open","id":"i","revision":1,"strict":true}"#,
    );
    let source = quote(r#"interface A version "1" { view { Text("Kept") Nope("x") } }"#);
    let state = ok(
        bridge,
        &format!(r#"{{"op":"push","handle":1,"text":{source}}}"#),
    );
    assert_eq!(state.get("status").unwrap().as_str(), Some("failed"));
    assert_eq!(
        ok(bridge, r#"{"op":"text","handle":1}"#),
        Json::Str("Kept\n".into())
    );
    assert_eq!(
        code(bridge, r#"{"op":"press","handle":1,"node":"$0"}"#),
        "incomplete"
    );
}

#[test]
fn hosts_can_limit_the_components() {
    let bridge = &mut Bridge::default();
    ok(
        bridge,
        r#"{"op":"open","id":"i","revision":1,"components":["Text"]}"#,
    );
    let source = quote(r#"interface A version "1" { view { Text("a") Heading("b") } }"#);
    ok(
        bridge,
        &format!(r#"{{"op":"push","handle":1,"text":{source}}}"#),
    );
    assert_eq!(
        ok(bridge, r#"{"op":"text","handle":1}"#),
        Json::Str("a\n[Heading is not available here] b\n".into())
    );
    assert_eq!(
        code(
            bridge,
            r#"{"op":"open","id":"i","revision":1,"components":["Txet"]}"#
        ),
        "invalid-command"
    );
}

#[test]
fn a_result_is_recorded_only_for_a_permitted_request() {
    let bridge = &mut Bridge::default();
    ok(bridge, r#"{"op":"broker.open"}"#);
    ok(
        bridge,
        r#"{"op":"broker.register","handle":1,"name":"svc.run","description":"Run it","effect":"write","params":[{"name":"count","type":"integer"}]}"#,
    );
    let submit = r#"{"op":"broker.submit","handle":1,"revision":1,"now":5,"request":{"action":"svc.run","params":{"count":5},"instance":"i","revision":1,"node":"go","sequence":1}}"#;
    assert_eq!(code(bridge, submit), "not-granted");
    ok(
        bridge,
        r#"{"op":"broker.grant","handle":1,"instance":"i","action":"svc.run","expiresAt":100}"#,
    );
    let preview = ok(bridge, submit);
    assert_eq!(preview.get("decision").unwrap().as_str(), Some("confirm"));
    assert_eq!(preview.get("description").unwrap().as_str(), Some("Run it"));

    let complete = r#"{"op":"broker.complete","handle":1,"instance":"i","sequence":1,"now":7,"result":"succeeded","value":true}"#;
    assert_eq!(code(bridge, complete), "unknown-request");
    let confirm =
        r#"{"op":"broker.confirm","handle":1,"instance":"i","sequence":1,"revision":1,"now":6}"#;
    let permit = ok(bridge, confirm);
    assert_eq!(permit.get("idempotencyKey").unwrap().as_str(), Some("i:1"));
    assert_eq!(code(bridge, confirm), "already-handled");
    ok(bridge, complete);
    assert_eq!(code(bridge, complete), "unknown-request");
    let again = ok(bridge, submit);
    assert_eq!(again.get("decision").unwrap().as_str(), Some("finished"));
}

#[test]
fn malformed_commands_are_refused() {
    let bridge = &mut Bridge::default();
    for command in [
        "",
        "[]",
        "{}",
        r#"{"op":1}"#,
        r#"{"op":"nope"}"#,
        r#"{"op":"view","handle":1}"#,
        r#"{"op":"view","handle":-1}"#,
        r#"{"op":"open"}"#,
        r#"{"op":"open","id":"","revision":1}"#,
        r#"{"op":"broker.submit","handle":9}"#,
    ] {
        assert_eq!(code(bridge, command), "invalid-command", "{command}");
    }
    assert!(bridge.call(b"\xff").contains("invalid-command"));
}

#[test]
fn a_reply_is_separated_and_a_guide_follows_the_host() {
    let bridge = &mut Bridge::default();
    assert_eq!(ok(bridge, r#"{"op":"reply.open"}"#).to_compact(), "1");
    let push = |text: &str| format!(r#"{{"op":"reply.push","handle":1,"text":{}}}"#, quote(text));
    assert_eq!(
        ok(bridge, &push("Hi\n```iui\nA")).to_compact(),
        r#"[{"text":"Hi\n"},{"start":true},{"source":"A"}]"#
    );
    assert_eq!(
        ok(bridge, r#"{"op":"reply.end","handle":1}"#).to_compact(),
        r#"[{"end":true}]"#
    );
    ok(bridge, r#"{"op":"reply.close","handle":1}"#);
    assert_eq!(code(bridge, &push("x")), "invalid-command");

    let guide = ok(
        bridge,
        r#"{"op":"guide","components":["Text","Button"],"actions":[{"name":"svc.run","description":"Run it",
            "effect":"write","params":[{"name":"count","type":"integer"}]}]}"#,
    );
    let guide = guide.as_str().unwrap();
    assert!(guide.contains(r#"`request("svc.run", count: integer)`: Run it"#));
    assert!(guide.contains("- `Text(text)`") && !guide.contains("- `Slider("));
    assert_eq!(
        code(bridge, r#"{"op":"guide","components":["Nope"]}"#),
        "invalid-command"
    );
}
