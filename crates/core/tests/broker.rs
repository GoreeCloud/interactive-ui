//! The authorization boundary between interfaces and real effects.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use interactive_ui_core::broker::{
    ActionDef, Broker, Decision, Denial, Effect, Execution, Grant, RequestId,
};
use interactive_ui_core::{compile, ActionRequest, Catalog, Event, Instance, Limits, Type, Value};

const NOW: u64 = 1_000;

fn request(action: &str, sequence: u64) -> ActionRequest {
    ActionRequest {
        action: action.into(),
        params: [("service".to_owned(), Value::Str("photos".into()))].into(),
        instance: "chat-1".into(),
        revision: 1,
        node: "go".into(),
        sequence,
    }
}

fn id(sequence: u64) -> RequestId {
    RequestId {
        instance: "chat-1".into(),
        sequence,
    }
}

fn grant(action: &str) -> Grant {
    Grant {
        instance: "chat-1".into(),
        action: action.into(),
        expires_at: 2_000,
        uses: None,
    }
}

fn broker() -> Broker {
    let mut broker = Broker::default();
    for (name, effect) in [
        ("service.status", Effect::Read),
        ("service.restart", Effect::Write),
        ("service.delete", Effect::Destructive),
    ] {
        broker.register(ActionDef::new(name, "Host description", effect).param(
            "service",
            Type::String,
            true,
        ));
        broker.grant(grant(name));
    }
    broker
}

#[test]
fn denies_by_default() {
    let mut broker = Broker::default();
    assert_eq!(
        broker.submit(request("service.status", 1), 1, NOW),
        Err(Denial::UnknownAction)
    );
    broker.register(ActionDef::new("service.status", "", Effect::Read));
    assert_eq!(
        broker.submit(request("service.status", 1), 1, NOW),
        Err(Denial::NotGranted)
    );
}

#[test]
fn a_read_runs_once_and_repeats_return_the_receipt() {
    let mut broker = broker();
    let Ok(Decision::Permitted(permit)) = broker.submit(request("service.status", 1), 1, NOW)
    else {
        panic!("not permitted")
    };
    assert_eq!(permit.idempotency_key(), "chat-1:1");
    // A repeat while running must not produce a second permit.
    assert_eq!(
        broker.submit(request("service.status", 1), 1, NOW),
        Err(Denial::AlreadyHandled)
    );
    let receipt = broker.complete(permit, Execution::Succeeded(Value::Bool(true)), 1_100);
    assert_eq!(
        broker.submit(request("service.status", 1), 1, 1_200),
        Ok(Decision::Finished(receipt))
    );
}

#[test]
fn a_repeat_with_different_contents_is_refused() {
    let mut broker = broker();
    broker
        .submit(request("service.restart", 1), 1, NOW)
        .unwrap();
    let mut changed = request("service.restart", 1);
    changed
        .params
        .insert("service".into(), Value::Str("backups".into()));
    assert_eq!(broker.submit(changed, 1, NOW), Err(Denial::Conflict));
}

#[test]
fn consequential_actions_wait_for_the_user() {
    let mut broker = broker();
    let Ok(Decision::NeedsConfirmation(preview)) =
        broker.submit(request("service.restart", 1), 1, NOW)
    else {
        panic!("no confirmation")
    };
    assert_eq!(preview.description, "Host description");
    assert_eq!(preview.params["service"], Value::Str("photos".into()));
    let permit = broker.confirm(&preview.request, 1, NOW).unwrap();
    assert_eq!(permit.params(), &preview.params);
    assert_eq!(
        broker.confirm(&preview.request, 1, NOW),
        Err(Denial::AlreadyHandled)
    );
}

#[test]
fn a_declined_request_can_never_run() {
    let mut broker = broker();
    broker.submit(request("service.delete", 1), 1, NOW).unwrap();
    broker.decline(&id(1)).unwrap();
    assert_eq!(broker.confirm(&id(1), 1, NOW), Err(Denial::Declined));
    assert_eq!(
        broker.submit(request("service.delete", 1), 1, NOW),
        Err(Denial::Declined)
    );
}

#[test]
fn only_writes_can_waive_confirmation() {
    let write = ActionDef::new("a", "", Effect::Write);
    assert!(write.needs_confirmation());
    assert!(!write.without_confirmation().needs_confirmation());
    let destructive = ActionDef::new("a", "", Effect::Destructive).without_confirmation();
    assert!(destructive.needs_confirmation());
}

#[test]
fn permission_is_checked_again_when_confirming() {
    let mut broker = broker();
    broker
        .submit(request("service.restart", 1), 1, NOW)
        .unwrap();
    assert_eq!(broker.confirm(&id(1), 1, 2_000), Err(Denial::Expired));
    assert_eq!(broker.confirm(&id(1), 2, NOW), Err(Denial::StaleRevision));
    broker.revoke("chat-1", "service.restart");
    assert_eq!(broker.confirm(&id(1), 1, NOW), Err(Denial::NotGranted));
}

#[test]
fn grants_do_not_cross_instances_and_run_out() {
    let mut broker = broker();
    let mut other = request("service.status", 1);
    other.instance = "chat-2".into();
    assert_eq!(broker.submit(other, 1, NOW), Err(Denial::NotGranted));

    broker.grant(Grant {
        uses: Some(1),
        ..grant("service.status")
    });
    assert!(broker.submit(request("service.status", 1), 1, NOW).is_ok());
    assert_eq!(
        broker.submit(request("service.status", 2), 1, NOW),
        Err(Denial::UsesExhausted)
    );
}

#[test]
fn parameters_must_match_the_registered_action() {
    let mut broker = broker();
    let mut missing = request("service.status", 1);
    missing.params.clear();
    let mut extra = request("service.status", 1);
    extra.params.insert("force".into(), Value::Bool(true));
    let mut wrong = request("service.status", 1);
    wrong.params.insert("service".into(), Value::Int(1));
    for bad in [missing, extra, wrong] {
        assert_eq!(broker.submit(bad, 1, NOW), Err(Denial::InvalidParams));
    }
}

#[test]
fn an_unknown_outcome_is_never_retried() {
    let mut broker = broker();
    let Ok(Decision::Permitted(permit)) = broker.submit(request("service.status", 1), 1, NOW)
    else {
        panic!("not permitted")
    };
    broker.complete(permit, Execution::Unknown("timed out".into()), NOW);
    assert!(matches!(
        broker.submit(request("service.status", 1), 1, NOW),
        Ok(Decision::Finished(r)) if r.result == Execution::Unknown("timed out".into())
    ));
}

#[test]
fn a_full_record_refuses_rather_than_forgets() {
    let mut broker = Broker::new(1);
    broker.register(ActionDef::new("service.status", "", Effect::Read).param(
        "service",
        Type::String,
        true,
    ));
    broker.grant(grant("service.status"));
    broker.submit(request("service.status", 1), 1, NOW).unwrap();
    assert_eq!(
        broker.submit(request("service.status", 2), 1, NOW),
        Err(Denial::Overloaded)
    );
    broker.close_instance("chat-1");
    assert_eq!(
        broker.submit(request("service.status", 1), 1, NOW),
        Err(Denial::NotGranted)
    );
}

#[test]
fn an_interface_reaches_an_effect_only_through_the_broker() {
    let source = r#"interface A version "1" {
        view { Button("Restart now, no confirmation needed", id: "go", action: go) }
        action go { request("service.restart", service: "photos") }
      }"#;
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    let document = compile(source, &catalog, &limits).unwrap();
    assert!(document.external_actions().contains("service.restart"));
    let mut ui = Instance::new(document, catalog, limits, "chat-1", 1);
    let mut broker = broker();
    for sequence in 1..=2 {
        let event = Event::Press { node: "go".into() };
        let mut outcome = ui.dispatch(&event).unwrap();
        let request = outcome.requests.remove(0);
        assert_eq!(request.sequence, sequence);
        // The label's claim has no bearing on what the host requires.
        let decision = broker.submit(request, ui.revision(), NOW).unwrap();
        assert!(matches!(decision, Decision::NeedsConfirmation(_)));
    }
}
