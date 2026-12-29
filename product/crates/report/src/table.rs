use crate::Units;
use crate::buffer::{Budget, PreparedPdf, Render};
use crate::pdf::{Page, Pdf, text};
use std::fmt::Write;
use swbpipe_project_store::ProjectError;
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
    lines(s, X[0], BODY, 122).collect()
}

fn cells(columns: &[Vec<String>], x: &[usize]) -> Block {
    let height = columns.iter().map(Vec::len).max().unwrap();
    let mut lines = vec![Vec::new(); height];
    for (index, column) in columns.iter().enumerate() {
        for (line, label) in lines.iter_mut().zip(column) {
            let left = if index == 3 {
                x[index] - 6 * label.chars().count()
            } else {
                x[index]
            };
            line.push((left, BOLD, label.clone()));
        }
    }
    lines
}

pub(super) struct Table<'a> {
    pdf: Pdf<'a>,
    identity: Page<'a>,
    header: Page<'a>,
    stream: Page<'a>,
    page: usize,
    y: usize,
    shade: bool,
}

// Why: Keep keys reversible when a standard PDF font lacks a glyph. Never substitute a question mark.
fn append_glyph(line: &mut String, c: char) -> usize {
    match c {
        '~' => {
            line.push_str("~~");
            2
        }
        ' '..='}' | '¡'..='¬' | '®'..='ÿ' => {
            line.push(c);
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

// Why: A soft break stands for a space. Mark hard breaks and keep each encoded glyph on one line.
fn wrapped(mut tail: &str, width: usize) -> impl Iterator<Item = String> + '_ {
    assert!(
        width >= 11,
        "Allow one six-digit Unicode escape and a join marker"
    );
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let mut line = String::new();
        let mut used = 0;
        let mut space = None;
        let mut hard = (0, 0);
        for (i, c) in tail.char_indices() {
            // Why: PDF readers can collapse repeated spaces and discard whitespace at a line boundary.
            if c == ' ' && (i == 0 || i + 1 == tail.len() || tail.as_bytes()[i - 1] == b' ') {
                line.push_str("~{0020}");
                used += 7;
            } else {
                if c == ' ' {
                    space = Some((line.len(), i + 1));
                }
                used += append_glyph(&mut line, c);
            }
            if used > width {
                let (end, resume) = space.unwrap_or(hard);
                line.truncate(end);
                if space.is_none() {
                    line.push_str("~+");
                }
                tail = &tail[resume..];
                return Some(line);
            }
            if used <= width - 2 {
                hard = (line.len(), i + c.len_utf8());
            }
        }
        done = true;
        Some(line)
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
        heading: &str,
        entries: impl Iterator<Item = String>,
    ) -> Render {
        if number == 1 {
            self.section(
                "SWBPIPE   /   Results",
                "/F3 17",
                &[(38, "Row"), (92, "Recorded case and combination outcomes")],
            )?;
        }
        // Why: Keeping a page-long reason together would leave the heading alone on the first sheet.
        let parts = entries.flat_map(|s| detail(&s)).map(|line| vec![line]);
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
        self.draw(row, &group.0, first, parts, &owner)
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
        heading: &str,
        entries: impl Iterator<Item = String>,
    ) -> Render {
        self.indexed("Definition row", number, heading, entries)
    }

    pub fn indexed(
        &mut self,
        label: &str,
        number: usize,
        heading: &str,
        entries: impl Iterator<Item = String>,
    ) -> Render {
        self.indexed_blocks(label, number, heading, entries.map(|entry| detail(&entry)))
    }

    fn indexed_blocks(
        &mut self,
        label: &str,
        number: usize,
        heading: &str,
        entries: impl Iterator<Item = Block>,
    ) -> Render {
        let title: Block = lines(heading, X[0], BOLD, 110).collect();
        let owner = if title.len() <= 8 {
            title.clone()
        } else {
            detail(&format!("{label} {number}"))
        };
        let parts = std::iter::once(title).chain(entries);
        self.draw(number, &[], false, parts, &owner)
    }

    pub fn empty(&mut self, message: &str) -> Render {
        self.new_page()?;
        text(&mut self.stream, 38, TOP - 21, BODY, message)
    }

    pub fn warning(&mut self, ordinal: usize, case: &str, key: &str, code: &str) -> Render {
        let data = cells(
            &[wrapped(case, 54).collect(), wrapped(code, 54).collect()],
            &[X[0], WARNING_X],
        );
        let mut owner = detail(&format!("Warning for {key}"));
        if owner.len() > 8 {
            owner = detail(&format!("Warning row {ordinal}"));
        }
        self.draw(ordinal, &[], false, std::iter::once(data), &owner)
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
        let columns = [
            format!("{place:?} {}", row.entity_ref),
            meta.map_or("-", |m| crate::stated(&m.component)).to_owned(),
            meta.map_or("-", |m| crate::stated(&m.location)).to_owned(),
            number,
            unit,
        ];
        let wrapped: Vec<_> = columns
            .iter()
            .zip(WIDTH)
            .map(|(cell, width)| wrapped(cell, width).collect())
            .collect();
        let mut main = cells(&wrapped, &X);
        let id = detail(&format!("ID {}", row.id));
        let mut long_id = None;
        let owner = if id.len() <= 8 {
            // Why: A trailing ID on a tall row could split and repeat over its own tail.
            if main.len() + id.len() > capacity(&group.band) {
                main.splice(..0, id.iter().cloned());
            } else {
                main.extend(id.iter().cloned());
            }
            id
        } else {
            long_id = Some(id);
            detail(&format!("Result ordinal {ordinal}"))
        };
        let body = row.component_body.as_ref().map(|b| {
            detail(&format!(
                "Body {} | Section {} | Stiffness scale {}",
                crate::field(&b.component_ref),
                crate::field(&b.section_role),
                b.stiffness_scale
            ))
        });
        // Why: Keep one source at a time alongside the current page, even for an envelope with many operands.
        let sources = row
            .source_result_refs
            .iter()
            .enumerate()
            .map(|(i, s)| detail(&format!("Source {i} {s}")));
        let parts = std::iter::once(main)
            .chain(long_id)
            .chain(group.inline.iter().map(|s| detail(s)))
            .chain(body)
            .chain(sources);
        self.draw(ordinal, &group.band, first, parts, &owner)
    }

    fn draw(
        &mut self,
        ordinal: usize,
        band: &[Line],
        first: bool,
        parts: impl Iterator<Item = Block>,
        owner: &[Line],
    ) -> Render {
        let capacity = capacity(band);
        // Why: A sheet holds at most this many lines. Move them here and borrow the repeated heading.
        const LINES: usize = (TOP - BOTTOM - PADDING) / LEADING;
        let mut chunk: [Line; LINES] = std::array::from_fn(|_| Line::new());
        let mut used = 0;
        let mut repeated: &[Line] = &[];
        for block in parts {
            let mut rest = block.into_iter();
            while rest.len() > 0 {
                let room = capacity - repeated.len() - used;
                // Why: Start a source on the next sheet when the entire reference will fit there.
                if rest.len() > room && used != 0 {
                    self.fragment(ordinal, band, first, repeated, &chunk[..used])?;
                    chunk[..used].fill_with(Line::new);
                    used = 0;
                    repeated = owner;
                    if repeated.len() >= capacity {
                        return Err(ProjectError::Refused(
                            "The continuation heading leaves no room for the report row.".into(),
                        ));
                    }
                }
                for line in rest.by_ref().take(capacity - repeated.len() - used) {
                    chunk[used] = line;
                    used += 1;
                }
            }
        }
        if used != 0 {
            self.fragment(ordinal, band, first, repeated, &chunk[..used])?;
        }
        Ok(())
    }

    fn fragment(
        &mut self,
        ordinal: usize,
        band: &[Line],
        first: bool,
        repeated: &[Line],
        chunk: &[Line],
    ) -> Render {
        let continued = !repeated.is_empty();
        let height =
            PADDING + LEADING * (chunk.len() + repeated.len()).max(if continued { 2 } else { 1 });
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
        self.paint(repeated, 12)?;
        self.paint(chunk, 12 + repeated.len() * LEADING)?;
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
