//! Separates the text of a model's reply from the interfaces in it.
//!
//! An interface stands in a Markdown code block marked `iui`. The reply is
//! read as it arrives, and the result never depends on how it was split.

/// A piece of a reply, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyPart {
    /// Ordinary text, usually Markdown. Other code blocks stay in it.
    Text(String),
    /// An interface begins. Its source follows.
    Start,
    /// Source text of the interface that began last.
    Source(String),
    /// All of the interface has arrived, or the reply stopped inside it.
    End,
}

/// Interfaces read from one reply. Later ones stay visible as code.
const MOST_INTERFACES: usize = 16;
/// Characters of one line kept back while it could still be a fence.
const LONGEST_FENCE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Text,
    /// In a code block of another kind.
    Code(Fence),
    Interface(Fence),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    mark: char,
    length: usize,
}

/// Reads one reply. Give it text with [`push`](Self::push), then call
/// [`end`](Self::end).
#[derive(Debug, Clone)]
pub struct ReplyReader {
    place: Place,
    /// The start of the current line, while it could still be a fence.
    line: String,
    /// Whether the current line is known not to be a fence.
    plain: bool,
    interfaces: usize,
    ended: bool,
}

impl Default for ReplyReader {
    fn default() -> Self {
        ReplyReader::new()
    }
}

impl ReplyReader {
    pub fn new() -> Self {
        ReplyReader {
            place: Place::Text,
            line: String::new(),
            plain: false,
            interfaces: 0,
            ended: false,
        }
    }

    /// Read more text. Up to one short line is kept back when it could turn
    /// out to start or end a code block.
    pub fn push(&mut self, text: &str) -> Vec<ReplyPart> {
        let mut parts = Vec::new();
        if self.ended {
            return parts;
        }
        for c in text.chars() {
            if self.plain {
                self.emit(&mut parts, c.encode_utf8(&mut [0; 4]));
                self.plain = c != '\n';
                continue;
            }
            self.line.push(c);
            if c == '\n' {
                self.finish_line(&mut parts);
            } else if !self.may_be_fence() {
                let line = std::mem::take(&mut self.line);
                self.emit(&mut parts, &line);
                self.plain = true;
            }
        }
        parts
    }

    /// Say that the reply is complete.
    pub fn end(&mut self) -> Vec<ReplyPart> {
        let mut parts = Vec::new();
        if self.ended {
            return parts;
        }
        self.ended = true;
        // A reply often ends with the closing fence and no line break. One
        // that ends with an opening fence has nothing to show in it.
        if !self.line.is_empty() {
            match self.place {
                Place::Text => {
                    let line = std::mem::take(&mut self.line);
                    self.emit(&mut parts, &line);
                }
                _ => self.finish_line(&mut parts),
            }
        }
        if matches!(self.place, Place::Interface(_)) {
            parts.push(ReplyPart::End);
        }
        parts
    }

    fn emit(&self, parts: &mut Vec<ReplyPart>, text: &str) {
        if text.is_empty() {
            return;
        }
        let source = matches!(self.place, Place::Interface(_));
        match parts.last_mut() {
            Some(ReplyPart::Text(last)) if !source => last.push_str(text),
            Some(ReplyPart::Source(last)) if source => last.push_str(text),
            _ if source => parts.push(ReplyPart::Source(text.into())),
            _ => parts.push(ReplyPart::Text(text.into())),
        }
    }

    /// The fence a line starts with, and what follows it.
    fn fence(line: &str) -> Option<(Fence, &str)> {
        let content = line.trim_start_matches(' ');
        let mark = content.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let rest = content.trim_start_matches(mark);
        let length = content.len() - rest.len();
        (line.len() - content.len() <= 3).then_some((Fence { mark, length }, rest))
    }

    fn may_be_fence(&self) -> bool {
        let line = &self.line;
        if line.len() <= 3 && line.chars().all(|c| c == ' ') {
            return true;
        }
        let Some((fence, rest)) = Self::fence(line) else {
            return false;
        };
        if line.len() > LONGEST_FENCE {
            return false;
        }
        match self.place {
            Place::Text if rest.is_empty() => true,
            // Text such as ```code``` is not a fence.
            Place::Text => fence.length >= 3 && !(fence.mark == '`' && rest.contains('`')),
            Place::Code(open) | Place::Interface(open) => {
                fence.mark == open.mark && rest.trim().is_empty()
            }
        }
    }

    /// Decide about a whole line that could be a fence until its end.
    fn finish_line(&mut self, parts: &mut Vec<ReplyPart>) {
        let line = std::mem::take(&mut self.line);
        self.plain = false;
        let fence = Self::fence(&line).filter(|(f, _)| f.length >= 3);
        match (self.place, fence) {
            (Place::Text, Some((fence, rest))) => {
                let word = rest.split_whitespace().next().unwrap_or_default();
                if word.eq_ignore_ascii_case("iui") && self.interfaces < MOST_INTERFACES {
                    self.interfaces += 1;
                    self.place = Place::Interface(fence);
                    parts.push(ReplyPart::Start);
                } else {
                    self.emit(parts, &line);
                    self.place = Place::Code(fence);
                }
            }
            (Place::Interface(open), Some((fence, rest))) if closes(open, fence, rest) => {
                self.place = Place::Text;
                parts.push(ReplyPart::End);
            }
            (Place::Code(open), Some((fence, rest))) if closes(open, fence, rest) => {
                self.emit(parts, &line);
                self.place = Place::Text;
            }
            _ => self.emit(parts, &line),
        }
    }
}

fn closes(open: Fence, fence: Fence, rest: &str) -> bool {
    fence.mark == open.mark && fence.length >= open.length && rest.trim().is_empty()
}
