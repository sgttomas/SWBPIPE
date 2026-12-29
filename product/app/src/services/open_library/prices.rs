//! Memory for reading a library and returning its contents to the window.
//!
//! The reader keeps the input while checking one record at a time. Its workspace
//! allowance uses eight times the cost of a serde JSON tree. Two tree budgets
//! cover named rows and checked records, two cover the parsed row and field
//! copies, and four cover canonical groups, members, generated array indices
//! and the render stack. Rejected rows also incur these costs.
//!
//! The input, decoded strings, quoted atoms and rendered text can overlap.
//! Each of these four buffers can double while its predecessor is still live.
//! Rounding both allocations up by at most a factor of two gives an allowance
//! of 24 times the input length.
//!
//! Each projected object has at most five members. Allow 1 KiB for one B-tree
//! leaf and 1 KiB for small keys, array slots and growth per object. Price
//! each variable string at its own allocation envelope.
//!
//! The resolver uses `serde_json::to_string`. Count encoded bytes including
//! escapes. The vector starts at 128 bytes and can double while the earlier
//! allocation is live. Reserve three times the allocation envelope of the
//! larger of 128 bytes and the encoded length.
use crate::ingress;
use serde_json::Value;
use swbpipe_libraries::Library;

pub(super) fn working(bound: ingress::IngressBound) -> Option<u64> {
    let tree = bound.materialization_bytes.checked_mul(8)?;
    let text = bound.raw_len.checked_mul(24)?;
    tree.checked_add(text)
}

pub(in crate::services) fn retained(library: &Library) -> Option<u64> {
    let mut objects = 1_u64;
    let mut text = 0_u64;
    let mut string = |s: &str| {
        text = text.checked_add(ingress::allocation_envelope(s.len() as u64)?)?;
        Some(())
    };
    string(library.file())?;
    string(library.version())?;
    string(library.content_sha256())?;
    for (name, row) in library.records() {
        objects = objects.checked_add(1)?;
        string(name)?;
        string(row.kind.token())?;
        string(row.family.as_deref().unwrap_or_default())?;
        for (field, q) in &row.values {
            objects = objects.checked_add(1)?;
            for s in [
                field,
                &q.unit,
                &q.source,
                q.dof.as_deref().unwrap_or_default(),
            ] {
                string(s)?;
            }
        }
    }
    for issue in library.unreadable() {
        objects = objects.checked_add(1)?;
        string(&issue.name)?;
        string(&issue.reason)?;
    }
    objects.checked_mul(2048)?.checked_add(text)
}

pub(in crate::services) fn serialization(value: &Value) -> Option<u64> {
    struct Length(u64);
    impl std::io::Write for Length {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(buf.len() as u64)
                .ok_or(std::io::ErrorKind::InvalidData)?;
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut len = Length(0);
    serde_json::to_writer(&mut len, value).ok()?;
    ingress::allocation_envelope(len.0.max(128))?.checked_mul(3)
}
