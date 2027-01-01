//! An act whose size grows with the project states what it needs before it loads anything.
use crate::{ProjectError, format::CACHE_BYTES};
use std::fmt::Debug;

/// The application's memory. A refusal gives its own reason.
pub trait Memory {
    fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String>;
}

/// Memory taken for one act, given back when it is dropped.
pub trait Lease: Debug + Send {
    /// Give back what the act turned out not to need.
    fn shrink_to(&mut self, bytes: u64);
}

pub(crate) fn take(
    memory: &dyn Memory,
    what: &str,
    bytes: u64,
) -> Result<Box<dyn Lease>, ProjectError> {
    memory
        .reserve(what, bytes)
        .map_err(|reason| ProjectError::Memory {
            what: what.to_owned(),
            bytes,
            reason,
        })
}

const OVERHEAD: u64 = 512 * 1024;

pub(crate) const FIXED: u64 = 2 * CACHE_BYTES + OVERHEAD;

// Why: A growing buffer holds its old and new allocation together at its last doubling.
pub(crate) const fn text(bytes: u64) -> u64 {
    bytes.saturating_mul(3)
}

impl crate::Store {
    // Why: Even a refused memory request can let another writer change the open project.
    pub(crate) fn grant(
        &self,
        memory: &dyn Memory,
        what: &str,
        bytes: u64,
    ) -> Result<Box<dyn Lease>, ProjectError> {
        let granted = take(memory, what, bytes);
        self.trusted()?;
        granted
    }

    pub(crate) fn measured(
        &self,
        memory: &dyn Memory,
        what: &str,
        price: impl FnOnce() -> Result<u64, ProjectError>,
    ) -> Result<Box<dyn Lease>, ProjectError> {
        measured_beside(memory, what, 0, || self.trusted(), price)
    }
}

// Why: Returning the measuring lease can run caller code too, before the next request.
pub(crate) fn measured_beside(
    memory: &dyn Memory,
    what: &str,
    beside: u64,
    check: impl Fn() -> Result<(), ProjectError>,
    price: impl FnOnce() -> Result<u64, ProjectError>,
) -> Result<Box<dyn Lease>, ProjectError> {
    let measuring = take(memory, what, FIXED.saturating_add(beside));
    check()?;
    let measuring = measuring?;
    let bytes = price();
    drop(measuring);
    check()?;
    let result = take(memory, what, bytes?);
    check()?;
    result
}

struct Count(u64);

impl std::io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// Why: A record is measured before memory is taken for its text.
pub(crate) fn written(record: &impl serde::Serialize) -> Result<u64, ProjectError> {
    let mut count = Count(0);
    serde_json::to_writer(&mut count, record)
        .map_err(|error| ProjectError::Refused(format!("The record cannot be written. {error}")))?;
    Ok(count.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Weight {
    bytes: u64,
    containers: u64,
    items: u64,
    quoted: bool,
    escaped: bool,
}

impl Weight {
    pub(crate) fn of(text: &[u8]) -> Self {
        let mut weight = Self::default();
        weight.add(text);
        weight
    }

    pub(crate) fn add(&mut self, piece: &[u8]) {
        self.bytes += piece.len() as u64;
        for byte in piece {
            if self.escaped {
                self.escaped = false;
            } else if self.quoted {
                match byte {
                    b'\\' => self.escaped = true,
                    b'"' => self.quoted = false,
                    _ => {}
                }
            } else {
                match byte {
                    b'"' => self.quoted = true,
                    b'{' | b'[' => self.containers += 1,
                    b',' => self.items += 1,
                    _ => {}
                }
            }
        }
    }

    // Why: The parser, the validator and the canonical form each hold the model for a while.
    pub(crate) fn price(&self) -> u64 {
        text(self.bytes)
            .saturating_add(self.containers.saturating_mul(1536))
            .saturating_add(self.items.saturating_mul(192))
            .saturating_add(self.bytes.saturating_mul(4))
    }
}

pub(crate) fn pack(text: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(text, 6)
}

pub(crate) fn unpack(packed: &[u8], bytes: u64) -> Result<String, ProjectError> {
    let damaged = || ProjectError::Damaged("A stored text does not have its stated size.".into());
    let limit = usize::try_from(bytes).map_err(|_| damaged())?;
    let text = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(packed, limit)
        .map_err(|_| damaged())?;
    if text.len() != limit {
        return Err(damaged());
    }
    String::from_utf8(text).map_err(|_| damaged())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_weighed_the_same_in_any_pieces_and_quoted_marks_do_not_count() {
        let text = br#"{"a":[1,2,{"b":"{[,\"]\\"}],"c":"\\"}"#;
        let whole = Weight::of(text);
        assert_eq!((whole.containers, whole.items), (3, 3));
        for cut in 0..=text.len() {
            let mut parts = Weight::default();
            parts.add(&text[..cut]);
            parts.add(&text[cut..]);
            assert_eq!(parts, whole);
        }
    }

    #[test]
    fn a_packed_text_returns_only_at_its_stated_size() {
        let original = "Line Δ ".repeat(5000);
        let packed = pack(original.as_bytes());
        assert!(packed.len() < original.len() / 20);
        let size = original.len() as u64;
        assert_eq!(unpack(&packed, size).unwrap(), original);
        for wrong in [0, size - 1, size + 1, u64::MAX] {
            assert!(unpack(&packed, wrong).is_err(), "{wrong}");
        }
        assert!(unpack(&packed[..packed.len() / 2], size).is_err());
    }
}
