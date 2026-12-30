//! A native project reply owns its memory through encoding and transfer.
use crate::{Reservation, ingress::allocation_envelope, memory_pool::Lease};
use serde::Serialize;
use serde_json::{
    Value,
    ser::{CompactFormatter, Formatter},
};
use std::io::{self, Write};

#[derive(Serialize)]
#[serde(transparent)]
pub struct Reply {
    value: Value,
    #[serde(skip)]
    lease: Option<Lease>,
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Self { value, lease: None }
    }
}

impl Reply {
    pub(crate) fn project(value: Value, lease: Lease) -> Self {
        Self {
            value,
            lease: Some(lease),
        }
    }

    pub(crate) fn reserved(&self) -> bool {
        self.lease.is_some()
    }

    pub(crate) fn into_value(self) -> Value {
        self.value
    }

    /// Inspect the identity while the answer is still held.
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// Hand the encoded answer and its remaining reservation to the transport.
    pub fn into_text(
        mut self,
        transport: impl FnOnce(usize) -> u64,
    ) -> Result<(String, Option<Reservation>), String> {
        // Why: On refusal the value must drop before its lease, in field order.
        let Some(lease) = &mut self.lease else {
            return Ok((self.value.to_string(), None));
        };
        let mut length = Length::default();
        serde_json::to_writer(&mut length, &self.value).map_err(|e| e.to_string())?;
        let bytes = allocation_envelope(length.0 as u64)
            .and_then(|size| size.checked_add(transport(length.0)))
            .ok_or(TOO_LARGE)?;
        extend(lease, bytes)?;
        let mut text = Vec::with_capacity(length.0);
        serde_json::to_writer(&mut text, &self.value).map_err(|e| e.to_string())?;
        drop(self.value);
        let text = String::from_utf8(text).expect("JSON is UTF-8");
        lease.shrink_to(bytes);
        Ok((text, self.lease.map(Reservation)))
    }
}

const TOO_LARGE: &str = "The project reply is too large.";

fn extend(lease: &mut Lease, bytes: u64) -> Result<(), String> {
    let target = lease.bytes().checked_add(bytes).ok_or(TOO_LARGE)?;
    lease
        .grow_to(target)
        .map_err(|e| format!("Not enough memory for the project reply. {e:?}"))
}

#[derive(Default)]
struct Length(usize);

impl Write for Length {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(bytes.len())
            .ok_or_else(|| io::Error::other(TOO_LARGE))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Projection(u64);

impl Formatter for &mut Projection {
    fn begin_object_key<W: Write + ?Sized>(&mut self, out: &mut W, first: bool) -> io::Result<()> {
        // Why: As in ingress, one root per object and at least five keys per further map node.
        self.0 = self.0.saturating_add(if first { 1024 + 205 } else { 205 });
        CompactFormatter.begin_object_key(out, first)
    }

    fn begin_array_value<W: Write + ?Sized>(&mut self, out: &mut W, first: bool) -> io::Result<()> {
        // Why: The lists supply their lengths. The allocation envelope can round their storage up to twice its size.
        self.0 = self.0.saturating_add(2 * size_of::<Value>() as u64);
        CompactFormatter.begin_array_value(out, first)
    }

    fn begin_string<W: Write + ?Sized>(&mut self, out: &mut W) -> io::Result<()> {
        // Why: Even a one-byte string or key can use a 16-byte allocation.
        self.0 = self.0.saturating_add(16);
        CompactFormatter.begin_string(out)
    }
}

pub(crate) fn project(lease: &mut Lease, source: &impl Serialize) -> Result<Value, String> {
    let mut length = Length::default();
    let mut price = Projection::default();
    source
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut length,
            &mut price,
        ))
        .map_err(|e| e.to_string())?;
    // Why: Twice the encoded length covers the size classes of all longer strings together.
    extend(
        lease,
        price.0.saturating_add((length.0 as u64).saturating_mul(2)),
    )?;
    serde_json::to_value(source).map_err(|e| e.to_string())
}
