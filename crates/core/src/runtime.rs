//! Live interface instances: state, events and resolved rendering.
//!
//! Everything here is local and deterministic. The only way an interface can
//! reach beyond its own state is an [`ActionRequest`], which is inert data
//! until a host-owned [`crate::broker::Broker`] accepts it.

use crate::catalog::{Binding, Catalog, ComponentDef, ELSE, WHEN};
use crate::diagnostic::check_text;
use crate::document::{Document, Node, Statement};
use crate::expr::{Budget, EvalError, Expr};
use crate::json::Json;
use crate::limits::Limits;
use crate::saved::{self, SavedInputError};
use crate::value::{Type, Value};
use std::collections::BTreeMap;
use std::fmt;

/// Something the user did, identified by component id.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Input { node: String, value: Value },
    Press { node: String },
}

/// Why an event was refused. State is unchanged whenever one is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventError {
    /// The interface is a preview of input that is still arriving.
    Incomplete,
    /// No visible component has this id.
    UnknownNode,
    Disabled,
    /// The component does not support this kind of event.
    NotSupported,
    InvalidValue(&'static str),
    Failed(EvalError),
}

impl EventError {
    /// Stable, machine-readable reason.
    pub fn code(&self) -> &'static str {
        match self {
            EventError::Incomplete => "incomplete",
            EventError::UnknownNode => "unknown-node",
            EventError::Disabled => "disabled",
            EventError::NotSupported => "not-supported",
            EventError::InvalidValue(_) => "invalid-value",
            EventError::Failed(_) => "failed",
        }
    }
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EventError::Incomplete => f.write_str("the interface is still loading"),
            EventError::UnknownNode => f.write_str("no visible component has this id"),
            EventError::Disabled => f.write_str("the component is disabled"),
            EventError::NotSupported => f.write_str("the component does not support this event"),
            EventError::InvalidValue(why) => write!(f, "invalid value: {why}"),
            EventError::Failed(e) => write!(f, "the action could not run: {e}"),
        }
    }
}

impl std::error::Error for EventError {}

/// A request for something outside the interface. It carries no authority.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionRequest {
    pub action: String,
    pub params: BTreeMap<String, Value>,
    /// Host-assigned identity of the instance that asked.
    pub instance: String,
    /// Interface revision the user was looking at.
    pub revision: u64,
    /// Component the user operated.
    pub node: String,
    /// Position in the instance's request sequence. Together with `instance`
    /// this identifies the request, so repeating it cannot repeat the effect.
    pub sequence: u64,
}

/// The accepted result of one event.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    /// State variables whose value changed.
    pub changed: Vec<String>,
    pub requests: Vec<ActionRequest>,
}

/// A component with every property evaluated, ready for a host to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderNode {
    pub id: String,
    pub component: String,
    pub role: String,
    pub props: BTreeMap<String, Value>,
    /// Properties that have no value, with the reason to show instead.
    pub unavailable: BTreeMap<String, EvalError>,
    /// Current value of the bound state variable.
    pub value: Option<Value>,
    /// Type of the bound state variable, so that a host can offer only whole
    /// numbers for an integer.
    pub value_type: Option<Type>,
    /// Whether the host may let the user operate this component.
    pub enabled: bool,
    pub children: Vec<RenderNode>,
}

impl RenderNode {
    pub fn to_json(&self) -> Json {
        let mut members = vec![
            ("id".into(), Json::Str(self.id.clone())),
            ("component".into(), Json::Str(self.component.clone())),
            ("role".into(), Json::Str(self.role.clone())),
            (
                "props".into(),
                Json::Obj(
                    self.props
                        .iter()
                        .map(|(k, v)| (k.clone(), v.to_json()))
                        .collect(),
                ),
            ),
        ];
        if !self.unavailable.is_empty() {
            let reasons = self
                .unavailable
                .iter()
                .map(|(k, e)| (k.clone(), Json::Str(e.to_string())));
            members.push(("unavailable".into(), Json::Obj(reasons.collect())));
        }
        if let Some(value) = &self.value {
            members.push(("value".into(), value.to_json()));
        }
        if let Some(ty) = self.value_type {
            members.push(("valueType".into(), Json::Str(ty.name().into())));
        }
        members.push(("enabled".into(), Json::Bool(self.enabled)));
        if !self.children.is_empty() {
            members.push((
                "children".into(),
                Json::Arr(self.children.iter().map(RenderNode::to_json).collect()),
            ));
        }
        Json::Obj(members)
    }
}

type Store = BTreeMap<String, Value>;
type Derived = BTreeMap<String, Result<Value, EvalError>>;

/// A running interface.
#[derive(Debug, Clone)]
pub struct Instance {
    document: Document,
    catalog: Catalog,
    limits: Limits,
    id: String,
    revision: u64,
    state: Store,
    derived: Derived,
    sequence: u64,
}

impl Instance {
    /// Start an interface. `id` and `revision` are chosen by the host; the
    /// interface itself can neither read nor influence them. An incomplete
    /// document renders but refuses every event.
    pub fn new(
        document: Document,
        catalog: Catalog,
        limits: Limits,
        id: impl Into<String>,
        revision: u64,
    ) -> Self {
        let state = document
            .state()
            .iter()
            .map(|s| (s.name.clone(), s.initial.clone()))
            .collect();
        let mut instance = Instance {
            document,
            catalog,
            limits,
            id: id.into(),
            revision,
            state,
            derived: Derived::new(),
            sequence: 0,
        };
        instance.derived = instance.derive(&instance.state);
        instance
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The current value of a state variable.
    pub fn state(&self, name: &str) -> Option<&Value> {
        self.state.get(name)
    }

    /// The current value of a computed value, or why it has none.
    pub fn computed(&self, name: &str) -> Option<&Result<Value, EvalError>> {
        self.derived.get(name)
    }

    /// What the user changed, as text to keep and later give to
    /// [`restore_input`](Self::restore_input). It contains what the user
    /// wrote, so store it as carefully as the conversation it belongs to.
    pub fn save_input(&self) -> Result<String, SavedInputError> {
        saved::write(&self.document, &self.state, &self.limits)
    }

    /// Put saved input back. Everything the text does not mention returns to
    /// its start. Either all of it is accepted or nothing changes.
    ///
    /// The instance keeps its own identity, so nothing that was permitted or
    /// requested before is taken over. Returns the variables that changed.
    pub fn restore_input(&mut self, saved: &str) -> Result<Vec<String>, SavedInputError> {
        let next = saved::read(&self.document, saved, &self.limits)?;
        let changed = self.changes(&next);
        self.derived = self.derive(&next);
        self.state = next;
        Ok(changed)
    }

    /// State variables that differ in `next`.
    fn changes(&self, next: &Store) -> Vec<String> {
        next.iter()
            .filter(|(name, value)| self.state.get(*name) != Some(value))
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn derive(&self, state: &Store) -> Derived {
        let mut budget = Budget::new(&self.limits);
        let mut derived = Derived::new();
        for item in self.document.computed() {
            let value = evaluate(&item.expr, state, &derived, &mut budget)
                .and_then(|v| v.coerce(item.ty).ok_or(EvalError::WrongType));
            derived.insert(item.name.clone(), value);
        }
        derived
    }

    /// Apply one user event. Either all of its effects happen or none do.
    pub fn dispatch(&mut self, event: &Event) -> Result<Outcome, EventError> {
        if !self.document.is_complete() {
            return Err(EventError::Incomplete);
        }
        let mut budget = Budget::new(&self.limits);
        let id = match event {
            Event::Input { node, .. } | Event::Press { node } => node,
        };
        let node = self
            .find_visible(self.document.view(), id, &mut budget)
            .ok_or(EventError::UnknownNode)?;
        let def = self
            .catalog
            .get(&node.component)
            .ok_or(EventError::NotSupported)?;
        if !self.is_enabled(node, def, &mut budget) {
            return Err(if def.is_interactive() {
                EventError::Disabled
            } else {
                EventError::NotSupported
            });
        }
        let mut next = self.state.clone();
        let mut requests = Vec::new();
        match event {
            Event::Input { value, .. } => {
                let (Some(binding), Some(target)) = (def.binding, &node.bind) else {
                    return Err(EventError::NotSupported);
                };
                let value = self.check_input(node, binding, target, value, &mut budget)?;
                next.insert(target.clone(), value);
            }
            Event::Press { .. } => {
                let action = node.action.as_ref().ok_or(EventError::NotSupported)?;
                self.run(action, node, &mut next, &mut requests, &mut budget)
                    .map_err(EventError::Failed)?;
            }
        }
        let changed = self.changes(&next);
        self.sequence += requests.len() as u64;
        self.derived = self.derive(&next);
        self.state = next;
        Ok(Outcome { changed, requests })
    }

    fn run(
        &self,
        action: &str,
        node: &Node,
        state: &mut Store,
        requests: &mut Vec<ActionRequest>,
        budget: &mut Budget,
    ) -> Result<(), EvalError> {
        let action = self
            .document
            .actions()
            .iter()
            .find(|a| a.name == action)
            .ok_or(EvalError::Unavailable)?;
        // Later statements see the effect of earlier ones, including on
        // computed values, which are refreshed only when something changed.
        let mut derived = self.derived.clone();
        let mut stale = false;
        for statement in &action.statements {
            if stale && !matches!(statement, Statement::Reset { .. }) {
                budget.spend(self.document.computed().len())?;
                derived = self.derive(state);
                stale = false;
            }
            match statement {
                Statement::Set { name, expr } => {
                    let ty = self.type_of(name).ok_or(EvalError::Unavailable)?;
                    let value = evaluate(expr, state, &derived, budget)?
                        .coerce(ty)
                        .ok_or(EvalError::WrongType)?;
                    state.insert(name.clone(), value);
                    stale = true;
                }
                Statement::Reset { names } => {
                    for decl in self.document.state() {
                        if names.is_empty() || names.contains(&decl.name) {
                            state.insert(decl.name.clone(), decl.initial.clone());
                        }
                    }
                    stale = true;
                }
                Statement::Request { action, params } => {
                    let params = params
                        .iter()
                        .map(|(k, e)| Ok((k.clone(), evaluate(e, state, &derived, budget)?)))
                        .collect::<Result<_, EvalError>>()?;
                    requests.push(ActionRequest {
                        action: action.clone(),
                        params,
                        instance: self.id.clone(),
                        revision: self.revision,
                        node: node.id.clone(),
                        sequence: self.sequence + requests.len() as u64 + 1,
                    });
                }
            }
        }
        Ok(())
    }

    fn type_of(&self, name: &str) -> Option<Type> {
        self.document
            .state()
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.ty)
    }

    fn prop(&self, node: &Node, name: &str, budget: &mut Budget) -> Option<Value> {
        let expr = node.props.get(name)?;
        evaluate(expr, &self.state, &self.derived, budget).ok()
    }

    /// Fails closed: a `disabled` expression without a value disables.
    fn is_enabled(&self, node: &Node, def: &ComponentDef, budget: &mut Budget) -> bool {
        self.document.is_complete()
            && def.is_interactive()
            && (!node.props.contains_key("disabled")
                || self.prop(node, "disabled", budget) == Some(Value::Bool(false)))
    }

    fn check_input(
        &self,
        node: &Node,
        binding: Binding,
        target: &str,
        value: &Value,
        budget: &mut Budget,
    ) -> Result<Value, EventError> {
        let ty = self.type_of(target).ok_or(EventError::NotSupported)?;
        let value = value
            .clone()
            .coerce(ty)
            .ok_or(EventError::InvalidValue("wrong type"))?;
        match binding {
            Binding::Boolean => {}
            Binding::Numeric => {
                let number = value
                    .as_f64()
                    .filter(|n| n.is_finite())
                    .ok_or(EventError::InvalidValue("not a number"))?;
                if let Value::Int(i) = value {
                    if i.unsigned_abs() > crate::value::MAX_SAFE_INTEGER as u64 {
                        return Err(EventError::InvalidValue("out of range"));
                    }
                }
                for (name, too_far) in [
                    ("min", (|n, bound| n < bound) as fn(f64, f64) -> bool),
                    ("max", |n, bound| n > bound),
                ] {
                    if !node.props.contains_key(name) {
                        continue;
                    }
                    let bound = self
                        .prop(node, name, budget)
                        .and_then(|b| b.as_f64())
                        .ok_or(EventError::InvalidValue("the allowed range is unavailable"))?;
                    if too_far(number, bound) {
                        return Err(EventError::InvalidValue("out of range"));
                    }
                }
            }
            Binding::Text => {
                let Value::Str(text) = &value else {
                    return Err(EventError::InvalidValue("not text"));
                };
                let mut max = self.limits.string_bytes;
                if node.props.contains_key("maxLength") {
                    max = match self.prop(node, "maxLength", budget) {
                        Some(Value::Int(n)) => max.min(usize::try_from(n).unwrap_or(0)),
                        _ => 0,
                    };
                }
                if text.len() > self.limits.string_bytes || text.chars().count() > max {
                    return Err(EventError::InvalidValue("too long"));
                }
                check_text(text)
                    .map_err(|_| EventError::InvalidValue("contains unsafe characters"))?;
            }
            Binding::Option => {
                let offered = match self.prop(node, "options", budget) {
                    Some(Value::List(options)) => options
                        .into_iter()
                        .any(|o| o.coerce(ty).as_ref() == Some(&value)),
                    _ => false,
                };
                if !offered {
                    return Err(EventError::InvalidValue("not one of the options"));
                }
            }
        }
        Ok(value)
    }

    /// Children of `nodes` that conditions currently allow to be shown.
    fn visible<'a>(&self, nodes: &'a [Node], budget: &mut Budget) -> Vec<&'a Node> {
        let mut shown = Vec::new();
        let mut last_condition = None;
        for node in nodes {
            let show = match node.component.as_str() {
                WHEN => {
                    last_condition = self.prop(node, "condition", budget);
                    last_condition == Some(Value::Bool(true))
                }
                // A condition without a value shows neither branch.
                ELSE => last_condition == Some(Value::Bool(false)),
                _ => true,
            };
            if show {
                shown.push(node);
            }
        }
        shown
    }

    fn find_visible<'a>(
        &self,
        nodes: &'a [Node],
        id: &str,
        budget: &mut Budget,
    ) -> Option<&'a Node> {
        for node in self.visible(nodes, budget) {
            if node.id == id {
                return Some(node);
            }
            if let Some(found) = self.find_visible(&node.children, id, budget) {
                return Some(found);
            }
        }
        None
    }

    /// Resolve the current view. This never fails: a property that cannot be
    /// calculated is reported as unavailable and everything else still shows.
    pub fn render(&self) -> Vec<RenderNode> {
        let mut budget = Budget::new(&self.limits);
        self.render_nodes(self.document.view(), &mut budget)
    }

    fn render_nodes(&self, nodes: &[Node], budget: &mut Budget) -> Vec<RenderNode> {
        self.visible(nodes, budget)
            .into_iter()
            .map(|node| {
                let mut props = BTreeMap::new();
                let mut unavailable = BTreeMap::new();
                for (name, expr) in &node.props {
                    match evaluate(expr, &self.state, &self.derived, budget) {
                        Ok(value) => drop(props.insert(name.clone(), value)),
                        Err(error) => drop(unavailable.insert(name.clone(), error)),
                    }
                }
                let def = self.catalog.get(&node.component);
                RenderNode {
                    id: node.id.clone(),
                    component: node.component.clone(),
                    role: def.map_or_else(|| "note".into(), |d| d.role.clone()),
                    props,
                    unavailable,
                    value: node.bind.as_ref().and_then(|b| self.state.get(b)).cloned(),
                    value_type: node.bind.as_ref().and_then(|b| self.type_of(b)),
                    enabled: def.is_some_and(|d| self.is_enabled(node, d, budget)),
                    children: self.render_nodes(&node.children, budget),
                }
            })
            .collect()
    }
}

fn evaluate(
    expr: &Expr,
    state: &Store,
    derived: &Derived,
    budget: &mut Budget,
) -> Result<Value, EvalError> {
    let lookup = |name: &str| match (state.get(name), derived.get(name)) {
        (Some(value), _) => Ok(value.clone()),
        // A value that depends on a missing one reports the original reason.
        (None, Some(derived)) => derived.clone(),
        _ => Err(EvalError::Unavailable),
    };
    expr.eval(&lookup, budget)
}
