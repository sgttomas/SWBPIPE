use std::fmt::Write;

#[derive(Default)]
pub(super) struct Pdf {
    file: String,
    offsets: Vec<usize>,
    pages: Vec<usize>,
}

impl Pdf {
    pub fn new() -> Self {
        let mut pdf = Self {
            file: "%PDF-1.4\n".into(),
            ..Self::default()
        };
        pdf.object("<< /Type /Catalog /Pages 2 0 R >>");
        // Why: The page tree is written last because the reader supplies rows in batches.
        pdf.offsets.push(0);
        for face in ["Courier", "Courier-Bold", "Helvetica-Bold"] {
            pdf.object(&format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{face} /Encoding /WinAnsiEncoding >>"
            ));
        }
        pdf
    }

    fn object(&mut self, body: &str) -> usize {
        self.offsets.push(self.file.len());
        let id = self.offsets.len();
        writeln!(self.file, "{id} 0 obj\n{body}\nendobj").unwrap();
        id
    }

    pub fn page(&mut self, stream: &str) {
        let content = self.object(&format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
        let page = self.object(&format!(
            "<< /Type /Page /Parent 2 0 R /Contents {content} 0 R >>"
        ));
        self.pages.push(page);
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        self.offsets[1] = self.file.len();
        write!(
            self.file,
            "2 0 obj\n<< /Type /Pages /MediaBox [0 0 792 612] \
              /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> \
              /Count {} /Kids [",
            self.pages.len()
        )
        .unwrap();
        for id in self.pages {
            write!(self.file, "{id} 0 R ").unwrap();
        }
        self.file.push_str("] >>\nendobj\n");
        let start = self.file.len();
        if start > 9_999_999_999 {
            return Err("The report exceeds the PDF cross-reference limit.".into());
        }
        let size = self.offsets.len() + 1;
        writeln!(self.file, "xref\n0 {size}\n0000000000 65535 f ").unwrap();
        for offset in self.offsets {
            writeln!(self.file, "{offset:010} 00000 n ").unwrap();
        }
        writeln!(
            self.file,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
        )
        .unwrap();
        Ok(self.file.into_bytes())
    }
}

pub(super) fn text(stream: &mut String, x: usize, y: usize, font: &str, label: &str) {
    write!(stream, "BT {font} Tf {x} {y} Td (").unwrap();
    for c in label.chars() {
        assert!(
            u8::try_from(c).is_ok(),
            "PDF text must be encoded for the selected font"
        );
        match c {
            '(' | ')' | '\\' => {
                stream.push('\\');
                stream.push(c);
            }
            ' '..='~' => stream.push(c),
            _ => write!(stream, "\\{:03o}", c as u32).unwrap(),
        }
    }
    stream.push_str(") Tj ET\n");
}
