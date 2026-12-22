//! Structured problems reported while compiling an interface.

use crate::json::Json;
use std::fmt;

/// Stable, machine-readable reason for a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Syntax,
    UnexpectedEnd,
    LimitExceeded,
    InvalidJson,
    UnsupportedVersion,
    UnknownComponent,
    UnknownProperty,
    MissingProperty,
    UnknownReference,
    UnknownFunction,
    UnknownAction,
    DuplicateName,
    TypeMismatch,
    InvalidStructure,
    UnsafeText,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Syntax => "syntax",
            Code::UnexpectedEnd => "unexpected-end",
            Code::LimitExceeded => "limit-exceeded",
            Code::InvalidJson => "invalid-json",
            Code::UnsupportedVersion => "unsupported-version",
            Code::UnknownComponent => "unknown-component",
            Code::UnknownProperty => "unknown-property",
            Code::MissingProperty => "missing-property",
            Code::UnknownReference => "unknown-reference",
            Code::UnknownFunction => "unknown-function",
            Code::UnknownAction => "unknown-action",
            Code::DuplicateName => "duplicate-name",
            Code::TypeMismatch => "type-mismatch",
            Code::InvalidStructure => "invalid-structure",
            Code::UnsafeText => "unsafe-text",
        }
    }
}

/// One-based source position. JSON input has no position and uses 0:0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

/// One problem found in an interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: Code,
    pub message: String,
    pub position: Position,
}

impl Diagnostic {
    /// Messages quote untrusted names, so anything that could disturb a
    /// terminal or log is replaced and the length is bounded.
    pub(crate) fn new(code: Code, message: impl AsRef<str>) -> Self {
        let mut message: String = message
            .as_ref()
            .chars()
            .take(301)
            .map(|c| if is_unsafe(c) { '\u{fffd}' } else { c })
            .collect();
        if message.chars().count() > 300 {
            message.pop();
            message.push('…');
        }
        Diagnostic {
            code,
            message,
            position: Position::default(),
        }
    }

    /// Attach a position unless a more specific one is already known.
    pub(crate) fn at(mut self, position: Position) -> Self {
        if self.position == Position::default() {
            self.position = position;
        }
        self
    }

    pub fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("code".into(), Json::Str(self.code.as_str().into())),
            ("message".into(), Json::Str(self.message.clone())),
            ("line".into(), Json::Int(self.position.line.into())),
            ("column".into(), Json::Int(self.position.column.into())),
        ])
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.position.line > 0 {
            write!(f, "{}:{}: ", self.position.line, self.position.column)?;
        }
        write!(f, "{} [{}]", self.message, self.code.as_str())
    }
}

impl std::error::Error for Diagnostic {}

/// Control characters and the embedding or override characters that can hide or
/// visually reorder text. Right-to-left text itself is unaffected.
fn is_unsafe(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t')) || matches!(c, '\u{202a}'..='\u{202e}')
}

/// Refuse text a host should not display.
pub(crate) fn check_text(text: &str) -> Result<(), Diagnostic> {
    match text.chars().find(|c| is_unsafe(*c)) {
        Some(c) => Err(Diagnostic::new(
            Code::UnsafeText,
            format!("text contains the disallowed character U+{:04X}", c as u32),
        )),
        None => Ok(()),
    }
}
