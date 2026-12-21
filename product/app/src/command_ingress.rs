//! Reserve space before materializing a raw operation request.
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

pub(crate) fn admit_raw(registry: &SolveJobRegistry, raw: &[u8]) -> Result<Lease, SolveJobError> {
    let bound = ingress::prescan(raw).map_err(|invalid| {
        registry.refuse(ResourceRefusal::IngressInvalid {
            reason: format!("{} at byte {}", invalid.reason, invalid.offset),
        })
    })?;
    reserve(registry, bound)
}

pub(super) fn reserve(
    registry: &SolveJobRegistry,
    bound: IngressBound,
) -> Result<Lease, SolveJobError> {
    let bytes =
        lease_bytes(bound, ArgsDecoding::Rebuilt { vec_expansion: 1 }).ok_or_else(|| {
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
                if args == "arguments" && query == "query"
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
