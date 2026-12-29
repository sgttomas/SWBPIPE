//! The reader owns the raw buffer while it checks one record at a time.
//! The projected rows and the JSON sent to the window have different shapes.
use crate::ingress;
use serde_json::Value;
use swbpipe_libraries::Library;

pub(super) fn working(bound: ingress::IngressBound) -> Option<u64> {
    // A serde tree alone misses the strict reader's intermediate structures.
    // Allow two tree budgets for the named rows and checked records, two for
    // the parsed row and field copies, and four for canonical groups, members,
    // generated array indices and the render stack. This also prices rejected rows.
    let tree = bound.materialization_bytes.checked_mul(8)?;
    // Include the input, decoded strings, quoted atoms and rendered text.
    // For each allow a doubling buffer plus its predecessor, both rounded
    // up by the allocator envelope (4 * (2 + 1) * 2).
    let text = bound.raw_len.checked_mul(24)?;
    tree.checked_add(text)
}

pub(super) fn retained(library: &Library) -> Option<u64> {
    // Each object has at most five members. One 1 KiB BTree leaf envelope
    // and another 1 KiB for the small keys, array slots and growth cover
    // the fixed part. Count each variable string at its own envelope.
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

pub(super) fn serialization(value: &Value) -> Option<u64> {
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
    // The resolver uses serde_json::to_string. Its Vec starts at 128 bytes
    // and can double while the earlier allocation is still live.
    let mut len = Length(0);
    serde_json::to_writer(&mut len, value).ok()?;
    ingress::allocation_envelope(len.0.max(128))?.checked_mul(3)
}
