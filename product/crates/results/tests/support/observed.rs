//! Linked only in a disposable observation build. The worker sends its ordinary binary frame.
use super::{Field, Frame, HEADER, WIDTH};
use std::{collections::BTreeMap, sync::Mutex};

type Counts = BTreeMap<u64, usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Row(usize),
    Number(usize),
    Field(usize, usize),
    Written,
}

#[derive(Default)]
struct Journal {
    address: usize,
    bytes: usize,
    reads: Vec<Read>,
    samples: usize,
    expected: Counts,
}

static ACTIVE: Mutex<Option<Journal>> = Mutex::new(None);

fn counts(values: impl IntoIterator<Item = u64>) -> Counts {
    let mut result = Counts::new();
    for value in values {
        *result.entry(value).or_default() += 1;
    }
    result
}

pub fn begin(numbers: impl IntoIterator<Item = u64>) {
    let expected = counts(numbers);
    assert!(expected.len() > 1);
    *ACTIVE.lock().unwrap() = Some(Journal {
        expected,
        ..Journal::default()
    });
}

pub fn receive(data: &[u8]) {
    if let Some(log) = ACTIVE.lock().unwrap().as_mut() {
        assert_eq!(log.address, 0, "two incoming results in a single solve");
        log.address = data.as_ptr() as usize;
        log.bytes = data.len();
    }
}

pub fn events() -> Vec<Read> {
    std::mem::take(&mut ACTIVE.lock().unwrap().as_mut().unwrap().reads)
}

// Why: Recording also runs where nothing is being observed.
pub fn handed_on() {
    if let Some(log) = ACTIVE.lock().unwrap().as_mut() {
        log.reads.push(Read::Written);
    }
}

pub fn samples() -> usize {
    ACTIVE.lock().unwrap().as_ref().unwrap().samples
}

pub fn end() {
    let log = ACTIVE.lock().unwrap().take().unwrap();
    assert_ne!(log.address, 0);
    assert!(log.reads.is_empty(), "unchecked accesses");
}

pub fn written() {
    ACTIVE
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .reads
        .push(Read::Written);
}

pub(super) fn field(frame: &Frame, ordinal: usize, key: Field) {
    read(frame, Read::Field(ordinal, key as usize));
}

pub(super) fn read(frame: &Frame, event: Read) {
    if let Some(log) = ACTIVE.lock().unwrap().as_mut() {
        verify_buffer(log, frame);
        if let Read::Row(_) = event {
            let values = &frame.data[HEADER..frame.strings];
            assert_eq!(
                stored(&[values]),
                log.expected,
                "values changed while reading"
            );
        }
        log.reads.push(event);
    }
}

fn verify_buffer(log: &mut Journal, frame: &Frame) {
    // Why: Destructuring forces a new result allocation to be accounted for here.
    let Frame {
        data,
        count: _,
        strings: _,
        index: _,
        directory: _,
    } = frame;
    assert_eq!(
        (data.as_ptr() as usize, data.len()),
        (log.address, log.bytes)
    );
    log.samples += 1;
}

pub fn sample(frame: &Frame) {
    if let Some(log) = ACTIVE.lock().unwrap().as_mut() {
        verify_buffer(log, frame);
        let values = &frame.data[HEADER..frame.strings];
        assert_eq!(stored(&[values]), log.expected, "wrong result multiplicity");
    }
}

fn stored(arenas: &[&[u8]]) -> Counts {
    counts(arenas.iter().flat_map(|bytes| {
        assert_eq!(bytes.len() % WIDTH, 0);
        bytes
            .chunks_exact(WIDTH)
            .map(|row| u64::from_le_bytes(row[..8].try_into().unwrap()))
    }))
}

pub fn challenge(frame: &Frame) {
    let values = &frame.data[HEADER..frame.strings];
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut doubled = Vec::new();
    for incoming in values.chunks_exact(WIDTH) {
        first.extend_from_slice(incoming);
        second.extend_from_slice(incoming);
        doubled.extend_from_slice(incoming);
        doubled.extend_from_slice(incoming);
    }
    let journal = ACTIVE.lock().unwrap();
    let expected = &journal.as_ref().unwrap().expected;
    assert_eq!(&stored(&[values]), expected);
    for incorrect in [stored(&[&first, &second]), stored(&[&doubled])] {
        assert_ne!(&incorrect, expected);
        assert!(expected
            .iter()
            .all(|(key, count)| incorrect[key] == 2 * count));
    }
}

pub fn allowed(field: usize, keys: &[&str]) -> bool {
    use Field::*;
    let fields = [
        (Id, "id"),
        (Kind, "kind"),
        (Unit, "unit"),
        (Entity, "entity"),
        (BasisType, "basis"),
        (Set, "case"),
        (Component, "component"),
        (Axes, "axes"),
        (Station, "station"),
        (Method, "method"),
        (Sign, "sign"),
        (Sources, "sources"),
    ];
    fields
        .iter()
        .any(|(k, name)| *k as usize == field && keys.contains(name))
}
