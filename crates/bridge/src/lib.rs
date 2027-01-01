//! JSON command interface to the InteractiveUI core.
//!
//! Every language binding needs the same operations. Offering them as one
//! function that takes and returns JSON keeps each binding small and lets all
//! of them share these tests. Commands come from the host, not from interface
//! documents; document text is only ever an argument.
//!
//! A command is an object with an `op`. A reply is `{"ok": ...}` or
//! `{"error": {"code": ..., "message": ...}}`.

use interactive_ui_core::broker::{
    ActionDef, Broker, Decision, Denial, Effect, Execution, Grant, Permit, Receipt, RequestId,
};
use interactive_ui_core::json::Json;
use interactive_ui_core::{
    guide, to_text, ActionRequest, Catalog, Compiler, Diagnostic, Document, Event, Instance,
    Limits, Recovery, RenderNode, ReplyPart, ReplyReader, SavedInputError, Type, Value,
    PROTOCOL_VERSION,
};
use std::collections::BTreeMap;

#[cfg(any(target_arch = "wasm32", feature = "c-api", test))]
mod exports;

/// Nesting allowed in a command. Documents are passed as text, so commands
/// themselves are shallow.
const COMMAND_DEPTH: usize = 16;

struct Failure {
    code: &'static str,
    message: String,
}

impl Failure {
    fn command(message: impl Into<String>) -> Self {
        Failure {
            code: "invalid-command",
            message: message.into(),
        }
    }
}

impl From<Denial> for Failure {
    fn from(denial: Denial) -> Self {
        Failure {
            code: denial.code(),
            message: denial.to_string(),
        }
    }
}

impl From<SavedInputError> for Failure {
    fn from(error: SavedInputError) -> Self {
        Failure {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

type Reply = Result<Json, Failure>;

fn object<const N: usize>(members: [(&str, Json); N]) -> Json {
    Json::Obj(members.map(|(k, v)| (k.to_owned(), v)).into())
}

fn text(s: &str) -> Json {
    Json::Str(s.into())
}

fn values(params: &BTreeMap<String, Value>) -> Json {
    Json::Obj(
        params
            .iter()
            .map(|(k, v)| (k.clone(), v.to_json()))
            .collect(),
    )
}

/// Typed access to a command's members.
struct Command<'a>(&'a Json);

impl<'a> Command<'a> {
    fn get(&self, key: &str) -> Result<&'a Json, Failure> {
        self.0
            .get(key)
            .ok_or_else(|| Failure::command(format!("`{key}` is missing")))
    }

    fn text(&self, key: &str) -> Result<&'a str, Failure> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| Failure::command(format!("`{key}` must be text")))
    }

    fn number(&self, key: &str) -> Result<u64, Failure> {
        match self.get(key)? {
            Json::Int(i) => u64::try_from(*i).ok(),
            _ => None,
        }
        .ok_or_else(|| Failure::command(format!("`{key}` must be a whole number from 0")))
    }

    /// False when absent.
    fn flag(&self, key: &str) -> Result<bool, Failure> {
        match self.0.get(key) {
            None => Ok(false),
            Some(Json::Bool(b)) => Ok(*b),
            Some(_) => Err(Failure::command(format!("`{key}` must be true or false"))),
        }
    }

    fn value(&self, key: &str) -> Result<Value, Failure> {
        Value::from_json(self.get(key)?)
            .ok_or_else(|| Failure::command(format!("`{key}` is not a usable value")))
    }

    fn values(&self, key: &str) -> Result<BTreeMap<String, Value>, Failure> {
        let bad = || Failure::command(format!("`{key}` must be an object of plain values"));
        self.get(key)?
            .as_obj()
            .ok_or_else(bad)?
            .iter()
            .map(|(k, v)| Some((k.clone(), Value::from_json(v)?)))
            .collect::<Option<_>>()
            .ok_or_else(bad)
    }

    fn request_id(&self) -> Result<RequestId, Failure> {
        Ok(RequestId {
            instance: self.text("instance")?.into(),
            sequence: self.number("sequence")?,
        })
    }
}

/// One interface, from its first streamed character to its last event.
struct Interface {
    compiler: Compiler,
    catalog: Catalog,
    limits: Limits,
    id: String,
    revision: u64,
    /// Present once the whole document has been accepted.
    running: Option<Instance>,
}

impl Interface {
    fn start(&self) -> Instance {
        Instance::new(
            self.compiler.document().clone(),
            self.catalog.clone(),
            self.limits.clone(),
            self.id.clone(),
            self.revision,
        )
    }

    fn view(&self) -> Vec<RenderNode> {
        match &self.running {
            Some(instance) => instance.render(),
            None => self.start().render(),
        }
    }

    fn status(&self) -> Json {
        let document = self.compiler.document();
        let status = match (&self.running, self.compiler.failure()) {
            (Some(_), _) => "ready",
            (None, Some(_)) => "failed",
            (None, None) => "loading",
        };
        let error = self
            .compiler
            .failure()
            .map_or(Json::Null, Diagnostic::to_json);
        object([
            ("status", text(status)),
            ("name", text(document.name())),
            ("version", text(document.version())),
            (
                "warnings",
                Json::Arr(
                    self.compiler
                        .warnings()
                        .iter()
                        .map(Diagnostic::to_json)
                        .collect(),
                ),
            ),
            ("error", error),
        ])
    }
}

/// A broker and the permits that are waiting for a result.
#[derive(Default)]
struct Gate {
    broker: Broker,
    permits: BTreeMap<RequestId, Permit>,
}

impl Gate {
    /// Keep the permit here and describe it to the host, so that a result can
    /// only be recorded for something that was actually permitted.
    fn issue(&mut self, permit: Permit) -> Json {
        let reply = object([
            ("decision", text("permitted")),
            ("instance", text(&permit.request().instance)),
            ("sequence", sequence(permit.request())),
            ("action", text(permit.action())),
            ("params", values(permit.params())),
            ("idempotencyKey", Json::Str(permit.idempotency_key())),
        ]);
        self.permits.insert(permit.request().clone(), permit);
        reply
    }
}

fn sequence(id: &RequestId) -> Json {
    Json::Int(i64::try_from(id.sequence).unwrap_or(i64::MAX))
}

fn receipt_json(receipt: &Receipt) -> Json {
    let (result, detail) = match &receipt.result {
        Execution::Succeeded(value) => ("succeeded", ("value", value.to_json())),
        Execution::Failed(reason) => ("failed", ("reason", text(reason))),
        Execution::Unknown(reason) => ("unknown", ("reason", text(reason))),
    };
    object([
        ("decision", text("finished")),
        ("instance", text(&receipt.request.instance)),
        ("sequence", sequence(&receipt.request)),
        ("action", text(&receipt.action)),
        ("result", text(result)),
        detail,
        (
            "finishedAt",
            Json::Int(i64::try_from(receipt.finished_at).unwrap_or(i64::MAX)),
        ),
    ])
}

fn request_json(request: &ActionRequest) -> Json {
    let number = |n: u64| Json::Int(i64::try_from(n).unwrap_or(i64::MAX));
    object([
        ("action", text(&request.action)),
        ("params", values(&request.params)),
        ("instance", text(&request.instance)),
        ("revision", number(request.revision)),
        ("node", text(&request.node)),
        ("sequence", number(request.sequence)),
    ])
}

/// Holds every open interface and broker of one host.
#[derive(Default)]
pub struct Bridge {
    interfaces: BTreeMap<u64, Interface>,
    gates: BTreeMap<u64, Gate>,
    replies: BTreeMap<u64, ReplyReader>,
    last_handle: u64,
}

impl Bridge {
    /// Run one UTF-8 JSON command and return the JSON reply.
    pub fn call(&mut self, command: &[u8]) -> String {
        let reply = std::str::from_utf8(command)
            .map_err(|_| Failure::command("the command is not UTF-8"))
            .and_then(|source| {
                Json::parse(source, COMMAND_DEPTH).map_err(|e| Failure::command(e.to_string()))
            })
            .and_then(|command| self.run(&Command(&command)));
        match reply {
            Ok(value) => object([("ok", value)]),
            Err(failure) => object([(
                "error",
                object([
                    ("code", text(failure.code)),
                    ("message", text(&failure.message)),
                ]),
            )]),
        }
        .to_compact()
    }

    fn next_handle(&mut self) -> (u64, Json) {
        self.last_handle += 1;
        let shown = Json::Int(i64::try_from(self.last_handle).unwrap_or(i64::MAX));
        (self.last_handle, shown)
    }

    fn run(&mut self, command: &Command<'_>) -> Reply {
        let op = command.text("op")?;
        if let Some(op) = op.strip_prefix("broker.") {
            return self.run_broker(op, command);
        }
        if let Some(op) = op.strip_prefix("reply.") {
            return self.run_reply(op, command);
        }
        match op {
            "about" => {
                return Ok(object([
                    ("version", text(env!("CARGO_PKG_VERSION"))),
                    ("protocol", text(PROTOCOL_VERSION)),
                    ("components", Catalog::standard().to_json()),
                ]))
            }
            "guide" => {
                let actions = match command.0.get("actions") {
                    None => Vec::new(),
                    Some(list) => list
                        .as_arr()
                        .ok_or_else(|| Failure::command("`actions` must be a list"))?
                        .iter()
                        .map(|action| action_def(&Command(action)))
                        .collect::<Result<_, _>>()?,
                };
                return Ok(Json::Str(guide(&catalog(command)?, &actions)));
            }
            "open" => return self.open(command),
            _ => {}
        }
        let handle = command.number("handle")?;
        if op == "close" {
            self.interfaces.remove(&handle);
            return Ok(Json::Null);
        }
        let interface = self
            .interfaces
            .get_mut(&handle)
            .ok_or_else(|| Failure::command("the interface is closed"))?;
        match op {
            // A rejected document is a normal state of the interface, reported
            // by its status, and not a failure of the command.
            "push" => {
                let _ = interface.compiler.push(command.text("text")?);
                interface.compiler.take_updates();
                Ok(interface.status())
            }
            "end" => {
                if interface.running.is_none() && interface.compiler.end().is_ok() {
                    interface.running = Some(interface.start());
                }
                interface.compiler.take_updates();
                Ok(interface.status())
            }
            "view" => Ok(Json::Arr(
                interface.view().iter().map(RenderNode::to_json).collect(),
            )),
            "text" => Ok(Json::Str(to_text(&interface.view()))),
            "document" => match &interface.running {
                Some(instance) => Ok(Json::Str(instance.document().to_json().to_pretty())),
                None => Err(Failure::command("the interface is not complete")),
            },
            "saveInput" => match &interface.running {
                Some(instance) => Ok(Json::Str(instance.save_input()?)),
                None => Err(SavedInputError::Incomplete.into()),
            },
            "restoreInput" => {
                let saved = command.text("saved")?;
                let instance = interface
                    .running
                    .as_mut()
                    .ok_or(SavedInputError::Incomplete)?;
                let changed = instance.restore_input(saved)?;
                Ok(Json::Arr(changed.iter().map(|c| text(c)).collect()))
            }
            "input" | "press" => {
                let node = command.text("node")?.to_owned();
                let event = if op == "press" {
                    Event::Press { node }
                } else {
                    Event::Input {
                        node,
                        value: command.value("value")?,
                    }
                };
                let result = match &mut interface.running {
                    Some(instance) => instance.dispatch(&event),
                    None => interface.start().dispatch(&event),
                };
                let outcome = result.map_err(|e| Failure {
                    code: e.code(),
                    message: e.to_string(),
                })?;
                Ok(object([
                    (
                        "changed",
                        Json::Arr(outcome.changed.iter().map(|c| text(c)).collect()),
                    ),
                    (
                        "requests",
                        Json::Arr(outcome.requests.iter().map(request_json).collect()),
                    ),
                ]))
            }
            _ => Err(Failure::command("unknown operation")),
        }
    }

    fn open(&mut self, command: &Command<'_>) -> Reply {
        let catalog = catalog(command)?;
        let id = command.text("id")?;
        if id.is_empty() || id.len() > 128 {
            return Err(Failure::command("`id` must have 1 to 128 bytes"));
        }
        let limits = Limits::default();
        let recovery = if command.flag("strict")? {
            Recovery::Strict
        } else {
            Recovery::Substitute
        };
        let mut interface = Interface {
            compiler: Compiler::new(catalog.clone(), limits.clone(), recovery),
            catalog,
            limits,
            id: id.into(),
            revision: command.number("revision")?,
            running: None,
        };
        if command.0.get("document").is_some() {
            let source = command.text("document")?;
            let document = Document::from_json(source, &interface.catalog, &interface.limits)
                .map_err(|d| Failure {
                    code: d.code.as_str(),
                    message: d.message,
                })?;
            interface.compiler = Compiler::finished(document, interface.catalog.clone());
            interface.running = Some(interface.start());
        }
        let status = interface.status();
        let (handle, shown) = self.next_handle();
        self.interfaces.insert(handle, interface);
        Ok(object([("handle", shown), ("state", status)]))
    }

    fn run_reply(&mut self, op: &str, command: &Command<'_>) -> Reply {
        if op == "open" {
            let (handle, shown) = self.next_handle();
            self.replies.insert(handle, ReplyReader::new());
            return Ok(shown);
        }
        let handle = command.number("handle")?;
        if op == "close" {
            self.replies.remove(&handle);
            return Ok(Json::Null);
        }
        let reader = self
            .replies
            .get_mut(&handle)
            .ok_or_else(|| Failure::command("the reply is closed"))?;
        let parts = match op {
            "push" => reader.push(command.text("text")?),
            "end" => reader.end(),
            _ => return Err(Failure::command("unknown operation")),
        };
        Ok(Json::Arr(
            parts
                .iter()
                .map(|part| match part {
                    ReplyPart::Text(s) => object([("text", text(s))]),
                    ReplyPart::Start => object([("start", Json::Bool(true))]),
                    ReplyPart::Source(s) => object([("source", text(s))]),
                    ReplyPart::End => object([("end", Json::Bool(true))]),
                })
                .collect(),
        ))
    }

    fn run_broker(&mut self, op: &str, command: &Command<'_>) -> Reply {
        if op == "open" {
            let (handle, shown) = self.next_handle();
            self.gates.insert(handle, Gate::default());
            return Ok(shown);
        }
        let handle = command.number("handle")?;
        if op == "close" {
            self.gates.remove(&handle);
            return Ok(Json::Null);
        }
        let gate = self
            .gates
            .get_mut(&handle)
            .ok_or_else(|| Failure::command("the broker is closed"))?;
        match op {
            "register" => gate.broker.register(action_def(command)?),
            "grant" => gate.broker.grant(Grant {
                instance: command.text("instance")?.into(),
                action: command.text("action")?.into(),
                expires_at: command.number("expiresAt")?,
                uses: match command.0.get("uses") {
                    None | Some(Json::Null) => None,
                    Some(_) => Some(
                        u32::try_from(command.number("uses")?)
                            .map_err(|_| Failure::command("`uses` is too large"))?,
                    ),
                },
            }),
            "revoke" => gate
                .broker
                .revoke(command.text("instance")?, command.text("action")?),
            "forget" => {
                let instance = command.text("instance")?;
                gate.broker.close_instance(instance);
                gate.permits.retain(|id, _| id.instance != instance);
            }
            "submit" => {
                let request = Command(command.get("request")?);
                let request = ActionRequest {
                    action: request.text("action")?.into(),
                    params: request.values("params")?,
                    instance: request.text("instance")?.into(),
                    revision: request.number("revision")?,
                    node: request.text("node")?.into(),
                    sequence: request.number("sequence")?,
                };
                let decision = gate.broker.submit(
                    request,
                    command.number("revision")?,
                    command.number("now")?,
                )?;
                return Ok(match decision {
                    Decision::Permitted(permit) => gate.issue(permit),
                    Decision::Finished(receipt) => receipt_json(&receipt),
                    Decision::NeedsConfirmation(preview) => object([
                        ("decision", text("confirm")),
                        ("instance", text(&preview.request.instance)),
                        ("sequence", sequence(&preview.request)),
                        ("action", text(&preview.action)),
                        ("description", text(&preview.description)),
                        ("effect", text(effect_name(preview.effect))),
                        ("params", values(&preview.params)),
                    ]),
                });
            }
            "confirm" => {
                let permit = gate.broker.confirm(
                    &command.request_id()?,
                    command.number("revision")?,
                    command.number("now")?,
                )?;
                return Ok(gate.issue(permit));
            }
            "decline" => gate.broker.decline(&command.request_id()?)?,
            "complete" => {
                let result = match command.text("result")? {
                    "succeeded" => Execution::Succeeded(command.value("value")?),
                    "failed" => Execution::Failed(command.text("reason")?.into()),
                    "unknown" => Execution::Unknown(command.text("reason")?.into()),
                    _ => return Err(Failure::command("`result` is not recognized")),
                };
                let now = command.number("now")?;
                let permit = gate
                    .permits
                    .remove(&command.request_id()?)
                    .ok_or(Denial::UnknownRequest)?;
                return Ok(receipt_json(&gate.broker.complete(permit, result, now)));
            }
            _ => return Err(Failure::command("unknown operation")),
        }
        Ok(Json::Null)
    }
}

/// The components this host can draw: all standard ones, or those it lists.
fn catalog(command: &Command<'_>) -> Result<Catalog, Failure> {
    let mut catalog = Catalog::standard();
    let Some(allowed) = command.0.get("components") else {
        return Ok(catalog);
    };
    let allowed: Vec<&str> = allowed
        .as_arr()
        .and_then(|a| a.iter().map(Json::as_str).collect::<Option<_>>())
        .ok_or_else(|| Failure::command("`components` must list component names"))?;
    if let Some(unknown) = allowed.iter().find(|name| catalog.get(name).is_none()) {
        return Err(Failure::command(format!(
            "`{unknown}` is not a known component"
        )));
    }
    let names: Vec<String> = catalog.iter().map(|c| c.name.clone()).collect();
    for name in names {
        if !allowed.contains(&name.as_str()) {
            catalog.remove(&name);
        }
    }
    Ok(catalog)
}

fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Read => "read",
        Effect::Write => "write",
        Effect::Destructive => "destructive",
    }
}

fn action_def(command: &Command<'_>) -> Result<ActionDef, Failure> {
    let effect = match command.text("effect")? {
        "read" => Effect::Read,
        "write" => Effect::Write,
        "destructive" => Effect::Destructive,
        _ => {
            return Err(Failure::command(
                "`effect` must be read, write or destructive",
            ))
        }
    };
    let mut action = ActionDef::new(command.text("name")?, command.text("description")?, effect);
    let params = command
        .get("params")?
        .as_arr()
        .ok_or_else(|| Failure::command("`params` must be a list"))?;
    for param in params {
        let param = Command(param);
        let ty = Type::from_name(param.text("type")?)
            .ok_or_else(|| Failure::command("unknown parameter type"))?;
        action = action.param(param.text("name")?, ty, !param.flag("optional")?);
    }
    if command.flag("withoutConfirmation")? {
        action = action.without_confirmation();
    }
    Ok(action)
}
