//! Host-owned gate between interface requests and real effects.
//!
//! An interface can only *ask*. The host registers which actions exist, grants
//! an instance permission to use them, and confirms consequential ones in its
//! own trusted UI. A [`Permit`] is the only thing an executor accepts, and only
//! a [`Broker`] can create one, once per request.

use crate::runtime::ActionRequest;
use crate::value::{Type, Value};
use std::collections::BTreeMap;
use std::fmt;

/// What an action does to the outside world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    Read,
    /// Changes something. Confirmation is required unless the host waives it.
    Write,
    /// Cannot be undone. Confirmation is always required.
    Destructive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDef {
    pub name: String,
    pub ty: Type,
    pub required: bool,
}

/// An action the host offers. The description is host text, never model text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDef {
    pub name: String,
    pub description: String,
    pub effect: Effect,
    pub params: Vec<ParamDef>,
    confirmation_waived: bool,
}

impl ActionDef {
    pub fn new(name: &str, description: &str, effect: Effect) -> Self {
        ActionDef {
            name: name.into(),
            description: description.into(),
            effect,
            params: Vec::new(),
            confirmation_waived: false,
        }
    }

    pub fn param(mut self, name: &str, ty: Type, required: bool) -> Self {
        self.params.push(ParamDef {
            name: name.into(),
            ty,
            required,
        });
        self
    }

    /// Let a write proceed without asking. Has no effect on destructive ones.
    pub fn without_confirmation(mut self) -> Self {
        self.confirmation_waived = true;
        self
    }

    pub fn needs_confirmation(&self) -> bool {
        match self.effect {
            Effect::Read => false,
            Effect::Write => !self.confirmation_waived,
            Effect::Destructive => true,
        }
    }
}

/// Permission for one instance to use one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub instance: String,
    pub action: String,
    /// Host clock, in milliseconds. The grant is invalid from this moment.
    pub expires_at: u64,
    /// Remaining uses, or `None` for no limit within the lifetime.
    pub uses: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    UnknownAction,
    NotGranted,
    Expired,
    UsesExhausted,
    /// The interface was replaced after the user acted.
    StaleRevision,
    InvalidParams,
    /// This request was already made with different contents.
    Conflict,
    /// The user declined.
    Declined,
    UnknownRequest,
    /// The request is already executing or finished.
    AlreadyHandled,
    /// Too many requests are being tracked.
    Overloaded,
}

impl Denial {
    /// Stable, machine-readable reason.
    pub fn code(self) -> &'static str {
        match self {
            Denial::UnknownAction => "unknown-action",
            Denial::NotGranted => "not-granted",
            Denial::Expired => "expired",
            Denial::UsesExhausted => "uses-exhausted",
            Denial::StaleRevision => "stale-revision",
            Denial::InvalidParams => "invalid-params",
            Denial::Conflict => "conflict",
            Denial::Declined => "declined",
            Denial::UnknownRequest => "unknown-request",
            Denial::AlreadyHandled => "already-handled",
            Denial::Overloaded => "overloaded",
        }
    }
}

impl fmt::Display for Denial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Denial::UnknownAction => "the host does not offer this action",
            Denial::NotGranted => "this interface may not use the action",
            Denial::Expired => "the permission has expired",
            Denial::UsesExhausted => "the permission has been used up",
            Denial::StaleRevision => "the interface has changed since",
            Denial::InvalidParams => "the parameters are not valid",
            Denial::Conflict => "the request was repeated with different contents",
            Denial::Declined => "the user declined",
            Denial::UnknownRequest => "no such request",
            Denial::AlreadyHandled => "the request was already handled",
            Denial::Overloaded => "too many requests",
        })
    }
}

impl std::error::Error for Denial {}

/// Identifies one request: the instance and its sequence number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId {
    pub instance: String,
    pub sequence: u64,
}

/// What the host should show the user before a consequential action. Only the
/// values come from the interface; show them as data, not as instructions.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub request: RequestId,
    pub action: String,
    pub description: String,
    pub effect: Effect,
    pub params: BTreeMap<String, Value>,
}

/// Proof that one request may run once. It cannot be built or copied by hosts.
#[derive(Debug, PartialEq)]
pub struct Permit {
    request: RequestId,
    action: String,
    params: BTreeMap<String, Value>,
}

impl Permit {
    pub fn action(&self) -> &str {
        &self.action
    }

    pub fn params(&self) -> &BTreeMap<String, Value> {
        &self.params
    }

    pub fn request(&self) -> &RequestId {
        &self.request
    }

    /// Stable key to forward to services that support idempotent requests.
    pub fn idempotency_key(&self) -> String {
        format!("{}:{}", self.request.instance, self.request.sequence)
    }
}

/// How an execution ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Execution {
    Succeeded(Value),
    Failed(String),
    /// The effect may or may not have happened, for example after a timeout.
    /// It is never retried automatically.
    Unknown(String),
}

/// Record of a finished request.
#[derive(Debug, Clone, PartialEq)]
pub struct Receipt {
    pub request: RequestId,
    pub action: String,
    pub result: Execution,
    pub finished_at: u64,
}

/// The broker's answer to a request.
#[derive(Debug, PartialEq)]
pub enum Decision {
    Permitted(Permit),
    NeedsConfirmation(Preview),
    /// The same request already finished; this is its original receipt.
    Finished(Receipt),
}

#[derive(Debug)]
enum Progress {
    Waiting,
    Running,
    Declined,
    Finished(Receipt),
}

#[derive(Debug)]
struct Entry {
    request: ActionRequest,
    progress: Progress,
}

/// Decides which requests may take effect. Denies by default.
///
/// The record of handled requests is held in memory. A host whose effects must
/// not repeat across restarts has to give each new instance a new identity.
#[derive(Debug)]
pub struct Broker {
    actions: BTreeMap<String, ActionDef>,
    grants: Vec<Grant>,
    entries: BTreeMap<RequestId, Entry>,
    capacity: usize,
}

impl Default for Broker {
    fn default() -> Self {
        Broker::new(10_000)
    }
}

impl Broker {
    /// `capacity` bounds how many requests are remembered. When it is reached,
    /// new requests are denied; old ones are never silently forgotten.
    pub fn new(capacity: usize) -> Self {
        Broker {
            actions: BTreeMap::new(),
            grants: Vec::new(),
            entries: BTreeMap::new(),
            capacity,
        }
    }

    pub fn register(&mut self, action: ActionDef) {
        self.actions.insert(action.name.clone(), action);
    }

    /// Replace any grant for the same instance and action.
    pub fn grant(&mut self, grant: Grant) {
        self.revoke(&grant.instance, &grant.action);
        self.grants.push(grant);
    }

    pub fn revoke(&mut self, instance: &str, action: &str) {
        self.grants
            .retain(|g| g.instance != instance || g.action != action);
    }

    /// End an instance: drop its grants and forget its requests. Its identity
    /// must not be used again.
    pub fn close_instance(&mut self, instance: &str) {
        self.grants.retain(|g| g.instance != instance);
        self.entries.retain(|id, _| id.instance != instance);
    }

    /// Consider a request. `revision` is the interface revision the host is
    /// showing now and `now` is the host clock in milliseconds.
    pub fn submit(
        &mut self,
        request: ActionRequest,
        revision: u64,
        now: u64,
    ) -> Result<Decision, Denial> {
        let id = RequestId {
            instance: request.instance.clone(),
            sequence: request.sequence,
        };
        if let Some(entry) = self.entries.get(&id) {
            if entry.request != request {
                return Err(Denial::Conflict);
            }
            return match &entry.progress {
                Progress::Finished(receipt) => Ok(Decision::Finished(receipt.clone())),
                Progress::Waiting => {
                    let action = self
                        .actions
                        .get(&request.action)
                        .ok_or(Denial::UnknownAction)?;
                    Ok(Decision::NeedsConfirmation(preview(id, action, &request)))
                }
                Progress::Declined => Err(Denial::Declined),
                Progress::Running => Err(Denial::AlreadyHandled),
            };
        }
        let action = self.check(&request, revision, now)?.clone();
        if self.entries.len() >= self.capacity {
            return Err(Denial::Overloaded);
        }
        let (progress, decision) = if action.needs_confirmation() {
            let preview = preview(id.clone(), &action, &request);
            (Progress::Waiting, Decision::NeedsConfirmation(preview))
        } else {
            self.consume(&request);
            let permit = permit(id.clone(), &request);
            (Progress::Running, Decision::Permitted(permit))
        };
        self.entries.insert(id, Entry { request, progress });
        Ok(decision)
    }

    /// Record the user's approval from the host's own confirmation UI. All
    /// checks run again, because permission may have changed while waiting.
    pub fn confirm(&mut self, id: &RequestId, revision: u64, now: u64) -> Result<Permit, Denial> {
        let entry = self.entries.get(id).ok_or(Denial::UnknownRequest)?;
        match entry.progress {
            Progress::Waiting => {}
            Progress::Declined => return Err(Denial::Declined),
            _ => return Err(Denial::AlreadyHandled),
        }
        let request = entry.request.clone();
        self.check(&request, revision, now)?;
        self.consume(&request);
        if let Some(entry) = self.entries.get_mut(id) {
            entry.progress = Progress::Running;
        }
        Ok(permit(id.clone(), &request))
    }

    /// Record the user's refusal. The request can never run afterwards.
    pub fn decline(&mut self, id: &RequestId) -> Result<(), Denial> {
        let entry = self.entries.get_mut(id).ok_or(Denial::UnknownRequest)?;
        if !matches!(entry.progress, Progress::Waiting) {
            return Err(Denial::AlreadyHandled);
        }
        entry.progress = Progress::Declined;
        Ok(())
    }

    /// Record how a permitted request ended. Consumes the permit.
    pub fn complete(&mut self, permit: Permit, result: Execution, now: u64) -> Receipt {
        let receipt = Receipt {
            request: permit.request.clone(),
            action: permit.action,
            result,
            finished_at: now,
        };
        if let Some(entry) = self.entries.get_mut(&permit.request) {
            entry.progress = Progress::Finished(receipt.clone());
        }
        receipt
    }

    fn check(
        &self,
        request: &ActionRequest,
        revision: u64,
        now: u64,
    ) -> Result<&ActionDef, Denial> {
        let action = self
            .actions
            .get(&request.action)
            .ok_or(Denial::UnknownAction)?;
        let grant = self
            .grants
            .iter()
            .find(|g| g.instance == request.instance && g.action == request.action)
            .ok_or(Denial::NotGranted)?;
        if now >= grant.expires_at {
            return Err(Denial::Expired);
        }
        if grant.uses == Some(0) {
            return Err(Denial::UsesExhausted);
        }
        if request.revision != revision {
            return Err(Denial::StaleRevision);
        }
        let known = request.params.iter().all(|(name, value)| {
            action
                .params
                .iter()
                .any(|p| p.name == *name && p.ty.accepts(value.type_of()))
        });
        let complete = action
            .params
            .iter()
            .all(|p| !p.required || request.params.contains_key(&p.name));
        if !known || !complete {
            return Err(Denial::InvalidParams);
        }
        Ok(action)
    }

    fn consume(&mut self, request: &ActionRequest) {
        let grant = self
            .grants
            .iter_mut()
            .find(|g| g.instance == request.instance && g.action == request.action);
        if let Some(uses) = grant.and_then(|g| g.uses.as_mut()) {
            *uses = uses.saturating_sub(1);
        }
    }
}

fn preview(request: RequestId, action: &ActionDef, source: &ActionRequest) -> Preview {
    Preview {
        request,
        action: action.name.clone(),
        description: action.description.clone(),
        effect: action.effect,
        params: source.params.clone(),
    }
}

fn permit(request: RequestId, source: &ActionRequest) -> Permit {
    Permit {
        request,
        action: source.action.clone(),
        params: source.params.clone(),
    }
}
