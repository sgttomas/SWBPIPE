//! The rule pack reference and the library inputs belong to the selected run.
//! A draft's checksum identifies its working contents, independently of the file it came from.
use crate::{Table, model_input::quoted};
use swbpipe_project_store::{ProjectError, RunHead, Source, references::stored_pack_version};

struct RulePackRef<'a> {
    rule_pack_id: &'a str,
    name: &'a str,
    version: Option<&'a str>,
    checksum: &'a str,
}

fn identity(source: &Source) -> (&str, &str) {
    match source {
        Source::Saved {
            name,
            content_sha256,
            ..
        }
        | Source::Draft {
            name,
            content_sha256,
            ..
        } => (name, content_sha256),
    }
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
    let (name, checksum) = identity(&run.source);
    let pack = RulePackRef {
        rule_pack_id: &run.pack_id,
        name,
        version: run.source.version_label(),
        checksum,
    };
    stored_pack_version(pack.version)?;
    if pack.name.trim().is_empty() || pack.name != run.pack {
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
        &format!("Run {}", head.name),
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
    );
    for (index, input) in run.library.iter().enumerate() {
        let (name, digest) = identity(&input.source);
        let title = format!(
            "Library input {} | {} {}",
            quoted(&input.input_id),
            input.value.value,
            input.value.unit
        );
        report.indexed(
            "Source index",
            index + 1,
            &title,
            [
                format!(
                    "Library {} | {}",
                    quoted(name),
                    version(input.source.version_label())
                ),
                origin(&input.source),
                format!("Library SHA-256 {digest}"),
            ]
            .into_iter(),
        );
    }
    Ok(())
}
