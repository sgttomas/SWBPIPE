//! Original-text ingress and canonical bytes for engineering records.
//! The historical receipt parser shares the scanner and digit selection.
//! A flat sequence of containers keeps parsing, rendering and drop off the call stack.
use super::{error, Parser};
use crate::ecma_number_to_string;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// One spelling for a model, its saved state and its content identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canonical(String);

impl Canonical {
    /// Read a document whose numbers are all engineering values.
    pub fn parse(input: &str) -> Result<Self, String> {
        Self::declared(input, |_| None)
    }

    /// Obtain each integer declaration from the schema at the actual input path.
    /// Path components are unescaped names or zero-based array positions.
    pub fn declared(
        input: &str,
        integer: impl Fn(&[String]) -> Option<RangeInclusive<i128>>,
    ) -> Result<Self, String> {
        let mut parser = Parser {
            input,
            offset: 0,
            nodes: 0,
            path_bytes: 0,
            numbers: BTreeMap::new(),
        };
        let mut tree = Tree::default();
        let mut path = Vec::new();
        let root = tree.read(&mut parser, integer(&path))?;
        while let Some(&here) = tree.parents.last() {
            path.truncate(tree.parents.len() - 1);
            if let Some(key) = tree.groups[here].next(&mut parser)? {
                path.push(key.clone());
                let child = tree.read(&mut parser, integer(&path))?;
                tree.groups[here].members.push((key, child));
            } else {
                tree.parents.pop();
            }
        }
        parser.whitespace();
        if parser.offset != input.len() {
            return Err(error("TRAILING-TEXT"));
        }
        Ok(Self(tree.render(&root)))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn sha256(&self) -> String {
        format!("{:x}", Sha256::digest(self.0.as_bytes()))
    }
}

enum Item {
    Atom(String),
    Group(usize),
}

enum Kind {
    Object,
    Array,
}

struct Group {
    kind: Kind,
    members: Vec<(String, Item)>,
}

impl Group {
    fn delimiters(&self) -> (char, char) {
        match self.kind {
            Kind::Object => ('{', '}'),
            Kind::Array => ('[', ']'),
        }
    }

    fn next(&mut self, parser: &mut Parser<'_>) -> Result<Option<String>, String> {
        parser.whitespace();
        let end = self.delimiters().1 as u8;
        if parser.peek() == Some(end) {
            parser.consume(end)?;
            if let Kind::Object = self.kind {
                self.members
                    .sort_unstable_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
                if self.members.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                    return Err(error("DUPLICATE-KEY"));
                }
            }
            return Ok(None);
        }
        if !self.members.is_empty() {
            parser.consume(b',')?;
        }
        match self.kind {
            Kind::Array => Ok(Some(self.members.len().to_string())),
            Kind::Object => {
                parser.whitespace();
                let name = parser.read_string()?;
                parser.consume(b':')?;
                Ok(Some(name))
            }
        }
    }
}

#[derive(Default)]
struct Tree {
    groups: Vec<Group>,
    parents: Vec<usize>,
}

impl Tree {
    fn start(&mut self, kind: Kind) -> Item {
        let index = self.groups.len();
        self.groups.push(Group {
            kind,
            members: Vec::new(),
        });
        self.parents.push(index);
        Item::Group(index)
    }

    fn read(
        &mut self,
        parser: &mut Parser<'_>,
        bounds: Option<RangeInclusive<i128>>,
    ) -> Result<Item, String> {
        parser.whitespace();
        if let Some(limits) = bounds {
            let (start, _, _) = parser.decimal()?;
            let token = &parser.input[start..parser.offset];
            let value = integer(token)?;
            if !limits.contains(&value) {
                return Err(error("EXACT-INTEGER-RANGE"));
            }
            return Ok(Item::Atom(value.to_string()));
        }
        let text = match parser.peek() {
            Some(b'{') => {
                parser.consume(b'{')?;
                return Ok(self.start(Kind::Object));
            }
            Some(b'[') => {
                parser.consume(b'[')?;
                return Ok(self.start(Kind::Array));
            }
            Some(b'"') => quote(&parser.read_string()?),
            Some(b'n') => {
                parser.literal("null")?;
                String::from("null")
            }
            Some(b't') => {
                parser.literal("true")?;
                String::from("true")
            }
            Some(b'f') => {
                parser.literal("false")?;
                String::from("false")
            }
            Some(b'-' | b'0'..=b'9') => {
                let (start, end, _) = parser.decimal()?;
                let value = parser.real(start, end)?;
                if value == 0.0 && value.is_sign_negative() {
                    return Ok(Item::Atom(String::from("-0.0")));
                }
                ecma_number_to_string(value)
            }
            _ => return Err(error("SYNTAX")),
        };
        Ok(Item::Atom(text))
    }

    fn render(&self, root: &Item) -> String {
        enum Part<'a> {
            Value(&'a Item),
            Name(&'a str),
            Mark(char),
        }
        let mut out = String::new();
        let mut stack = vec![Part::Value(root)];
        while let Some(part) = stack.pop() {
            match part {
                Part::Value(Item::Atom(text)) => out.push_str(text),
                Part::Value(Item::Group(index)) => {
                    let group = &self.groups[*index];
                    let (start, end) = group.delimiters();
                    out.push(start);
                    stack.push(Part::Mark(end));
                    for (position, (key, item)) in group.members.iter().enumerate().rev() {
                        stack.push(Part::Value(item));
                        if let Kind::Object = group.kind {
                            stack.push(Part::Name(key));
                        }
                        if position != 0 {
                            stack.push(Part::Mark(','));
                        }
                    }
                }
                Part::Name(key) => {
                    out.push_str(&quote(key));
                    out.push(':');
                }
                Part::Mark(ch) => out.push(ch),
            }
        }
        out
    }
}

fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

/// The scanner has established JSON number syntax. Apply the power of ten
/// to the original digits and require an exact integral result before conversion.
fn integer(token: &str) -> Result<i128, String> {
    let negative = token.starts_with('-');
    let unsigned = token.trim_start_matches('-');
    let (coefficient, power) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let (whole, fraction) = coefficient.split_once('.').unwrap_or((coefficient, ""));
    let digits = [whole, fraction].concat();
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Ok(0);
    }
    let kept = significant.trim_end_matches('0');
    let exponent = power
        .parse::<i128>()
        .map_err(|_| error("EXACT-INTEGER-RANGE"))?;
    let scaled = exponent
        .saturating_sub(fraction.len() as i128)
        .saturating_add((significant.len() - kept.len()) as i128);
    if scaled < 0 {
        return Err(error("EXACT-INTEGER-TOKEN"));
    }
    let power = u32::try_from(scaled).map_err(|_| error("EXACT-INTEGER-RANGE"))?;
    let exact = if negative {
        format!("-{kept}")
    } else {
        kept.to_owned()
    };
    let mantissa = exact
        .parse::<i128>()
        .map_err(|_| error("EXACT-INTEGER-RANGE"))?;
    10_i128
        .checked_pow(power)
        .and_then(|factor| mantissa.checked_mul(factor))
        .ok_or_else(|| error("EXACT-INTEGER-RANGE"))
}
