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

#[derive(Default)]
pub(crate) struct Marks {
    names: HashMap<String, Mark>,
    last: Option<(Row, Mark)>,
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
        let ty = |row: &Row| row.basis_ref.as_ref().map(|b| b.ref_type.clone());
        if let Some((last, mark)) = &self.last
            && last.kind == row.kind
            && last.unit == row.unit
            && last.metadata == row.metadata
            && ty(last) == ty(row)
        {
            return *mark;
        }
        let mark = mark_of_shape(&crate::results_write::shape_of(row));
        self.last = Some((row.clone(), mark));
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
