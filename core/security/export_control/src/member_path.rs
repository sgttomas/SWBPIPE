//! A node of content, named by its sequence of segments: a member name (one segment, whatever
//! characters it holds) or a list index (a segment of another kind). The rule never identifies a
//! node by a string built from its segments, since two different nodes can build one string
//! (`$.group.rows` is both the member `rows` of `group` and the member named `group.rows`).
//!
//! A caller names a counted member in one unambiguous syntax, parsed once:
//!
//! - `$` is the root;
//! - `.name` is a member whose name is one or more ASCII letters, digits or underscores;
//! - `[n]` is the list index `n`, written without a leading zero;
//! - `["…"]` is a member of any name, written as a JSON string (so `["group.rows"]`,
//!   `["a\"b"]` and `[""]` name the members `group.rows`, `a"b` and the empty name).
//!
//! Anything else is refused. [`MemberPath::canonical`] writes a path back in this syntax, the
//! short form wherever it applies; distinct paths have distinct canonical texts.

use std::fmt;

/// One step from a node to a child.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Segment {
    Name(String),
    Index(usize),
}

/// A node, as the segments from the root to it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemberPath {
    segments: Vec<Segment>,
}

/// A member path that cannot be read unambiguously, and the byte at which reading stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberPathError {
    pub path: String,
    pub at: usize,
}

impl fmt::Display for MemberPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "EXPORT_MEMBER_PATH_UNREADABLE: {:?} cannot be read unambiguously at byte {}", self.path, self.at)
    }
}

impl std::error::Error for MemberPathError {}

fn short_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

impl MemberPath {
    pub fn root() -> Self {
        MemberPath { segments: Vec::new() }
    }

    pub fn from_segments(segments: Vec<Segment>) -> Self {
        MemberPath { segments }
    }

    /// The path of the members named `names`, in order, from the root.
    pub fn of_names(names: &[&str]) -> Self {
        MemberPath { segments: names.iter().map(|name| Segment::Name((*name).to_owned())).collect() }
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Reads `text` in the syntax above; refuses anything else.
    pub fn parse(text: &str) -> Result<Self, MemberPathError> {
        let refuse = |at: usize| MemberPathError { path: text.to_owned(), at };
        let bytes = text.as_bytes();
        if bytes.first() != Some(&b'$') {
            return Err(refuse(0));
        }
        let mut segments = Vec::new();
        let mut at = 1;
        while at < bytes.len() {
            match bytes[at] {
                b'.' => {
                    let start = at + 1;
                    let mut end = start;
                    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                        end += 1;
                    }
                    if end == start {
                        return Err(refuse(at));
                    }
                    segments.push(Segment::Name(text[start..end].to_owned()));
                    at = end;
                }
                b'[' if bytes.get(at + 1) == Some(&b'"') => {
                    // A JSON string literal: up to the first unescaped quote.
                    let start = at + 1;
                    let mut end = start + 1;
                    let mut escaped = false;
                    loop {
                        match bytes.get(end) {
                            None => return Err(refuse(at)),
                            Some(b'\\') if !escaped => escaped = true,
                            Some(b'"') if !escaped => break,
                            Some(_) => escaped = false,
                        }
                        end += 1;
                    }
                    let name: String = serde_json::from_str(&text[start..=end]).map_err(|_| refuse(start))?;
                    if bytes.get(end + 1) != Some(&b']') {
                        return Err(refuse(end + 1));
                    }
                    segments.push(Segment::Name(name));
                    at = end + 2;
                }
                b'[' => {
                    let start = at + 1;
                    let mut end = start;
                    while end < bytes.len() && bytes[end].is_ascii_digit() {
                        end += 1;
                    }
                    let digits = &text[start..end];
                    if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) || bytes.get(end) != Some(&b']') {
                        return Err(refuse(at));
                    }
                    segments.push(Segment::Index(digits.parse().map_err(|_| refuse(start))?));
                    at = end + 1;
                }
                _ => return Err(refuse(at)),
            }
        }
        Ok(MemberPath { segments })
    }

    /// The path in the syntax above, the short form wherever it applies.
    pub fn canonical(&self) -> String {
        let mut text = String::from("$");
        for segment in &self.segments {
            match segment {
                Segment::Name(name) if short_name(name) => {
                    text.push('.');
                    text.push_str(name);
                }
                Segment::Name(name) => {
                    text.push('[');
                    text.push_str(&serde_json::to_string(name).expect("a string serialises"));
                    text.push(']');
                }
                Segment::Index(index) => text.push_str(&format!("[{index}]")),
            }
        }
        text
    }
}

impl fmt::Display for MemberPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.canonical())
    }
}

/// A segment as a walk meets it, borrowed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step<'a> {
    Name(&'a str),
    Index(usize),
}

impl Segment {
    pub(crate) fn is(&self, step: Step<'_>) -> bool {
        match (self, step) {
            (Segment::Name(own), Step::Name(name)) => own == name,
            (Segment::Index(own), Step::Index(index)) => *own == index,
            _ => false,
        }
    }
}

/// The counted members a walk tracks: for each node on the current path, the members whose
/// segments it still follows. A node is a member's exactly when the member's segments are the
/// node's; a node lies in a member when an enclosing node is the member's.
#[derive(Debug, Default)]
pub(crate) struct Tracker {
    members: Vec<MemberPath>,
    /// For each node on the current path, the members whose first `depth` segments are its.
    following: Vec<Vec<usize>>,
}

impl Tracker {
    pub(crate) fn new(members: Vec<MemberPath>) -> Self {
        let all = (0..members.len()).collect();
        Tracker { members, following: vec![all] }
    }

    pub(crate) fn members(&self) -> &[MemberPath] {
        &self.members
    }

    fn depth(&self) -> usize {
        self.following.len() - 1
    }

    /// Starts again at the root.
    pub(crate) fn reset(&mut self) {
        self.following.truncate(1);
    }

    /// Steps into a child.
    pub(crate) fn enter(&mut self, step: Step<'_>) {
        let depth = self.depth();
        let next: Vec<usize> = match self.following.last() {
            Some(parent) if !parent.is_empty() => parent
                .iter()
                .copied()
                .filter(|member| self.members[*member].segments.get(depth).is_some_and(|segment| segment.is(step)))
                .collect(),
            _ => Vec::new(),
        };
        self.following.push(next);
    }

    pub(crate) fn leave(&mut self) {
        self.following.pop();
    }

    /// The member the current node is, if any.
    pub(crate) fn here(&self) -> Option<usize> {
        let depth = self.depth();
        self.following.last()?.iter().copied().find(|member| self.members[*member].segments.len() == depth)
    }
}
