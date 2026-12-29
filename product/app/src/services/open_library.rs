//! Project one personally chosen snapshot. No path or file handle leaves this call.
use super::{Answer, Implementation, Registration, SourceDialog};
use crate::{command_ingress, ingress, memory_pool::Lease};
use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use swbpipe_libraries::Library;
use swbpipe_model_records::document_validator::is_file_name;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseOpen(SourceDialog {
            title: "Open library",
            filter: "Library",
            extension: "json",
            warning: "",
            message: "",
            unavailable: "Use the window to choose a library file",
        }, inspect),
        integers: &[],
    }
}

fn inspect(path: &Path, grant: &mut Lease) -> Answer {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| is_file_name(n))
        .ok_or("Choose a library file with a valid name")?;
    let mut file = File::open(path).map_err(|_| format!("Cannot open {name}"))?;
    let metadata = file.metadata().map_err(|_| format!("Cannot read {name}"))?;
    if !metadata.is_file() {
        return Err(format!("{name} is not a regular file"));
    }
    read(&mut file, name, metadata.len(), grant)
        .map_err(|reason| format!("Cannot read {name}. {reason}"))
}

fn read(file: &mut impl Read, name: &str, size: u64, grant: &mut Lease) -> Answer {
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
    // Why: Charge the checked input, decoded records and window projection before materializing any of them.
    let bound = ingress::prescan(&bytes)
        .map_err(|error| format!("{} at byte {}", error.reason, error.offset))?;
    let price = command_ingress::lease_bytes(
        bound,
        command_ingress::ArgsDecoding::Rebuilt { vec_expansion: 1 },
    )
    .ok_or(too_large)?;
    reserve(price)?;
    let library = Library::read(name, &bytes).map_err(|issue| issue.reason)?;
    Ok(snapshot(&library))
}

fn snapshot(library: &Library) -> Value {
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
