//! The rule pack reference and the library inputs belong to the selected run.
//! A draft's checksum identifies its working contents, independently of the file it came from.
use crate::table::{
    Scalar,
    Span::{Quoted, Text},
};
use crate::{Table, model_input::quoted};
use swbpipe_model_records::document_validator::is_file_name;
use swbpipe_project_store::{ProjectError, RunHead, Source, references::stored_pack_version};

struct RulePackRef<'a> {
    rule_pack_id: &'a str,
    name: &'a str,
    version: Option<&'a str>,
    checksum: &'a str,
}

pub(super) fn required(value: &str, field: &str) -> Result<(), ProjectError> {
    if value.trim().is_empty() || value.contains('\0') {
        return Err(ProjectError::Refused(format!("Invalid recorded {field}.")));
    }
    Ok(())
}

fn identity(source: &Source) -> Result<(&str, &str), ProjectError> {
    let digest = |value: &str| {
        value.len() == 64
            && value
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    };
    let file = |name: &str| is_file_name(name) && !name.contains('\0');
    let (name, checksum, valid_origin) = match source {
        Source::Saved {
            name,
            content_sha256,
            file: leaf,
            ..
        } => (name, content_sha256, file(leaf)),
        Source::Draft {
            name,
            content_sha256,
            opened_from,
            ..
        } => (
            name,
            content_sha256,
            opened_from
                .as_ref()
                .is_none_or(|(leaf, original)| file(leaf) && digest(original)),
        ),
    };
    stored_pack_version(source.version_label())?;
    required(name, "source name")?;
    if !valid_origin || !digest(checksum) {
        return Err(ProjectError::Refused(
            "The recorded source has an invalid file or checksum.".into(),
        ));
    }
    Ok((name, checksum))
}

fn version(label: Option<&str>) -> String {
    label.map_or_else(
        || "No version label".into(),
        |v| format!("Version {}", quoted(v)),
    )
}

fn origin(source: &Source) -> String {
    match source {
        Source::Saved { file, .. } => format!("Saved file {}", quoted(file)),
        Source::Draft {
            opened_from: Some((file, digest)),
            ..
        } => format!(
            "Draft opened from {} | Original SHA-256 {digest}",
            quoted(file)
        ),
        Source::Draft {
            opened_from: None, ..
        } => "Draft without an original file".into(),
    }
}

pub(super) fn print(report: &mut Table, head: &RunHead) -> Result<(), ProjectError> {
    let run = &head.run;
    required(&head.recorded, "run time")?;
    required(&run.language_version, "rule language version")?;
    required(&run.swbpipe_version, "evaluation build")?;
    // Why: IF-13 permits an omitted pack ID. Its source name and content are still required.
    if !run.pack_id.is_empty() {
        required(&run.pack_id, "pack identifier")?;
    }
    let (name, checksum) = identity(&run.source)?;
    let pack = RulePackRef {
        rule_pack_id: &run.pack_id,
        name,
        version: run.source.version_label(),
        checksum,
    };
    if pack.name != run.pack {
        return Err(ProjectError::Refused(
            "The recorded pack and its source disagree on the pack name.".into(),
        ));
    }
    let details = [
        format!(
            "Pack {} | ID {} | {}",
            quoted(pack.name),
            quoted(pack.rule_pack_id),
            version(pack.version)
        ),
        origin(&run.source),
        format!("Pack SHA-256 {}", pack.checksum),
        format!(
            "Rule language {} | Evaluated by SWBPIPE {} | Recorded {}",
            quoted(&run.language_version),
            quoted(&run.swbpipe_version),
            quoted(&head.recorded)
        ),
        format!(
            "Evaluations {} | Library inputs {}",
            head.count(),
            run.library.len()
        ),
    ];
    report.indexed(
        "Source index",
        0,
        &[Text("Run "), Text(&head.name)],
        details
            .into_iter()
            .chain(
                run.rules_without_a_case
                    .iter()
                    .map(|name| format!("Rule without a matching case {}", quoted(name))),
            )
            .chain(
                run.warnings_of_no_case
                    .iter()
                    .map(|code| format!("Solve warning without a case {}", quoted(code))),
            ),
    )?;
    for (index, input) in run.library.iter().enumerate() {
        required(&input.input_id, "library input identifier")?;
        required(&input.value.unit, "library input unit")?;
        let (name, digest) = identity(&input.source)?;
        let value = Scalar::number(input.value.value);
        let title = [
            Text("Library input "),
            Quoted(&input.input_id),
            Text(" | "),
            Text(value.as_str()),
            Text(" "),
            Text(&input.value.unit),
        ];
        let label = version(input.source.version_label());
        let file = origin(&input.source);
        let checksum = format!("Library SHA-256 {digest}");
        let details = if let Some(selected) = &input.origin {
            let mut record = format!(
                "Record {} | Field {}",
                quoted(&selected.record),
                quoted(&selected.field)
            );
            if let Some(axis) = &selected.dof {
                record.push_str(&format!(" | Supplied axis {axis}"));
            }
            [
                record,
                format!("{file} | {label}"),
                checksum,
                format!("Source note {}", quoted(&selected.note)),
            ]
        } else {
            // Why: Equal values in the same record can come from different fields.
            [
                format!("Library {} | {label}", quoted(name)),
                file,
                checksum,
                "Exact library field unknown (not recorded).".into(),
            ]
        };
        report.indexed("Source index", index + 1, &title, details.into_iter())?;
    }
    Ok(())
}
