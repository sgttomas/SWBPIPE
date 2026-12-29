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
    header: String,
    stream: String,
    page: usize,
    y: usize,
}

// Why: Keep keys reversible when a standard PDF font lacks a glyph. Never substitute a question mark.
fn printable(label: &str) -> String {
    let mut result = String::new();
    for c in label.chars() {
        match c {
            '~' => result.push_str("~~"),
            ' '..='}' | '¡'..='¬' | '®'..='ÿ' => result.push(c),
            _ => write!(result, "~{{{:04X}}}", c as u32).unwrap(),
        }
    }
    result
}

fn wrap(label: &str, width: usize) -> Vec<String> {
    let printable = printable(label);
    let mut tail = printable.as_str();
    let mut lines = Vec::new();
    while let Some((end, _)) = tail.char_indices().nth(width) {
        let cut = tail[..end].rfind(' ').filter(|i| *i > 0).unwrap_or(end);
        lines.push(tail[..cut].into());
        tail = tail[cut..].strip_prefix(' ').unwrap_or(&tail[cut..]);
    }
    lines.push(tail.into());
    lines
}

impl Table {
    pub fn new(identity: &Identity, units: Units) -> Result<Self, String> {
        let mut header = String::from("0.08 0.18 0.25 rg\n");
        text(&mut header, 34, 567, "/F3 17", "SWBPIPE   /   Results");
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
        let system = match units {
            Units::Stored => "Recorded units",
            Units::Si => "SI units",
            Units::UsCustomary => "US customary where available",
        };
        text(
            &mut header,
            34,
            39,
            BODY,
            &format!("{system}   |   Values rounded to six significant digits"),
        );
        text(
            &mut header,
            34,
            25,
            BODY,
            "Text key: ~{XXXX} denotes a Unicode code point, ~~ a literal tilde.",
        );
        text(
            &mut header,
            485,
            25,
            "/F3 10",
            "This report is not a statement of code compliance.",
        );
        writeln!(header, "0.08 0.24 0.32 rg 32 {TOP} 728 18 re f 1 g").unwrap();
        for (x, title) in [
            (38, "Row"),
            (X[0], "Case / combination"),
            (X[1], "Quantity"),
            (X[2], "Place / item"),
            (645, "Value"),
            (X[4], "Unit"),
        ] {
            text(&mut header, x, TOP + 5, "/F3 10", title);
        }
        Ok(Self {
            pdf: Pdf::new(),
            header,
            stream: String::new(),
            page: 0,
            y: 0,
        })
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
        let height = columns.iter().map(Vec::len).max().unwrap();
        let details: Vec<_> = row.details.iter().flat_map(|s| wrap(s, 122)).collect();
        let total = height + details.len();
        let mut line = 0;
        while line < total {
            if self.y < BOTTOM + 10 + (total - line) * LEADING {
                self.new_page();
            }
            let take = (total - line).min((self.y - BOTTOM - 10) / LEADING);
            let block = take * LEADING + 10;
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
                                X[index] - 6 * cell.chars().count()
                            } else {
                                X[index]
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
