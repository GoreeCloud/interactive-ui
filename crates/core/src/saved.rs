//! What a user entered, as text a host can keep and give back later.
//!
//! Only values that differ from their start are written. The text holds no
//! identity, grant or request, so giving it back can never repeat or permit
//! anything outside the interface. It is checked like any other input.

use crate::diagnostic::check_text;
use crate::document::{Document, PROTOCOL_VERSION};
use crate::json::Json;
use crate::limits::Limits;
use crate::value::Value;
use std::collections::BTreeMap;
use std::fmt;

/// The object, its `input`, a list and a row in that list.
const DEPTH: usize = 4;

/// Why input could not be saved or restored. Nothing has changed then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedInputError {
    /// The interface is a preview of input that is still arriving.
    Incomplete,
    TooLarge,
    /// The text is not saved input of this protocol version.
    Unreadable(String),
    /// It was saved from another interface, or from another version of it.
    OtherInterface,
    /// A value has no place in this interface.
    DoesNotFit(String),
}

impl SavedInputError {
    /// Stable, machine-readable reason.
    pub fn code(&self) -> &'static str {
        match self {
            SavedInputError::Incomplete => "incomplete",
            SavedInputError::TooLarge => "too-large",
            SavedInputError::Unreadable(_) => "unreadable",
            SavedInputError::OtherInterface => "other-interface",
            SavedInputError::DoesNotFit(_) => "does-not-fit",
        }
    }
}

impl fmt::Display for SavedInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SavedInputError::Incomplete => f.write_str("the interface is still loading"),
            SavedInputError::TooLarge => f.write_str("the saved input is too large"),
            SavedInputError::Unreadable(why) => write!(f, "this is not saved input: {why}"),
            SavedInputError::OtherInterface => {
                f.write_str("the input was saved from another interface")
            }
            SavedInputError::DoesNotFit(name) => {
                write!(f, "the saved value of `{name}` does not fit this interface")
            }
        }
    }
}

impl std::error::Error for SavedInputError {}

pub(crate) fn write(
    document: &Document,
    state: &BTreeMap<String, Value>,
    limits: &Limits,
) -> Result<String, SavedInputError> {
    if !document.is_complete() {
        return Err(SavedInputError::Incomplete);
    }
    let input = document
        .state()
        .iter()
        .filter_map(|decl| {
            let value = state.get(&decl.name)?;
            (*value != decl.initial).then(|| (decl.name.clone(), value.to_json()))
        })
        .collect();
    let text = |s: &str| Json::Str(s.into());
    let saved = Json::Obj(vec![
        ("interactiveui".into(), text(PROTOCOL_VERSION)),
        ("name".into(), text(document.name())),
        ("version".into(), text(document.version())),
        ("input".into(), Json::Obj(input)),
    ])
    .to_compact();
    // Never hand out what `read` would refuse.
    if saved.len() > limits.source_bytes {
        return Err(SavedInputError::TooLarge);
    }
    Ok(saved)
}

/// The complete state that `saved` describes.
pub(crate) fn read(
    document: &Document,
    saved: &str,
    limits: &Limits,
) -> Result<BTreeMap<String, Value>, SavedInputError> {
    if !document.is_complete() {
        return Err(SavedInputError::Incomplete);
    }
    if saved.len() > limits.source_bytes {
        return Err(SavedInputError::TooLarge);
    }
    let unreadable = |why: &str| SavedInputError::Unreadable(why.into());
    let json = Json::parse(saved, DEPTH).map_err(|e| SavedInputError::Unreadable(e.to_string()))?;
    let members = json.as_obj().ok_or_else(|| unreadable("not an object"))?;
    let (mut protocol, mut name, mut version, mut input) = (None, None, None, None);
    for (key, value) in members {
        match key.as_str() {
            "interactiveui" => protocol = value.as_str(),
            "name" => name = value.as_str(),
            "version" => version = value.as_str(),
            "input" => input = value.as_obj(),
            _ => return Err(unreadable("it has an unknown member")),
        }
    }
    let (Some(protocol), Some(name), Some(version), Some(input)) = (protocol, name, version, input)
    else {
        return Err(unreadable("a member is missing or has the wrong type"));
    };
    if protocol != PROTOCOL_VERSION {
        return Err(unreadable("it belongs to another protocol version"));
    }
    if (name, version) != (document.name(), document.version()) {
        return Err(SavedInputError::OtherInterface);
    }

    let mut state: BTreeMap<String, Value> = document
        .state()
        .iter()
        .map(|decl| (decl.name.clone(), decl.initial.clone()))
        .collect();
    for (name, value) in input {
        // The name can come from anywhere, so show it short and harmless.
        let misfit = || {
            SavedInputError::DoesNotFit(
                name.chars().take(64).flat_map(char::escape_debug).collect(),
            )
        };
        let decl = document
            .state()
            .iter()
            .find(|decl| decl.name == *name)
            .ok_or_else(misfit)?;
        let value = Value::from_json(value)
            .and_then(|value| value.coerce(decl.ty))
            .filter(|value| is_possible(value, limits))
            .ok_or_else(misfit)?;
        state.insert(name.clone(), value);
    }
    Ok(state)
}

/// Whether a running interface could hold this value. Actions may go beyond
/// the range of a control, so that range is not asked for here.
fn is_possible(value: &Value, limits: &Limits) -> bool {
    match value {
        Value::Str(text) => text.len() <= limits.computed_string_bytes && check_text(text).is_ok(),
        Value::List(items) => items.iter().all(|item| is_possible(item, limits)),
        Value::Num(n) => n.is_finite(),
        Value::Bool(_) | Value::Int(_) => true,
    }
}
