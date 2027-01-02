//! A native project reply owns its memory through encoding and transfer.
use crate::{Reservation, ingress::allocation_envelope, memory_pool::Lease};
use serde::Serialize;
use serde_json::{
    Value,
    ser::{CompactFormatter, Formatter},
};
use std::io::{self, Write};

enum Encoding {
    OnDemand,
    Window { text: String, bytes: u64 },
}

#[derive(Serialize)]
#[serde(transparent)]
pub struct Reply {
    value: Value,
    // Why: Both representations must drop before the reservation, including on refusal.
    #[serde(skip)]
    encoding: Encoding,
    #[serde(skip)]
    lease: Option<Lease>,
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Self {
            value,
            encoding: Encoding::OnDemand,
            lease: None,
        }
    }
}

impl Reply {
    pub(crate) fn project(value: Value, lease: Lease) -> Self {
        Self {
            value,
            encoding: Encoding::OnDemand,
            lease: Some(lease),
        }
    }

    // Why: A file can be placed before folder sync reports which of two prepared receipts to send.
    pub(crate) fn file(
        memory: &crate::MemoryGrant,
        source: &impl Serialize,
    ) -> Result<Self, String> {
        let Reservation(mut lease) = memory.reserve(0)?;
        let value = project(&mut lease, source)?;
        let length = encoded_length(&value)?;
        let bytes = allocation_envelope(length as u64).ok_or(TOO_LARGE)?;
        extend(&mut lease, bytes)?;
        let text = encode(&value, length)?;
        Ok(Self {
            value,
            encoding: Encoding::Window { text, bytes },
            lease: Some(lease),
        })
    }

    pub(crate) fn prepared_for_window(&self) -> bool {
        matches!(self.encoding, Encoding::Window { .. }) && self.reserved()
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
        let (text, bytes) = match self.encoding {
            Encoding::Window { text, bytes } => {
                // Why: The native resolver takes the string directly. No extra packet was reserved.
                if transport(text.len()) != 0 {
                    return Err("A file receipt requires direct window delivery.".into());
                }
                (text, bytes)
            }
            Encoding::OnDemand => {
                let length = encoded_length(&self.value)?;
                let bytes = allocation_envelope(length as u64)
                    .and_then(|size| size.checked_add(transport(length)))
                    .ok_or(TOO_LARGE)?;
                extend(lease, bytes)?;
                (encode(&self.value, length)?, bytes)
            }
        };
        drop(self.value);
        lease.shrink_to(bytes);
        Ok((text, self.lease.map(Reservation)))
    }
}

fn encoded_length(value: &Value) -> Result<usize, String> {
    let mut length = Length::default();
    serde_json::to_writer(&mut length, value).map_err(|e| e.to_string())?;
    Ok(length.0)
}

fn encode(value: &Value, length: usize) -> Result<String, String> {
    let mut text = Vec::with_capacity(length);
    serde_json::to_writer(&mut text, value).map_err(|e| e.to_string())?;
    Ok(String::from_utf8(text).expect("JSON is UTF-8"))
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

pub(crate) fn price(source: &impl Serialize) -> Result<(u64, u64), String> {
    let mut length = Length::default();
    let mut price = Projection::default();
    source
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut length,
            &mut price,
        ))
        .map_err(|e| e.to_string())?;
    // Why: Twice the encoded length covers the size classes of all longer strings together.
    let tree = price.0.saturating_add((length.0 as u64).saturating_mul(2));
    let wire = allocation_envelope(length.0 as u64).ok_or(TOO_LARGE)?;
    Ok((tree, wire))
}

pub(crate) fn project(lease: &mut Lease, source: &impl Serialize) -> Result<Value, String> {
    let (tree, _) = price(source)?;
    extend(lease, tree)?;
    serde_json::to_value(source).map_err(|e| e.to_string())
}
