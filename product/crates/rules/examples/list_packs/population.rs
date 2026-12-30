//! Apply the real reader first. Also identify rejected files worth reading by hand.

use serde::Serialize;
use swbpipe_rules::pack_file;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Finding {
    Pack,
    Candidate { suffix: bool, lines: Vec<usize> },
}

pub fn inspect(name: &str, bytes: &[u8]) -> Option<Finding> {
    if pack_file::decode(name, bytes).is_ok() {
        return Some(Finding::Pack);
    }
    // Why: The file format has no mandatory suffix. Include the spellings used by current and earlier examples.
    let suffix = name.rsplit_once('.').is_some_and(|(_, end)| {
        ["json", "rules", "yaml", "yml"]
            .iter()
            .any(|s| end.eq_ignore_ascii_case(s))
    });
    // Why: Rejected and embedded packs may be inside source strings, including files in the earlier format.
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<_> = text
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            [
                "swbpipe_rule_pack_v1",
                "rule_pack_kind",
                "formula_declarations",
                "check_definitions",
            ]
            .iter()
            .any(|key| line.contains(key))
            .then_some(index + 1)
        })
        .collect();
    (suffix || !lines.is_empty()).then_some(Finding::Candidate { suffix, lines })
}
