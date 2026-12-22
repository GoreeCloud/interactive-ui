//! Resumable compiler for the authoring language.
//!
//! There is one parser for both complete and streamed input. It consumes one
//! item at a time (a declaration, a component or a statement) and only commits
//! an item once all of it has arrived, so the result never depends on how the
//! input was split and a half-received item never has any effect.

use crate::catalog::Catalog;
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::document::{Builder, Document, Draft, Statement};
use crate::expr::{unknown_function, BinaryOp, Expr, Function, UnaryOp};
use crate::lexer::{Lexer, Tok, Token};
use crate::limits::Limits;
use crate::value::{Type, Value};
use std::collections::BTreeMap;

/// What to do with a well-formed component that fails its checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Recovery {
    /// Stop with an error. Right for authored and stored interfaces.
    #[default]
    Strict,
    /// Show a readable stand-in, record a warning and continue. Right for
    /// interfaces streamed from a model.
    Substitute,
}

/// A change to the partial document, reported in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Started,
    State(String),
    Computed(String),
    /// A component was appended to `parent`, or to the top level.
    Node {
        id: String,
        parent: Option<String>,
    },
    Action(String),
    /// A component already shown became a readable stand-in, because the
    /// action it needs was never declared.
    Replaced(String),
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Header,
    Body,
    State,
    Computed,
    View,
    Action,
    End,
}

/// Compiles an interface from text that may arrive in pieces.
#[derive(Debug)]
pub struct Compiler {
    lexer: Lexer,
    tokens: Vec<Token>,
    pos: usize,
    section: Section,
    seen: Vec<Section>,
    builder: Builder,
    containers: Vec<String>,
    recovery: Recovery,
    warnings: Vec<Diagnostic>,
    failure: Option<Diagnostic>,
    updates: Vec<Update>,
    /// UTF-8 bytes received so far of a character split between chunks.
    partial_char: Vec<u8>,
    /// Bracket balance of the current item, counted up to `scanned`.
    balance: usize,
    scanned: usize,
}

/// Compile a complete interface in strict mode.
pub fn compile(source: &str, catalog: &Catalog, limits: &Limits) -> Result<Document, Diagnostic> {
    let mut compiler = Compiler::new(catalog.clone(), limits.clone(), Recovery::Strict);
    compiler.push(source)?;
    compiler.finish()
}

impl Compiler {
    pub fn new(catalog: Catalog, limits: Limits, recovery: Recovery) -> Self {
        Compiler {
            lexer: Lexer::new(),
            tokens: Vec::new(),
            pos: 0,
            section: Section::Header,
            seen: Vec::new(),
            builder: Builder::new(catalog, limits),
            containers: Vec::new(),
            recovery,
            warnings: Vec::new(),
            failure: None,
            updates: Vec::new(),
            partial_char: Vec::new(),
            balance: 0,
            scanned: 0,
        }
    }

    /// Wrap a document that was already accepted, for hosts that treat stored
    /// and streamed interfaces alike. Later input is refused.
    pub fn finished(document: Document, catalog: Catalog) -> Self {
        let mut compiler = Compiler::new(catalog, Limits::default(), Recovery::Strict);
        compiler.section = Section::End;
        compiler.builder.document = document;
        compiler
    }

    /// The valid part received so far. It stays available after a failure.
    pub fn document(&self) -> &Document {
        &self.builder.document
    }

    /// Take the changes made since the last call, oldest first.
    ///
    /// Call this after every `push`, including one that failed: whatever was
    /// accepted before the problem is part of [`Compiler::document`].
    pub fn take_updates(&mut self) -> Vec<Update> {
        std::mem::take(&mut self.updates)
    }

    /// Components replaced by readable stand-ins, with the reasons.
    pub fn warnings(&self) -> &[Diagnostic] {
        &self.warnings
    }

    /// The error that stopped compilation, if any.
    pub fn failure(&self) -> Option<&Diagnostic> {
        self.failure.as_ref()
    }

    /// Add source text. After an error every later call returns it again.
    pub fn push(&mut self, text: &str) -> Result<(), Diagnostic> {
        self.advance(text, false)
    }

    /// Add UTF-8 bytes; a character may be split between calls.
    pub fn push_bytes(&mut self, bytes: &[u8]) -> Result<(), Diagnostic> {
        self.partial_char.extend_from_slice(bytes);
        let pending = std::mem::take(&mut self.partial_char);
        match std::str::from_utf8(&pending) {
            Ok(text) => self.advance(text, false),
            Err(e) => {
                let (valid, rest) = pending.split_at(e.valid_up_to());
                let text = std::str::from_utf8(valid).unwrap_or_default();
                self.advance(text, false)?;
                if e.error_len().is_some() {
                    return Err(self.fail(Diagnostic::new(Code::Syntax, "input is not UTF-8")));
                }
                self.partial_char = rest.to_vec();
                Ok(())
            }
        }
    }

    /// Signal the end of input and take the finished document.
    pub fn finish(mut self) -> Result<Document, Diagnostic> {
        self.end()?;
        Ok(self.builder.document)
    }

    /// Signal the end of input, keeping the compiler for inspection.
    pub fn end(&mut self) -> Result<(), Diagnostic> {
        if !self.partial_char.is_empty() {
            return Err(self.fail(Diagnostic::new(Code::Syntax, "input is not UTF-8")));
        }
        self.advance("", true)
    }

    fn fail(&mut self, diagnostic: Diagnostic) -> Diagnostic {
        self.failure
            .get_or_insert(diagnostic.at(self.lexer.position()))
            .clone()
    }

    fn advance(&mut self, text: &str, end: bool) -> Result<(), Diagnostic> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let limits = self.builder.limits.clone();
        let lexed = self.lexer.push(text, end, &limits, &mut self.tokens);
        let ended = end && lexed.is_ok();
        loop {
            if self.pos == self.tokens.len() {
                self.tokens.clear();
                (self.pos, self.scanned) = (0, 0);
                if self.section == Section::End || !ended {
                    break;
                }
            }
            if !ended && !self.item_may_be_complete() {
                break;
            }
            match self.item(ended) {
                Ok(()) => (self.balance, self.scanned) = (0, self.pos),
                Err(Stop::NeedMore) => break,
                Err(Stop::Failed(d)) => return Err(self.fail(d)),
            }
        }
        lexed.map_err(|d| self.fail(d))?;
        if end && !self.builder.document.complete {
            if self.recovery == Recovery::Substitute {
                for (id, problem) in self.builder.missing_actions() {
                    self.builder.withdraw(&id);
                    self.warnings.push(problem);
                    self.updates.push(Update::Replaced(id));
                }
            }
            self.builder.finish().map_err(|d| self.fail(d))?;
            self.updates.push(Update::Completed);
        }
        Ok(())
    }

    /// Whether tokens not yet considered could complete the current item.
    ///
    /// Without this, a long table streamed one token at a time would be read
    /// again from its start for every token. An item cannot end while one of
    /// its brackets is open, so it is only read when its brackets balance.
    fn item_may_be_complete(&mut self) -> bool {
        while let Some(token) = self.tokens.get(self.scanned) {
            self.scanned += 1;
            match token.tok {
                Tok::Sym("(" | "[") => self.balance += 1,
                Tok::Sym(")" | "]") => self.balance = self.balance.saturating_sub(1),
                _ => {}
            }
            if self.balance == 0 {
                return true;
            }
        }
        false
    }

    fn enter(&mut self, section: Section, at: Position) -> Result<(), Stop> {
        let order = [Section::State, Section::Computed, Section::View];
        if section != Section::Action {
            let rank = |s: &Section| order.iter().position(|o| o == s);
            if self.seen.iter().any(|s| rank(s) >= rank(&section)) {
                return Err(Stop::Failed(
                    Diagnostic::new(
                        Code::InvalidStructure,
                        "sections must appear once each, in the order state, computed, view",
                    )
                    .at(at),
                ));
            }
            self.seen.push(section);
        }
        self.section = section;
        Ok(())
    }

    fn item(&mut self, ended: bool) -> Result<(), Stop> {
        let mut cursor = Cursor {
            tokens: &self.tokens,
            pos: self.pos,
            ended,
            end_at: self.lexer.position(),
            limits: &self.builder.limits,
            nodes: 0,
        };
        let at = cursor.here();
        let positioned = |d: Diagnostic| Stop::Failed(d.at(at));
        match self.section {
            Section::Header => {
                cursor.keyword("interface")?;
                let name = cursor.ident("an interface name")?;
                cursor.keyword("version")?;
                let version = cursor.string("a version in quotes")?;
                cursor.expect("{")?;
                self.pos = cursor.pos;
                self.builder.begin(&name, &version).map_err(positioned)?;
                self.section = Section::Body;
                self.updates.push(Update::Started);
            }
            Section::Body => {
                if cursor.eat("}")? {
                    self.pos = cursor.pos;
                    self.section = Section::End;
                    return Ok(());
                }
                let keyword = cursor.ident("state, computed, view or action")?;
                let section = match keyword.as_str() {
                    "state" => Section::State,
                    "computed" => Section::Computed,
                    "view" => Section::View,
                    "action" => Section::Action,
                    _ => {
                        return Err(Stop::Failed(
                            Diagnostic::new(
                                Code::Syntax,
                                format!(
                                    "expected state, computed, view or action, not `{keyword}`"
                                ),
                            )
                            .at(at),
                        ))
                    }
                };
                let name = match section {
                    Section::Action => Some(cursor.ident("an action name")?),
                    _ => None,
                };
                cursor.expect("{")?;
                self.pos = cursor.pos;
                self.enter(section, at)?;
                if let Some(name) = name {
                    self.builder.begin_action(&name).map_err(positioned)?;
                }
            }
            Section::State => {
                if cursor.eat("}")? {
                    self.pos = cursor.pos;
                    self.section = Section::Body;
                    return Ok(());
                }
                let name = cursor.ident("a state variable or `}`")?;
                cursor.expect(":")?;
                let ty_at = cursor.here();
                let ty = cursor.ident("a type")?;
                let ty = Type::from_name(&ty).ok_or_else(|| {
                    Stop::Failed(
                        Diagnostic::new(Code::Syntax, format!("unknown type `{ty}`")).at(ty_at),
                    )
                })?;
                cursor.expect("=")?;
                let value_at = cursor.here();
                let Expr::Literal(initial) = cursor.expression()? else {
                    return Err(Stop::Failed(
                        Diagnostic::new(Code::Syntax, "a starting value must be a literal")
                            .at(value_at),
                    ));
                };
                cursor.separator()?;
                self.pos = cursor.pos;
                self.builder
                    .add_state(&name, ty, initial)
                    .map_err(positioned)?;
                self.updates.push(Update::State(name));
            }
            Section::Computed => {
                if cursor.eat("}")? {
                    self.pos = cursor.pos;
                    self.section = Section::Body;
                    return Ok(());
                }
                let name = cursor.ident("a computed value or `}`")?;
                cursor.expect("=")?;
                let expr = cursor.expression()?;
                cursor.separator()?;
                self.pos = cursor.pos;
                self.builder.add_computed(&name, expr).map_err(positioned)?;
                self.updates.push(Update::Computed(name));
            }
            Section::View => {
                if cursor.eat("}")? {
                    self.pos = cursor.pos;
                    if self.builder.depth() > 0 {
                        self.builder.close_container();
                        self.containers.pop();
                    } else {
                        self.section = Section::Body;
                    }
                    return Ok(());
                }
                // A component is reported at its `)`, before a `;` that may
                // follow has arrived, so separators are items of their own.
                if cursor.eat(";")? {
                    self.pos = cursor.pos;
                    return Ok(());
                }
                let (draft, has_args) = cursor.component()?;
                // A component that cannot have children is complete at `)`.
                let leaf = has_args
                    && self
                        .builder
                        .catalog
                        .get(&draft.component)
                        .is_some_and(|d| !d.children);
                let container = !leaf && cursor.eat("{")?;
                self.pos = cursor.pos;
                self.component(draft, container, at)?;
            }
            Section::Action => {
                if cursor.eat("}")? {
                    self.pos = cursor.pos;
                    self.section = Section::Body;
                    if let Some(action) = self.builder.document.actions.last() {
                        self.updates.push(Update::Action(action.name.clone()));
                    }
                    return Ok(());
                }
                let statement = cursor.statement()?;
                cursor.separator()?;
                self.pos = cursor.pos;
                self.builder.add_statement(statement).map_err(positioned)?;
            }
            Section::End => {
                return Err(Stop::Failed(
                    Diagnostic::new(Code::Syntax, "unexpected text after the interface").at(at),
                ));
            }
        }
        Ok(())
    }

    fn component(&mut self, draft: Draft, container: bool, at: Position) -> Result<(), Stop> {
        let substitute = Builder::unsupported(&draft);
        let id = match self.builder.add_node(draft, container, at) {
            Ok(id) => id,
            Err(problem)
                if self.recovery == Recovery::Substitute
                    && !matches!(problem.code, Code::LimitExceeded | Code::UnsafeText) =>
            {
                self.warnings.push(problem.at(at));
                self.builder
                    .add_node(substitute, container, at)
                    .map_err(|d| Stop::Failed(d.at(at)))?
            }
            Err(problem) => return Err(Stop::Failed(problem.at(at))),
        };
        self.updates.push(Update::Node {
            id: id.clone(),
            parent: self.containers.last().cloned(),
        });
        if container {
            self.containers.push(id);
        }
        Ok(())
    }
}

enum Stop {
    NeedMore,
    Failed(Diagnostic),
}

/// Reads one item from the available tokens without consuming them.
struct Cursor<'a> {
    tokens: &'a [Token],
    pos: usize,
    ended: bool,
    end_at: Position,
    limits: &'a Limits,
    nodes: usize,
}

impl Cursor<'_> {
    fn here(&self) -> Position {
        self.tokens.get(self.pos).map_or(self.end_at, |t| t.at)
    }

    fn peek(&self) -> Result<&Tok, Stop> {
        match self.tokens.get(self.pos) {
            Some(token) => Ok(&token.tok),
            None if self.ended => Err(Stop::Failed(
                Diagnostic::new(Code::UnexpectedEnd, "the interface ends too early")
                    .at(self.end_at),
            )),
            None => Err(Stop::NeedMore),
        }
    }

    fn unexpected<T>(&self, wanted: &str) -> Result<T, Stop> {
        let found = match self.peek()? {
            Tok::Ident(name) => format!("`{name}`"),
            Tok::Int(_) | Tok::Num(_) => "a number".into(),
            Tok::Str(_) => "text".into(),
            Tok::Sym(symbol) => format!("`{symbol}`"),
        };
        Err(Stop::Failed(
            Diagnostic::new(Code::Syntax, format!("expected {wanted}, not {found}"))
                .at(self.here()),
        ))
    }

    fn eat(&mut self, symbol: &'static str) -> Result<bool, Stop> {
        let found = *self.peek()? == Tok::Sym(symbol);
        if found {
            self.pos += 1;
        }
        Ok(found)
    }

    fn expect(&mut self, symbol: &'static str) -> Result<(), Stop> {
        if self.eat(symbol)? {
            Ok(())
        } else {
            self.unexpected(&format!("`{symbol}`"))
        }
    }

    fn ident(&mut self, wanted: &str) -> Result<String, Stop> {
        match self.peek()? {
            Tok::Ident(name) => {
                let name = name.clone();
                self.pos += 1;
                Ok(name)
            }
            _ => self.unexpected(wanted),
        }
    }

    fn keyword(&mut self, word: &str) -> Result<(), Stop> {
        if matches!(self.peek()?, Tok::Ident(name) if name == word) {
            self.pos += 1;
            Ok(())
        } else {
            self.unexpected(&format!("`{word}`"))
        }
    }

    fn string(&mut self, wanted: &str) -> Result<String, Stop> {
        match self.peek()? {
            Tok::Str(text) => {
                let text = text.clone();
                self.pos += 1;
                Ok(text)
            }
            _ => self.unexpected(wanted),
        }
    }

    /// Items may end with `;`. Requiring the next token also proves that the
    /// preceding expression is complete.
    fn separator(&mut self) -> Result<(), Stop> {
        self.eat(";").map(|_| ())
    }

    fn component(&mut self) -> Result<(Draft, bool), Stop> {
        let mut draft = Draft {
            component: self.ident("a component or `}`")?,
            ..Draft::default()
        };
        if !self.eat("(")? {
            return Ok((draft, false));
        }
        while !self.eat(")")? {
            let at = self.here();
            let named = match (self.peek()?, self.tokens.get(self.pos + 1)) {
                (Tok::Ident(name), Some(next)) if next.tok == Tok::Sym(":") => Some(name.clone()),
                (Tok::Ident(_), None) if !self.ended => return Err(Stop::NeedMore),
                _ => None,
            };
            match named {
                Some(name) => {
                    self.pos += 2;
                    let slot = match name.as_str() {
                        "bind" => &mut draft.bind,
                        "action" => &mut draft.action,
                        "id" => &mut draft.id,
                        _ => {
                            draft.named.push((name, self.expression()?));
                            self.comma(")")?;
                            continue;
                        }
                    };
                    let value = if name == "id" {
                        self.string("an id in quotes")?
                    } else {
                        self.ident("a name")?
                    };
                    if slot.replace(value).is_some() {
                        return Err(Stop::Failed(
                            Diagnostic::new(
                                Code::DuplicateName,
                                format!("`{name}` is given twice"),
                            )
                            .at(at),
                        ));
                    }
                }
                None if draft.named.is_empty() => draft.positional.push(self.expression()?),
                None => return self.unexpected("a named property"),
            }
            self.comma(")")?;
        }
        Ok((draft, true))
    }

    /// Require `,` unless the list closes next. A trailing comma is accepted.
    fn comma(&mut self, close: &'static str) -> Result<(), Stop> {
        if *self.peek()? == Tok::Sym(close) || self.eat(",")? {
            Ok(())
        } else {
            self.unexpected(&format!("`,` or `{close}`"))
        }
    }

    fn statement(&mut self) -> Result<Statement, Stop> {
        let at = self.here();
        let name = self.ident("a statement or `}`")?;
        if name == "state" {
            self.expect(".")?;
            self.keyword("reset")?;
            self.expect("(")?;
            let mut names = Vec::new();
            while !self.eat(")")? {
                names.push(self.ident("a state variable")?);
                self.comma(")")?;
            }
            return Ok(Statement::Reset { names });
        }
        if name == "request" && *self.peek()? == Tok::Sym("(") {
            self.pos += 1;
            let action = self.string("an external action name in quotes")?;
            self.comma(")")?;
            let mut params = BTreeMap::new();
            while !self.eat(")")? {
                let key = self.ident("a named parameter")?;
                self.expect(":")?;
                let value = self.expression()?;
                if params.insert(key.clone(), value).is_some() {
                    return Err(Stop::Failed(
                        Diagnostic::new(Code::DuplicateName, format!("`{key}` is given twice"))
                            .at(at),
                    ));
                }
                self.comma(")")?;
            }
            return Ok(Statement::Request { action, params });
        }
        self.expect("=")?;
        Ok(Statement::Set {
            name,
            expr: self.expression()?,
        })
    }

    fn expression(&mut self) -> Result<Expr, Stop> {
        self.nodes = 0;
        self.ternary(0)
    }

    /// Stop runaway expressions before they are built.
    fn grow(&mut self, depth: usize) -> Result<(), Stop> {
        self.nodes += 1;
        let max = self.limits.expression_nodes + self.limits.list_items;
        if self.nodes > max || depth > self.limits.expression_depth {
            return Err(Stop::Failed(
                Diagnostic::new(Code::LimitExceeded, "expression is too large").at(self.here()),
            ));
        }
        Ok(())
    }

    fn ternary(&mut self, depth: usize) -> Result<Expr, Stop> {
        let cond = self.binary(0, depth)?;
        if !self.eat("?")? {
            return Ok(cond);
        }
        let then = self.ternary(depth + 1)?;
        self.expect(":")?;
        let other = self.ternary(depth + 1)?;
        Ok(Expr::If(Box::new(cond), Box::new(then), Box::new(other)))
    }

    fn binary(&mut self, min: u8, depth: usize) -> Result<Expr, Stop> {
        let mut left = self.unary(depth)?;
        loop {
            let Tok::Sym(symbol) = self.peek()? else {
                return Ok(left);
            };
            let (op, power) = match *symbol {
                "||" => (BinaryOp::Or, 1),
                "&&" => (BinaryOp::And, 2),
                "==" => (BinaryOp::Eq, 3),
                "!=" => (BinaryOp::Ne, 3),
                "<" => (BinaryOp::Lt, 4),
                "<=" => (BinaryOp::Le, 4),
                ">" => (BinaryOp::Gt, 4),
                ">=" => (BinaryOp::Ge, 4),
                "+" => (BinaryOp::Add, 5),
                "-" => (BinaryOp::Sub, 5),
                "*" => (BinaryOp::Mul, 6),
                "/" => (BinaryOp::Div, 6),
                "%" => (BinaryOp::Rem, 6),
                _ => return Ok(left),
            };
            if power <= min {
                return Ok(left);
            }
            self.pos += 1;
            self.grow(depth)?;
            let right = self.binary(power, depth)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn unary(&mut self, depth: usize) -> Result<Expr, Stop> {
        self.grow(depth)?;
        if self.eat("-")? {
            return Ok(Expr::negate(self.unary(depth + 1)?));
        }
        if self.eat("!")? {
            return Ok(Expr::Unary(UnaryOp::Not, Box::new(self.unary(depth + 1)?)));
        }
        let at = self.here();
        let literal = match self.peek()? {
            Tok::Int(i) => Value::Int(*i),
            Tok::Num(n) => Value::Num(*n),
            Tok::Str(s) => Value::Str(s.clone()),
            Tok::Ident(name) if name == "true" => Value::Bool(true),
            Tok::Ident(name) if name == "false" => Value::Bool(false),
            Tok::Ident(name) => {
                let name = name.clone();
                self.pos += 1;
                if !self.eat("(")? {
                    return Ok(Expr::Ref(name));
                }
                let function = Function::from_name(&name)
                    .ok_or_else(|| Stop::Failed(unknown_function(&name).at(at)))?;
                return Ok(Expr::Call(function, self.items(")", depth)?));
            }
            Tok::Sym("(") => {
                self.pos += 1;
                let inner = self.ternary(depth + 1)?;
                self.expect(")")?;
                return Ok(inner);
            }
            Tok::Sym("[") => {
                self.pos += 1;
                return Ok(Expr::list(self.items("]", depth)?));
            }
            Tok::Sym(_) => return self.unexpected("a value"),
        };
        self.pos += 1;
        Ok(Expr::Literal(literal))
    }

    fn items(&mut self, close: &'static str, depth: usize) -> Result<Vec<Expr>, Stop> {
        let mut items = Vec::new();
        while !self.eat(close)? {
            items.push(self.ternary(depth + 1)?);
            self.comma(close)?;
        }
        Ok(items)
    }
}
