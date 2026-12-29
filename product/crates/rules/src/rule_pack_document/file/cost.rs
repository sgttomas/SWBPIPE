//! Heap reservations for the IF-13 reader. Charge requested allocations rounded
//! up to powers of two (minimum 16 bytes), including both blocks during growth.
//! This uses the application's accounting convention without depending on it.

use super::DEEPEST_PART;

/// Reserve this much in addition to the caller's existing request before
/// allocating an exact-length byte buffer. Refuse an unrepresentable size.
pub fn buffer_bytes(length: u64) -> Option<u64> {
    match length {
        0 => Some(0),
        n if n > isize::MAX as u64 => None,
        _ => Some(length.checked_next_power_of_two()?.max(16)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeCost {
    /// Total for the buffer and decode through the return of a pack or error.
    pub peak: u64,
    /// Keep this much for that result once the buffer has been dropped.
    pub retained: u64,
}

/// Price the same leaf name and bytes that will go to [`super::decode`].
/// Keep the buffer reserved while pricing. Before decoding, grow the same
/// lease to the original request plus `peak` (which includes the buffer).
/// Use checked addition and refuse if either estimate or growth fails.
/// Charge any copies, formatting or serialization separately. Neither
/// estimate allocates. Bad input still has a price so the decoder can name
/// unreadable files and entries.
pub fn decode_cost(file: &str, bytes: &[u8]) -> Option<DecodeCost> {
    let buffer = u128::from(buffer_bytes(bytes.len() as u64)?);
    let leaf = u128::from(buffer_bytes(file.len() as u64)?);
    // All sums fit u128 even for maximum-length slices. Narrow only at return.
    // Count even unfinished containers. Each can start one member without a
    // comma. Only layout whitespace outside strings disappears on rendering.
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

    // A serde_json object has at most 1 + floor(entries / 5) B-tree
    // nodes of at most 1024 priced bytes. 256 per member covers the extra
    // nodes and short keys/values, or an array of 32-byte Values. For a
    // refusal it covers the Vec<String> and each entry's prefix and index.
    // Allow four rounded copies of text for owned strings, labels or errors.
    let retained = 4096 + leaf + 1024 * containers + 256 * members + 8 * text;

    // The canonical reader stores groups, (key, item) vectors and quoted
    // atoms, then renders with an explicit stack. Per member allow 256 for
    // the vector slot, 256 for the group and index, 128 for a short atom
    // and 384 for render steps and number spellings. The second pass also
    // holds the compact input. Eight growing text buffers at up to four
    // times their contents cover quoting, parsing and rendering transients.
    let canonical = 1024 * members + 32 * text;

    // During entry checking the same per-member allowance covers one typed
    // expression, reference sets and pending error names. Each path
    // step adds at most ".operands[" + 20 digits + "]". Model field paths
    // split at dots, with old and new vectors of 24-byte Strings live at
    // growth (up to 96 bytes per separator plus the short string). An
    // escaped dot already costs six bytes of input text.
    let levels = containers.min(DEEPEST_PART as u128);
    let paths = 4 * 32 * levels * levels + 128 * dots;

    // sha256_hex copies the original bytes, then grows that copy for
    // padding. Layout whitespace counts in full here. The fixed allowance
    // covers small buffers, diagnostics, and float parsing scratch.
    let work = (3 * buffer).max(canonical + paths);
    let peak = buffer + retained + leaf + work + 32 * 1024;
    Some(DecodeCost {
        peak: peak.try_into().ok()?,
        retained: retained.try_into().ok()?,
    })
}
