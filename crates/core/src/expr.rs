//! The bounded expression language: types, evaluation and JSON form.
//!
//! Expressions are pure and total. They cannot loop, call host code or observe
//! time, randomness or the environment, and every evaluation draws from a
//! finite budget. Only operations with exactly specified IEEE 754 results are
//! offered, so a document computes the same values on every platform.

use crate::diagnostic::{check_text, Code, Diagnostic};
use crate::json::Json;
use crate::limits::Limits;
use crate::value::{Type, Value, MAX_SAFE_INTEGER, MIN_SAFE_INTEGER};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

const BINARY_NAMES: [(BinaryOp, &str); 13] = [
    (BinaryOp::Or, "or"),
    (BinaryOp::And, "and"),
    (BinaryOp::Eq, "eq"),
    (BinaryOp::Ne, "ne"),
    (BinaryOp::Lt, "lt"),
    (BinaryOp::Le, "le"),
    (BinaryOp::Gt, "gt"),
    (BinaryOp::Ge, "ge"),
    (BinaryOp::Add, "add"),
    (BinaryOp::Sub, "sub"),
    (BinaryOp::Mul, "mul"),
    (BinaryOp::Div, "div"),
    (BinaryOp::Rem, "rem"),
];

impl BinaryOp {
    fn name(self) -> &'static str {
        BINARY_NAMES
            .iter()
            .find(|(op, _)| *op == self)
            .map_or("", |(_, name)| name)
    }
}

/// The complete set of callable functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    Abs,
    Avg,
    Ceil,
    Clamp,
    Concat,
    Count,
    Floor,
    Format,
    Length,
    Max,
    Min,
    Pow,
    Round,
    Sqrt,
    Sum,
}

const FUNCTIONS: [(Function, &str, usize, usize); 15] = [
    (Function::Abs, "abs", 1, 1),
    (Function::Avg, "avg", 1, 1),
    (Function::Ceil, "ceil", 1, 1),
    (Function::Clamp, "clamp", 3, 3),
    (Function::Concat, "concat", 1, 32),
    (Function::Count, "count", 1, 1),
    (Function::Floor, "floor", 1, 1),
    (Function::Format, "format", 2, 2),
    (Function::Length, "length", 1, 1),
    (Function::Max, "max", 2, 32),
    (Function::Min, "min", 2, 32),
    (Function::Pow, "pow", 2, 2),
    (Function::Round, "round", 1, 2),
    (Function::Sqrt, "sqrt", 1, 1),
    (Function::Sum, "sum", 1, 1),
];

impl Function {
    pub fn from_name(name: &str) -> Option<Function> {
        FUNCTIONS.iter().find(|f| f.1 == name).map(|f| f.0)
    }

    pub fn name(self) -> &'static str {
        self.entry().1
    }

    /// Every function name, in alphabetical order.
    pub fn names() -> impl Iterator<Item = &'static str> {
        FUNCTIONS.iter().map(|f| f.1)
    }

    fn entry(self) -> &'static (Function, &'static str, usize, usize) {
        FUNCTIONS
            .iter()
            .find(|f| f.0 == self)
            .unwrap_or(&FUNCTIONS[0])
    }
}

/// A side-effect-free expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal(Value),
    Ref(String),
    List(Vec<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(Function, Vec<Expr>),
}

/// Why an expression has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalError {
    DivisionByZero,
    OutOfRange,
    WrongType,
    EmptyList,
    TextTooLong,
    BudgetExhausted,
    /// The expression uses a name that has no value.
    Unavailable,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EvalError::DivisionByZero => "division by zero",
            EvalError::OutOfRange => "result is out of range",
            EvalError::WrongType => "a list item has the wrong type",
            EvalError::EmptyList => "the list is empty",
            EvalError::TextTooLong => "text is too long",
            EvalError::BudgetExhausted => "calculation is too large",
            EvalError::Unavailable => "depends on an unavailable value",
        })
    }
}

impl std::error::Error for EvalError {}

/// Remaining work for one evaluation pass.
pub(crate) struct Budget {
    steps: usize,
    text: usize,
}

impl Budget {
    pub(crate) fn new(limits: &Limits) -> Self {
        Budget {
            steps: limits.evaluation_steps,
            text: limits.computed_string_bytes,
        }
    }

    pub(crate) fn spend(&mut self, steps: usize) -> Result<(), EvalError> {
        match self.steps.checked_sub(steps) {
            Some(left) => {
                self.steps = left;
                Ok(())
            }
            None => {
                self.steps = 0;
                Err(EvalError::BudgetExhausted)
            }
        }
    }
}

fn number(n: f64) -> Result<Value, EvalError> {
    if n.is_finite() {
        // Adding zero turns -0.0 into 0.0 so equal results print identically.
        Ok(Value::Num(n + 0.0))
    } else {
        Err(EvalError::OutOfRange)
    }
}

fn integer(i: Option<i64>) -> Result<Value, EvalError> {
    match i {
        Some(i) if (MIN_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i) => Ok(Value::Int(i)),
        _ => Err(EvalError::OutOfRange),
    }
}

fn whole(n: f64) -> Result<Value, EvalError> {
    if n.abs() <= MAX_SAFE_INTEGER as f64 {
        Ok(Value::Int(n as i64))
    } else {
        Err(EvalError::OutOfRange)
    }
}

fn mismatch(message: String) -> Diagnostic {
    Diagnostic::new(Code::TypeMismatch, message)
}

impl Expr {
    /// Build a list, folding it to a literal when every item is a literal.
    pub(crate) fn list(items: Vec<Expr>) -> Expr {
        if items.iter().all(|i| matches!(i, Expr::Literal(_))) {
            Expr::Literal(Value::List(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        Expr::Literal(v) => Some(v),
                        _ => None,
                    })
                    .collect(),
            ))
        } else {
            Expr::List(items)
        }
    }

    /// Build a negation, folding numeric literals.
    pub(crate) fn negate(inner: Expr) -> Expr {
        match inner {
            Expr::Literal(Value::Int(i)) => Expr::Literal(Value::Int(-i)),
            Expr::Literal(Value::Num(n)) => Expr::Literal(Value::Num(0.0 - n)),
            other => Expr::Unary(UnaryOp::Neg, Box::new(other)),
        }
    }

    fn children(&self) -> Vec<&Expr> {
        match self {
            Expr::Literal(_) | Expr::Ref(_) => Vec::new(),
            Expr::List(items) | Expr::Call(_, items) => items.iter().collect(),
            Expr::Unary(_, a) => vec![a],
            Expr::Binary(_, a, b) => vec![a, b],
            Expr::If(a, b, c) => vec![a, b, c],
        }
    }

    /// Check size limits and literal contents.
    pub(crate) fn check_bounds(&self, limits: &Limits) -> Result<(), Diagnostic> {
        let mut nodes = 0;
        let mut stack = vec![(self, 1)];
        while let Some((expr, depth)) = stack.pop() {
            nodes += 1;
            if nodes > limits.expression_nodes || depth > limits.expression_depth {
                return Err(Diagnostic::new(
                    Code::LimitExceeded,
                    "expression is too large",
                ));
            }
            if let Expr::Literal(value) = expr {
                check_literal(value, limits)?;
            }
            stack.extend(expr.children().into_iter().map(|c| (c, depth + 1)));
        }
        Ok(())
    }

    /// Infer the type of this expression, resolving names with `lookup`.
    pub(crate) fn infer(&self, lookup: &dyn Fn(&str) -> Option<Type>) -> Result<Type, Diagnostic> {
        match self {
            Expr::Literal(value) => Ok(value.type_of()),
            Expr::Ref(name) => lookup(name).ok_or_else(|| {
                Diagnostic::new(
                    Code::UnknownReference,
                    format!("`{name}` is not a state variable or an earlier computed value"),
                )
            }),
            Expr::List(items) => {
                for item in items {
                    let ty = item.infer(lookup)?;
                    let nested_row = matches!(item, Expr::List(_) | Expr::Literal(_));
                    if ty == Type::List && !nested_row {
                        return Err(mismatch("a list item must be a single value".into()));
                    }
                    if let Expr::Literal(Value::List(row)) = item {
                        if row.iter().any(|cell| matches!(cell, Value::List(_))) {
                            return Err(mismatch("lists can be nested only once".into()));
                        }
                    }
                    if let Expr::List(row) = item {
                        for cell in row {
                            if cell.infer(lookup)? == Type::List {
                                return Err(mismatch("lists can be nested only once".into()));
                            }
                        }
                    }
                }
                Ok(Type::List)
            }
            Expr::Unary(UnaryOp::Neg, a) => match a.infer(lookup)? {
                ty if ty.is_numeric() => Ok(ty),
                ty => Err(mismatch(format!("cannot negate a {ty}"))),
            },
            Expr::Unary(UnaryOp::Not, a) => match a.infer(lookup)? {
                Type::Boolean => Ok(Type::Boolean),
                ty => Err(mismatch(format!("`!` needs a boolean, not a {ty}"))),
            },
            Expr::Binary(op, a, b) => infer_binary(*op, a.infer(lookup)?, b.infer(lookup)?),
            Expr::If(cond, then, other) => {
                let ty = cond.infer(lookup)?;
                if ty != Type::Boolean {
                    return Err(mismatch(format!(
                        "a condition must be a boolean, not a {ty}"
                    )));
                }
                let (a, b) = (then.infer(lookup)?, other.infer(lookup)?);
                if a == b {
                    Ok(a)
                } else if a.is_numeric() && b.is_numeric() {
                    Ok(Type::Number)
                } else {
                    Err(mismatch(format!(
                        "both results of a condition must have the same type, not {a} and {b}"
                    )))
                }
            }
            Expr::Call(function, args) => infer_call(*function, args, lookup),
        }
    }

    pub(crate) fn eval(
        &self,
        lookup: &dyn Fn(&str) -> Result<Value, EvalError>,
        budget: &mut Budget,
    ) -> Result<Value, EvalError> {
        budget.spend(1)?;
        match self {
            Expr::Literal(value) => {
                budget.spend(value.weight())?;
                Ok(value.clone())
            }
            Expr::Ref(name) => {
                let value = lookup(name)?;
                budget.spend(value.weight())?;
                Ok(value)
            }
            Expr::List(items) => items
                .iter()
                .map(|i| i.eval(lookup, budget))
                .collect::<Result<_, _>>()
                .map(Value::List),
            Expr::Unary(op, a) => match (op, a.eval(lookup, budget)?) {
                (UnaryOp::Neg, Value::Int(i)) => integer(i.checked_neg()),
                (UnaryOp::Neg, Value::Num(n)) => number(-n),
                (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                _ => Err(EvalError::WrongType),
            },
            Expr::Binary(op @ (BinaryOp::And | BinaryOp::Or), a, b) => {
                match a.eval(lookup, budget)? {
                    Value::Bool(left) if left == (*op == BinaryOp::Or) => Ok(Value::Bool(left)),
                    Value::Bool(_) => b.eval(lookup, budget),
                    _ => Err(EvalError::WrongType),
                }
            }
            Expr::Binary(op, a, b) => {
                let left = a.eval(lookup, budget)?;
                let right = b.eval(lookup, budget)?;
                eval_binary(*op, &left, &right)
            }
            Expr::If(cond, then, other) => match cond.eval(lookup, budget)? {
                Value::Bool(true) => then.eval(lookup, budget),
                Value::Bool(false) => other.eval(lookup, budget),
                _ => Err(EvalError::WrongType),
            },
            Expr::Call(function, args) => {
                let args = args
                    .iter()
                    .map(|a| a.eval(lookup, budget))
                    .collect::<Result<Vec<_>, _>>()?;
                eval_call(*function, &args, budget)
            }
        }
    }

    pub fn to_json(&self) -> Json {
        let args = |items: &[&Expr]| Json::Arr(items.iter().map(|e| e.to_json()).collect());
        let op = |name: &str, items: &[&Expr]| {
            Json::Obj(vec![
                ("op".into(), Json::Str(name.into())),
                ("args".into(), args(items)),
            ])
        };
        match self {
            Expr::Literal(value) => Json::Obj(vec![("value".into(), value.to_json())]),
            Expr::Ref(name) => Json::Obj(vec![("ref".into(), Json::Str(name.clone()))]),
            Expr::List(items) => Json::Obj(vec![(
                "list".into(),
                Json::Arr(items.iter().map(Expr::to_json).collect()),
            )]),
            Expr::Unary(UnaryOp::Neg, a) => op("neg", &[a]),
            Expr::Unary(UnaryOp::Not, a) => op("not", &[a]),
            Expr::Binary(o, a, b) => op(o.name(), &[a, b]),
            Expr::If(a, b, c) => op("if", &[a, b, c]),
            Expr::Call(function, items) => Json::Obj(vec![
                ("call".into(), Json::Str(function.name().into())),
                (
                    "args".into(),
                    Json::Arr(items.iter().map(Expr::to_json).collect()),
                ),
            ]),
        }
    }

    /// Recursion is bounded by the nesting limit already applied to the JSON.
    pub(crate) fn from_json(json: &Json) -> Result<Expr, Diagnostic> {
        let bad = |message: &str| Diagnostic::new(Code::InvalidStructure, message);
        let members = json
            .as_obj()
            .ok_or_else(|| bad("an expression must be an object"))?;
        let exprs = |json: &Json| -> Result<Vec<Expr>, Diagnostic> {
            json.as_arr()
                .ok_or_else(|| bad("expression arguments must be an array"))?
                .iter()
                .map(Expr::from_json)
                .collect()
        };
        let entries: Vec<(&str, &Json)> = members.iter().map(|(k, v)| (k.as_str(), v)).collect();
        match entries.as_slice() {
            [("value", value)] => Value::from_json(value)
                .map(Expr::Literal)
                .ok_or_else(|| bad("a literal cannot be null or an object")),
            [("ref", Json::Str(name))] => Ok(Expr::Ref(name.clone())),
            [("list", items)] => Ok(Expr::list(exprs(items)?)),
            [("call", Json::Str(name)), ("args", args)]
            | [("args", args), ("call", Json::Str(name))] => {
                let function = Function::from_name(name).ok_or_else(|| unknown_function(name))?;
                Ok(Expr::Call(function, exprs(args)?))
            }
            [("op", Json::Str(name)), ("args", args)]
            | [("args", args), ("op", Json::Str(name))] => {
                let mut args = exprs(args)?.into_iter();
                let expr = match (name.as_str(), args.next(), args.next(), args.next()) {
                    ("neg", Some(a), None, None) => Expr::negate(a),
                    ("not", Some(a), None, None) => Expr::Unary(UnaryOp::Not, Box::new(a)),
                    ("if", Some(a), Some(b), Some(c)) => {
                        Expr::If(Box::new(a), Box::new(b), Box::new(c))
                    }
                    (name, Some(a), Some(b), None) => {
                        let op = BINARY_NAMES
                            .iter()
                            .find(|(_, n)| *n == name)
                            .ok_or_else(|| bad("unknown operator"))?
                            .0;
                        Expr::Binary(op, Box::new(a), Box::new(b))
                    }
                    _ => return Err(bad("unknown operator or wrong number of arguments")),
                };
                if args.next().is_some() {
                    return Err(bad("operator has too many arguments"));
                }
                Ok(expr)
            }
            _ => Err(bad("unrecognized expression")),
        }
    }
}

pub(crate) fn unknown_function(name: &str) -> Diagnostic {
    Diagnostic::new(
        Code::UnknownFunction,
        format!("`{name}` is not an available function"),
    )
}

/// Check text safety, list shape and sizes of one literal.
pub(crate) fn check_literal(value: &Value, limits: &Limits) -> Result<(), Diagnostic> {
    fn scalars(value: &Value, limits: &Limits, depth: usize) -> Result<usize, Diagnostic> {
        match value {
            Value::Str(s) => {
                if s.len() > limits.string_bytes {
                    return Err(Diagnostic::new(Code::LimitExceeded, "text is too long"));
                }
                check_text(s)?;
                Ok(1)
            }
            Value::List(_) if depth == 2 => Err(mismatch("lists can be nested only once".into())),
            Value::List(items) => items
                .iter()
                .try_fold(1, |n, item| Ok(n + scalars(item, limits, depth + 1)?)),
            _ => Ok(1),
        }
    }
    if scalars(value, limits, 0)? > limits.list_items.saturating_add(1) {
        return Err(Diagnostic::new(Code::LimitExceeded, "list is too long"));
    }
    Ok(())
}

fn infer_binary(op: BinaryOp, a: Type, b: Type) -> Result<Type, Diagnostic> {
    let numeric = a.is_numeric() && b.is_numeric();
    match op {
        BinaryOp::And | BinaryOp::Or if a == Type::Boolean && b == Type::Boolean => {
            Ok(Type::Boolean)
        }
        BinaryOp::Eq | BinaryOp::Ne if numeric || (a == b && a.is_scalar()) => Ok(Type::Boolean),
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge if numeric => Ok(Type::Boolean),
        BinaryOp::Div if numeric => Ok(Type::Number),
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Rem if numeric => {
            Ok(join_numeric(a, b))
        }
        BinaryOp::Add if a == Type::String || b == Type::String => Err(mismatch(
            "`+` adds numbers; use concat(...) to join text".into(),
        )),
        _ => Err(mismatch(format!(
            "operator `{}` cannot combine {a} and {b}",
            op.name()
        ))),
    }
}

fn join_numeric(a: Type, b: Type) -> Type {
    if a == Type::Integer && b == Type::Integer {
        Type::Integer
    } else {
        Type::Number
    }
}

fn infer_call(
    function: Function,
    args: &[Expr],
    lookup: &dyn Fn(&str) -> Option<Type>,
) -> Result<Type, Diagnostic> {
    let (_, name, min, max) = *function.entry();
    if args.len() < min || args.len() > max {
        let expected = if min == max {
            format!("{min}")
        } else {
            format!("{min} to {max}")
        };
        return Err(mismatch(format!(
            "`{name}` takes {expected} argument(s), not {}",
            args.len()
        )));
    }
    let types = args
        .iter()
        .map(|a| a.infer(lookup))
        .collect::<Result<Vec<_>, _>>()?;
    let want = |ok: bool, what: &str| {
        if ok {
            Ok(())
        } else {
            Err(mismatch(format!("`{name}` needs {what}")))
        }
    };
    match function {
        Function::Sum | Function::Avg | Function::Count => {
            want(types[0] == Type::List, "a list")?;
            Ok(if function == Function::Count {
                Type::Integer
            } else {
                Type::Number
            })
        }
        Function::Length => {
            want(types[0] == Type::String, "text")?;
            Ok(Type::Integer)
        }
        Function::Concat => {
            want(types.iter().all(|t| t.is_scalar()), "single values")?;
            Ok(Type::String)
        }
        Function::Format | Function::Pow | Function::Round => {
            want(types[0].is_numeric(), "a number first")?;
            // A power may be calculated, such as `years * 12`, and is checked for being whole later.
            let calculated = function == Function::Pow && types[1].is_numeric();
            want(
                calculated || types.get(1).is_none_or(|t| *t == Type::Integer),
                "an integer second",
            )?;
            Ok(match function {
                Function::Format => Type::String,
                Function::Round if types.len() == 1 => Type::Integer,
                _ => Type::Number,
            })
        }
        _ => {
            want(types.iter().all(|t| t.is_numeric()), "numbers")?;
            Ok(match function {
                Function::Ceil | Function::Floor => Type::Integer,
                Function::Sqrt => Type::Number,
                _ => types.into_iter().fold(Type::Integer, join_numeric),
            })
        }
    }
}

/// `x` with exactly `digits` decimals, rounded as a person would on paper.
///
/// 1.5 * 0.15 * 5 is 1.125, but its nearest binary number lies just below. So the
/// first 15 significant digits decide, which every such number keeps, and halves
/// go away from zero. Never gives "-0".
fn rounded(x: f64, digits: usize) -> String {
    // No binary number this large has a digit to round that anyone wrote.
    if x.abs() >= 1e15 {
        return format!("{x:.digits$}");
    }
    let text = format!("{:.14e}", x.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let all: u128 = mantissa.replace('.', "").parse().unwrap_or(0);
    let exponent: i32 = exponent.parse().unwrap_or(0);
    // `all` counts units of 10^(exponent - 14); make it count units of 10^-digits.
    let shift = 14 - exponent - digits as i32;
    let units = match shift {
        ..=0 => all * 10u128.pow(shift.unsigned_abs()),
        1..=16 => {
            let step = 10u128.pow(shift.unsigned_abs());
            (all + step / 2) / step
        }
        _ => 0,
    };
    let sign = if x < 0.0 && units > 0 { "-" } else { "" };
    let plain = format!("{units:0>width$}", width = digits + 1);
    let (whole, part) = plain.split_at(plain.len() - digits);
    if digits == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part}")
    }
}

fn floats(a: &Value, b: &Value) -> Result<(f64, f64), EvalError> {
    a.as_f64().zip(b.as_f64()).ok_or(EvalError::WrongType)
}

fn eval_binary(op: BinaryOp, a: &Value, b: &Value) -> Result<Value, EvalError> {
    match op {
        BinaryOp::Eq | BinaryOp::Ne => {
            let equal = match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => x == y,
                _ => a == b,
            };
            return Ok(Value::Bool(equal == (op == BinaryOp::Eq)));
        }
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            let (x, y) = floats(a, b)?;
            return Ok(Value::Bool(match op {
                BinaryOp::Lt => x < y,
                BinaryOp::Le => x <= y,
                BinaryOp::Gt => x > y,
                _ => x >= y,
            }));
        }
        _ => {}
    }
    if let (Value::Int(x), Value::Int(y)) = (a, b) {
        match op {
            BinaryOp::Add => return integer(x.checked_add(*y)),
            BinaryOp::Sub => return integer(x.checked_sub(*y)),
            BinaryOp::Mul => return integer(x.checked_mul(*y)),
            BinaryOp::Rem if *y == 0 => return Err(EvalError::DivisionByZero),
            BinaryOp::Rem => return integer(x.checked_rem(*y)),
            _ => {}
        }
    }
    let (x, y) = floats(a, b)?;
    match op {
        BinaryOp::Add => number(x + y),
        BinaryOp::Sub => number(x - y),
        BinaryOp::Mul => number(x * y),
        BinaryOp::Div | BinaryOp::Rem if y == 0.0 => Err(EvalError::DivisionByZero),
        BinaryOp::Div => number(x / y),
        BinaryOp::Rem => number(x % y),
        _ => Err(EvalError::WrongType),
    }
}

fn numbers(list: &Value, budget: &mut Budget) -> Result<Vec<f64>, EvalError> {
    let Value::List(items) = list else {
        return Err(EvalError::WrongType);
    };
    budget.spend(items.len())?;
    items
        .iter()
        .map(|i| i.as_f64().ok_or(EvalError::WrongType))
        .collect()
}

/// Repeated multiplication, because `powf` is not exact across platforms.
/// A whole power, also from a calculation that is whole except for the last binary digits,
/// such as 0.1 * 30. A real fraction is refused: its result would depend on the platform.
fn whole_power(value: &Value) -> Result<i64, EvalError> {
    if let Value::Int(exponent) = value {
        return Ok(*exponent);
    }
    let exact = value.as_f64().ok_or(EvalError::WrongType)?;
    let near = exact.round();
    if near.abs() > 1024.0 || (exact - near).abs() > 1e-9 {
        return Err(EvalError::OutOfRange);
    }
    Ok(near as i64)
}

fn power(base: f64, exponent: i64) -> Result<Value, EvalError> {
    if exponent.abs() > 1024 {
        return Err(EvalError::OutOfRange);
    }
    let mut result = 1.0;
    for _ in 0..exponent.abs() {
        result *= base;
    }
    if exponent < 0 {
        if result == 0.0 {
            return Err(EvalError::DivisionByZero);
        }
        result = 1.0 / result;
    }
    number(result)
}

fn decimals(digits: &Value) -> Result<usize, EvalError> {
    match digits {
        Value::Int(d @ 0..=12) => Ok(*d as usize),
        _ => Err(EvalError::OutOfRange),
    }
}

fn eval_call(function: Function, args: &[Value], budget: &mut Budget) -> Result<Value, EvalError> {
    let first = args.first().ok_or(EvalError::WrongType)?;
    let float = |v: &Value| v.as_f64().ok_or(EvalError::WrongType);
    match function {
        Function::Abs => match first {
            Value::Int(i) => integer(i.checked_abs()),
            v => number(float(v)?.abs()),
        },
        Function::Ceil => whole(float(first)?.ceil()),
        Function::Floor => whole(float(first)?.floor()),
        Function::Round => match args.get(1) {
            None => whole(
                rounded(float(first)?, 0)
                    .parse()
                    .map_err(|_| EvalError::OutOfRange)?,
            ),
            Some(digits) => number(
                rounded(float(first)?, decimals(digits)?)
                    .parse()
                    .map_err(|_| EvalError::OutOfRange)?,
            ),
        },
        Function::Sqrt => match float(first)? {
            n if n < 0.0 => Err(EvalError::OutOfRange),
            n => number(n.sqrt()),
        },
        Function::Pow => {
            let exponent = whole_power(args.get(1).ok_or(EvalError::WrongType)?)?;
            budget.spend(exponent.unsigned_abs().min(1024) as usize)?;
            power(float(first)?, exponent)
        }
        Function::Min | Function::Max => {
            let mut best = first;
            for candidate in &args[1..] {
                let (x, y) = floats(candidate, best)?;
                if (function == Function::Min && x < y) || (function == Function::Max && x > y) {
                    best = candidate;
                }
            }
            widen(best.clone(), args)
        }
        Function::Clamp => {
            let [value, low, high] = args else {
                return Err(EvalError::WrongType);
            };
            if float(low)? > float(high)? {
                return Err(EvalError::OutOfRange);
            }
            let picked = if float(value)? < float(low)? {
                low
            } else if float(value)? > float(high)? {
                high
            } else {
                value
            };
            widen(picked.clone(), args)
        }
        Function::Sum => number(numbers(first, budget)?.iter().sum()),
        Function::Avg => {
            let items = numbers(first, budget)?;
            if items.is_empty() {
                return Err(EvalError::EmptyList);
            }
            number(items.iter().sum::<f64>() / items.len() as f64)
        }
        Function::Count => match first {
            Value::List(items) => integer(i64::try_from(items.len()).ok()),
            _ => Err(EvalError::WrongType),
        },
        Function::Length => match first {
            Value::Str(s) => {
                budget.spend(s.len() / 32)?;
                integer(i64::try_from(s.chars().count()).ok())
            }
            _ => Err(EvalError::WrongType),
        },
        Function::Format => {
            let digits = decimals(args.get(1).ok_or(EvalError::WrongType)?)?;
            Ok(Value::Str(rounded(float(first)?, digits)))
        }
        Function::Concat => {
            let mut out = String::new();
            for arg in args {
                out.push_str(&arg.to_string());
                if out.len() > budget.text {
                    return Err(EvalError::TextTooLong);
                }
            }
            budget.spend(out.len() / 32)?;
            Ok(Value::Str(out))
        }
    }
}

/// Keep the runtime type in step with the inferred type of a mixed call.
fn widen(value: Value, args: &[Value]) -> Result<Value, EvalError> {
    if args.iter().all(|a| matches!(a, Value::Int(_))) {
        Ok(value)
    } else {
        value.coerce(Type::Number).ok_or(EvalError::WrongType)
    }
}

#[cfg(test)]
mod rounding {
    use super::rounded;

    #[test]
    fn it_rounds_as_on_paper() {
        for (x, digits, text) in [
            (1.5 * 0.15 * 5.0, 2, "1.13"),
            (0.15 * 1.5, 2, "0.23"),
            (1.005, 2, "1.01"),
            (2.675, 2, "2.68"),
            (-2.675, 2, "-2.68"),
            (2.665, 2, "2.67"),
            (0.1 + 0.2, 12, "0.300000000000"),
            (2.4999, 0, "2"),
            (2.5, 0, "3"),
            (-0.004, 2, "0.00"),
            (0.005, 2, "0.01"),
            (0.0049, 2, "0.00"),
            (1e-300, 12, "0.000000000000"),
            (0.0, 0, "0"),
            (999.995, 2, "1000.00"),
            (999_999_999_999_999.0, 0, "999999999999999"),
            (123_456_789_012.345, 2, "123456789012.35"),
            (9_007_199_254_740_991.0, 0, "9007199254740991"),
            (1e21, 1, "1000000000000000000000.0"),
        ] {
            assert_eq!(rounded(x, digits), text, "{x} to {digits}");
        }
    }

    #[test]
    fn it_never_moves_a_number_by_more_than_half_a_step() {
        let mut seed = 7u64;
        for _ in 0..200_000 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let digits = (seed >> 60) as usize % 7;
            let x = ((seed >> 20) as i32 as f64) / 10f64.powi((seed % 9) as i32);
            let y: f64 = rounded(x, digits).parse().unwrap();
            let half = 0.5 / 10f64.powi(digits as i32);
            assert!(
                (x - y).abs() <= half * (1.0 + 1e-6) + x.abs() * 1e-14,
                "{x} {digits} {y}"
            );
        }
    }
}

#[cfg(test)]
mod powers {
    use super::{whole_power, Value};

    #[test]
    fn only_whole_powers_are_accepted() {
        for (given, power) in [
            (360.0, 360),
            (-360.0, -360),
            (0.1 * 30.0, 3),
            (0.0, 0),
            (1024.0, 1024),
        ] {
            assert_eq!(whole_power(&Value::Num(given)).ok(), Some(power), "{given}");
        }
        for refused in [0.5, 56.4, -1.001, 1025.0, 1e300] {
            assert!(whole_power(&Value::Num(refused)).is_err(), "{refused}");
        }
        assert!(whole_power(&Value::Str("2".into())).is_err());
    }
}
