//! The validated interface document and the builder that enforces its rules.
//!
//! Both input forms, the authoring language and canonical JSON, are turned
//! into a [`Document`] by the same [`Builder`]. A `Document` therefore cannot
//! exist without having passed every check, whichever way it arrived.

use crate::catalog::{Catalog, PropType, ELSE, UNSUPPORTED, WHEN};
use crate::diagnostic::{Code, Diagnostic};
use crate::expr::{check_literal, Expr};
use crate::json::Json;
use crate::limits::Limits;
use crate::value::{Type, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Protocol version written to and required in canonical JSON.
pub const PROTOCOL_VERSION: &str = "0.1";

#[derive(Debug, Clone, PartialEq)]
pub struct StateDecl {
    pub name: String,
    pub ty: Type,
    pub initial: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedDecl {
    pub name: String,
    pub ty: Type,
    pub expr: Expr,
}

/// One component in the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stable identity: author-chosen, or `$` plus the position in the view.
    pub id: String,
    pub component: String,
    pub props: BTreeMap<String, Expr>,
    /// State variable edited by this component.
    pub bind: Option<String>,
    /// Declared action triggered by this component.
    pub action: Option<String>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    /// Assign a state variable.
    Set { name: String, expr: Expr },
    /// Restore state variables to their initial values; empty means all.
    Reset { names: Vec<String> },
    /// Ask the host to consider an external action. Never executes anything.
    Request {
        action: String,
        params: BTreeMap<String, Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionDecl {
    pub name: String,
    pub statements: Vec<Statement>,
}

/// A validated interface. While streaming, a document can be incomplete.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) state: Vec<StateDecl>,
    pub(crate) computed: Vec<ComputedDecl>,
    pub(crate) view: Vec<Node>,
    pub(crate) actions: Vec<ActionDecl>,
    pub(crate) complete: bool,
}

impl Document {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The author's version of this interface, not the protocol version.
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn state(&self) -> &[StateDecl] {
        &self.state
    }

    pub fn computed(&self) -> &[ComputedDecl] {
        &self.computed
    }

    pub fn view(&self) -> &[Node] {
        &self.view
    }

    pub fn actions(&self) -> &[ActionDecl] {
        &self.actions
    }

    /// Whether the whole interface was received and checked.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Names of every external action this interface may ask for.
    pub fn external_actions(&self) -> BTreeSet<&str> {
        self.actions
            .iter()
            .flat_map(|a| &a.statements)
            .filter_map(|s| match s {
                Statement::Request { action, .. } => Some(action.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Canonical JSON. Equal documents produce identical bytes.
    pub fn to_json(&self) -> Json {
        let text = |s: &str| Json::Str(s.into());
        let state = self.state.iter().map(|s| {
            Json::Obj(vec![
                ("name".into(), text(&s.name)),
                ("type".into(), text(s.ty.name())),
                ("initial".into(), s.initial.to_json()),
            ])
        });
        let computed = self.computed.iter().map(|c| {
            Json::Obj(vec![
                ("name".into(), text(&c.name)),
                ("expr".into(), c.expr.to_json()),
            ])
        });
        let actions = self.actions.iter().map(|a| {
            Json::Obj(vec![
                ("name".into(), text(&a.name)),
                (
                    "do".into(),
                    Json::Arr(a.statements.iter().map(statement_json).collect()),
                ),
            ])
        });
        Json::Obj(vec![
            ("interactiveui".into(), text(PROTOCOL_VERSION)),
            ("name".into(), text(&self.name)),
            ("version".into(), text(&self.version)),
            ("state".into(), Json::Arr(state.collect())),
            ("computed".into(), Json::Arr(computed.collect())),
            (
                "view".into(),
                Json::Arr(self.view.iter().map(node_json).collect()),
            ),
            ("actions".into(), Json::Arr(actions.collect())),
        ])
    }

    /// Read and fully validate canonical JSON.
    pub fn from_json(
        source: &str,
        catalog: &Catalog,
        limits: &Limits,
    ) -> Result<Document, Diagnostic> {
        if source.len() > limits.source_bytes {
            return Err(Diagnostic::new(
                Code::LimitExceeded,
                "interface source is too long",
            ));
        }
        let json = Json::parse(source, limits.json_depth())
            .map_err(|e| Diagnostic::new(Code::InvalidJson, e.to_string()))?;
        decode(&json, catalog, limits)
    }
}

fn exprs_json(props: &BTreeMap<String, Expr>) -> Json {
    Json::Obj(
        props
            .iter()
            .map(|(k, v)| (k.clone(), v.to_json()))
            .collect(),
    )
}

fn node_json(node: &Node) -> Json {
    let mut members = vec![
        ("id".into(), Json::Str(node.id.clone())),
        ("component".into(), Json::Str(node.component.clone())),
        ("props".into(), exprs_json(&node.props)),
    ];
    if let Some(bind) = &node.bind {
        members.push(("bind".into(), Json::Str(bind.clone())));
    }
    if let Some(action) = &node.action {
        members.push(("action".into(), Json::Str(action.clone())));
    }
    if !node.children.is_empty() {
        members.push((
            "children".into(),
            Json::Arr(node.children.iter().map(node_json).collect()),
        ));
    }
    Json::Obj(members)
}

fn statement_json(statement: &Statement) -> Json {
    Json::Obj(match statement {
        Statement::Set { name, expr } => vec![
            ("set".into(), Json::Str(name.clone())),
            ("to".into(), expr.to_json()),
        ],
        Statement::Reset { names } => vec![(
            "reset".into(),
            Json::Arr(names.iter().map(|n| Json::Str(n.clone())).collect()),
        )],
        Statement::Request { action, params } => vec![
            ("request".into(), Json::Str(action.clone())),
            ("with".into(), exprs_json(params)),
        ],
    })
}

/// A component as written, before it is checked against the catalog.
#[derive(Debug, Default)]
pub(crate) struct Draft {
    pub component: String,
    pub id: Option<String>,
    pub positional: Vec<Expr>,
    pub named: Vec<(String, Expr)>,
    pub bind: Option<String>,
    pub action: Option<String>,
}

#[derive(Debug)]
struct WantedAction {
    action: String,
    node: String,
    at: crate::diagnostic::Position,
}

/// Assembles a document, checking each piece as it arrives.
#[derive(Debug)]
pub(crate) struct Builder {
    pub catalog: Catalog,
    pub limits: Limits,
    pub document: Document,
    /// Child indices leading to the innermost open container.
    open: Vec<usize>,
    types: BTreeMap<String, Type>,
    ids: BTreeSet<String>,
    nodes: usize,
    /// Action references waiting for their declaration.
    wanted_actions: Vec<WantedAction>,
}

fn structure(message: impl AsRef<str>) -> Diagnostic {
    Diagnostic::new(Code::InvalidStructure, message)
}

fn limit(message: &str) -> Diagnostic {
    Diagnostic::new(Code::LimitExceeded, message)
}

fn is_name(name: &str) -> bool {
    name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn check_name(name: &str) -> Result<(), Diagnostic> {
    if !is_name(name) || matches!(name, "true" | "false" | "state") {
        return Err(structure(format!("`{name}` cannot be used as a name")));
    }
    Ok(())
}

impl Builder {
    pub(crate) fn new(catalog: Catalog, limits: Limits) -> Self {
        Builder {
            catalog,
            limits,
            document: Document::default(),
            open: Vec::new(),
            types: BTreeMap::new(),
            ids: BTreeSet::new(),
            nodes: 0,
            wanted_actions: Vec::new(),
        }
    }

    pub(crate) fn begin(&mut self, name: &str, version: &str) -> Result<(), Diagnostic> {
        check_name(name)?;
        let ok = !version.is_empty()
            && version.len() <= 32
            && version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'));
        if !ok {
            return Err(structure("the interface version is not valid"));
        }
        self.document.name = name.into();
        self.document.version = version.into();
        Ok(())
    }

    fn declare(&mut self, name: &str, ty: Type) -> Result<(), Diagnostic> {
        check_name(name)?;
        if self.types.len() >= self.limits.names {
            return Err(limit("too many state variables and computed values"));
        }
        if self.types.contains_key(name) {
            return Err(Diagnostic::new(
                Code::DuplicateName,
                format!("`{name}` is already declared"),
            ));
        }
        self.types.insert(name.into(), ty);
        Ok(())
    }

    pub(crate) fn add_state(
        &mut self,
        name: &str,
        ty: Type,
        initial: Value,
    ) -> Result<(), Diagnostic> {
        check_literal(&initial, &self.limits)?;
        let from = initial.type_of();
        let initial = initial.coerce(ty).ok_or_else(|| {
            Diagnostic::new(
                Code::TypeMismatch,
                format!("`{name}` is declared as {ty} but starts as {from}"),
            )
        })?;
        self.declare(name, ty)?;
        self.document.state.push(StateDecl {
            name: name.into(),
            ty,
            initial,
        });
        Ok(())
    }

    fn infer(&self, expr: &Expr) -> Result<Type, Diagnostic> {
        expr.check_bounds(&self.limits)?;
        expr.infer(&|name| self.types.get(name).copied())
    }

    pub(crate) fn add_computed(&mut self, name: &str, expr: Expr) -> Result<(), Diagnostic> {
        let ty = self.infer(&expr)?;
        self.declare(name, ty)?;
        self.document.computed.push(ComputedDecl {
            name: name.into(),
            ty,
            expr,
        });
        Ok(())
    }

    fn state_type(&self, name: &str) -> Result<Type, Diagnostic> {
        self.document
            .state
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.ty)
            .ok_or_else(|| {
                Diagnostic::new(
                    Code::UnknownReference,
                    format!("`{name}` is not a state variable"),
                )
            })
    }

    fn siblings(&mut self) -> &mut Vec<Node> {
        let mut list = &mut self.document.view;
        for &index in &self.open {
            list = &mut list[index].children;
        }
        list
    }

    pub(crate) fn depth(&self) -> usize {
        self.open.len()
    }

    /// Check `draft` against the catalog and add it to the view. Nothing is
    /// changed when this fails.
    pub(crate) fn add_node(
        &mut self,
        draft: Draft,
        container: bool,
        at: crate::diagnostic::Position,
    ) -> Result<String, Diagnostic> {
        if self.nodes >= self.limits.nodes {
            return Err(limit("too many components"));
        }
        if self.open.len() >= self.limits.view_depth {
            return Err(limit("components are nested too deeply"));
        }
        let name = draft.component;
        let def = self.catalog.get(&name).ok_or_else(|| {
            Diagnostic::new(
                Code::UnknownComponent,
                format!("`{name}` is not an available component"),
            )
        })?;
        if container && !def.children {
            return Err(structure(format!("`{name}` cannot contain components")));
        }
        if draft.positional.len() > def.positional {
            return Err(Diagnostic::new(
                Code::UnknownProperty,
                format!("`{name}` has too many unnamed properties"),
            ));
        }

        let mut props = BTreeMap::new();
        let positional = def.props.iter().map(|p| p.name.clone());
        for (key, expr) in positional.zip(draft.positional).chain(draft.named) {
            let prop = def.prop_def(&key).ok_or_else(|| {
                Diagnostic::new(
                    Code::UnknownProperty,
                    format!("`{name}` has no property `{key}`"),
                )
            })?;
            let ty = self.infer(&expr)?;
            let mismatch = || {
                Diagnostic::new(
                    Code::TypeMismatch,
                    format!("`{name}.{key}` must be {}, not {ty}", prop.ty.describe()),
                )
            };
            if !prop.ty.accepts(ty) {
                return Err(mismatch());
            }
            if let PropType::Choice(options) = &prop.ty {
                match &expr {
                    Expr::Literal(Value::Str(s)) if options.contains(s) => {}
                    _ => {
                        return Err(Diagnostic::new(
                            Code::TypeMismatch,
                            format!("`{name}.{key}` must be {}", prop.ty.describe()),
                        ))
                    }
                }
            }
            if props.insert(key.clone(), expr).is_some() {
                return Err(Diagnostic::new(
                    Code::DuplicateName,
                    format!("`{name}.{key}` is given twice"),
                ));
            }
        }
        if let Some(missing) = def
            .props
            .iter()
            .find(|p| p.required && !props.contains_key(&p.name))
        {
            return Err(Diagnostic::new(
                Code::MissingProperty,
                format!("`{name}` needs the property `{}`", missing.name),
            ));
        }

        match (def.binding, &draft.bind) {
            (Some(binding), Some(target)) => {
                let ty = self.state_type(target)?;
                if !binding.accepts(ty) {
                    return Err(Diagnostic::new(
                        Code::TypeMismatch,
                        format!("`{name}` cannot edit `{target}`, which is {ty}"),
                    ));
                }
            }
            (Some(_), None) => {
                return Err(Diagnostic::new(
                    Code::MissingProperty,
                    format!("`{name}` needs `bind:` with a state variable"),
                ))
            }
            (None, Some(_)) => {
                return Err(Diagnostic::new(
                    Code::UnknownProperty,
                    format!("`{name}` cannot be bound to state"),
                ))
            }
            (None, None) => {}
        }
        if def.action != draft.action.is_some() {
            return Err(if def.action {
                Diagnostic::new(
                    Code::MissingProperty,
                    format!("`{name}` needs `action:` with a declared action"),
                )
            } else {
                Diagnostic::new(
                    Code::UnknownProperty,
                    format!("`{name}` cannot trigger an action"),
                )
            });
        }

        let siblings = self.siblings();
        let index = siblings.len();
        if name == ELSE && siblings.last().is_none_or(|n| n.component != WHEN) {
            return Err(structure("`Else` must directly follow `When`"));
        }
        let auto = std::iter::once(String::from("$"))
            .chain(self.open.iter().map(|i| format!("{i}.")))
            .chain(std::iter::once(index.to_string()))
            .collect::<String>();
        let id = match draft.id {
            Some(id) if id == auto => id,
            Some(id) if is_name(&id) => id,
            Some(id) => return Err(structure(format!("`{id}` cannot be used as an id"))),
            None => auto,
        };
        if self.ids.contains(&id) {
            return Err(Diagnostic::new(
                Code::DuplicateName,
                format!("the id `{id}` is already used"),
            ));
        }

        self.ids.insert(id.clone());
        self.nodes += 1;
        if let Some(action) = &draft.action {
            self.wanted_actions.push(WantedAction {
                action: action.clone(),
                node: id.clone(),
                at,
            });
        }
        self.siblings().push(Node {
            id: id.clone(),
            component: name,
            props,
            bind: draft.bind,
            action: draft.action,
            children: Vec::new(),
        });
        if container {
            self.open.push(index);
        }
        Ok(id)
    }

    pub(crate) fn close_container(&mut self) {
        self.open.pop();
    }

    /// Readable stand-in for a component that failed its checks.
    pub(crate) fn unsupported(draft: &Draft) -> Draft {
        let words: Vec<&str> = draft
            .positional
            .iter()
            .chain(draft.named.iter().map(|(_, e)| e))
            .filter_map(|e| match e {
                Expr::Literal(Value::Str(s)) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        let text = |s: String| Expr::Literal(Value::Str(s));
        let mut summary = words.join(" — ");
        if summary.len() > 512 {
            let cut = (0..=512).rev().find(|i| summary.is_char_boundary(*i));
            summary.truncate(cut.unwrap_or(0));
            summary.push('…');
        }
        Draft {
            component: UNSUPPORTED.into(),
            positional: vec![text(draft.component.clone()), text(summary)],
            ..Draft::default()
        }
    }

    pub(crate) fn begin_action(&mut self, name: &str) -> Result<(), Diagnostic> {
        check_name(name)?;
        if self.document.actions.len() >= self.limits.actions {
            return Err(limit("too many actions"));
        }
        if self.document.actions.iter().any(|a| a.name == name) {
            return Err(Diagnostic::new(
                Code::DuplicateName,
                format!("the action `{name}` is already declared"),
            ));
        }
        self.document.actions.push(ActionDecl {
            name: name.into(),
            statements: Vec::new(),
        });
        Ok(())
    }

    /// Add a statement to the most recently begun action.
    pub(crate) fn add_statement(&mut self, statement: Statement) -> Result<(), Diagnostic> {
        match &statement {
            Statement::Set { name, expr } => {
                let ty = self.state_type(name)?;
                let from = self.infer(expr)?;
                if !ty.accepts(from) {
                    return Err(Diagnostic::new(
                        Code::TypeMismatch,
                        format!("`{name}` is {ty} and cannot be set to {from}"),
                    ));
                }
            }
            Statement::Reset { names } => {
                for name in names {
                    self.state_type(name)?;
                }
            }
            Statement::Request { action, params } => {
                let segments = action.split('.').all(is_name);
                if !segments || action.len() > 128 {
                    return Err(structure(format!(
                        "`{action}` is not a valid external action name"
                    )));
                }
                if params.len() > 32 || !params.keys().all(|k| is_name(k)) {
                    return Err(structure("external action parameters are not valid"));
                }
                for expr in params.values() {
                    self.infer(expr)?;
                }
            }
        }
        let max = self.limits.statements;
        match self.document.actions.last_mut() {
            Some(action) if action.statements.len() < max => {
                action.statements.push(statement);
                Ok(())
            }
            _ => Err(limit("too many statements in one action")),
        }
    }

    /// Components whose action was never declared, with the reason for each.
    pub(crate) fn missing_actions(&self) -> Vec<(String, Diagnostic)> {
        self.wanted_actions
            .iter()
            .filter(|w| !self.document.actions.iter().any(|a| a.name == w.action))
            .map(|w| {
                let problem = Diagnostic::new(
                    Code::UnknownAction,
                    format!("the action `{}` is not declared", w.action),
                );
                (w.node.clone(), problem.at(w.at))
            })
            .collect()
    }

    /// Replace a component that needs an action by its readable stand-in. Its
    /// id and position stay the same, so the rest of the view is unaffected.
    pub(crate) fn withdraw(&mut self, id: &str) {
        fn find<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
            nodes.iter_mut().find_map(|n| {
                if n.id == id {
                    Some(n)
                } else {
                    find(&mut n.children, id)
                }
            })
        }
        if let Some(node) = find(&mut self.document.view, id) {
            let label = node.props.remove("label");
            let text = |s: &str| Expr::Literal(Value::Str(s.into()));
            node.props = BTreeMap::from([
                ("component".into(), text(&node.component)),
                ("text".into(), label.unwrap_or_else(|| text(""))),
            ]);
            node.component = UNSUPPORTED.into();
            node.action = None;
        }
        self.wanted_actions.retain(|w| w.node != id);
    }

    pub(crate) fn finish(&mut self) -> Result<(), Diagnostic> {
        match self.missing_actions().into_iter().next() {
            Some((_, problem)) => Err(problem),
            None => {
                self.document.complete = true;
                Ok(())
            }
        }
    }
}

/// Read members by name, refusing any that are not expected.
struct Members<'a>(&'a [(String, Json)]);

impl<'a> Members<'a> {
    fn of(json: &'a Json, what: &str, allowed: &[&str]) -> Result<Self, Diagnostic> {
        let members = json
            .as_obj()
            .ok_or_else(|| structure(format!("{what} must be an object")))?;
        match members.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
            Some((key, _)) => Err(structure(format!("{what} has an unknown member `{key}`"))),
            None => Ok(Members(members)),
        }
    }

    fn get(&self, key: &str) -> Option<&'a Json> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn need(&self, key: &str) -> Result<&'a Json, Diagnostic> {
        self.get(key)
            .ok_or_else(|| structure(format!("the member `{key}` is missing")))
    }

    fn text(&self, key: &str) -> Result<&'a str, Diagnostic> {
        self.need(key)?
            .as_str()
            .ok_or_else(|| structure(format!("`{key}` must be text")))
    }

    fn optional_text(&self, key: &str) -> Result<Option<String>, Diagnostic> {
        self.get(key).map_or(Ok(None), |_| {
            self.text(key).map(|text| Some(text.to_owned()))
        })
    }

    fn list(&self, key: &str) -> Result<&'a [Json], Diagnostic> {
        self.need(key)?
            .as_arr()
            .ok_or_else(|| structure(format!("`{key}` must be an array")))
    }

    fn exprs(&self, key: &str) -> Result<Vec<(String, Expr)>, Diagnostic> {
        self.need(key)?
            .as_obj()
            .ok_or_else(|| structure(format!("`{key}` must be an object")))?
            .iter()
            .map(|(k, v)| Ok((k.clone(), Expr::from_json(v)?)))
            .collect()
    }
}

fn decode(json: &Json, catalog: &Catalog, limits: &Limits) -> Result<Document, Diagnostic> {
    let root = Members::of(
        json,
        "the interface",
        &[
            "interactiveui",
            "name",
            "version",
            "state",
            "computed",
            "view",
            "actions",
        ],
    )?;
    let protocol = root.text("interactiveui")?;
    if protocol != PROTOCOL_VERSION {
        return Err(Diagnostic::new(
            Code::UnsupportedVersion,
            format!("protocol version `{protocol}` is not supported; expected {PROTOCOL_VERSION}"),
        ));
    }
    let mut builder = Builder::new(catalog.clone(), limits.clone());
    builder.begin(root.text("name")?, root.text("version")?)?;
    for item in root.list("state")? {
        let item = Members::of(item, "a state variable", &["name", "type", "initial"])?;
        let ty = item.text("type")?;
        let ty = Type::from_name(ty).ok_or_else(|| structure(format!("unknown type `{ty}`")))?;
        let initial = Value::from_json(item.need("initial")?)
            .ok_or_else(|| structure("a state variable cannot start as null or an object"))?;
        builder.add_state(item.text("name")?, ty, initial)?;
    }
    for item in root.list("computed")? {
        let item = Members::of(item, "a computed value", &["name", "expr"])?;
        builder.add_computed(item.text("name")?, Expr::from_json(item.need("expr")?)?)?;
    }
    for item in root.list("view")? {
        decode_node(&mut builder, item)?;
    }
    for item in root.list("actions")? {
        let item = Members::of(item, "an action", &["name", "do"])?;
        builder.begin_action(item.text("name")?)?;
        for statement in item.list("do")? {
            builder.add_statement(decode_statement(statement)?)?;
        }
    }
    builder.finish()?;
    Ok(builder.document)
}

fn decode_node(builder: &mut Builder, json: &Json) -> Result<(), Diagnostic> {
    let node = Members::of(
        json,
        "a component",
        &["id", "component", "props", "bind", "action", "children"],
    )?;
    let children = match node.get("children") {
        Some(_) => node.list("children")?,
        None => &[],
    };
    let draft = Draft {
        component: node.text("component")?.into(),
        id: node.optional_text("id")?,
        positional: Vec::new(),
        named: node.exprs("props")?,
        bind: node.optional_text("bind")?,
        action: node.optional_text("action")?,
    };
    let container = !children.is_empty();
    builder.add_node(draft, container, Default::default())?;
    for child in children {
        decode_node(builder, child)?;
    }
    if container {
        builder.close_container();
    }
    Ok(())
}

fn decode_statement(json: &Json) -> Result<Statement, Diagnostic> {
    let item = Members::of(
        json,
        "a statement",
        &["set", "to", "reset", "request", "with"],
    )?;
    let kinds = ["set", "reset", "request"]
        .iter()
        .filter(|k| item.get(k).is_some())
        .count();
    if kinds != 1 {
        return Err(structure(
            "a statement must have exactly one of `set`, `reset` or `request`",
        ));
    }
    if item.get("set").is_some() && item.get("with").is_none() {
        return Ok(Statement::Set {
            name: item.text("set")?.into(),
            expr: Expr::from_json(item.need("to")?)?,
        });
    }
    if item.get("request").is_some() && item.get("to").is_none() {
        return Ok(Statement::Request {
            action: item.text("request")?.into(),
            params: item.exprs("with")?.into_iter().collect(),
        });
    }
    if item.get("to").is_some() || item.get("with").is_some() {
        return Err(structure(
            "a statement has members that do not belong together",
        ));
    }
    let names = item
        .list("reset")?
        .iter()
        .map(|n| n.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| structure("`reset` must list state variable names"))?;
    Ok(Statement::Reset { names })
}
