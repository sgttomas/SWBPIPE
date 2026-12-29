use crate::buffer::{Budget, Buffer, PreparedPdf, Render, too_large};
use std::fmt::{self, Display};
use swbpipe_project_store::ProjectError;

// Why: Formatting directly into the destination avoids a second, unpriced page string.
fn emit(args: fmt::Arguments<'_>, append: impl FnMut(&str) -> Render) -> Render {
    struct Fragments<F>(F, Option<ProjectError>);
    impl<F: FnMut(&str) -> Render> fmt::Write for Fragments<F> {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            (self.0)(text).map_err(|err| {
                self.1 = Some(err);
                fmt::Error
            })
        }
    }
    let mut out = Fragments(append, None);
    fmt::write(&mut out, args).map_err(|_| out.1.unwrap_or_else(too_large))
}

pub(super) struct Page<'a> {
    memory: Budget<'a>,
    bytes: Buffer<u8>,
}

impl<'a> Page<'a> {
    pub fn new(memory: Budget<'a>) -> Self {
        Self {
            memory,
            bytes: Buffer::empty(),
        }
    }

    fn append(&mut self, bytes: &[u8]) -> Render {
        self.bytes.room(self.memory, "PDF page", bytes.len())?;
        self.bytes.data.extend_from_slice(bytes);
        Ok(())
    }

    pub fn reset(&mut self, source: &Self) -> Render {
        self.bytes.data.clear();
        self.append(&source.bytes.data)
    }

    pub fn push_str(&mut self, text: &str) -> Render {
        self.append(text.as_bytes())
    }

    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Render {
        emit(args, |s| self.push_str(s))
    }
}

pub(super) fn text(
    stream: &mut Page<'_>,
    x: usize,
    y: usize,
    font: &str,
    label: impl Display,
) -> Render {
    write!(stream, "BT {font} Tf {x} {y} Td (")?;
    emit(format_args!("{label}"), |part| {
        for c in part.chars() {
            let byte =
                u8::try_from(c).map_err(|_| ProjectError::Refused("Unencoded PDF text.".into()))?;
            match c {
                '(' | ')' | '\\' => stream.append(&[b'\\', byte])?,
                ' '..='~' => stream.append(&[byte])?,
                _ => write!(stream, "\\{byte:03o}")?,
            }
        }
        Ok(())
    })?;
    stream.push_str(") Tj ET\n")
}

const MAX_OFFSET: u64 = 9_999_999_999;

pub(super) struct Pdf<'a> {
    memory: Budget<'a>,
    file: PreparedPdf,
    offsets: Buffer<usize>,
    limit: u64,
}

impl<'a> Pdf<'a> {
    pub fn new(memory: Budget<'a>) -> Render<Self> {
        let mut pdf = Self {
            memory,
            file: PreparedPdf::new(),
            offsets: Buffer::empty(),
            limit: MAX_OFFSET,
        };
        pdf.append(b"%PDF-1.4\n")?;
        pdf.begin_object()?;
        pdf.append(b"<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")?;
        // Why: The page tree is written last because the reader supplies rows in batches.
        pdf.offsets.room(memory, "PDF offsets", 1)?;
        pdf.offsets.data.push(0);
        for face in ["Courier", "Courier-Bold", "Helvetica-Bold"] {
            pdf.begin_object()?;
            write!(
                pdf,
                "<< /Type /Font /Subtype /Type1 /BaseFont /{face} /Encoding /WinAnsiEncoding >>\nendobj\n"
            )?;
        }
        Ok(pdf)
    }

    fn check_span(&self, length: usize) -> Render {
        let end = self
            .file
            .byte_count()
            .checked_add(length)
            .ok_or_else(too_large)?;
        if end as u64 > self.limit {
            return Err(ProjectError::Refused(
                "The report exceeds the PDF cross-reference limit.".into(),
            ));
        }
        Ok(())
    }

    fn append(&mut self, bytes: &[u8]) -> Render {
        self.check_span(bytes.len())?;
        self.file.append(self.memory, bytes)
    }

    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Render {
        emit(args, |s| self.append(s.as_bytes()))
    }

    fn begin_object(&mut self) -> Render<usize> {
        self.offsets.room(self.memory, "PDF offsets", 1)?;
        self.offsets.data.push(self.file.byte_count());
        let id = self.offsets.data.len();
        writeln!(self, "{id} 0 obj")?;
        Ok(id)
    }

    pub fn page(&mut self, stream: &Page<'_>) -> Render {
        let len = stream.bytes.data.len();
        self.check_span(len)?;
        let content = self.begin_object()?;
        write!(self, "<< /Length {len} >>\nstream\n")?;
        self.append(&stream.bytes.data)?;
        self.append(b"endstream\nendobj\n")?;
        self.begin_object()?;
        write!(
            self,
            "<< /Type /Page /Parent 2 0 R /Contents {content} 0 R >>\nendobj\n"
        )
    }

    pub fn finish(mut self) -> Render<PreparedPdf> {
        self.offsets.data[1] = self.file.byte_count();
        // Why: Five fixed objects precede alternating content and page objects.
        let count = (self.offsets.data.len() - 5) / 2;
        write!(
            self,
            "2 0 obj\n<< /Type /Pages /MediaBox [0 0 792 612] \
              /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> \
              /Count {count} /Kids ["
        )?;
        for id in (7..=self.offsets.data.len()).step_by(2) {
            write!(self, "{id} 0 R ")?;
        }
        self.append(b"] >>\nendobj\n")?;
        let start = self.file.byte_count();
        // Why: Nothing in the cross-reference table or trailer needs another object offset.
        self.limit = u64::MAX;
        let size = self.offsets.data.len() + 1;
        writeln!(self, "xref\n0 {size}\n0000000000 65535 f ")?;
        for i in 0..self.offsets.data.len() {
            let offset = self.offsets.data[i];
            writeln!(self, "{offset:010} 00000 n ")?;
        }
        writeln!(
            self,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
        )?;
        Ok(self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(limit: u64) -> Render<Vec<u8>> {
        let mut pdf = Pdf::new(None)?;
        pdf.limit = limit;
        for i in 0..12 {
            let mut page = Page::new(None);
            text(
                &mut page,
                37,
                91,
                "/F1 9",
                format_args!(r#"Test {i} (µ) \ Côté"#),
            )?;
            pdf.page(&page)?;
        }
        pdf.finish()?.into_vec(None)
    }

    #[test]
    fn page_pairs_offsets_escapes_and_trailer_match_the_original_bytes() {
        // Why: The encoder at 88fa36b8 wrote this sample with startxref at byte 2657.
        let output = sample(2657).unwrap();
        assert_eq!(output.len(), 3323);
        assert_eq!(
            swbpipe_rules::rule_pack_lifecycle::sha256_hex(&output),
            "decf01825a5354ec796162cf86cd4644ff0d30b425f7623a31d51a81a3bef3f6"
        );
        assert!(
            sample(2656)
                .unwrap_err()
                .to_string()
                .contains("cross-reference")
        );
    }

    #[test]
    fn oversized_content_stops_before_appending_the_offending_bytes() {
        let mut pdf = Pdf::new(None).unwrap();
        let before = pdf.file.byte_count();
        pdf.limit = before as u64 + 1;
        let mut page = Page::new(None);
        page.append(&[b'X'; 32768]).unwrap();
        let err = pdf.page(&page).unwrap_err();
        assert!(err.to_string().contains("cross-reference"));
        assert_eq!(pdf.offsets.data.len(), 5);
        assert_eq!(pdf.file.byte_count(), before);
        assert_eq!(pdf.file.chunks().len(), 1);
    }
}
