mod indexed;

use crate::Units;
use crate::buffer::{Budget, PreparedPdf, Render};
use crate::pdf::{Page, Pdf, text};
use indexed::Indexed;
pub(super) use indexed::{Scalar, Span};
use std::fmt::Write;
use swbpipe_project_store::{Lease, ProjectError};
use swbpipe_results::reader::{Identity, Place, Row};

const TOP: usize = 510;
const BOTTOM: usize = 56;
const LEADING: usize = 12;
const BODY: &str = "/F1 9";
const BOLD: &str = "/F2 10";
const X: [usize; 5] = [92, 277, 480, 676, 692];
const WARNING_X: usize = 428;
const WIDTH: [usize; 5] = [29, 32, 18, 13, 11];
const PADDING: usize = 6;
const MAX_BAND: usize = 12;
const DETAIL_WIDTH: usize = 122;
const MAX_ID_LINES: usize = 8;

type Line = Vec<(usize, &'static str, String)>;
type Block = Vec<Line>;

pub(super) struct Group<'a> {
    band: Block,
    inline: Vec<Vec<Span<'a>>>,
}

impl<'a> Group<'a> {
    pub fn new(case: Vec<Span<'a>>, title: Vec<Span<'a>>, details: Vec<Vec<Span<'a>>>) -> Self {
        let fields: Vec<_> = [case, title].into_iter().chain(details).collect();
        let band: Block = fields
            .iter()
            .enumerate()
            .flat_map(|(i, parts)| {
                let (font, width) = if i < 2 { (BOLD, 118) } else { (BODY, 132) };
                let mut cursor = Wrapped::fields(parts);
                std::iter::from_fn(move || {
                    let mut line = String::new();
                    cursor
                        .next_line(width, &mut line)
                        .then_some(vec![(38, font, line)])
                })
            })
            .take(MAX_BAND + 1)
            .collect();
        // Why: A very long label or sign cannot be repeated as a header and still leave room for a reading.
        if band.len() > MAX_BAND {
            Self {
                band: vec![vec![(
                    38,
                    BOLD,
                    "Full group details follow each result ID".into(),
                )]],
                inline: fields,
            }
        } else {
            Self {
                band,
                inline: vec![],
            }
        }
    }
}

struct Column<'a> {
    x: usize,
    width: usize,
    text: Wrapped<'a>,
}

impl<'a> Column<'a> {
    fn new(x: usize, width: usize, prefix: &'a str, text: &'a str) -> Self {
        Self {
            x,
            width,
            text: Wrapped::new(prefix, text),
        }
    }
}

#[derive(Default)]
struct CellLine {
    line: String,
    _grant: Option<Box<dyn Lease>>,
}

// Why: A printable glyph takes up to two UTF-8 bytes. Wrapping examines one extra glyph, up to ~{10FFFF}.
const fn line_capacity(width: usize) -> usize {
    2 * width + 9
}

impl CellLine {
    fn reserve(&mut self, memory: Budget<'_>, what: &str, width: usize) -> Render {
        let capacity = line_capacity(width);
        if self.line.capacity() >= capacity {
            return Ok(());
        }
        let bytes = capacity as u64;
        let error = |reason| ProjectError::Memory {
            what: what.into(),
            bytes,
            reason,
        };
        let grant = memory
            .map(|m| m.reserve(what, bytes))
            .transpose()
            .map_err(error)?;
        let mut line = String::new();
        line.try_reserve_exact(capacity)
            .map_err(|e| error(e.to_string()))?;
        *self = Self {
            line,
            _grant: grant,
        };
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Detail<'a> {
    Id(&'a str),
    Ordinal(usize),
    Source(usize, &'a str),
    Text(&'a str),
}

impl<'a> Detail<'a> {
    // Why: The longest numbered prefix fits in the reserved cell line and ends on the first detail line.
    fn read(self, table: &mut Table) -> Option<&'a str> {
        const DIGITS: usize = usize::MAX.ilog10() as usize + 1;
        debug_assert!(table.detail.line.capacity() >= line_capacity(DETAIL_WIDTH));
        let prefix = &mut table.cell.line;
        let (prefix, body) = match self {
            Self::Id(id) => ("ID ", id),
            Self::Text(t) => ("", t),
            Self::Ordinal(n) => {
                debug_assert!(prefix.capacity() >= "Result ordinal ".len() + DIGITS);
                prefix.clear();
                write!(prefix, "Result ordinal {n}").unwrap();
                (prefix.as_str(), "")
            }
            Self::Source(n, reference) => {
                debug_assert!(prefix.capacity() >= "Source  ".len() + DIGITS);
                prefix.clear();
                write!(prefix, "Source {n} ").unwrap();
                (prefix.as_str(), reference)
            }
        };
        let mut cursor = Wrapped::new(prefix, body);
        // Why: A line holding only ID or Source can make PDF readers separate the labels from their values.
        let more = wrap_after_prefix(
            &mut cursor,
            Wrapped::next_char,
            DETAIL_WIDTH,
            &mut table.detail.line,
            prefix.len(),
        );
        debug_assert!(cursor.prefix.is_empty());
        more.then(|| &body[body.len() - cursor.tail.len()..])
    }

    fn measure(self, table: &mut Table, limit: usize) -> usize {
        let mut next = Some(self);
        let mut count = 0;
        while let Some(line) = next {
            if count == limit {
                break;
            }
            count += 1;
            next = line.read(table).map(Self::Text);
        }
        count
    }

    fn paint(self, table: &mut Table, inset: usize) -> Render<Option<Self>> {
        let rest = self.read(table);
        text(
            &mut table.stream,
            X[0],
            table.y - inset,
            BODY,
            &table.detail.line,
        )?;
        Ok(rest.map(Self::Text))
    }
}

#[derive(Clone, Copy)]
enum Heading<'a> {
    Lines(&'a [Line]),
    Result(Detail<'a>, usize),
    Indexed(Indexed<'a>, usize),
}

impl Heading<'_> {
    fn len(self) -> usize {
        match self {
            Self::Lines(lines) => lines.len(),
            Self::Result(_, count) | Self::Indexed(_, count) => count,
        }
    }

    fn paint(self, table: &mut Table, mut inset: usize) -> Render {
        match self {
            Self::Lines(lines) => table.paint(lines, inset),
            Self::Indexed(label, _) => {
                let mut next = Some(label);
                while let Some(line) = next {
                    next = line.paint(table, inset)?;
                    inset += LEADING;
                }
                Ok(())
            }
            Self::Result(label, _) => {
                let mut next = Some(label);
                while let Some(line) = next {
                    next = line.paint(table, inset)?;
                    inset += LEADING;
                }
                Ok(())
            }
        }
    }
}

enum Part<'a> {
    Detail(Option<Detail<'a>>),
    Indexed(Option<Indexed<'a>>),
}

enum PageLine<'a> {
    Detail(Detail<'a>),
    Indexed(Indexed<'a>),
}

impl<'a> Part<'a> {
    fn detail(label: Detail<'a>) -> Self {
        Self::Detail(Some(label))
    }

    fn indexed(line: Indexed<'a>) -> Self {
        Self::Indexed(Some(line))
    }

    fn height_up_to(&self, table: &mut Table, limit: usize) -> usize {
        match self {
            Self::Indexed(cursor) => cursor.map_or(0, |line| line.height_up_to(limit)),
            Self::Detail(cursor) => cursor.map_or(0, |d| d.measure(table, limit)),
        }
    }

    fn next(&mut self, table: &mut Table) -> Option<PageLine<'a>> {
        match self {
            Self::Indexed(next) => {
                let line = (*next)?;
                *next = line.advance();
                Some(PageLine::Indexed(line))
            }
            Self::Detail(next) => {
                let line = (*next)?;
                *next = line.read(table).map(Detail::Text);
                Some(PageLine::Detail(line))
            }
        }
    }
}

struct Cells<'a> {
    columns: &'a mut [Column<'a>],
    before: Heading<'a>,
    after: Heading<'a>,
    rows: usize,
}

impl<'a> Cells<'a> {
    fn new(columns: &'a mut [Column<'a>], id: Heading<'a>) -> Self {
        Self {
            columns,
            before: Heading::Lines(&[]),
            after: id,
            rows: 0,
        }
    }

    // Why: Only the sheet height and one more line affect pagination. Painting advances the original cursors.
    fn measure(&self, room: usize, line: &mut String) -> usize {
        self.columns
            .iter()
            .map(|column| {
                let mut cursor = column.text;
                (0..=room)
                    .take_while(|_| cursor.next_line(column.width, line))
                    .count()
            })
            .max()
            .unwrap()
    }

    fn height(&self) -> usize {
        self.before.len() + self.rows + self.after.len()
    }

    fn paint(&mut self, table: &mut Table, mut inset: usize) -> Render {
        self.before.paint(table, inset)?;
        inset += LEADING * self.before.len();
        let line = &mut table.cell.line;
        for _ in 0..self.rows {
            for column in &mut *self.columns {
                if column.text.next_line(column.width, line) {
                    let left = if column.x == X[3] {
                        column.x - 6 * line.chars().count()
                    } else {
                        column.x
                    };
                    text(&mut table.stream, left, table.y - inset, BOLD, &*line)?;
                }
            }
            inset += LEADING;
        }
        self.after.paint(table, inset)?;
        self.before = Heading::Lines(&[]);
        self.after = Heading::Lines(&[]);
        self.rows = 0;
        Ok(())
    }
}

pub(super) struct Table<'a> {
    memory: Budget<'a>,
    cell: CellLine,
    detail: CellLine,
    pdf: Pdf<'a>,
    identity: Page<'a>,
    header: Page<'a>,
    stream: Page<'a>,
    page: usize,
    y: usize,
    shade: bool,
}

// Why: Keep keys reversible when a standard PDF font lacks a glyph. Never substitute a question mark.
fn append_glyph(line: &mut impl LineText, c: char) -> usize {
    match c {
        '~' => {
            line.write_str("~~").unwrap();
            2
        }
        ' '..='}' | '¡'..='¬' | '®'..='ÿ' => {
            line.write_char(c).unwrap();
            1
        }
        _ => {
            let start = line.len();
            write!(line, "~{{{:04X}}}", c as u32).unwrap();
            line.len() - start
        }
    }
}

fn header_key(label: &str) -> Result<String, String> {
    let mut lines = wrapped(label, 118);
    let first = lines.next().unwrap();
    if lines.next().is_some() {
        return Err("The model or solve identifier is too long for the page header.".into());
    }
    Ok(first)
}

#[derive(Clone, Copy)]
struct Wrapped<'a> {
    prefix: &'a str,
    tail: &'a str,
    fields: Option<Indexed<'a>>,
    done: bool,
}

impl<'a> Wrapped<'a> {
    fn new(prefix: &'a str, tail: &'a str) -> Self {
        Self {
            prefix,
            tail,
            fields: None,
            done: false,
        }
    }

    fn fields(fields: &'a [Span<'a>]) -> Self {
        Self {
            fields: Some(Indexed::component(fields)),
            ..Self::new("", "")
        }
    }
    fn next_char(&mut self) -> Option<char> {
        if let Some(fields) = &mut self.fields {
            return fields.next_char();
        }
        let source = if self.prefix.is_empty() {
            &mut self.tail
        } else {
            &mut self.prefix
        };
        let c = source.chars().next()?;
        *source = &source[c.len_utf8()..];
        Some(c)
    }

    fn next_line(&mut self, width: usize, line: &mut String) -> bool {
        if self.done {
            return false;
        }
        self.done = !wrap(self, Self::next_char, width, line);
        true
    }
}

trait LineText: Write {
    fn len(&self) -> usize;
    fn truncate(&mut self, len: usize);
}

impl LineText for String {
    fn len(&self) -> usize {
        String::len(self)
    }
    fn truncate(&mut self, len: usize) {
        String::truncate(self, len)
    }
}

// Why: A soft break stands for a space. Mark hard breaks and keep each encoded glyph on one line.
fn wrap<C: Copy>(
    cursor: &mut C,
    next: impl Fn(&mut C) -> Option<char>,
    width: usize,
    line: &mut impl LineText,
) -> bool {
    wrap_after_prefix(cursor, next, width, line, 0)
}

fn wrap_after_prefix<C: Copy>(
    cursor: &mut C,
    next: impl Fn(&mut C) -> Option<char>,
    width: usize,
    line: &mut impl LineText,
    prefix: usize,
) -> bool {
    assert!(
        width >= 11,
        "Allow one six-digit Unicode escape and a join marker"
    );
    line.truncate(0);
    let mut used = 0;
    let mut space = None;
    let mut hard = (0, *cursor);
    let mut previous_space = false;
    while let Some(c) = next(cursor) {
        // Why: PDF readers can collapse repeated spaces and discard whitespace at a line boundary.
        let mut peek = *cursor;
        if c == ' ' && (line.len() == 0 || previous_space || next(&mut peek).is_none()) {
            line.write_str("~{0020}").unwrap();
            used += 7;
        } else {
            if c == ' ' && used >= prefix {
                space = Some((line.len(), *cursor));
            }
            used += append_glyph(line, c);
        }
        if used > width {
            let join = space.is_none();
            let (end, resume) = space.unwrap_or(hard);
            line.truncate(end);
            if join {
                line.write_str("~+").unwrap();
            }
            *cursor = resume;
            return true;
        }
        previous_space = c == ' ';
        if used <= width - 2 {
            hard = (line.len(), *cursor);
        }
    }
    false
}

fn wrapped(text: &str, width: usize) -> impl Iterator<Item = String> + '_ {
    let mut cursor = Wrapped::new("", text);
    std::iter::from_fn(move || {
        let mut line = String::new();
        cursor.next_line(width, &mut line).then_some(line)
    })
}

impl<'a> Table<'a> {
    pub fn new(identity: &Identity, memory: Budget<'a>) -> Render<Self> {
        let state = header_key(&identity.state).map_err(ProjectError::Refused)?;
        let solve = header_key(&identity.solve).map_err(ProjectError::Refused)?;
        let mut header = Page::new(memory);
        header.push_str("0.08 0.18 0.25 rg\n")?;
        let version = format_args!(
            "Version {}    Revision {}",
            env!("CARGO_PKG_VERSION"),
            identity.revision
        );
        text(&mut header, 275, 568, BODY, version)?;
        text(
            &mut header,
            34,
            546,
            BODY,
            format_args!("Model state  {state}"),
        )?;
        text(
            &mut header,
            34,
            532,
            BODY,
            format_args!("Solve        {solve}"),
        )?;
        text(
            &mut header,
            34,
            25,
            BODY,
            "Text key: ~{XXXX} Unicode, ~~ literal tilde, ~+ joins wrapped text.",
        )?;
        text(
            &mut header,
            485,
            25,
            "/F3 10",
            "This report is not a statement of code compliance.",
        )?;
        Ok(Self {
            memory,
            cell: CellLine::default(),
            detail: CellLine::default(),
            pdf: Pdf::new(memory)?,
            identity: header,
            header: Page::new(memory),
            stream: Page::new(memory),
            page: 0,
            y: 0,
            shade: false,
        })
    }

    fn section(&mut self, title: &str, font: &str, columns: &[(usize, &str)]) -> Render {
        self.cell = CellLine::default();
        self.detail = CellLine::default();
        self.header.reset(&self.identity)?;
        text(&mut self.header, 34, 567, font, title)?;
        writeln!(self.header, "0.08 0.24 0.32 rg 32 {TOP} 728 18 re f 1 g")?;
        for &(x, name) in columns {
            text(&mut self.header, x, TOP + 5, "/F3 10", name)?;
        }
        self.y = 0;
        self.shade = false;
        Ok(())
    }

    pub fn results(&mut self, units: Units) -> Render {
        self.section(
            "SWBPIPE   /   Results",
            "/F3 17",
            &[
                (38, "Ordinal"),
                (X[0], "Place / item"),
                (X[1], "Component"),
                (X[2], "Location"),
                (645, "Value"),
                (X[4], "Unit"),
            ],
        )?;
        self.header.push_str("0.08 0.18 0.25 rg\n")?;
        text(
            &mut self.header,
            485,
            39,
            BODY,
            "Ordinal = original row, starting at 0",
        )?;
        let system = match units {
            Units::Stored => "Recorded units",
            Units::Si => "SI units",
            Units::UsCustomary => "US customary where available",
        };
        text(
            &mut self.header,
            34,
            39,
            BODY,
            format_args!("{system}   |   Values rounded to six significant digits"),
        )
    }

    pub fn result_outcome(
        &mut self,
        number: usize,
        heading: &[Span],
        reason: &str,
        places: &[String],
    ) -> Render {
        if number == 1 {
            self.section(
                "SWBPIPE   /   Results",
                "/F3 17",
                &[(38, "Row"), (92, "Recorded case and combination outcomes")],
            )?;
        }
        let reason = std::iter::once(Indexed::reason(reason));
        let missing = places.is_empty().then(Indexed::missing_places);
        let references = places
            .iter()
            .enumerate()
            .map(|(i, s)| Indexed::reference(i + 1, s));
        let parts = reason.chain(missing).chain(references).map(Part::indexed);
        self.indexed_blocks("Outcome row", number, heading, parts)
    }

    pub fn warnings(&mut self) -> Render {
        self.section(
            "SWBPIPE   /   Warnings",
            "/F3 17",
            &[
                (38, "Row"),
                (X[0], "Case / combination"),
                (WARNING_X, "Warning code"),
            ],
        )
    }

    fn indexed_blocks<'r>(
        &mut self,
        label: &str,
        number: usize,
        heading: &'r [Span<'r>],
        entries: impl Iterator<Item = Part<'r>>,
    ) -> Render {
        let title = Indexed::title(heading);
        let height = title.height_up_to(MAX_ID_LINES + 1);
        let owner = if height <= MAX_ID_LINES {
            Heading::Indexed(title, height)
        } else {
            Heading::Indexed(Indexed::continuation(label, number), 1)
        };
        let parts = std::iter::once(Part::indexed(title)).chain(entries);
        self.draw(number, &[], false, parts, owner, None)
    }

    pub fn empty(&mut self, message: &str) -> Render {
        self.new_page()?;
        text(&mut self.stream, 38, TOP - 21, BODY, message)
    }

    pub fn warning(&mut self, ordinal: usize, case: &[Span], code: &str) -> Render {
        let mut columns = [
            Column {
                x: X[0],
                width: 54,
                text: Wrapped::fields(case),
            },
            Column::new(WARNING_X, 54, "", code),
        ];
        let cells = Cells::new(&mut columns, Heading::Lines(&[]));
        // Why: The typed key ends before the optional solved name.
        let mut key = vec![Span::Text("Warning for ")];
        key.extend_from_slice(&case[..case.len().min(3)]);
        let title = Indexed::component(&key);
        let height = title.height_up_to(MAX_ID_LINES + 1);
        let owner = if height <= MAX_ID_LINES {
            Heading::Indexed(title, height)
        } else {
            Heading::Indexed(Indexed::continuation("Warning row", ordinal), 1)
        };
        self.draw(ordinal, &[], false, std::iter::empty(), owner, Some(cells))
    }

    fn new_page(&mut self) -> Render {
        if self.page > 0 {
            self.pdf.page(&self.stream)?;
        }
        self.stream.reset(&self.header)?;
        self.page += 1;
        self.stream.push_str("0.08 0.18 0.25 rg\n")?;
        text(
            &mut self.stream,
            666,
            567,
            BOLD,
            format_args!("Page {}", self.page),
        )?;
        self.y = TOP;
        Ok(())
    }

    pub fn add(
        &mut self,
        ordinal: usize,
        group: &Group,
        first: bool,
        row: &Row,
        place: Place,
        (number, unit): (String, String),
    ) -> Render {
        let meta = row.metadata.as_ref();
        let prefix = match place {
            Place::Node => "Node ",
            Place::Member => "Member ",
            Place::Support => "Support ",
            Place::Case => "Case ",
            Place::Connector => "Connector ",
            Place::Schedule => "Schedule ",
        };
        let mut columns = [
            Column::new(X[0], WIDTH[0], prefix, &row.entity_ref),
            Column::new(
                X[1],
                WIDTH[1],
                "",
                meta.map_or("-", |m| crate::stated(&m.component)),
            ),
            Column::new(
                X[2],
                WIDTH[2],
                "",
                meta.map_or("-", |m| crate::stated(&m.location)),
            ),
            Column::new(X[3], WIDTH[3], "", &number),
            Column::new(X[4], WIDTH[4], "", &unit),
        ];
        self.detail
            .reserve(self.memory, "PDF detail", DETAIL_WIDTH)?;
        let id = Detail::Id(&row.id);
        let lines = id.measure(self, MAX_ID_LINES + 1);
        // Why: Repeated IDs still allow one label line and seven lines of text, even when the first line holds both.
        let repeat = lines < MAX_ID_LINES
            || (lines == MAX_ID_LINES
                && Detail::Text(&row.id).measure(self, MAX_ID_LINES) < MAX_ID_LINES);
        let (owner, inline, long_id) = if repeat {
            let owner = Heading::Result(id, lines);
            (owner, owner, None)
        } else {
            (
                Heading::Result(Detail::Ordinal(ordinal), 1),
                Heading::Lines(&[]),
                Some(Part::detail(id)),
            )
        };
        let cells = Cells::new(&mut columns, inline);
        let scale;
        let fields;
        let body = if let Some(b) = &row.component_body {
            scale = Scalar::number(b.stiffness_scale);
            fields = [
                Span::Text("Body "),
                Span::field(&b.component_ref),
                Span::Text(" | Section "),
                Span::field(&b.section_role),
                Span::Text(" | Stiffness scale "),
                Span::Text(scale.as_str()),
            ];
            Some(Part::indexed(Indexed::component(&fields)))
        } else {
            None
        };
        // Why: Keep one source at a time alongside the current page, even for an envelope with many operands.
        let sources = row
            .source_result_refs
            .iter()
            .enumerate()
            .map(|(i, s)| Part::detail(Detail::Source(i, s)));
        let parts = long_id
            .into_iter()
            .chain(
                group
                    .inline
                    .iter()
                    .map(|s| Part::indexed(Indexed::component(s))),
            )
            .chain(body)
            .chain(sources);
        self.draw(ordinal, &group.band, first, parts, owner, Some(cells))
    }

    fn draw<'r>(
        &mut self,
        ordinal: usize,
        band: &[Line],
        first: bool,
        parts: impl Iterator<Item = Part<'r>>,
        owner: Heading,
        mut cells: Option<Cells>,
    ) -> Render {
        let capacity = capacity(band);
        // Why: A sheet holds at most this many lines. Move them here and borrow the repeated heading.
        const LINES: usize = (TOP - BOTTOM - PADDING) / LEADING;
        let mut chunk: [PageLine; LINES] =
            std::array::from_fn(|_| PageLine::Detail(Detail::Text("")));
        let mut used = 0;
        let mut repeated = Heading::Lines(&[]);
        if let Some(grid) = &mut cells {
            let width = grid.columns.iter().map(|c| c.width).max().unwrap();
            self.cell.reserve(self.memory, "PDF cell", width)?;
            loop {
                let room = capacity - repeated.len() - grid.after.len();
                let needed = grid.measure(room, &mut self.cell.line);
                grid.rows = needed.min(room);
                if needed <= room {
                    break;
                }
                // Why: A trailing ID on a tall row could split and repeat over its own tail.
                grid.before = std::mem::replace(&mut grid.after, Heading::Lines(&[]));
                self.fragment(ordinal, band, first, repeated, &[], Some(grid))?;
                repeated = owner;
            }
        }
        let mut leading = cells.as_ref().map_or(0, Cells::height);
        for mut part in parts {
            loop {
                let room = capacity - repeated.len() - leading - used;
                // Why: Start a source on the next sheet when the entire reference will fit there.
                let count = part.height_up_to(self, room + 1);
                if count == 0 {
                    break;
                }
                if count > room && leading + used != 0 {
                    self.fragment(
                        ordinal,
                        band,
                        first,
                        repeated,
                        &chunk[..used],
                        cells.as_mut(),
                    )?;
                    used = 0;
                    leading = 0;
                    cells = None;
                    repeated = owner;
                    if repeated.len() >= capacity {
                        return Err(ProjectError::Refused(
                            "The continuation heading leaves no room for the report row.".into(),
                        ));
                    }
                }
                while leading + used < capacity - repeated.len() {
                    let Some(line) = part.next(self) else { break };
                    chunk[used] = line;
                    used += 1;
                }
            }
        }
        if leading + used != 0 {
            self.fragment(
                ordinal,
                band,
                first,
                repeated,
                &chunk[..used],
                cells.as_mut(),
            )?;
        }
        Ok(())
    }

    fn fragment(
        &mut self,
        ordinal: usize,
        band: &[Line],
        first: bool,
        repeated: Heading,
        chunk: &[PageLine],
        cells: Option<&mut Cells>,
    ) -> Render {
        let leading = cells.as_deref().map_or(0, Cells::height);
        let continued = repeated.len() != 0;
        let height = PADDING
            + LEADING * (leading + chunk.len() + repeated.len()).max(if continued { 2 } else { 1 });
        let page =
            continued || self.y < BOTTOM + height + if first { band_height(band) } else { 0 };
        if page {
            self.new_page()?;
        }
        if !band.is_empty() && (page || first) {
            let size = band_height(band);
            writeln!(
                self.stream,
                "0.855 0.916 0.936 rg 32 {} 728 {size} re f 0.05 0.21 0.27 rg",
                self.y - size
            )?;
            self.paint(band, 13)?;
            self.y -= size;
            self.shade = false;
        }
        if self.shade {
            writeln!(
                self.stream,
                "0.94 0.96 0.97 rg 32 {} 728 {height} re f",
                self.y - height
            )?;
        }
        self.shade = !self.shade;
        self.stream.push_str("0.08 0.18 0.25 rg\n")?;
        text(&mut self.stream, 38, self.y - 12, BODY, ordinal)?;
        if continued {
            text(&mut self.stream, 38, self.y - 12 - LEADING, BODY, "(cont.)")?;
        }
        repeated.paint(self, 12)?;
        if let Some(grid) = cells {
            grid.paint(self, 12 + repeated.len() * LEADING)?;
        }
        for (index, part) in chunk.iter().enumerate() {
            let inset = 12 + (leading + repeated.len() + index) * LEADING;
            match part {
                PageLine::Indexed(line) => {
                    line.paint(self, inset)?;
                }
                PageLine::Detail(line) => {
                    line.paint(self, inset)?;
                }
            }
        }
        self.y -= height;
        Ok(())
    }

    fn paint(&mut self, lines: &[Line], inset: usize) -> Render {
        for (n, line) in lines.iter().enumerate() {
            let baseline = self.y - inset - n * LEADING;
            for (x, font, label) in line {
                text(&mut self.stream, *x, baseline, font, label)?;
            }
        }
        Ok(())
    }

    fn last_page(mut self) -> Render<Pdf<'a>> {
        self.pdf.page(&self.stream)?;
        Ok(self.pdf)
    }

    pub fn finish(self) -> Render<PreparedPdf> {
        // Why: Release page buffers before the page tree and cross-reference table grow.
        self.last_page()?.finish()
    }
}

fn capacity(band: &[Line]) -> usize {
    (TOP - BOTTOM - band_height(band) - PADDING) / LEADING
}

fn band_height(lines: &[Line]) -> usize {
    if lines.is_empty() {
        0
    } else {
        lines.len() * LEADING + 8
    }
}
