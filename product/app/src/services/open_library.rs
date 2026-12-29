//! Project one personally chosen snapshot. No path or file handle leaves this call.
use super::{Answer, Implementation, Registration, SourceDialog};
use crate::{ingress, memory_pool::Lease};
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Read;
use std::path::Path;
use swbpipe_libraries::Library;
use swbpipe_model_records::document_validator::is_file_name;

pub(super) mod prices;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseOpen(SourceDialog {
            title: "Open library",
            filter: "Library",
            extension: "json",
            warning: "",
            act: "Opening a library",
            unavailable: "Use the window to choose a library file",
        }, inspect),
        integers: &[],
    }
}

fn inspect(path: &Path, grant: &mut Lease) -> Answer {
    with_file(path, grant, read)
}

pub(super) fn load(path: &Path, grant: &mut Lease) -> Result<Library, String> {
    with_file(path, grant, parse)
}

fn with_file<T>(
    path: &Path,
    grant: &mut Lease,
    read: impl FnOnce(&mut std::fs::File, &str, u64, &mut Lease) -> Result<T, String>,
) -> Result<T, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| is_file_name(n))
        .ok_or("Choose a library file with a valid name")?;
    let mut options = OpenOptions::new();
    // Why: Opening a FIFO can block before we can check the file type.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let mut file = options
        .read(true)
        .open(path)
        .map_err(|_| format!("Cannot open {name}"))?;
    let metadata = file.metadata().map_err(|_| format!("Cannot read {name}"))?;
    if !metadata.is_file() {
        return Err(format!("{name} is not a regular file"));
    }
    read(&mut file, name, metadata.len(), grant)
        .map_err(|reason| format!("Cannot read {name}. {reason}"))
}

fn parse(file: &mut impl Read, name: &str, size: u64, grant: &mut Lease) -> Result<Library, String> {
    let too_large = "The library is too large to inspect";
    let changed = "The file changed during the read. Choose it again.";
    let request = grant.bytes();
    let mut reserve = |bytes: u64| {
        let total = request.checked_add(bytes).ok_or(too_large)?;
        grant
            .grow_to(total)
            .map_err(|_| "Memory unavailable for this library")
    };
    reserve(ingress::allocation_envelope(size).ok_or(too_large)?)?;
    let length = usize::try_from(size).map_err(|_| too_large)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).map_err(|_| too_large)?;
    bytes.resize(length, 0);
    file.read_exact(&mut bytes).map_err(|_| changed)?;
    if file.read(&mut [0]).map_err(|_| changed)? != 0 {
        return Err(changed.into());
    }
    let bound = ingress::prescan(&bytes)
        .map_err(|error| format!("{} at byte {}", error.reason, error.offset))?;
    let working = prices::working(bound).ok_or(too_large)?;
    reserve(working)?;
    Library::read(name, &bytes).map_err(|issue| issue.reason)
}

fn read(file: &mut impl Read, name: &str, size: u64, grant: &mut Lease) -> Answer {
    let request = grant.bytes();
    let library = parse(file, name, size, grant)?;
    let too_large = "The library is too large to inspect";
    let working = grant.bytes() - request;
    let mut reserve = |bytes: u64| {
        grant
            .grow_to(request.checked_add(bytes).ok_or(too_large)?)
            .map_err(|_| "Memory unavailable for this library")
    };
    let retained = prices::retained(&library).ok_or(too_large)?;
    reserve(working.checked_add(retained).ok_or(too_large)?)?;
    let reply = snapshot(&library);
    drop(library);
    // Why: The reader has finished, but the resolver still needs space to serialize the reply.
    let wire = prices::serialization(&reply).ok_or(too_large)?;
    reserve(retained.checked_add(wire).ok_or(too_large)?)?;
    Ok(reply)
}

pub(super) fn snapshot(library: &Library) -> Value {
    let records: Vec<_> = library
        .records()
        .iter()
        .map(|(name, record)| {
            let values = record
                .values
                .iter()
                .map(|(field, q)| {
                    json!({
                        "field": field, "value": q.value, "unit": q.unit,
                        "source": q.source, "dof": q.dof
                    })
                })
                .collect();
            let mut item = json!({"name":name,"kind":record.kind.token(),"family":record.family});
            item["values"] = Value::Array(values);
            item
        })
        .collect();
    let unreadable: Vec<_> = library
        .unreadable()
        .iter()
        .map(|issue| json!({"name":issue.name, "reason":issue.reason}))
        .collect();
    let mut reply = json!({
        "file":library.file(), "version":library.version(), "content_sha256":library.content_sha256()
    });
    reply["records"] = Value::Array(records);
    reply["unreadable"] = Value::Array(unreadable);
    reply
}

#[cfg(test)]
mod tests;
