use crate::Units;
use crate::pdf::{Pdf, text};
use std::fmt::Write;
use swbpipe_results::reader::Identity;

const TOP: usize = 510;
const BOTTOM: usize = 56;
const LEADING: usize = 12;
const BODY: &str = "/F1 9";
const BOLD: &str = "/F2 10";
const X: [usize; 5] = [92, 248, 460, 676, 692];
const WIDTH: [usize; 5] = [24, 33, 21, 13, 11];

pub(super) struct Entry {
    pub cells: [String; 5],
    pub details: Vec<String>,
}

pub(super) struct Table {
    pdf: Pdf,
    identity: String,
    header: String,
    stream: String,
    page: usize,
    y: usize,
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

fn printable(label: &str) -> String {
    let mut result = String::new();
    for c in label.chars() {
        append_glyph(&mut result, c);
    }
    result
}

// Why: A soft break stands for a space. Mark hard breaks and keep each encoded glyph on one line.
fn wrap(mut tail: &str, width: usize) -> Vec<String> {
    assert!(
        width >= 11,
        "Allow one six-digit Unicode escape and a join marker"
    );
    let mut lines = Vec::new();
    'line: loop {
        let mut line = String::new();
        let mut used = 0;
        let mut space = None;
        let mut hard = (0, 0);
        for (i, c) in tail.char_indices() {
            if c == ' ' && i > 0 {
                space = Some((line.len(), i + 1));
            }
            used += append_glyph(&mut line, c);
            if used > width {
                let (end, resume) = space.unwrap_or(hard);
                line.truncate(end);
                if space.is_none() {
                    line.push_str("~+");
                }
                lines.push(line);
                tail = &tail[resume..];
                continue 'line;
            }
            if used <= width - 2 {
                hard = (line.len(), i + c.len_utf8());
            }
        }
        lines.push(line);
        return lines;
    }
}

impl Table {
    pub fn new(identity: &Identity) -> Result<Self, String> {
        let mut header = String::from("0.08 0.18 0.25 rg\n");
        let version = format!(
            "Version {}    Revision {}",
            env!("CARGO_PKG_VERSION"),
            identity.revision
        );
        text(&mut header, 275, 568, BODY, &version);
        let state = printable(&identity.state);
        let solve = printable(&identity.solve);
        if state.chars().count() > 118 || solve.chars().count() > 118 {
            return Err("The model or solve identifier is too long for the page header.".into());
        }
        text(&mut header, 34, 546, BODY, &format!("Model state  {state}"));
        text(&mut header, 34, 532, BODY, &format!("Solve        {solve}"));
        text(
            &mut header,
            34,
            25,
            BODY,
            "Text key: ~{XXXX} Unicode, ~~ literal tilde, ~+ joins wrapped text.",
        );
        text(
            &mut header,
            485,
            25,
            "/F3 10",
            "This report is not a statement of code compliance.",
        );
        Ok(Self {
            pdf: Pdf::new(),
            identity: header,
            header: String::new(),
            stream: String::new(),
            page: 0,
            y: 0,
        })
    }

    fn section(&mut self, title: &str, columns: &[(usize, &str)]) {
        self.header.clone_from(&self.identity);
        text(&mut self.header, 34, 567, "/F3 17", title);
        writeln!(self.header, "0.08 0.24 0.32 rg 32 {TOP} 728 18 re f 1 g").unwrap();
        for &(x, name) in columns {
            text(&mut self.header, x, TOP + 5, "/F3 10", name);
        }
        self.y = 0;
    }

    pub fn results(&mut self, units: Units) {
        self.section(
            "SWBPIPE   /   Results",
            &[
                (38, "Row"),
                (X[0], "Case / combination"),
                (X[1], "Quantity"),
                (X[2], "Place / item"),
                (645, "Value"),
                (X[4], "Unit"),
            ],
        );
        self.header.push_str("0.08 0.18 0.25 rg\n");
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
            &format!("{system}   |   Values rounded to six significant digits"),
        );
    }

    pub fn warnings(&mut self) {
        self.section(
            "SWBPIPE   /   Warnings",
            &[
                (38, "Row"),
                (X[0], "Case / combination"),
                (330, "Warning code"),
            ],
        );
    }

    pub fn no_warnings(&mut self) {
        self.new_page();
        text(
            &mut self.stream,
            38,
            TOP - 21,
            BODY,
            "No warnings recorded.",
        );
    }

    pub fn warning(&mut self, ordinal: usize, case: &str, code: &str) {
        self.draw(
            ordinal,
            &[X[0], 330],
            &[wrap(case, 37), wrap(code, 70)],
            &[],
        );
    }

    fn new_page(&mut self) {
        if self.page > 0 {
            self.pdf.page(&self.stream);
        }
        self.stream.clone_from(&self.header);
        self.page += 1;
        self.stream.push_str("0.08 0.18 0.25 rg\n");
        text(
            &mut self.stream,
            666,
            567,
            BOLD,
            &format!("Page {}", self.page),
        );
        self.y = TOP;
    }

    pub fn add(&mut self, ordinal: usize, row: Entry) {
        let columns: Vec<_> = row
            .cells
            .iter()
            .zip(WIDTH)
            .map(|(cell, width)| wrap(cell, width))
            .collect();
        let details: Vec<_> = row.details.iter().flat_map(|s| wrap(s, 122)).collect();
        self.draw(ordinal, &X, &columns, &details);
    }

    fn draw(
        &mut self,
        ordinal: usize,
        x_positions: &[usize],
        columns: &[Vec<String>],
        details: &[String],
    ) {
        let height = columns.iter().map(Vec::len).max().unwrap();
        let total = height + details.len();
        let mut line = 0;
        while line < total {
            if self.y < BOTTOM + 10 + (total - line) * LEADING {
                self.new_page();
            }
            let take = (total - line).min((self.y - BOTTOM - 10) / LEADING);
            let lines = if line == 0 { take } else { take.max(2) };
            let block = lines * LEADING + 10;
            let bottom = self.y - block;
            if ordinal.is_multiple_of(2) {
                writeln!(
                    self.stream,
                    "0.94 0.96 0.97 rg 32 {bottom} 728 {block} re f"
                )
                .unwrap();
            }
            self.stream.push_str("0.08 0.18 0.25 rg\n");
            self.y -= 14;
            text(&mut self.stream, 38, self.y, BODY, &ordinal.to_string());
            if line > 0 {
                text(&mut self.stream, 38, self.y - LEADING, BODY, "(cont.)");
            }
            for i in line..line + take {
                if i < height {
                    for (index, column) in columns.iter().enumerate() {
                        if let Some(cell) = column.get(i) {
                            let x = if index == 3 {
                                x_positions[index] - 6 * cell.chars().count()
                            } else {
                                x_positions[index]
                            };
                            text(&mut self.stream, x, self.y, BOLD, cell);
                        }
                    }
                } else {
                    text(&mut self.stream, X[0], self.y, BODY, &details[i - height]);
                }
                self.y -= LEADING;
            }
            self.y = bottom;
            line += take;
        }
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        self.pdf.page(&self.stream);
        self.pdf.finish()
    }
}
