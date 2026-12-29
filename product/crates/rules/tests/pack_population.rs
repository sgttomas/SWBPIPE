//! Files can hold a rule pack even when neither the folder nor the name suggests it.

#[path = "../examples/list_packs/population.rs"]
mod population;

use population::{Finding, inspect};

const EXAMPLE: &[u8] = include_bytes!("../examples/invented_demo.json");

#[test]
fn a_misnamed_pack_is_read_and_a_broken_pack_is_still_listed() {
    assert_eq!(inspect("notes.data", EXAMPLE), Some(Finding::Pack));
    for file in ["broken.json", "broken.YAML", "broken.rules", "broken.yml"] {
        assert_eq!(
            inspect(file, b"not a document"),
            Some(Finding::Candidate {
                suffix: true,
                lines: vec![]
            })
        );
    }
    let broken = b"broken\nswbpipe_rule_pack_v1";
    assert_eq!(
        inspect("notes", broken),
        Some(Finding::Candidate {
            suffix: false,
            lines: vec![2]
        })
    );
    assert_eq!(inspect("notes", b"not a document"), None);
}

#[test]
fn embedded_examples_are_located_even_without_a_recognised_suffix() {
    let text = format!(
        "a test\nlet pack = {:?};\n",
        std::str::from_utf8(EXAMPLE).unwrap()
    );
    assert_eq!(
        inspect("other.rs", text.as_bytes()),
        Some(Finding::Candidate {
            suffix: false,
            lines: vec![2]
        })
    );
    assert_eq!(
        inspect(
            "earlier.txt",
            b"rule_pack_kind\n\nformula_declarations\ncheck_definitions"
        ),
        Some(Finding::Candidate {
            suffix: false,
            lines: vec![1, 3, 4]
        })
    );
    assert_eq!(inspect("other.rs", b"let pack = {};"), None);
}
