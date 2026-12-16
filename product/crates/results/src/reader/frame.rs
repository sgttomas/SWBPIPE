use super::{Basis, ComponentBody, Metadata, Row};
use std::collections::{BTreeMap, HashMap};

const MAGIC: &[u8; 8] = b"SWBROW01";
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

fn word(value: usize) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| "Solved table is too large".to_owned())
}

fn slot(ordinal: usize, field: Field) -> usize {
    HEADER + ordinal * WIDTH + 8 + WORD * field as usize
}

fn read<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], String> {
    let mut value = [0; N];
    value.copy_from_slice(bytes.get(at..).and_then(|s| s.get(..N)).ok_or(INVALID)?);
    Ok(value)
}

fn read_word(bytes: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(read(bytes, at)?))
}

fn address(bytes: &[u8], at: usize) -> Result<usize, String> {
    usize::try_from(u64::from_le_bytes(read(bytes, at)?)).map_err(|_| INVALID.into())
}

fn finite(value: f64) -> Result<f64, String> {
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
}

impl Builder {
    pub fn new(count: usize) -> Result<Self, String> {
        word(count)?;
        let size = count
            .checked_mul(WIDTH)
            .and_then(|n| HEADER.checked_add(n))
            .ok_or(INVALID)?;
        word(size / WORD)?;
        let mut data = vec![0; size];
        data[..8].copy_from_slice(MAGIC);
        data[8..16].copy_from_slice(&(count as u64).to_le_bytes());
        Ok(Self {
            data,
            count,
            written: 0,
            names: HashMap::new(),
            groups: BTreeMap::new(),
        })
    }

    fn offset(&self) -> Result<u32, String> {
        word(self.data.len() / WORD)
    }

    fn intern(&mut self, name: String) -> Result<u32, String> {
        if let Some(index) = self.names.get(&name) {
            return Ok(*index);
        }
        let index = self.offset()?;
        self.data
            .extend_from_slice(&word(name.len())?.to_le_bytes());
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
        if self.written >= self.count {
            return Err("Too many published results".into());
        }
        let number = row
            .value
            .map(finite)
            .transpose()?
            .map_or(ABSENT, f64::to_bits);
        if let Some(body) = &row.component_body {
            finite(body.stiffness_scale)?;
        }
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
                .push(word(self.written)?);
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
            self.put(Sources, self.offset()?);
            self.append(&sources)?;
        }
        if let Some(body) = row.component_body {
            let name = self.intern(body.component_ref)?;
            let role = self.intern(body.section_role)?;
            self.put(Body, self.offset()?);
            self.data.extend_from_slice(&name.to_le_bytes());
            self.data.extend_from_slice(&role.to_le_bytes());
            self.data
                .extend_from_slice(&body.stiffness_scale.to_le_bytes());
        }
        self.written += 1;
        Ok(())
    }

    fn append(&mut self, words: &[u32]) -> Result<(), String> {
        self.data
            .extend_from_slice(&word(words.len())?.to_le_bytes());
        for value in words {
            self.data.extend_from_slice(&value.to_le_bytes());
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        if self.written != self.count {
            return Err("Missing published results".into());
        }
        let index = self.data.len() as u64;
        self.data[16..HEADER].copy_from_slice(&index.to_le_bytes());
        for (key, ordinals) in std::mem::take(&mut self.groups) {
            for symbol in key {
                self.data.extend_from_slice(&symbol.to_le_bytes());
            }
            self.append(&ordinals)?;
        }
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
}

impl Frame {
    pub fn open(data: Vec<u8>) -> Result<Self, String> {
        if data.get(..8) != Some(MAGIC) {
            return Err(INVALID.into());
        }
        let count = address(&data, 8)?;
        let index = address(&data, 16)?;
        let strings = count
            .checked_mul(WIDTH)
            .and_then(|n| HEADER.checked_add(n))
            .ok_or(INVALID)?;
        if !(strings..=data.len()).contains(&index) || index % WORD != 0 {
            return Err(INVALID.into());
        }
        Ok(Self {
            data,
            count,
            strings,
            index,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    fn pointer(&self, reference: u32) -> Result<usize, String> {
        let at = (reference as usize).checked_mul(WORD).ok_or(INVALID)?;
        if !(self.strings..self.index).contains(&at) {
            return Err(INVALID.into());
        }
        Ok(at)
    }

    fn string(&self, reference: u32) -> Result<&str, String> {
        let at = self.pointer(reference)?;
        let length = read_word(&self.data, at)? as usize;
        let text = self.data[at + WORD..self.index]
            .get(..length)
            .ok_or(INVALID)?;
        std::str::from_utf8(text).map_err(|_| INVALID.into())
    }

    fn symbol(&self, ordinal: usize, field: Field) -> Result<u32, String> {
        if ordinal >= self.count {
            return Err(INVALID.into());
        }
        read_word(&self.data, slot(ordinal, field))
    }

    pub(super) fn present(&self, ordinal: usize, field: Field) -> Result<bool, String> {
        Ok(self.symbol(ordinal, field)? != 0)
    }

    pub(super) fn text(&self, ordinal: usize, field: Field) -> Result<&str, String> {
        let symbol = self.symbol(ordinal, field)?;
        if symbol == 0 && (field as usize) >= BasisType as usize {
            return Ok("");
        }
        self.string(symbol)
    }

    pub(super) fn amount(&self, ordinal: usize) -> Result<Option<f64>, String> {
        if ordinal >= self.count {
            return Err(INVALID.into());
        }
        let bits = u64::from_le_bytes(read(&self.data, HEADER + ordinal * WIDTH)?);
        if bits == ABSENT {
            return Ok(None);
        }
        finite(f64::from_bits(bits)).map(Some)
    }

    pub(super) fn sources(&self, ordinal: usize) -> Result<Vec<&str>, String> {
        let offset = self.symbol(ordinal, Sources)?;
        if offset == 0 {
            return Ok(Vec::new());
        }
        let at = self.pointer(offset)?;
        let words = sequence(&self.data[..self.index], at)?;
        words
            .chunks_exact(WORD)
            .map(|word| self.string(read_word(word, 0)?))
            .collect()
    }

    pub(super) fn row(&self, ordinal: usize) -> Result<Row, String> {
        let string = |field| self.text(ordinal, field).map(str::to_owned);
        let basis_ref = if self.symbol(ordinal, BasisType)? == 0 {
            None
        } else {
            Some(super::Basis {
                ref_type: string(BasisType)?,
                ref_id: string(Set)?,
            })
        };
        let metadata = if self.symbol(ordinal, Component)? == 0 {
            None
        } else {
            Some(Metadata {
                component: string(Component)?,
                coordinate_system: string(Axes)?,
                location: string(Station)?,
                basis: string(Method)?,
                sign_convention: string(Sign)?,
            })
        };
        let body = self.symbol(ordinal, Body)?;
        let component_body = if body == 0 {
            None
        } else {
            let at = self.pointer(body)?;
            let part = self.data[at..self.index].get(..16).ok_or(INVALID)?;
            Some(ComponentBody {
                component_ref: self.string(read_word(part, 0)?)?.into(),
                section_role: self.string(read_word(part, 4)?)?.into(),
                stiffness_scale: finite(f64::from_le_bytes(read(part, 8)?))?,
            })
        };
        Ok(Row {
            id: string(Id)?,
            kind: string(Kind)?,
            unit: string(Unit)?,
            entity_ref: string(Entity)?,
            value: self.amount(ordinal)?,
            basis_ref,
            metadata,
            component_body,
            source_result_refs: self
                .sources(ordinal)?
                .into_iter()
                .map(str::to_owned)
                .collect(),
        })
    }

    pub(super) fn group(&self, basis: &Basis, kind: &str) -> Result<Vec<usize>, String> {
        let mut at = self.index;
        while at < self.data.len() {
            let header = self.data[at..].get(..12).ok_or(INVALID)?;
            let words = sequence(&self.data, at + 12)?;
            if self.string(read_word(header, 0)?)? == basis.ref_type
                && self.string(read_word(header, 4)?)? == basis.ref_id
                && self.string(read_word(header, 8)?)? == kind
            {
                return words
                    .chunks_exact(WORD)
                    .map(|word| Ok(read_word(word, 0)? as usize))
                    .collect();
            }
            at += 16 + words.len();
        }
        Ok(Vec::new())
    }
}

fn sequence(data: &[u8], at: usize) -> Result<&[u8], String> {
    let length = read_word(data, at)? as usize;
    let bytes = length.checked_mul(WORD).ok_or(INVALID)?;
    data[at + WORD..].get(..bytes).ok_or_else(|| INVALID.into())
}

#[cfg(test)]
mod tests;
