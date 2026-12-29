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

pub(super) struct InputRecord(Block);

impl InputRecord {
    pub fn new(kind: &str, id: &str, row: usize) -> Self {
        let heading = format!("Record {row} | {kind} {id}");
        let mut band: Block = lines(&heading, 38, BOLD, 118).take(3).collect();
        // Why: Even a very long identity must leave room for fields and sources on each page.
        if band.len() > 2 {
            band = lines(
                &format!("Record {row} | {kind} | Full ID in row {row}"),
                38,
                BOLD,
                118,
            )
            .collect();
        }
        Self(band)
    }
}

pub(super) struct Group {
    band: Block,
    inline: Vec<String>,
}

impl Group {
    pub fn new(case: String, title: String, details: Vec<String>) -> Self {
        let headings = [&case, &title]
            .into_iter()
            .flat_map(|s| lines(s, 38, BOLD, 118));
        let notes = details.iter().flat_map(|s| lines(s, 38, BODY, 132));
        let band: Block = headings.chain(notes).take(MAX_BAND + 1).collect();
        // Why: A very long label or sign cannot be repeated as a header and still leave room for a reading.
        if band.len() > MAX_BAND {
            Self {
                band: lines("Full group details follow each result ID", 38, BOLD, 118).collect(),
                inline: [case, title].into_iter().chain(details).collect(),
            }
        } else {
            Self {
                band,
                inline: vec![],
            }
        }
    }
}

fn lines<'a>(
    s: &'a str,
    x: usize,
    font: &'static str,
    width: usize,
) -> impl Iterator<Item = Line> + 'a {
    wrapped(s, width).map(move |line| vec![(x, font, line)])
}

fn detail(s: &str) -> Block {
    lines(s, X[0], BODY, DETAIL_WIDTH).collect()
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
        cursor.next_line(DETAIL_WIDTH, &mut table.detail.line);
        debug_assert!(cursor.prefix.is_empty());
        (!cursor.done).then(|| &body[body.len() - cursor.tail.len()..])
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

// Why: Generated entries live only until the final page using their text is painted.
struct Entry {
    text: std::rc::Rc<String>,
    start: usize,
}

impl Entry {
    fn detail(&self) -> Detail<'_> {
        Detail::Text(&self.text[self.start..])
    }
}

enum Part<'a> {
    Entry(Option<Entry>),
    Block(std::vec::IntoIter<Line>),
    Detail(Option<Detail<'a>>),
    Indexed(Option<Indexed<'a>>),
}

enum PageLine<'a> {
    Entry(Entry),
    Cells(Line),
    Detail(Detail<'a>),
    Indexed(Indexed<'a>),
}

impl<'a> Part<'a> {
    fn entry(text: String) -> Self {
        Self::Entry(Some(Entry {
            text: std::rc::Rc::new(text),
            start: 0,
        }))
    }

    fn block(lines: Block) -> Self {
        Self::Block(lines.into_iter())
    }

    fn detail(label: Detail<'a>) -> Self {
        Self::Detail(Some(label))
    }

    fn indexed(line: Indexed<'a>) -> Self {
        Self::Indexed(Some(line))
    }

    fn height_up_to(&self, table: &mut Table, limit: usize) -> usize {
        match self {
            Self::Entry(next) => next
                .as_ref()
                .map_or(0, |e| e.detail().measure(table, limit)),
            Self::Block(lines) => lines.len().min(limit),
            Self::Indexed(cursor) => cursor.map_or(0, |line| line.height_up_to(limit)),
            Self::Detail(cursor) => cursor.map_or(0, |d| d.measure(table, limit)),
        }
    }

    fn next(&mut self, table: &mut Table) -> Option<PageLine<'a>> {
        match self {
            Self::Entry(next) => {
                let line = next.take()?;
                *next = line.detail().read(table).map(|rest| Entry {
                    text: line.text.clone(),
                    start: line.text.len() - rest.len(),
                });
                Some(PageLine::Entry(line))
            }
            Self::Block(lines) => lines.next().map(PageLine::Cells),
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
    done: bool,
}

impl<'a> Wrapped<'a> {
    fn new(prefix: &'a str, tail: &'a str) -> Self {
        Self {
            prefix,
            tail,
            done: false,
        }
    }

    fn next_char(&mut self) -> Option<char> {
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
            if c == ' ' {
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

    pub fn rules(&mut self) -> Render {
        self.section(
            "SWBPIPE  /  Rule outcomes",
            "/F3 15",
            &[(38, "Index"), (92, "Recorded sources and evaluations")],
        )?;
        self.header.push_str("0.08 0.18 0.25 rg\n")?;
        text(
            &mut self.header,
            34,
            39,
            BODY,
            "Evaluation and result indices start at 0   |   Comparisons use recorded values before display rounding",
        )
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

    pub fn inputs(&mut self) -> Render {
        self.section(
            "SWBPIPE   /   Model input",
            "/F3 17",
            &[
                (38, "Row"),
                (92, "Field [domain]"),
                (282, "Value [stored unit]"),
                (488, "Origin, author and source note"),
            ],
        )?;
        self.header.push_str("0.08 0.18 0.25 rg\n")?;
        text(
            &mut self.header,
            34,
            39,
            BODY,
            "Recorded inputs   |   Offers are shown separately   |   Absent fields are omitted",
        )
    }

    pub fn input_row(
        &mut self,
        group: &InputRecord,
        row: usize,
        first: bool,
        field: &str,
        value: &str,
        source: &str,
    ) -> Render {
        let mut columns = [
            (92, wrapped(field, 30)),
            (282, wrapped(value, 35)),
            (488, wrapped(source, 48)),
        ];
        // Why: A long note can span many sheets. Wrap all three columns in step, one line at a time.
        let parts = std::iter::from_fn(|| {
            let line: Line = columns
                .iter_mut()
                .filter_map(|(x, parts)| parts.next().map(|label| (*x, BODY, label)))
                .collect();
            (!line.is_empty()).then(|| vec![line])
        });
        let owner = detail(&format!("Continued | {field}"));
        self.draw(
            row,
            &group.0,
            first,
            parts.map(Part::block),
            Heading::Lines(&owner),
            None,
        )
    }

    pub fn definitions(&mut self) -> Render {
        self.section(
            "SWBPIPE  /  Cases and combinations",
            "/F3 13",
            &[(38, "Row"), (92, "Recorded definitions and loads")],
        )?;
        self.header.push_str("0.08 0.18 0.25 rg\n")?;
        text(
            &mut self.header,
            34,
            39,
            BODY,
            "Definitions as recorded   |   Units in brackets   |   Only entered values are shown",
        )
    }

    pub fn definition(
        &mut self,
        number: usize,
        heading: &[Span],
        entries: impl Iterator<Item = String>,
    ) -> Render {
        self.indexed("Definition row", number, heading, entries)
    }

    pub fn indexed(
        &mut self,
        label: &str,
        number: usize,
        heading: &[Span],
        entries: impl Iterator<Item = String>,
    ) -> Render {
        self.detail
            .reserve(self.memory, "PDF detail", DETAIL_WIDTH)?;
        self.indexed_blocks(label, number, heading, entries.map(Part::entry))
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

    pub fn warning(&mut self, ordinal: usize, case: &str, key: &str, code: &str) -> Render {
        let mut columns = [
            Column::new(X[0], 54, "", case),
            Column::new(WARNING_X, 54, "", code),
        ];
        let cells = Cells::new(&mut columns, Heading::Lines(&[]));
        let mut owner = detail(&format!("Warning for {key}"));
        if owner.len() > 8 {
            owner = detail(&format!("Warning row {ordinal}"));
        }
        self.draw(
            ordinal,
            &[],
            false,
            std::iter::empty(),
            Heading::Lines(&owner),
            Some(cells),
        )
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
        let (owner, inline, long_id) = if lines <= MAX_ID_LINES {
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
            .chain(group.inline.iter().map(|s| Part::detail(Detail::Text(s))))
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
        let mut chunk: [PageLine; LINES] = std::array::from_fn(|_| PageLine::Cells(Line::new()));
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
                    chunk[..used].fill_with(|| PageLine::Cells(Line::new()));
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
                PageLine::Cells(line) => self.paint(std::slice::from_ref(line), inset)?,
                PageLine::Indexed(line) => {
                    line.paint(self, inset)?;
                }
                PageLine::Entry(line) => {
                    line.detail().paint(self, inset)?;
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
