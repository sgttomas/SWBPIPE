//! A personally chosen IF-13 file supplies only its saved identity.
use super::{Answer, Implementation, Registration, SourceDialog};
use crate::memory_pool::Lease;
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Read;
use std::path::Path;
use swbpipe_project_store::references::stored_pack_version;
use swbpipe_rules::pack_file::{self, buffer_bytes, decode_cost};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseOpen(SourceDialog {
            title: "Choose the recorded rule pack",
            filter: "Rule pack",
            extension: "json",
            warning: "",
            act: "Checking a rule pack",
            unavailable: "Use History in the window to choose a pack",
        }, inspect),
        integers: &[],
    }
}

const REFUSED: &str = "Cannot verify this rule pack";
const CHANGED: &str = "The file changed during the read. Choose it again.";
const LARGE: &str = "The rule pack is too large to inspect";
const MEMORY: &str = "Memory unavailable for this rule pack";

fn inspect(path: &Path, grant: &mut Lease) -> Answer {
    let file = path.file_name().and_then(|n| n.to_str()).ok_or(REFUSED)?;
    let mut options = OpenOptions::new();
    // Why: Opening a pipe can block before its type is known.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let mut selected = options.read(true).open(path).map_err(|_| REFUSED)?;
    let info = selected.metadata().map_err(|_| REFUSED)?;
    if !info.is_file() {
        return Err(REFUSED.into());
    }
    read(&mut selected, file, info.len(), grant)
}

// Why: The five-key object needs one map node and small strings in addition to the four variable strings.
fn receipt_cost(fields: [&str; 4]) -> Option<(u64, u64)> {
    let mut retained = 2048_u64;
    let mut encoded = 128_u64;
    for field in fields {
        let len = field.len() as u64;
        retained = retained.checked_add(buffer_bytes(len)?)?;
        // Why: A control byte can take six JSON bytes. The resolver can hold old and new buffers during growth.
        encoded = encoded.checked_add(len.checked_mul(6)?)?;
    }
    Some((retained, buffer_bytes(encoded)?.checked_mul(3)?))
}

fn read(input: &mut impl Read, file: &str, size: u64, grant: &mut Lease) -> Answer {
    let request = grant.bytes();
    let mut reserve = |bytes: u64| {
        grant
            .grow_to(request.checked_add(bytes).ok_or(LARGE)?)
            .map_err(|_| MEMORY)
    };
    reserve(buffer_bytes(size).ok_or(LARGE)?)?;
    let length = usize::try_from(size).map_err(|_| LARGE)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).map_err(|_| LARGE)?;
    bytes.resize(length, 0);
    input.read_exact(&mut bytes).map_err(|_| CHANGED)?;
    if input.read(&mut [0]).map_err(|_| CHANGED)? != 0 {
        return Err(CHANGED.into());
    }
    let cost = decode_cost(file, &bytes).ok_or(LARGE)?;
    reserve(cost.peak)?;
    let pack = pack_file::decode(file, &bytes).map_err(|_| REFUSED)?;
    drop(bytes);
    let source = pack.source();
    let pack_file::Origin::Saved(original) = &source.origin else {
        return Err(REFUSED.into());
    };
    let version = stored_pack_version(source.version.as_deref()).map_err(|_| REFUSED)?;
    if source.name.contains('\0') {
        return Err(REFUSED.into());
    }
    let (retained, wire) =
        receipt_cost([&original.file, &source.name, version, &original.sha256]).ok_or(LARGE)?;
    reserve(cost.peak.checked_add(retained).ok_or(LARGE)?)?;
    let receipt = json!({"source":"saved","file":original.file,"name":source.name,
        "version":version,"content_sha256":original.sha256});
    drop(pack);
    // Why: The original request, its receipt and serialization all remain live until the resolver finishes.
    reserve(retained.checked_add(wire).ok_or(LARGE)?)?;
    Ok(receipt)
}

#[cfg(test)]
mod tests;
