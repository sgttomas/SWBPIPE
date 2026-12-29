use open_pipe_stress_canonical_json::document_validator::*;

#[test]
fn library_vocabulary_matches_the_record_validator() {
    use open_pipe_stress_library_import_document::{LibraryKind, REQUIRED_PROVENANCE_FIELDS};
    assert_eq!(PROVENANCE_RECORD_FIELDS, REQUIRED_PROVENANCE_FIELDS);
    for kind in LIBRARY_KINDS {
        assert_eq!(LibraryKind::from_token(kind).map(LibraryKind::token), Some(kind));
    }
}
