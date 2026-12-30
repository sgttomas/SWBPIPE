use super::{stored::Cells, Basis, ComponentBody, Metadata, Row};
use std::collections::{BTreeMap, HashMap};

const MAGIC: &[u8; 8] = b"SWBROW01";
const WITH_CONTEXT: &[u8; 8] = b"SWBROW02";
const HEADER: usize = 24;
const WORD: usize = 4;
const ABSENT: u64 = f64::NAN.to_bits();
const INVALID: &str = "Invalid solved table";

#[derive(Clone, Copy)]
#[repr(usize)]
pub(super) enum Field {
    Id,
    Kind,
    Unit,
    Entity,
    BasisType,
    Set,
    Component,
    Axes,
    Station,
    Method,
    Sign,
    Sources,
    Body,
}

use Field::*;

const WIDTH: usize = 8 + WORD * (Body as usize + 1);

const MAX_BYTES: usize = (u32::MAX as usize).saturating_mul(WORD);
const TOO_LARGE: &str = "Solved table exceeds the result allowance";

fn layout(count: usize, width: usize, size: usize) -> Result<usize, String> {
    count
        .checked_mul(width)
        .and_then(|n| size.checked_add(n))
        .ok_or_else(|| TOO_LARGE.into())
}

fn slot(ordinal: usize, field: Field) -> usize {
    HEADER + ordinal * WIDTH + 8 + WORD * field as usize
}

// Why: The header, record, directory entry or complete word is bounds checked before field access.
fn field<const N: usize>(record: &[u8], offset: usize) -> [u8; N] {
    record[offset..offset + N].try_into().unwrap()
}

fn read_word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(field(data, offset))
}

pub(super) fn finite(value: f64) -> Result<f64, String> {
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "Result values must be finite".to_owned())
}

/// Fixed slots contain binary64 readings and word offsets. Zero denotes an absent optional field.
pub struct Builder {
    data: Vec<u8>,
    names: HashMap<String, u32>,
    groups: BTreeMap<[u32; 3], Vec<u32>>,
    count: usize,
    written: usize,
    limit: usize,
    failed: bool,
}

impl Builder {
    pub fn new(count: usize) -> Result<Self, String> {
        Self::bounded(count, MAX_BYTES)
    }

    /// Store a solve's non-numeric context as the first symbol, outside its rows.
    pub fn with_context(count: usize, limit: usize, context: String) -> Result<Self, String> {
        let mut frame = Self::bounded(count, limit)?;
        frame.data[..8].copy_from_slice(WITH_CONTEXT);
        frame.intern(context)?;
        Ok(frame)
    }

    /// Refuse an output larger than the caller's byte grant.
    pub fn bounded(count: usize, limit: usize) -> Result<Self, String> {
        let limit = limit.min(MAX_BYTES);
        let size = layout(count, WIDTH, HEADER)?;
        if size > limit {
            return Err(TOO_LARGE.into());
        }
        let mut data = vec![0; size];
        data[..8].copy_from_slice(MAGIC);
        data[8..12].copy_from_slice(&(count as u32).to_le_bytes());
        Ok(Self {
            data,
            count,
            written: 0,
            limit,
            failed: false,
            names: HashMap::new(),
            groups: BTreeMap::new(),
        })
    }

    fn reserve(&self, count: usize, width: usize) -> Result<u32, String> {
        if u32::try_from(count).is_err() || layout(count, width, self.data.len())? > self.limit {
            return Err(TOO_LARGE.into());
        }
        Ok((self.data.len() / WORD) as u32)
    }

    fn intern(&mut self, name: String) -> Result<u32, String> {
        if let Some(index) = self.names.get(&name) {
            return Ok(*index);
        }
        let extra = name.len().next_multiple_of(WORD) + WORD;
        let index = self.reserve(extra, 1)?;
        self.data
            .extend_from_slice(&(name.len() as u32).to_le_bytes());
        self.data.extend_from_slice(name.as_bytes());
        self.data.resize(self.data.len().next_multiple_of(WORD), 0);
        self.names.insert(name, index);
        Ok(index)
    }

    fn put(&mut self, field: Field, value: u32) {
        let at = slot(self.written, field);
        self.data[at..at + WORD].copy_from_slice(&value.to_le_bytes());
    }

    fn label(&mut self, field: Field, name: String) -> Result<u32, String> {
        let symbol = self.intern(name)?;
        self.put(field, symbol);
        Ok(symbol)
    }

    pub fn push(&mut self, row: Row) -> Result<(), String> {
        if self.failed {
            return Err("A previous result was refused".into());
        }
        self.failed = true;
        if self.written >= self.count {
            return Err("Too many published results".into());
        }
        let number = row.amount()?.map_or(ABSENT, f64::to_bits);
        row.check_scale()?;
        let at = HEADER + self.written * WIDTH;
        self.data[at..at + 8].copy_from_slice(&number.to_le_bytes());
        self.label(Id, row.id)?;
        self.label(Entity, row.entity_ref)?;
        self.label(Unit, row.unit)?;
        let kind = self.label(Kind, row.kind)?;
        if let Some(reference) = row.basis_ref {
            let ty = self.label(BasisType, reference.ref_type)?;
            let id = self.label(Set, reference.ref_id)?;
            self.groups
                .entry([ty, id, kind])
                .or_default()
                .push(self.written as u32);
        }
        if let Some(meta) = row.metadata {
            self.label(Component, meta.component)?;
            self.label(Axes, meta.coordinate_system)?;
            self.label(Station, meta.location)?;
            self.label(Method, meta.basis)?;
            self.label(Sign, meta.sign_convention)?;
        }
        if !row.source_result_refs.is_empty() {
            let sources = row
                .source_result_refs
                .into_iter()
                .map(|s| self.intern(s))
                .collect::<Result<Vec<_>, _>>()?;
            let index = self.append(&sources)?;
            self.put(Sources, index);
        }
        if let Some(body) = row.component_body {
            let name = self.intern(body.component_ref)?;
            let role = self.intern(body.section_role)?;
            self.put(Body, self.reserve(4, WORD)?);
            self.data.extend_from_slice(&name.to_le_bytes());
            self.data.extend_from_slice(&role.to_le_bytes());
            self.data
                .extend_from_slice(&body.stiffness_scale.to_le_bytes());
        }
        self.written += 1;
        self.failed = false;
        Ok(())
    }

    fn append(&mut self, words: &[u32]) -> Result<u32, String> {
        let index = self.reserve(words.len() + 1, WORD)?;
        self.data
            .extend_from_slice(&(words.len() as u32).to_le_bytes());
        for value in words {
            self.data.extend_from_slice(&value.to_le_bytes());
        }
        Ok(index)
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        if self.failed || self.written != self.count {
            return Err("Missing published results".into());
        }
        let index = (self.data.len() / WORD) as u32;
        self.data[12..16].copy_from_slice(&index.to_le_bytes());
        for (key, ordinals) in std::mem::take(&mut self.groups) {
            self.reserve(key.len(), WORD)?;
            for symbol in key {
                self.data.extend_from_slice(&symbol.to_le_bytes());
            }
            self.append(&ordinals)?;
        }
        let length = self.data.len() as u64;
        self.data[16..HEADER].copy_from_slice(&length.to_le_bytes());
        self.data.shrink_to_fit();
        Ok(self.data)
    }
}

/// Own the received bytes without unpacking the result set.
#[derive(Debug)]
pub struct Frame {
    data: Vec<u8>,
    pub(super) count: usize,
    strings: usize,
    index: usize,
    directory: Result<(), String>,
}

fn check_directory(data: &[u8], count: usize, index: usize) -> Result<(), String> {
    // Why: Checking integer references at ingestion leaves the readings untouched.
    let mut expected = 0;
    for i in 0..count {
        let present = read_word(data, slot(i, BasisType)) != 0;
        if present != (read_word(data, slot(i, Set)) != 0) {
            return Err(INVALID.into());
        }
        expected += usize::from(present);
    }
    let mut seen = 0;
    let mut previous: Option<[u32; 3]> = None;
    let mut remaining = &data[index..];
    while !remaining.is_empty() {
        let header = remaining.split_off(..12).ok_or(INVALID)?;
        let key = [0, 4, 8].map(|at| read_word(header, at));
        let words = sequence(&mut remaining)?;
        if key.contains(&0) || words.is_empty() || previous.is_some_and(|prior| prior >= key) {
            return Err(INVALID.into());
        }
        previous = Some(key);
        let mut last: Option<usize> = None;
        for word in words.chunks_exact(WORD) {
            let i = read_word(word, 0) as usize;
            if i >= count {
                return Err(format!("Unknown result ordinal {i}"));
            }
            if last.is_some_and(|prior| prior >= i) {
                return Err(INVALID.into());
            }
            last = Some(i);
            if [BasisType, Set, Kind].map(|field| read_word(data, slot(i, field))) != key {
                return Err("Array index disagrees with the published value".into());
            }
            seen += 1;
        }
    }
    if seen != expected {
        return Err(INVALID.into());
    }
    Ok(())
}

type Group<'a> = (&'a str, &'a str, &'a str);
type Counts<'a> = BTreeMap<(Option<(&'a str, &'a str)>, &'a str), usize>;

impl Frame {
    pub fn open(data: Vec<u8>) -> Result<Self, String> {
        let header = data.get(..HEADER).ok_or(INVALID)?;
        let signature = field::<8>(header, 0);
        if ![*MAGIC, *WITH_CONTEXT].contains(&signature)
            || !data.len().is_multiple_of(WORD)
            || u64::from_le_bytes(field(header, 16)) != data.len() as u64
        {
            return Err(INVALID.into());
        }
        let count = read_word(header, 8) as usize;
        let index = (read_word(header, 12) as usize).saturating_mul(WORD);
        let strings = count.saturating_mul(WIDTH).saturating_add(HEADER);
        if !(strings..=data.len()).contains(&index) {
            return Err(INVALID.into());
        }
        Ok(Self {
            directory: check_directory(&data, count, index),
            data,
            count,
            strings,
            index,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn context(&self) -> Result<&str, String> {
        if &self.data[..8] != WITH_CONTEXT {
            return Err("Missing solve context".into());
        }
        self.string((self.strings / WORD) as u32)
    }

    fn pointer(&self, reference: u32) -> Result<usize, String> {
        let at = (reference as usize).saturating_mul(WORD);
        if !(self.strings..self.index).contains(&at) {
            return Err(INVALID.into());
        }
        Ok(at)
    }

    fn string(&self, reference: u32) -> Result<&str, String> {
        let at = self.pointer(reference)?;
        let length = read_word(&self.data, at) as usize;
        let text = self.data[at + WORD..self.index]
            .get(..length)
            .ok_or(INVALID)?;
        std::str::from_utf8(text).map_err(|_| INVALID.into())
    }

    fn symbol(&self, ordinal: usize, field: Field) -> u32 {
        read_word(&self.data, slot(ordinal, field))
    }

    pub(super) fn optional_text(
        &self,
        ordinal: usize,
        field: Field,
    ) -> Result<Option<&str>, String> {
        let symbol = self.symbol(ordinal, field);
        let group: &[Field] = match field {
            BasisType | Set => &[BasisType, Set],
            Component | Axes | Station | Method | Sign => &[Component, Axes, Station, Method, Sign],
            _ => return self.string(symbol).map(Some),
        };
        // Why: An absent structure has no references. Even an empty string has a nonzero reference.
        let absent = symbol == 0;
        if group
            .iter()
            .any(|&member| (read_word(&self.data, slot(ordinal, member)) == 0) != absent)
        {
            return Err(INVALID.into());
        }
        if absent {
            return Ok(None);
        }
        self.string(symbol).map(Some)
    }

    pub(super) fn text(&self, ordinal: usize, field: Field) -> Result<&str, String> {
        self.optional_text(ordinal, field)
            .map(Option::unwrap_or_default)
    }

    pub(super) fn amount(&self, ordinal: usize) -> Result<Option<f64>, String> {
        let bits = u64::from_le_bytes(field(&self.data, HEADER + ordinal * WIDTH));
        if bits == ABSENT {
            return Ok(None);
        }
        finite(f64::from_bits(bits)).map(Some)
    }

    fn each_source<'a>(
        &'a self,
        ordinal: usize,
        see: &mut dyn FnMut(&'a str),
    ) -> Result<(), String> {
        let offset = self.symbol(ordinal, Sources);
        if offset == 0 {
            return Ok(());
        }
        let at = self.pointer(offset)?;
        for word in sequence(&mut &self.data[at..self.index])?.chunks_exact(WORD) {
            see(self.string(read_word(word, 0))?);
        }
        Ok(())
    }

    pub(super) fn body(&self, ordinal: usize) -> Result<Option<(&str, &str, f64)>, String> {
        let body = self.symbol(ordinal, Body);
        if body == 0 {
            return Ok(None);
        }
        let at = self.pointer(body)?;
        let part = self.data[at..self.index].get(..16).ok_or(INVALID)?;
        Ok(Some((
            self.string(read_word(part, 0))?,
            self.string(read_word(part, 4))?,
            finite(f64::from_le_bytes(field(part, 8)))?,
        )))
    }

    pub(super) fn row(&self, ordinal: usize) -> Result<Row, String> {
        if ordinal >= self.count {
            return Err(format!("Unknown result ordinal {ordinal}"));
        }
        let string = |field| self.text(ordinal, field).map(str::to_owned);
        let basis_ref = if let Some(kind) = self.optional_text(ordinal, BasisType)? {
            Some(super::Basis {
                ref_type: kind.to_owned(),
                ref_id: string(Set)?,
            })
        } else {
            None
        };
        let metadata = if let Some(component) = self.optional_text(ordinal, Component)? {
            Some(Metadata {
                component: component.to_owned(),
                coordinate_system: string(Axes)?,
                location: string(Station)?,
                basis: string(Method)?,
                sign_convention: string(Sign)?,
            })
        } else {
            None
        };
        let mut source_result_refs = Vec::new();
        self.each_source(ordinal, &mut |source| source_result_refs.push(source.to_owned()))?;
        let component_body = self.body(ordinal)?.map(|(component, role, scale)| ComponentBody {
            component_ref: component.into(),
            section_role: role.into(),
            stiffness_scale: scale,
        });
        Ok(Row {
            id: string(Id)?,
            kind: string(Kind)?,
            unit: string(Unit)?,
            entity_ref: string(Entity)?,
            value: self.amount(ordinal)?,
            basis_ref,
            metadata,
            component_body,
            source_result_refs,
        })
    }

    pub(super) fn checked_directory(&self) -> Result<(), String> {
        self.directory.clone()
    }

    fn visit_groups<'a>(
        &'a self,
        mut visit: impl FnMut(Group<'a>, &'a [u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        self.checked_directory()?;
        let mut remaining = &self.data[self.index..];
        // Why: The complete directory was checked on these immutable bytes before any lookup.
        while !remaining.is_empty() {
            let header = remaining.split_off(..12).unwrap();
            let words = sequence(&mut remaining).unwrap();
            let key = (
                self.string(read_word(header, 0))?,
                self.string(read_word(header, 4))?,
                self.string(read_word(header, 8))?,
            );
            visit(key, words)?;
        }
        Ok(())
    }

    /// Visit only the result IDs and basis names in the checked case directory.
    /// This does not decode values or validate the contents of individual rows.
    pub fn visit_bases(&self, mut see: impl FnMut(&str, &str, &str)) -> Result<(), String> {
        // Why: The checked directory already binds each case row to its basis. Only its id is needed.
        self.visit_groups(|(ty, case, _), words| {
            for word in words.chunks_exact(WORD) {
                let ordinal = read_word(word, 0) as usize;
                see(self.text(ordinal, Id)?, ty, case);
            }
            Ok(())
        })
    }

    pub(super) fn counts(&self, include_model: bool) -> Result<Counts<'_>, String> {
        let mut groups = BTreeMap::new();
        let mut indexed = 0;
        self.visit_groups(|(ty, id, kind), words| {
            let count = words.len() / WORD;
            if groups.insert((Some((ty, id)), kind), count).is_some() {
                return Err(INVALID.into());
            }
            indexed += count;
            Ok(())
        })?;
        // Why: Model-level readings have no basis and are absent from the array directory.
        if include_model && indexed < self.count {
            for i in self.model_rows() {
                *groups.entry((None, self.text(i, Kind)?)).or_default() += 1;
            }
        }
        Ok(groups)
    }

    fn model_rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.count).filter(|&i| self.symbol(i, BasisType) == 0)
    }

    pub(super) fn model_group(&self, kind: &str) -> Result<Vec<usize>, String> {
        self.checked_directory()?;
        let mut ordinals = Vec::new();
        for i in self.model_rows() {
            if self.text(i, Kind)? == kind {
                ordinals.push(i);
            }
        }
        Ok(ordinals)
    }

    pub(super) fn group(&self, basis: &Basis, kind: &str) -> Result<Vec<usize>, String> {
        let wanted = (basis.ref_type.as_str(), basis.ref_id.as_str(), kind);
        let mut found = None;
        self.visit_groups(|key, words| {
            // Why: Corruption can make distinct offsets spell the same case and kind.
            if key == wanted && found.replace(words).is_some() {
                return Err(INVALID.into());
            }
            Ok(())
        })?;
        Ok(found
            .unwrap_or_default()
            .chunks_exact(WORD)
            .map(|word| read_word(word, 0) as usize)
            .collect())
    }
}

impl<'a> Cells<'a> for (&'a Frame, usize) {
    fn optional_text(self, field: Field) -> Result<Option<&'a str>, String> {
        self.0.optional_text(self.1, field)
    }

    fn amount(self) -> Result<Option<f64>, String> {
        self.0.amount(self.1)
    }

    fn each_source(self, see: &mut dyn FnMut(&'a str)) -> Result<(), String> {
        self.0.each_source(self.1, see)
    }
}

fn sequence<'a>(data: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let length = read_word(data.split_off(..WORD).ok_or(INVALID)?, 0) as usize;
    let bytes = length.saturating_mul(WORD);
    data.split_off(..bytes).ok_or_else(|| INVALID.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{Column, Direction, Filter, Held, Identity, Kinds, Published, Query, Sort};
    use std::path::Path;
    use std::sync::Arc;

    fn declarations() -> Arc<Kinds> {
        Arc::new(Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds")).unwrap())
    }

    fn frame() -> (Vec<u8>, Arc<Kinds>) {
        let registry = declarations();
        let mut builder = Builder::new(3).unwrap();
        for (i, kind) in [
            "global_nodal_displacement_x",
            "global_nodal_displacement_y",
            "global_nodal_displacement_x",
        ]
        .iter()
        .enumerate()
        {
            let mut row = registry.get(kind).unwrap().example.clone();
            row.entity_ref = format!("Node {i}");
            row.id = format!("Reading {i}");
            row.value = Some(f64::from_bits(0x3fef_763a_451b_74ea + i as u64));
            builder.push(row).unwrap();
        }
        (builder.finish().unwrap(), registry)
    }

    fn held(bytes: Vec<u8>, registry: Arc<Kinds>) -> Held {
        Held::new(
            Identity {
                solve: "solve".into(),
                state: "state".into(),
                revision: 8,
            },
            Frame::open(bytes).unwrap(),
            registry,
        )
        .unwrap()
    }

    fn held_frame(held: &Held) -> &Frame {
        match &held.table {
            crate::reader::Table::Frame(frame) => frame,
            crate::reader::Table::Stored(_) => panic!("Expected a held frame"),
        }
    }

    fn request(offset: usize) -> Query {
        Query {
            offset,
            limit: 1,
            filter: Filter::default(),
            sort: None,
            locate: None,
        }
    }

    fn copies(bytes: &[u8], bits: u64) -> usize {
        bytes
            .windows(8)
            .filter(|w| *w == bits.to_le_bytes())
            .count()
    }

    #[test]
    fn distinct_value_bits_occur_once_in_the_only_result_allocation() {
        let (bytes, registry) = frame();
        let before = bytes.as_ptr();
        let mut doubled = bytes.clone();
        doubled.extend_from_slice(&bytes);
        let data = held(bytes, registry);
        let single = || {
            assert_eq!(held_frame(&data).data.as_ptr(), before);
            for n in 0..3 {
                let key = 0x3fef_763a_451b_74ea + n;
                assert_eq!(copies(held_frame(&data).bytes(), key), 1);
                assert_eq!(copies(&doubled, key), 2);
            }
        };
        single();
        let page = data.page(&request(1)).unwrap();
        single();
        let array = data
            .array(
                &Basis::new("load_case", "Example"),
                "global_nodal_displacement_x",
            )
            .unwrap();
        single();
        assert_eq!(page.rows[0].ordinal, 1);
        assert_eq!(
            array.entries.iter().map(|r| r.ordinal).collect::<Vec<_>>(),
            [0, 2]
        );
    }

    #[test]
    fn quantity_choices_distinguish_a_model_from_like_named_cases_and_combinations() {
        let registry = declarations();
        let item = registry.get("global_nodal_displacement_y").unwrap();
        let mut builder = Builder::new(6).unwrap();
        for (i, basis) in [
            None,
            Some("load_case"),
            Some("combination"),
            None,
            Some("load_case"),
            None,
        ]
        .into_iter()
        .enumerate()
        {
            let mut row = item.example.clone();
            row.id = i.to_string();
            row.basis_ref = basis.map(|name| Basis::new(name, "same"));
            row.value = None;
            builder.push(row).unwrap();
        }
        let table = held(builder.finish().unwrap(), registry);
        let groups = table.quantities().unwrap();
        assert_eq!(groups.len(), 3);
        assert_eq!(
            groups.iter().map(|group| group.count).sum::<usize>(),
            table.len()
        );
        assert_eq!(groups[0].count, 3);
        assert!(groups[0].basis.is_none());
        assert_eq!(
            serde_json::json!(table.case_quantities().unwrap()),
            serde_json::json!(&groups[1..])
        );
        let model = table.model_view_array(groups[0].kind).unwrap();
        let entries = model
            .entries
            .iter()
            .map(|e| {
                assert!(e.source.row.basis_ref.is_none());
                assert!(e.shown.is_none() && e.si_shown.is_none());
                e.source.ordinal
            })
            .collect::<Vec<_>>();
        assert_eq!(entries, [0, 3, 5]);
        for group in &groups[1..] {
            let basis = group.basis.as_ref().unwrap();
            let array = table.view_array(basis, group.kind).unwrap();
            assert_eq!(array.entries.len(), group.count);
            assert_eq!(array.quantity, group.quantity);
            assert_eq!(group.units["mm"].dimension, "length");
            assert_eq!(group.units["mm"].family, "displacement");
            assert_eq!(array.place, group.place);
            assert_eq!(array.sign, group.sign);
            assert_eq!(array.combine, group.combine);
            assert_eq!(group.axes, "model");
            assert_eq!(basis.ref_id, "same");
            assert_eq!(
                group.count,
                if basis.ref_type == "load_case" { 2 } else { 1 }
            );
        }
    }

    #[test]
    fn listing_model_and_case_groups_never_needs_their_values() {
        let registry = declarations();
        let kind = "global_nodal_displacement_y";
        let mut row = registry.get(kind).unwrap().example.clone();
        let mut builder = Builder::new(2).unwrap();
        builder.push(row.clone()).unwrap();
        let case = row.basis_ref.take().unwrap();
        row.id = "model-input".into();
        builder.push(row).unwrap();
        let bytes = builder.finish().unwrap();
        for bad in 0..2 {
            let mut damaged = bytes.clone();
            let start = HEADER + bad * WIDTH;
            damaged[start..start + 8].copy_from_slice(&f64::INFINITY.to_le_bytes());
            let table = held(damaged, registry.clone());
            let inventory = table.quantities().unwrap();
            assert_eq!(inventory.len(), 2);
            assert!(inventory.iter().all(|item| item.kind == kind && item.count == 1));
            assert!(inventory[0].basis.is_none());
            assert_eq!(inventory[1].basis.as_ref(), Some(&case));
            assert_eq!(table.view_array(&case, kind).is_err(), bad == 0);
            assert_eq!(table.model_view_array(kind).is_err(), bad == 1);
        }
    }

    #[test]
    fn a_model_reading_uses_the_same_native_rounding_and_units_as_a_case_reading() {
        let registry = declarations();
        let kind = "global_nodal_displacement_y";
        let mut row = registry.get(kind).unwrap().example.clone();
        row.value = Some(10.15625);
        let mut builder = Builder::new(2).unwrap();
        builder.push(row.clone()).unwrap();
        let case = row.basis_ref.take().unwrap();
        row.id = "model-only".into();
        builder.push(row).unwrap();
        let data = held(builder.finish().unwrap(), registry);
        let model = data.model_view_array(kind).unwrap();
        let normal = data.view_array(&case, kind).unwrap();
        assert_eq!(model.entries.len(), 1);
        assert_eq!(normal.entries.len(), 1);
        let entry = &model.entries[0];
        assert_eq!(entry.source.ordinal, 1);
        assert_eq!(entry.shown.as_deref(), Some("10.1562 mm"));
        assert_eq!(entry.si_unit, "m");
        assert_eq!(entry.si_value, normal.entries[0].si_value);
        assert_eq!(entry.si_shown, normal.entries[0].si_shown);
        assert!(data.model_view_array("unknown").is_err());
    }

    #[test]
    fn unavailable_or_ambiguous_quantity_directory_fails_before_menu_publication() {
        let (mut bytes, registry) = frame();
        let index = read_word(&bytes, 12) as usize * WORD;
        bytes[index + 12..index + 16].copy_from_slice(&0u32.to_le_bytes());
        let invalid = held(bytes, registry.clone());
        assert!(invalid.quantities().is_err());
        assert!(invalid.case_quantities().is_err());
        assert!(invalid
            .model_view_array("global_nodal_displacement_x")
            .is_err());

        // Why: Distinct directory offsets can still spell the same case and kind.
        let (mut duplicate, _) = frame();
        let start = read_word(&duplicate, slot(1, Kind)) as usize * WORD + WORD;
        let axis = start + "global_nodal_displacement_".len();
        assert_eq!(duplicate[axis], b'y');
        duplicate[axis] = b'x';
        let ambiguous = held(duplicate, registry.clone());
        assert!(ambiguous.quantities().is_err());
        assert!(ambiguous.case_quantities().is_err());

        let mut unknown = registry
            .get("global_nodal_displacement_x")
            .unwrap()
            .example
            .clone();
        unknown.kind = "unlisted".into();
        assert!(held(single(unknown.clone()), registry.clone())
            .case_quantities()
            .is_err());
        assert!(held(single(unknown.clone()), registry.clone())
            .quantities()
            .is_err());
        unknown.basis_ref = None;
        assert!(held(single(unknown), registry.clone())
            .quantities()
            .is_err());
        assert!(held(Builder::new(0).unwrap().finish().unwrap(), registry)
            .quantities()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn unrelated_inaccessible_values_do_not_affect_pages_or_an_array() {
        let (mut bytes, registry) = frame();
        let invalid = f64::INFINITY.to_le_bytes();
        bytes[HEADER + WIDTH..HEADER + WIDTH + 8].copy_from_slice(&invalid);
        let data = held(bytes, registry);
        assert_eq!(data.quantities().unwrap().len(), 2);
        assert!(data.page(&request(1)).is_err());
        for i in [0, 2] {
            let result = data.page(&request(i)).unwrap();
            let [Published { ordinal, .. }] = result.rows[..] else {
                panic!("missing page")
            };
            assert_eq!(ordinal, i);
            assert_eq!(result.total, 3);
        }
        let filtered = Query {
            filter: Filter {
                kinds: vec!["global_nodal_displacement_x".into()],
                ..Default::default()
            },
            ..request(0)
        };
        assert_eq!(data.page(&filtered).unwrap().total, 2);
        let mut sorted = Query {
            sort: Some(Sort {
                column: Column::Id,
                direction: Direction::Ascending,
            }),
            ..request(0)
        };
        assert_eq!(data.page(&sorted).unwrap().rows[0].ordinal, 0);
        sorted.sort.as_mut().unwrap().column = Column::Value;
        assert!(data.page(&sorted).is_err());
        let basis = Basis::new("load_case", "Example");
        assert_eq!(
            data.array(&basis, "global_nodal_displacement_x")
                .unwrap()
                .entries
                .len(),
            2
        );
        assert!(data.array(&basis, "global_nodal_displacement_y").is_err());
    }

    #[test]
    fn a_bad_reference_fails_the_read_that_needs_it() {
        let (bytes, registry) = frame();
        for field in [Id, Kind, Unit, Entity, Body, Sources] {
            let mut broken = bytes.clone();
            let at = slot(1, field);
            broken[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
            let table = held(broken, registry.clone());
            assert!(table.page(&request(1)).is_err());
            assert!(table.page(&request(0)).is_ok());
            let ordered = Query {
                sort: Some(Sort {
                    column: Column::Id,
                    direction: Direction::Ascending,
                }),
                ..request(0)
            };
            assert_eq!(table.page(&ordered).is_err(), matches!(field, Id));
        }
        let mut broken = bytes.clone();
        let at = read_word(&broken, slot(0, Id)) as usize * WORD;
        broken[at + WORD] = 0xff;
        assert!(held(broken, registry.clone()).page(&request(0)).is_err());
        let mut broken = bytes;
        broken[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(held(broken, registry).page(&request(0)).is_err());
    }

    #[test]
    fn invalid_or_short_frames_and_wrong_array_members_fail() {
        let (bytes, registry) = frame();
        for cut in 0..HEADER {
            assert!(Frame::open(bytes[..cut].to_vec()).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[0] += 1;
        assert!(Frame::open(wrong).is_err());
        for (start, number) in [
            (8, u64::MAX),
            (8, u64::MAX / (WIDTH as u64)),
            (16, 0),
            (16, 157),
            (16, u64::MAX),
        ] {
            let mut wrong = bytes.clone();
            wrong[start..start + 8].copy_from_slice(&number.to_le_bytes());
            assert!(Frame::open(wrong).is_err());
        }
        let index = read_word(&bytes, 12) as usize * WORD;
        let basis = Basis::new("load_case", "Example");
        let kind = "global_nodal_displacement_x";
        for end in [index + 1, index + 4, index + 12, index + 17, index + 20] {
            assert!(Frame::open(bytes[..end].to_vec()).is_err());
            let mut cut = bytes[..end].to_vec();
            cut[16..HEADER].copy_from_slice(&(end as u64).to_le_bytes());
            if end.is_multiple_of(WORD) {
                let data = held(cut, registry.clone());
                assert!(data.array(&basis, kind).is_err());
            } else {
                assert!(Frame::open(cut).is_err());
            }
        }
        for position in [1, 3, u32::MAX] {
            let mut wrong = bytes.clone();
            wrong[index + 16..index + 20].copy_from_slice(&position.to_le_bytes());
            assert!(held(wrong, registry.clone()).array(&basis, kind).is_err());
        }
    }
    fn full_row() -> Row {
        Row {
            id: "row".into(),
            kind: "support_reaction_component_v2".into(),
            unit: "N".into(),
            entity_ref: "support".into(),
            value: Some(-12.5),
            basis_ref: Some(Basis::new("load_case", "weight")),
            metadata: Some(Metadata {
                component: "Fx".into(),
                coordinate_system: "global".into(),
                location: "node".into(),
                basis: "direct".into(),
                sign_convention: "on the pipe".into(),
            }),
            source_result_refs: vec!["from-a".into(), "from-b".into()],
            component_body: Some(ComponentBody {
                component_ref: "bend".into(),
                section_role: "reference".into(),
                stiffness_scale: 4.25,
            }),
        }
    }

    fn single(row: Row) -> Vec<u8> {
        let mut frame = Builder::new(1).unwrap();
        frame.push(row).unwrap();
        frame.finish().unwrap()
    }

    #[test]
    fn a_warning_follows_the_indexed_result_only_in_a_checked_group() {
        let context = serde_json::json!({"diagnostics": [
            {"severity": "warning", "code": "LINKED", "affected_refs": ["row"]}
        ]});
        let mut builder = Builder::with_context(2, usize::MAX, context.to_string()).unwrap();
        let mut model = full_row();
        model.basis_ref = None;
        model.id = "model".into();
        builder.push(model).unwrap();
        builder.push(full_row()).unwrap();
        let mut bytes = builder.finish().unwrap();
        let cases = [Basis::new("load_case", "weight")];
        let table = held(bytes.clone(), declarations());
        let warnings = table.warnings(&cases).unwrap();
        assert_eq!(warnings.of(&cases[0]).collect::<Vec<_>>(), ["LINKED"]);

        // Why: A directory pointing at the model row must not silently lose the case warning.
        let index = read_word(&bytes, 12) as usize * WORD;
        bytes[index + 16..index + 20].copy_from_slice(&0u32.to_le_bytes());
        assert!(held(bytes, declarations()).warnings(&cases).is_err());
    }

    #[test]
    fn every_too_small_grant_refuses_a_partial_record_or_index() {
        assert_eq!(
            Builder::bounded(0, HEADER).unwrap().finish().unwrap().len(),
            HEADER
        );
        assert!(Builder::new(0)
            .unwrap()
            .reserve(u32::MAX as usize, 1)
            .is_ok());
        let row = full_row();
        let bytes = single(row.clone());
        for bound in 0..=bytes.len() + 1 {
            let result = Builder::bounded(1, bound).and_then(|mut builder| {
                if let Err(error) = builder.push(row.clone()) {
                    assert_eq!(
                        builder.push(row.clone()).unwrap_err(),
                        "A previous result was refused"
                    );
                    assert!(builder.finish().is_err());
                    return Err(error);
                }
                builder.finish()
            });
            if bound < bytes.len() {
                assert_eq!(result.unwrap_err(), TOO_LARGE);
            } else {
                assert_eq!(result.unwrap(), bytes);
            }
        }
        let builder = Builder::new(0).unwrap();
        assert!(builder.reserve(2, usize::MAX).is_err());
        assert!(builder.reserve(usize::MAX, 1).is_err());
        let mut invalid = row;
        invalid.component_body.as_mut().unwrap().stiffness_scale = f64::NAN;
        let mut refused = Builder::new(1).unwrap();
        assert!(refused.push(invalid).is_err());
        assert!(refused.finish().is_err());
    }

    #[test]
    fn only_the_columns_used_by_an_operation_are_read() {
        let registry = declarations();
        let bytes = single(full_row());
        let frame = Frame::open(bytes.clone()).unwrap();
        let check = |field, filter: Filter| {
            let mut data = bytes.clone();
            let offset = slot(0, field);
            data[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            let table = held(data, registry.clone());
            assert!(table.page(&request(0)).is_err());
            let query = Query {
                filter,
                ..request(1)
            };
            assert!(table.page(&query).is_err());
            let ignore = Query {
                filter: Filter {
                    ids: vec!["not the id".into()],
                    ..Default::default()
                },
                ..request(0)
            };
            if !matches!(field, Id) {
                assert_eq!(table.page(&ignore).unwrap().total, 0);
            }
        };
        for field in [
            Id, Kind, Unit, Entity, BasisType, Set, Component, Axes, Station, Method, Sign, Sources,
        ] {
            check(
                field,
                Filter {
                    text: "record".into(),
                    ..Default::default()
                },
            );
        }
        for field in [Kind, Unit] {
            check(
                field,
                Filter {
                    family: Some("force".into()),
                    ..Default::default()
                },
            );
        }
        for field in [BasisType, Set] {
            check(
                field,
                Filter {
                    case: Some("case".into()),
                    ..Default::default()
                },
            );
        }
        check(
            Axes,
            Filter {
                frame: Some("global".into()),
                ..Default::default()
            },
        );
        check(
            Entity,
            Filter {
                entities: vec!["support".into()],
                ..Default::default()
            },
        );
        check(
            Station,
            Filter {
                station: Some("end".into()),
                ..Default::default()
            },
        );
        let mut missing = bytes.clone();
        missing[slot(0, Id)..slot(0, Id) + WORD].fill(0);
        assert!(Frame::open(missing).unwrap().row(0).is_err());
        let mut corrupt = bytes.clone();
        corrupt[HEADER..HEADER + 8].copy_from_slice(&f64::NEG_INFINITY.to_le_bytes());
        let q = Query {
            filter: Filter {
                text: "select".into(),
                ..Default::default()
            },
            ..request(1)
        };
        assert!(held(corrupt, registry.clone()).page(&q).is_err());
        let mut no_number = full_row();
        no_number.value = None;
        assert_eq!(
            held(single(no_number), registry.clone())
                .page(&q)
                .unwrap()
                .total,
            0
        );
        let mut wrong = bytes.clone();
        let at = slot(0, Unit);
        wrong[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(held(wrong, registry)
            .page(&Query {
                sort: Some(Sort {
                    column: Column::Value,
                    direction: Direction::Descending
                }),
                ..request(1)
            })
            .is_err());
        assert_eq!(frame.row(1).unwrap_err(), "Unknown result ordinal 1");
    }

    #[test]
    fn invalid_body_source_list_or_group_is_never_returned() {
        let row = full_row();
        let bytes = single(row.clone());
        let base = Frame::open(bytes.clone()).unwrap();
        let index = base.index;
        let body = base.pointer(base.symbol(0, Body)).unwrap();
        let sources = base.pointer(base.symbol(0, Sources)).unwrap();
        for at in [body, body + 4, sources, sources + WORD] {
            let mut corrupted = bytes.clone();
            corrupted[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(Frame::open(corrupted).unwrap().row(0).is_err());
        }
        let mut over = bytes.clone();
        over[body + 8..body + 16].copy_from_slice(&f64::INFINITY.to_le_bytes());
        assert!(Frame::open(over).unwrap().row(0).is_err());
        let mut incomplete = bytes.clone();
        let at = slot(0, Body);
        incomplete[at..at + WORD].copy_from_slice(&((index / WORD - 1) as u32).to_le_bytes());
        assert!(Frame::open(incomplete).unwrap().row(0).is_err());
        let basis = row.basis_ref.as_ref().unwrap();
        assert!(base
            .group(&Basis::new("load_case", "other"), &row.kind)
            .unwrap()
            .is_empty());
        assert!(base
            .group(&Basis::new("combination", "weight"), &row.kind)
            .unwrap()
            .is_empty());
        for at in [index, index + 4, index + 8] {
            let mut corrupted = bytes.clone();
            corrupted[at..at + WORD].fill(0);
            assert!(Frame::open(corrupted)
                .unwrap()
                .group(basis, &row.kind)
                .is_err());
        }
        for field in [Set, Kind] {
            let mut wrong = bytes.clone();
            let at = slot(0, field);
            let alias = base.symbol(0, Entity);
            wrong[at..at + WORD].copy_from_slice(&alias.to_le_bytes());
            assert!(held(wrong, declarations()).array(basis, &row.kind).is_err());
        }
        let (mut duplicates, _) = frame();
        let at = read_word(&duplicates, 12) as usize * WORD + 20;
        duplicates[at..at + WORD].fill(0);
        assert!(Frame::open(duplicates)
            .unwrap()
            .group(
                &Basis::new("load_case", "Example"),
                "global_nodal_displacement_x"
            )
            .is_err());
    }

    #[test]
    fn both_sides_of_a_sort_comparison_propagate_invalid_metadata() {
        let (original, kinds) = frame();
        for (field, column) in [
            (BasisType, Column::Case),
            (Set, Column::Case),
            (Axes, Column::Frame),
            (Kind, Column::Family),
            (Unit, Column::Family),
        ] {
            for index in 0..=1 {
                let mut first = original.clone();
                let at = slot(index, field);
                first[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
                let data = held(first, kinds.clone());
                let query = Query {
                    sort: Some(Sort {
                        column,
                        direction: Direction::Ascending,
                    }),
                    ..request(0)
                };
                assert!(data.page(&query).is_err());
            }
        }
        for field in [Kind, Unit] {
            let mut bad = original.clone();
            let offset = slot(0, field);
            let index = read_word(&bad, slot(0, Entity));
            bad[offset..offset + WORD].copy_from_slice(&index.to_le_bytes());
            let table = held(bad, kinds.clone());
            assert!(table
                .page(&Query {
                    filter: Filter {
                        family: Some("other".into()),
                        ..Default::default()
                    },
                    ..request(2)
                })
                .is_err());
        }
    }

    #[test]
    fn a_last_string_or_component_must_fit_even_without_a_case_index() {
        for body in [false, true] {
            let mut row = full_row();
            row.basis_ref = None;
            row.source_result_refs.clear();
            row.metadata = None;
            row.kind = "K".into();
            if !body {
                row.component_body = None;
            }
            let exact = single(row.clone()).len();
            let mut tight = Builder::bounded(1, exact - 1).unwrap();
            assert_eq!(tight.push(row.clone()).unwrap_err(), TOO_LARGE);
            let mut fit = Builder::bounded(1, exact).unwrap();
            fit.push(row).unwrap();
            let data = fit.finish().unwrap();
            assert_eq!(data.len(), exact);
            let pos = read_word(&data, slot(0, Kind)) as usize * WORD;
            assert_eq!(&data[pos + WORD..pos + 2 * WORD], b"K\0\0\0");
        }
    }
}
