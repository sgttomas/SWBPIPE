//! Reserve space before materializing a raw operation request.
//!
//! IF-02 builds a flat tree of groups and member vectors, then renders
//! with a work stack. Group and stack entries fit 32 bytes, members
//! (a String and an Item) fit 64. Parent indices and path strings use
//! separate vectors. Non-byte vectors start at up to four elements and
//! double. A growing byte buffer needs at most twice the final content
//! length or its starting capacity, plus its previous buffer at growth.
//!
//! The tree drops before serde reads the rendered text. The text drops
//! before rebuilding arguments. Price the largest overlapping set and
//! keep the previous argument allowance wherever it already suffices.
use crate::ingress::{self, IngressBound, allocation_envelope};
use crate::memory_pool::{Lease, ResourceRefusal};
use crate::solve_jobs::{SolveJobError, SolveJobRegistry};
pub(crate) const ARGS_ERROR_ALLOWANCE_BYTES: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArgsDecoding {
    Moved,
    Rebuilt { vec_expansion: u64 },
}
pub(crate) fn lease_bytes(bound: IngressBound, decoding: ArgsDecoding) -> Option<u64> {
    allocation_envelope(bound.raw_len)?
        .checked_add(decoded_bytes(bound.materialization_bytes, decoding)?)?
        .checked_add(ARGS_ERROR_ALLOWANCE_BYTES)
}

fn decoded_bytes(materialization: u64, decoding: ArgsDecoding) -> Option<u64> {
    match decoding {
        ArgsDecoding::Moved => Some(materialization),
        ArgsDecoding::Rebuilt { vec_expansion } => {
            materialization.checked_mul(vec_expansion.checked_add(2)?)
        }
    }
}

#[derive(Default)]
struct CanonicalCost {
    groups: u64,
    depth: u64,
    tree: u64,
    read_temporary: u64,
    parts: u64,
    rendered: u64,
    longest_key: u64,
    key_quote: u64,
}

fn vector(count: u64, width: u64) -> Option<u64> {
    if count == 0 {
        return Some(0);
    }
    count.checked_next_power_of_two()?.max(4).checked_mul(width)
}

impl CanonicalCost {
    fn observe(&mut self, token: ingress::Token) -> Option<()> {
        use ingress::Token;
        let (retained, rendered) = match token {
            Token::String {
                key,
                decoded,
                quoted,
            } => {
                // Why: Serde starts at 128 bytes and re-quoting cannot exceed the original JSON token length.
                let quote = if quoted <= 128 {
                    128
                } else {
                    allocation_envelope(quoted.checked_mul(2)?)?
                };
                let owned = allocation_envelope(decoded)?;
                // Why: An escape may need four spare bytes, double capacity and an old buffer during growth.
                let scratch = if quoted > decoded + 2 {
                    allocation_envelope(decoded.checked_add(4)?)?.checked_mul(3)?
                } else {
                    0
                };
                let temporary = if key {
                    self.longest_key = self.longest_key.max(decoded);
                    self.key_quote = self.key_quote.max(quote);
                    scratch
                } else {
                    owned.checked_add(scratch.max(quote / 2))?
                };
                self.read_temporary = self.read_temporary.max(temporary);
                // Why: Keys have a path copy. Even empty string atoms retain the writer buffer.
                (if key { owned.checked_mul(2)? } else { quote }, quoted)
            }
            Token::Number(len) => {
                // Why: Exact integer validation can hold both concatenated digits and a signed mantissa.
                self.read_temporary = self
                    .read_temporary
                    .max(allocation_envelope(len)?.checked_mul(2)?);
                // Why: A sign, zero, point, five leading zeros and 17 significant digits fit in 25 bytes.
                (64, 25)
            }
            Token::Literal => (16, 5),
            Token::Group {
                object,
                entries,
                depth,
            } => {
                self.groups = self.groups.checked_add(1)?;
                self.depth = self.depth.max(depth);
                let members = vector(entries, 64)?;
                self.read_temporary = self.read_temporary.max(members / 2);
                // Why: Array members store decimal indices as keys and clone them onto the path.
                let names = if object {
                    0
                } else {
                    let digits = u64::from(entries.max(1).ilog10()) + 1;
                    entries
                        .checked_mul(allocation_envelope(digits)?)?
                        .checked_mul(2)?
                };
                // Why: The end mark replaces the group. Each entry adds a value, optional key and all but one comma.
                let parts = entries.checked_mul(if object { 3 } else { 2 })?;
                self.parts = self.parts.checked_add(parts.saturating_sub(1))?;
                let punctuation = entries
                    .checked_mul(if object { 2 } else { 1 })?
                    .checked_add(2)?;
                (members.checked_add(names)?, punctuation)
            }
        };
        self.tree = self.tree.checked_add(retained)?;
        self.rendered = self.rendered.checked_add(rendered)?;
        Some(())
    }

    fn peak(self, materialization: u64) -> Option<u64> {
        let groups = vector(self.groups, 32)?;
        let path = vector(self.depth, 32)?.checked_add(vector(self.depth, 8)?)?;
        let tree = self.tree.checked_add(groups)?.checked_add(path)?;
        let read = self.read_temporary.max(groups / 2).max(path / 2);
        let stack = vector(self.parts.checked_add(1)?, 32)?;
        let output = allocation_envelope(self.rendered.checked_mul(2)?)?;
        // Why: Output can grow while a quoted key is live. Only one buffer reallocates at a time.
        let growth = stack.max(output).max(self.key_quote) / 2;
        let render = stack
            .checked_add(output)?
            .checked_add(self.key_quote)?
            .checked_add(growth)?;
        let canonical = tree.checked_add(read.max(render))?;
        // Why: Re-rendered numbers need at most 25 bytes. Fixed error space also covers their scratch growth.
        let parse = output.checked_add(materialization)?;
        // Why: An unknown field can put a full key into the error writer, its old buffer and the boxed message.
        let diagnostic = allocation_envelope(self.longest_key.checked_add(256)?)?.checked_mul(4)?;
        let rebuild = materialization.checked_mul(2)?.checked_add(diagnostic)?;
        canonical
            .max(parse)
            .max(rebuild)
            .checked_add(ARGS_ERROR_ALLOWANCE_BYTES)
    }
}

pub(crate) fn admit_raw(registry: &SolveJobRegistry, raw: &[u8]) -> Result<Lease, SolveJobError> {
    let mut cost = CanonicalCost::default();
    let (bound, _) =
        ingress::scan_with(raw, None, |token| cost.observe(token)).map_err(|invalid| {
            registry.refuse(ResourceRefusal::IngressInvalid {
                reason: format!("{} at byte {}", invalid.reason, invalid.offset),
            })
        })?;
    reserve(registry, bound, cost.peak(bound.materialization_bytes))
}

pub(super) fn reserve(
    registry: &SolveJobRegistry,
    bound: IngressBound,
    parse_peak: Option<u64>,
) -> Result<Lease, SolveJobError> {
    let bytes = parse_peak
        .and_then(|peak| {
            let parse = allocation_envelope(bound.raw_len)?.checked_add(peak)?;
            Some(parse.max(lease_bytes(
                bound,
                ArgsDecoding::Rebuilt { vec_expansion: 1 },
            )?))
        })
        .ok_or_else(|| {
            registry.refuse(ResourceRefusal::IngressInvalid {
                reason: "Request size overflows the memory estimate".into(),
            })
        })?;
    registry.acquire_interactive_ingress_capped(bytes)
}

use crate::capabilities::{Argument, Capability};
use serde::Deserialize;
use serde_json::Value;
use swbpipe_model_records::binary64::engineering::Canonical;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expected {
    pub model: Option<u64>,
    pub pack: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub id: String,
    pub request: String,
    #[serde(default)]
    pub expected: Expected,
    pub arguments: Value,
}

impl Request {
    #[cfg(test)]
    pub fn parse(capability: &Capability<'_>, input: &str) -> Result<Self, String> {
        Self::parse_with_integers(capability, input, &[])
    }

    pub fn parse_with_integers(
        capability: &Capability<'_>,
        input: &str,
        integers: &[&[&str]],
    ) -> Result<Self, String> {
        let checked = Canonical::declared(input, |path| match path {
            [group, key] if group == "expected" && (key == "model" || key == "pack") => {
                Some(0..=u64::MAX as i128)
            }
            [group, key] if group == "arguments" => match capability {
                Capability::Operation(_) if key == "position" => Some(0..=usize::MAX as i128),
                Capability::Service(service)
                    if service.arguments.get(key) == Some(&Argument::Integer) =>
                {
                    Some(0..=u64::MAX as i128)
                }
                _ => None,
            },
            [args, changes, _, nested, key]
                if args == "arguments"
                    && changes == "changes"
                    && nested == "arguments"
                    && key == "position" =>
            {
                Some(0..=usize::MAX as i128)
            }
            [args, query, key]
                if args == "arguments"
                    && query == "query"
                    && ["offset", "limit", "locate"].contains(&key.as_str())
                    && matches!(capability, Capability::Service(s) if s.handler == crate::Handler::ResultPage) =>
            {
                Some(0..=usize::MAX as i128)
            }
            [group, nested @ ..]
                if group == "arguments" && integers.iter().any(|p| nested == *p) =>
            {
                Some(0..=usize::MAX as i128)
            }
            _ => None,
        })?;
        let raw: Value = serde_json::from_str(checked.text()).map_err(|e| e.to_string())?;
        drop(checked);
        if !raw.is_object() || raw.get("expected").is_some_and(|x| !x.is_object()) {
            return Err("Use a named request and revisions".into());
        }
        let parsed: Self = serde_json::from_value(raw).map_err(|e| e.to_string())?;
        if parsed.id.trim().is_empty()
            || parsed.request.trim().is_empty()
            || !parsed.arguments.is_object()
        {
            return Err("Supply request and change identities and named arguments".into());
        }
        if let Capability::Service(service) = capability {
            service.check(&parsed.arguments)?;
        }
        Ok(parsed)
    }
}
