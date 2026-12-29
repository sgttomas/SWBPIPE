//! IF-13 heap reservations use the application's accounting convention without depending on it.

use super::DEEPEST_PART;

/// Reserve this amount above the caller's request before allocating an
/// exact-length buffer. Round nonzero lengths up to a power of two with
/// a 16-byte minimum. Reject lengths beyond the signed pointer range.
pub fn buffer_bytes(length: u64) -> Option<u64> {
    match length {
        0 => Some(0),
        n if n > isize::MAX as u64 => None,
        _ => Some(length.checked_next_power_of_two()?.max(16)),
    }
}

/// Heap bounds for one IF-13 read, using the rounding in [`buffer_bytes`].
/// Growth charges both the old and new blocks while they coexist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeCost {
    /// Total for the buffer and decode through the return of a pack or error.
    ///
    /// The peak includes the retained result, another copy of the leaf
    /// name and 32 KiB for small buffers, diagnostics and float parsing.
    /// The larger of two temporary costs applies. Hashing copies all bytes,
    /// including whitespace, and can double the copy for padding. This
    /// needs three buffer charges. Parsing and validation instead use the
    /// workspace described in [`decode_cost`].
    pub peak: u64,
    /// Keep this much for that result once the buffer has been dropped.
    ///
    /// Allow 4 KiB plus the leaf name and four rounded copies of the text
    /// for owned strings, labels and errors. A JSON object has at most
    /// one B-tree node plus one per five entries. Each costs at most 1024
    /// bytes. The container charge covers the first node. The 256 bytes
    /// per member cover additional nodes and short strings, array storage
    /// for 32-byte values, or the error list with entry prefixes and indices.
    pub retained: u64,
}

/// Price the same leaf name and bytes that will go to [`super::decode`].
/// Keep the buffer reserved while pricing. Before decoding, grow the same
/// lease to the original request plus `peak` (which includes the buffer).
/// Use checked addition and refuse if either estimate or growth fails.
/// Charge any copies, formatting or serialization separately. Neither
/// estimate allocates. Bad input still has a price so the decoder can name
/// unreadable files and entries.
///
/// # Counting the input
///
/// Each opening delimiter allows a first member, even in an unfinished
/// container. Commas outside strings allow further members. Text excludes
/// only layout whitespace outside strings. Even maximum-length slices fit
/// the intermediate sums in `u128`. Conversion to `u64` can refuse the cost.
///
/// # Temporary storage
///
/// Canonical parsing allows 1024 bytes per member. The key and item slot
/// takes 256, the group and index 256, a short quoted atom 128, and the
/// render stack and number spellings 384. Eight growing buffers at up to
/// four times the text length cover quoting, parsing, rendering and the
/// compact input held during the second pass.
///
/// Entry checking reuses this allowance for one typed expression, reference
/// sets and pending error names. The container count and the grammar limit
/// both bound path depth. Each level can hold a full path. Allow four
/// times its length for growth at 32 bytes per step, including up to 20
/// index digits. Splitting a model field at dots allows 128 bytes per
/// separator. The old and new vectors of 24-byte strings need up to 96
/// of those bytes, leaving room for a short string. An escaped dot already
/// contributes six bytes to the text charge.
pub fn decode_cost(file: &str, bytes: &[u8]) -> Option<DecodeCost> {
    let buffer = u128::from(buffer_bytes(bytes.len() as u64)?);
    let leaf = u128::from(buffer_bytes(file.len() as u64)?);
    let (mut quoted, mut escaped) = (false, false);
    let (mut text, mut containers, mut commas, mut dots) = (0u128, 0u128, 0u128, 0u128);
    for &byte in bytes {
        if escaped {
            escaped = false;
        } else if byte == b'"' {
            quoted = !quoted;
        } else if quoted {
            escaped = byte == b'\\';
            dots += u128::from(byte == b'.');
        } else {
            match byte {
                b' ' | b'\n' | b'\r' | b'\t' => continue,
                b'{' | b'[' => containers += 1,
                b',' => commas += 1,
                _ => {}
            }
        }
        text += 1;
    }
    let members = containers + commas;

    let retained = 4096 + leaf + 1024 * containers + 256 * members + 8 * text;

    let canonical = 1024 * members + 32 * text;

    let levels = containers.min(DEEPEST_PART as u128);
    let paths = 4 * 32 * levels * levels + 128 * dots;

    let work = (3 * buffer).max(canonical + paths);
    let peak = buffer + retained + leaf + work + 32 * 1024;
    Some(DecodeCost {
        peak: peak.try_into().ok()?,
        retained: retained.try_into().ok()?,
    })
}
