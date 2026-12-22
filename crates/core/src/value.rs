//! Runtime values and their static types.

use crate::json::Json;
use std::fmt;

/// Largest integer every JSON implementation represents exactly (2^53 - 1).
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
/// Smallest integer every JSON implementation represents exactly.
pub const MIN_SAFE_INTEGER: i64 = -MAX_SAFE_INTEGER;

/// The type of a state variable or expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Boolean,
    Integer,
    Number,
    String,
    List,
}

impl Type {
    pub fn name(self) -> &'static str {
        match self {
            Type::Boolean => "boolean",
            Type::Integer => "integer",
            Type::Number => "number",
            Type::String => "string",
            Type::List => "list",
        }
    }

    pub fn from_name(name: &str) -> Option<Type> {
        [
            Type::Boolean,
            Type::Integer,
            Type::Number,
            Type::String,
            Type::List,
        ]
        .into_iter()
        .find(|t| t.name() == name)
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, Type::Integer | Type::Number)
    }

    pub fn is_scalar(self) -> bool {
        self != Type::List
    }

    /// Whether a value of type `from` can be stored where `self` is expected.
    /// Integers widen to numbers; numbers never narrow implicitly.
    pub fn accepts(self, from: Type) -> bool {
        self == from || (self == Type::Number && from == Type::Integer)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A plain data value. Numbers are always finite.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    List(Vec<Value>),
}

impl Value {
    pub fn type_of(&self) -> Type {
        match self {
            Value::Bool(_) => Type::Boolean,
            Value::Int(_) => Type::Integer,
            Value::Num(_) => Type::Number,
            Value::Str(_) => Type::String,
            Value::List(_) => Type::List,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            // Exact: integers are limited to the 53-bit safe range.
            Value::Int(i) => Some(*i as f64),
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// Convert to `ty` when the conversion is lossless and implicit.
    pub fn coerce(self, ty: Type) -> Option<Value> {
        match (self, ty) {
            (Value::Int(i), Type::Number) => Some(Value::Num(i as f64)),
            (value, ty) if value.type_of() == ty => Some(value),
            _ => None,
        }
    }

    /// Relative cost of copying this value, used by the evaluation budget.
    pub(crate) fn weight(&self) -> usize {
        match self {
            Value::Str(s) => 1 + s.len() / 32,
            Value::List(items) => 1 + items.iter().map(Value::weight).sum::<usize>(),
            _ => 1,
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            Value::Bool(b) => Json::Bool(*b),
            Value::Int(i) => Json::Int(*i),
            Value::Num(n) => Json::Num(*n),
            Value::Str(s) => Json::Str(s.clone()),
            Value::List(items) => Json::Arr(items.iter().map(Value::to_json).collect()),
        }
    }

    /// `None` when the JSON holds something with no value form (null, object).
    pub fn from_json(json: &Json) -> Option<Value> {
        Some(match json {
            Json::Bool(b) => Value::Bool(*b),
            Json::Int(i) => Value::Int(*i),
            Json::Num(n) => Value::Num(*n),
            Json::Str(s) => Value::Str(s.clone()),
            Json::Arr(items) => Value::List(
                items
                    .iter()
                    .map(Value::from_json)
                    .collect::<Option<Vec<_>>>()?,
            ),
            Json::Null | Json::Obj(_) => return None,
        })
    }
}

/// Human-readable form used by `concat`, text properties and text fallbacks.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Bool(b) => f.write_str(if *b { "yes" } else { "no" }),
            Value::Int(i) => write!(f, "{i}"),
            Value::Num(n) => write!(f, "{n}"),
            Value::Str(s) => f.write_str(s),
            Value::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                Ok(())
            }
        }
    }
}
