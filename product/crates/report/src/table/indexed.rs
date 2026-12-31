//! Headings, component bodies and recorded outcomes borrow their fields through the last continuation.
use super::{BODY, BOLD, DETAIL_WIDTH, LineText, Render, Table, X, text, wrap};
use std::fmt::{self, Write};

struct Fixed<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Fixed<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap()
    }
}

impl<const N: usize> Write for Fixed<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

impl<const N: usize> LineText for Fixed<N> {
    fn len(&self) -> usize {
        self.len
    }

    fn truncate(&mut self, len: usize) {
        self.len = len;
    }
}

// Why: The smallest subnormal in decimal can need a sign, a zero, a point and 324 fractional digits.
pub(crate) struct Scalar(Fixed<328>);

impl Scalar {
    pub(crate) fn number(value: f64) -> Self {
        let mut out = Fixed::new();
        write!(out, "{value}").unwrap();
        Self(out)
    }

    pub(crate) fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Span<'a> {
    Text(&'a str),
    Quoted(&'a str),
    Index(usize),
}

impl<'a> Span<'a> {
    pub(crate) fn field(value: &'a str) -> Self {
        if crate::needs_quotes(value) {
            Self::Quoted(value)
        } else {
            Self::Text(value)
        }
    }

    pub(crate) fn fact(value: &'a str) -> Self {
        if value.trim().is_empty() {
            Self::Text("Missing")
        } else {
            Self::Quoted(value)
        }
    }
}

#[derive(Clone, Copy)]
enum Fields<'a> {
    Title(&'a [Span<'a>]),
    Component(&'a [Span<'a>]),
    Continuation(&'a str, usize),
    Reason(Span<'a>),
    Reference(usize, Span<'a>),
    MissingPlaces,
}

impl<'a> Fields<'a> {
    fn get(self, at: usize) -> Option<Span<'a>> {
        use Span::{Index, Text};
        match self {
            Self::Title(fields) | Self::Component(fields) => fields.get(at).copied(),
            Self::Continuation(label, n) => [Text(label), Text(" "), Index(n)].get(at).copied(),
            Self::Reason(reason) => [Text("Reason "), reason].get(at).copied(),
            Self::Reference(n, place) => [Text("Affected reference "), Index(n), Text(" "), place]
                .get(at)
                .copied(),
            Self::MissingPlaces => (at == 0).then_some(Text("Affected references Missing")),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Indexed<'a> {
    fields: Fields<'a>,
    at: usize,
    offset: usize,
    repeat_quote: bool,
}

impl<'a> Indexed<'a> {
    fn new(fields: Fields<'a>) -> Self {
        Self {
            fields,
            at: 0,
            offset: 0,
            repeat_quote: false,
        }
    }

    pub(super) fn title(fields: &'a [Span<'a>]) -> Self {
        Self::new(Fields::Title(fields))
    }

    pub(super) fn component(fields: &'a [Span<'a>]) -> Self {
        Self::new(Fields::Component(fields))
    }

    pub(super) fn continuation(label: &'a str, number: usize) -> Self {
        Self::new(Fields::Continuation(label, number))
    }

    pub(super) fn reason(reason: &'a str) -> Self {
        Self::new(Fields::Reason(Span::fact(reason)))
    }

    pub(super) fn reference(n: usize, place: &'a str) -> Self {
        Self::new(Fields::Reference(n, Span::fact(place)))
    }

    pub(super) fn missing_places() -> Self {
        Self::new(Fields::MissingPlaces)
    }

    // Why: A hard wrap can fall between the two printed copies of an embedded quote.
    pub(super) fn next_char(&mut self) -> Option<char> {
        loop {
            let mut digits = Fixed::<20>::new();
            let (value, quoted) = match self.fields.get(self.at)? {
                Span::Text(s) => (s, false),
                Span::Quoted(s) => (s, true),
                Span::Index(n) => {
                    write!(digits, "{n}").unwrap();
                    (digits.as_str(), false)
                }
            };
            if quoted && self.offset == 0 {
                self.offset = 1;
                return Some('"');
            }
            let start = self.offset - usize::from(quoted);
            if let Some(c) = value[start..].chars().next() {
                if quoted && c == '"' && !self.repeat_quote {
                    self.repeat_quote = true;
                } else {
                    self.offset += c.len_utf8();
                    self.repeat_quote = false;
                }
                return Some(c);
            }
            self.at += 1;
            self.offset = 0;
            if quoted {
                return Some('"');
            }
        }
    }

    fn read(mut self, line: &mut Scratch) -> Option<Self> {
        let width = if matches!(self.fields, Fields::Title(_)) {
            110
        } else {
            DETAIL_WIDTH
        };
        wrap(&mut self, Self::next_char, width, line).then_some(self)
    }

    pub(super) fn advance(self) -> Option<Self> {
        self.read(&mut Scratch::new())
    }

    pub(super) fn height_up_to(self, limit: usize) -> usize {
        // Why: Reasons and affected references begin in the space left under their heading.
        if !matches!(self.fields, Fields::Title(_) | Fields::Component(_)) {
            return 1;
        }
        let mut next = Some(self);
        let mut count = 0;
        while let Some(line) = next {
            if count == limit {
                break;
            }
            count += 1;
            next = line.advance();
        }
        count
    }

    pub(super) fn paint(self, table: &mut Table, inset: usize) -> Render<Option<Self>> {
        let mut line = Scratch::new();
        let rest = self.read(&mut line);
        let font = if matches!(self.fields, Fields::Title(_)) {
            BOLD
        } else {
            BODY
        };
        text(
            &mut table.stream,
            X[0],
            table.y - inset,
            font,
            line.as_str(),
        )?;
        Ok(rest)
    }
}

type Scratch = Fixed<{ super::line_capacity(DETAIL_WIDTH) }>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_maximum_width_glyphs_fit_the_bounded_lines() {
        for value in [
            -f64::from_bits(1),
            f64::MIN_POSITIVE,
            -0.,
            f64::MAX,
            f64::MIN,
        ] {
            assert_eq!(Scalar::number(value).as_str(), value.to_string());
        }
        let name = format!("{}{}", "ÿ".repeat(DETAIL_WIDTH), char::MAX);
        let mut title = Indexed::title(&[Span::Index(usize::MAX)]);
        let mut line = Scratch::new();
        assert!(title.read(&mut line).is_none());
        assert_eq!(line.as_str(), usize::MAX.to_string());
        let fields = [Span::Text(&name)];
        title = Indexed::title(&fields);
        let rest = title.read(&mut line).unwrap();
        assert_eq!(line.as_str(), format!("{}~+", "ÿ".repeat(108)));
        assert!(rest.read(&mut line).is_none());
        assert_eq!(line.as_str(), format!("{}~{{10FFFF}}", "ÿ".repeat(14)));
        let reason_text = format!("{}{}", "ÿ".repeat(119 + DETAIL_WIDTH), char::MAX);
        let reason = Indexed::reason(&reason_text);
        let rest = reason.read(&mut line).unwrap();
        assert_eq!(line.as_str(), "Reason");
        let rest = rest.read(&mut line).unwrap();
        assert_eq!(line.as_str(), format!("\"{}~+", "ÿ".repeat(119)));
        let rest = rest.read(&mut line).unwrap();
        assert_eq!(line.as_str(), format!("{}~+", "ÿ".repeat(120)));
        assert!(rest.read(&mut line).is_none());
        assert_eq!(line.as_str(), "ÿÿ~{10FFFF}\"");
    }
}
