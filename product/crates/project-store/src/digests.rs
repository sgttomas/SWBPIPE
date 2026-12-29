//! The digests of a recorded solve. Each distinct name is hashed once, so a check is quick.
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use swbpipe_results::reader::Row;

const RECENT: usize = 4096;
const WAITING: usize = 64 * 1024;

// Why: Half of a SHA-256 tells names apart. Its first eight bytes are the number a label is found by.
pub(crate) type Mark = [u8; 16];

pub(crate) fn mark(text: &str) -> Mark {
    Sha256::digest(text.as_bytes())[..16].try_into().unwrap()
}

pub(crate) fn number_of(mark: &Mark) -> i64 {
    i64::from_be_bytes(mark[..8].try_into().unwrap())
}

pub(crate) type Shape = [Option<String>; 8];

pub(crate) fn mark_of_shape(shape: &Shape) -> Mark {
    let mut stream = Stream::default();
    for text in shape {
        stream.mark(text.as_deref().map(mark));
    }
    stream.half()
}

// Why: Many small updates cost more than the hashing itself.
#[derive(Default)]
pub(crate) struct Stream {
    digest: Sha256,
    waiting: Vec<u8>,
}

impl Stream {
    fn bytes(&mut self, bytes: &[u8]) {
        if self.waiting.len() + bytes.len() > WAITING {
            self.digest.update(&self.waiting);
            self.waiting.clear();
        }
        if bytes.len() > WAITING {
            self.digest.update(bytes);
        } else {
            self.waiting.extend_from_slice(bytes);
        }
    }

    pub(crate) fn whole(&mut self, value: i64) {
        self.bytes(&value.to_le_bytes());
    }

    pub(crate) fn maybe(&mut self, value: Option<i64>) {
        self.bytes(&[u8::from(value.is_some())]);
        self.whole(value.unwrap_or(0));
    }

    pub(crate) fn text(&mut self, text: &[u8]) {
        self.whole(text.len() as i64);
        self.bytes(text);
    }

    pub(crate) fn number(&mut self, value: Option<f64>) {
        self.bytes(&[u8::from(value.is_some())]);
        self.bytes(&value.unwrap_or(0.0).to_bits().to_le_bytes());
    }

    pub(crate) fn mark(&mut self, mark: Option<Mark>) {
        self.bytes(&[u8::from(mark.is_some())]);
        self.bytes(&mark.unwrap_or_default());
    }

    pub(crate) fn row(
        &mut self,
        [head, tail, entity]: [Mark; 3],
        basis: Option<Mark>,
        shape: Mark,
        parts: i64,
    ) {
        for mark in [head, tail, entity, shape] {
            self.bytes(&mark);
        }
        self.mark(basis);
        self.whole(parts);
    }

    pub(crate) fn part(&mut self, number: i64, text: Mark, role: Option<Mark>, scale: Option<f64>) {
        self.whole(number);
        self.bytes(&text);
        self.mark(role);
        self.number(scale);
    }

    fn close(mut self) -> [u8; 32] {
        self.digest.update(&self.waiting);
        self.digest.finalize().into()
    }

    pub(crate) fn half(self) -> Mark {
        self.close()[..16].try_into().unwrap()
    }

    pub(crate) fn finish(self) -> String {
        self.close()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

const SHAPES: usize = 512;
const TEXT: usize = 512 * 1024;
const MAX_FIELD: usize = 32 * 1024;
type Entry = (Box<Shape>, Mark);

// Why: The index never grows and each shape has one box. Count each allocation
// at its next power of two (at least 16 bytes) within the allocator's size classes.
pub(crate) const SHAPE_BYTES: u64 = ((SHAPES * size_of::<Entry>()).next_power_of_two()
    + SHAPES * size_of::<Shape>().next_power_of_two()
    + TEXT) as u64;

fn shape_text(fields: &[Option<&str>; 8]) -> Option<usize> {
    let mut bytes = 0;
    for field in fields.iter().flatten() {
        match field.len() {
            0 => (),
            n @ 1..=MAX_FIELD => bytes += n.next_power_of_two().max(16),
            _ => return None,
        }
    }
    (bytes <= TEXT).then_some(bytes)
}

#[derive(Default)]
pub(crate) struct Marks {
    names: HashMap<String, Mark>,
    shapes: Vec<Entry>,
    text: usize,
}

impl Marks {
    pub(crate) fn name(&mut self, text: &str) -> Mark {
        if let Some(mark) = self.names.get(text) {
            return *mark;
        }
        if self.names.len() >= RECENT {
            self.names.clear();
        }
        let mark = mark(text);
        self.names.insert(text.to_owned(), mark);
        mark
    }

    fn shape(&mut self, row: &Row) -> Mark {
        // Why: A record often repeats the shapes of the previous record in the same order.
        let fields = crate::results_write::shape_fields(row);
        let place = self
            .shapes
            .binary_search_by(|(key, _)| key.each_ref().map(Option::as_deref).cmp(&fields));
        let mut at = match place {
            Ok(at) => return self.shapes[at].1,
            Err(at) => at,
        };
        let Some(bytes) = shape_text(&fields) else {
            return mark_of_shape(&crate::results_write::shape_of(row));
        };
        if self.shapes.len() == SHAPES || bytes > TEXT - self.text {
            self.shapes.clear();
            self.text = 0;
            at = 0;
        }
        if self.shapes.capacity() == 0 {
            self.shapes.reserve_exact(SHAPES);
        }
        let key = Box::new(crate::results_write::shape_of(row));
        let mark = mark_of_shape(&key);
        self.shapes.insert(at, (key, mark));
        self.text += bytes;
        mark
    }

    pub(crate) fn row(&mut self, stream: &mut Stream, row: &Row) {
        let (head, tail) = crate::results_write::split(&row.id);
        let names = [head, tail, &row.entity_ref].map(|text| self.name(text));
        let basis = row.basis_ref.as_ref().map(|b| self.name(&b.ref_id));
        let shape = self.shape(row);
        let body = row.component_body.as_ref();
        let parts = usize::from(body.is_some()) + row.source_result_refs.len();
        stream.row(names, basis, shape, parts as i64);
        if let Some(body) = body {
            let (text, role) = (
                self.name(&body.component_ref),
                self.name(&body.section_role),
            );
            stream.part(0, text, Some(role), Some(body.stiffness_scale));
        }
        for (i, source) in row.source_result_refs.iter().enumerate() {
            let text = self.name(source);
            stream.part(i as i64 + 1, text, None, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use swbpipe_results::reader::{Basis, Metadata};

    fn row() -> Row {
        Row {
            id: String::new(),
            kind: String::new(),
            unit: String::new(),
            value: None,
            entity_ref: String::new(),
            basis_ref: Some(Basis::new("", "")),
            metadata: Some(Metadata {
                component: String::new(),
                coordinate_system: String::new(),
                location: String::new(),
                basis: String::new(),
                sign_convention: String::new(),
            }),
            component_body: None,
            source_result_refs: Vec::new(),
        }
    }

    #[test]
    fn only_the_eight_shape_fields_must_match_including_absence() {
        let mut marks = Marks::default();
        let empty = row();
        let first = marks.shape(&empty);
        for field in 0..10 {
            let mut other = row();
            let mut expected = [const { Some(String::new()) }; 8];
            let value = String::from("Δ\0x");
            if field < 8 {
                expected[field] = Some(value.clone());
            }
            let m = other.metadata.as_mut().unwrap();
            match field {
                0 => other.kind = value,
                1 => other.unit = value,
                2 => other.basis_ref.as_mut().unwrap().ref_type = value,
                3 => m.component = value,
                4 => m.coordinate_system = value,
                5 => m.location = value,
                6 => m.basis = value,
                7 => m.sign_convention = value,
                8 => {
                    other.basis_ref = None;
                    expected[2] = None;
                }
                _ => {
                    other.metadata = None;
                    expected[3..].fill(None);
                }
            }
            assert_eq!(marks.shape(&other), mark_of_shape(&expected));
            assert_eq!(marks.shape(&empty), first);
            assert_eq!(marks.shapes.len(), field + 2);
        }
        let mut same = row();
        same.value = Some(7.);
        same.entity_ref = "other".into();
        same.id = "another row".into();
        same.basis_ref.as_mut().unwrap().ref_id = "another case".into();
        assert_eq!(marks.shape(&same), first);
        assert_eq!(marks.shapes.len(), 11);
    }

    #[test]
    fn shape_limits_count_rounded_strings_and_eviction_preserves_the_mark() {
        assert!(SHAPE_BYTES <= crate::memory::FIXED);
        let mut marks = Marks::default();
        let mut r = row();
        let original = marks.shape(&r);
        for i in 1..SHAPES {
            r.kind = i.to_string();
            marks.shape(&r);
        }
        assert_eq!(marks.shapes.len(), SHAPES);
        r.kind = "x".repeat(32769);
        assert_eq!(
            marks.shape(&r),
            mark_of_shape(&crate::results_write::shape_of(&r))
        );
        assert_eq!(marks.shapes.len(), SHAPES);
        for i in 0..TEXT / 32768 {
            r.kind = format!("{i:016385}");
            marks.shape(&r);
        }
        assert_eq!(marks.text, TEXT);
        assert_eq!(marks.shapes.len(), TEXT / 32768);
        r.kind = "x".into();
        marks.shape(&r);
        assert_eq!((marks.shapes.len(), marks.text), (1, 16));
        assert_eq!(marks.shape(&row()), original);
    }
}
