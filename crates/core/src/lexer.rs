//! Incremental tokenizer.
//!
//! Text arrives in arbitrary pieces. A token is only produced once the
//! following input can no longer change it, so tokens never need revising.

use crate::diagnostic::{check_text, Code, Diagnostic, Position};
use crate::limits::Limits;
use crate::value::MAX_SAFE_INTEGER;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tok {
    Ident(String),
    Int(i64),
    Num(f64),
    Str(String),
    Sym(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    pub tok: Tok,
    pub at: Position,
}

/// Longest symbols first, so `<=` wins over `<`.
const SYMBOLS: [&str; 26] = [
    "&&", "||", "==", "!=", "<=", ">=", "{", "}", "(", ")", "[", "]", ":", ",", ";", "?", ".", "+",
    "-", "*", "/", "%", "=", "<", ">", "!",
];

#[derive(Debug)]
pub(crate) struct Lexer {
    buffer: String,
    pos: usize,
    received: usize,
    at: Position,
    in_comment: bool,
}

enum Scan {
    Token(Tok, usize),
    NeedMore,
}

impl Lexer {
    pub(crate) fn new() -> Self {
        Lexer {
            buffer: String::new(),
            pos: 0,
            received: 0,
            at: Position { line: 1, column: 1 },
            in_comment: false,
        }
    }

    pub(crate) fn position(&self) -> Position {
        self.at
    }

    /// Consume `text`, appending every completed token to `out`. With `end`
    /// set, the final token is completed by the end of input.
    pub(crate) fn push(
        &mut self,
        text: &str,
        end: bool,
        limits: &Limits,
        out: &mut Vec<Token>,
    ) -> Result<(), Diagnostic> {
        self.received = self.received.saturating_add(text.len());
        if self.received > limits.source_bytes {
            return Err(
                Diagnostic::new(Code::LimitExceeded, "interface source is too long").at(self.at),
            );
        }
        self.buffer.drain(..self.pos);
        self.pos = 0;
        self.buffer.push_str(text);
        loop {
            self.skip_blank(end);
            let rest = &self.buffer[self.pos..];
            if rest.is_empty() || self.in_comment {
                return Ok(());
            }
            let at = self.at;
            match scan(rest, end, limits).map_err(|d| d.at(at))? {
                Scan::NeedMore => return Ok(()),
                Scan::Token(tok, len) => {
                    self.advance(len);
                    out.push(Token { tok, at });
                }
            }
        }
    }

    fn advance(&mut self, len: usize) {
        for c in self.buffer[self.pos..self.pos + len].chars() {
            if c == '\n' {
                self.at.line += 1;
                self.at.column = 1;
            } else {
                self.at.column += 1;
            }
        }
        self.pos += len;
    }

    fn skip_blank(&mut self, end: bool) {
        loop {
            let rest = &self.buffer[self.pos..];
            if self.in_comment {
                match rest.find('\n') {
                    Some(i) => {
                        self.advance(i);
                        self.in_comment = false;
                    }
                    None => {
                        self.advance(rest.len());
                        self.in_comment = !end;
                        return;
                    }
                }
                continue;
            }
            let blank = rest
                .find(|c: char| !matches!(c, ' ' | '\t' | '\n' | '\r'))
                .unwrap_or(rest.len());
            let comment = rest[blank..].starts_with("//");
            self.advance(blank + if comment { 2 } else { 0 });
            if !comment {
                return;
            }
            self.in_comment = true;
        }
    }
}

fn scan(rest: &str, end: bool, limits: &Limits) -> Result<Scan, Diagnostic> {
    let Some(first) = rest.chars().next() else {
        return Ok(Scan::NeedMore);
    };
    if first == '"' {
        return scan_string(rest, end, limits);
    }
    if first.is_ascii_alphabetic() || first == '_' {
        let len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        if len > 64 {
            return Err(Diagnostic::new(Code::LimitExceeded, "name is too long"));
        }
        if len == rest.len() && !end {
            return Ok(Scan::NeedMore);
        }
        return Ok(Scan::Token(Tok::Ident(rest[..len].to_owned()), len));
    }
    if first.is_ascii_digit() {
        return scan_number(rest, end);
    }
    if rest.len() == 1 && !end && matches!(first, '&' | '|' | '=' | '!' | '<' | '>' | '/') {
        return Ok(Scan::NeedMore);
    }
    match SYMBOLS.iter().find(|s| rest.starts_with(**s)) {
        Some(symbol) => Ok(Scan::Token(Tok::Sym(symbol), symbol.len())),
        None => Err(Diagnostic::new(
            Code::Syntax,
            format!("unexpected character {first:?}"),
        )),
    }
}

fn scan_number(rest: &str, end: bool) -> Result<Scan, Diagnostic> {
    let len = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_')))
        .unwrap_or(rest.len());
    if len > 64 {
        return Err(Diagnostic::new(Code::LimitExceeded, "number is too long"));
    }
    if len == rest.len() && !end {
        return Ok(Scan::NeedMore);
    }
    let text = &rest[..len];
    let bad = || Diagnostic::new(Code::Syntax, format!("`{text}` is not a valid number"));
    let (whole, fraction) = match text.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (text, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || (whole.len() > 1 && whole.starts_with('0')) {
        return Err(bad());
    }
    let tok = match fraction {
        None => match whole.parse::<i64>() {
            Ok(i) if i <= MAX_SAFE_INTEGER => Tok::Int(i),
            _ => {
                return Err(Diagnostic::new(
                    Code::LimitExceeded,
                    "integer is outside the interoperable range",
                ))
            }
        },
        Some(f) if digits(f) => Tok::Num(text.parse().map_err(|_| bad())?),
        Some(_) => return Err(bad()),
    };
    Ok(Scan::Token(tok, len))
}

fn scan_string(rest: &str, end: bool, limits: &Limits) -> Result<Scan, Diagnostic> {
    let unterminated = || {
        Diagnostic::new(
            Code::Syntax,
            "text must be closed with `\"` on the same line",
        )
    };
    let mut out = String::new();
    let mut chars = rest.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        if out.len() > limits.string_bytes {
            return Err(Diagnostic::new(Code::LimitExceeded, "text is too long"));
        }
        match c {
            '"' => {
                check_text(&out)?;
                return Ok(Scan::Token(Tok::Str(out), i + 1));
            }
            '\n' | '\r' => return Err(unterminated()),
            '\\' => {
                let Some((_, escape)) = chars.next() else {
                    break;
                };
                match escape {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    '"' | '\\' => out.push(escape),
                    'u' => {
                        let mut code = 0u32;
                        let mut digits = 0;
                        if !matches!(chars.next(), Some((_, '{'))) {
                            if rest.ends_with("\\u") && !end {
                                return Ok(Scan::NeedMore);
                            }
                            return Err(bad_escape());
                        }
                        loop {
                            match chars.next() {
                                Some((_, '}')) if digits > 0 => break,
                                Some((_, h)) if h.is_ascii_hexdigit() && digits < 6 => {
                                    code = code * 16 + h.to_digit(16).unwrap_or(0);
                                    digits += 1;
                                }
                                Some(_) => return Err(bad_escape()),
                                None if end => return Err(unterminated()),
                                None => return Ok(Scan::NeedMore),
                            }
                        }
                        out.push(char::from_u32(code).ok_or_else(bad_escape)?);
                    }
                    _ => return Err(bad_escape()),
                }
            }
            c => out.push(c),
        }
    }
    if end {
        Err(unterminated())
    } else {
        Ok(Scan::NeedMore)
    }
}

fn bad_escape() -> Diagnostic {
    Diagnostic::new(
        Code::Syntax,
        "unknown escape; use \\n, \\t, \\\", \\\\ or \\u{...}",
    )
}
