//! Check the binary boundary through its public writer and reader, including corrupt child replies.
use super::*;
use std::fs;
use std::path::PathBuf;

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

fn frame(items: &[Row]) -> Vec<u8> {
    let mut builder = Builder::new(items.len()).unwrap();
    for item in items {
        builder.push(item.clone()).unwrap();
    }
    builder.finish().unwrap()
}

fn open(bytes: Vec<u8>) -> Held {
    let key = Identity {
        solve: "run".into(),
        state: "model".into(),
        revision: 1,
    };
    Held::new(key, Frame::open(bytes).unwrap(), kinds()).unwrap()
}

#[test]
fn exact_frame_grants_cover_padding_source_lists_component_bodies_and_the_case_index() {
    let empty = Builder::bounded(0, 24).unwrap().finish().unwrap();
    assert_eq!(empty.len(), 24);
    assert_eq!(&empty[..8], b"SWBROW01");
    for body in [false, true] {
        for grouped in [false, true] {
            let mut row = value(0);
            if !grouped {
                row.basis_ref = None;
            }
            if body {
                row.component_body = Some(ComponentBody {
                    component_ref: "C".into(),
                    section_role: "reference_pipe_section".into(),
                    stiffness_scale: 3.25,
                });
            }
            let expected = frame(&[row.clone()]);
            let id = word(&expected, 32) * 4;
            assert_eq!(word(&expected, id), 5);
            assert_eq!(&expected[id + 4..id + 12], b"row-0\0\0\0");
            let exact = expected.len();
            for limit in 0..=exact + 1 {
                let attempt = Builder::bounded(1, limit).and_then(|mut builder| {
                    if let Err(error) = builder.push(row.clone()) {
                        assert_eq!(
                            builder.push(value(1)).unwrap_err(),
                            "A previous result was refused"
                        );
                        assert!(builder.finish().is_err());
                        return Err(error);
                    }
                    builder.finish()
                });
                if limit < exact {
                    assert_eq!(
                        attempt.unwrap_err(),
                        "Solved table exceeds the result allowance"
                    );
                } else {
                    assert_eq!(attempt.unwrap(), expected);
                }
            }
        }
    }
}

#[test]
fn the_final_string_and_its_padding_must_fit_even_without_a_following_index() {
    let mut row = value(0);
    row.basis_ref = None;
    row.source_result_refs.clear();
    for text in ["ab", "abcd", "abcde"] {
        row.metadata.as_mut().unwrap().sign_convention = text.into();
        let required = frame(&[row.clone()]);
        let mut under = Builder::bounded(1, required.len() - 1).unwrap();
        assert_eq!(
            under.push(row.clone()).unwrap_err(),
            "Solved table exceeds the result allowance"
        );
        assert!(under.finish().is_err());
        let mut exact = Builder::bounded(1, required.len()).unwrap();
        exact.push(row.clone()).unwrap();
        assert_eq!(exact.finish().unwrap(), required);
    }
}

#[test]
fn a_malformed_header_group_position_or_member_cannot_publish_an_array() {
    let row = value(0);
    let basis = row.basis_ref.as_ref().unwrap();
    let data = frame(&[row.clone(), value(1)]);
    let mut wrong = data.clone();
    wrong[0] ^= 1;
    assert!(Frame::open(wrong).is_err());
    assert!(Frame::open(data[..data.len() - 1].to_vec()).is_err());
    let group = word(&data, 12) * 4;
    assert_eq!(word(&data, group + 12), 2);
    for (offset, n) in [(group + 12, u32::MAX), (group + 20, 0), (group + 20, 2)] {
        let mut wrong = data.clone();
        wrong[offset..offset + 4].copy_from_slice(&n.to_le_bytes());
        let reason = open(wrong).array(basis, &row.kind).unwrap_err();
        if n == 2 {
            assert_eq!(reason, "Unknown result ordinal 2");
        } else {
            assert_eq!(reason, "Invalid solved table");
        }
    }
    let mut wrong = data.clone();
    wrong[52..56].copy_from_slice(&data[44..48]);
    assert_eq!(
        open(wrong).array(basis, &row.kind).unwrap_err(),
        "Array index disagrees with the published value"
    );
}

#[test]
fn the_sort_reads_its_keys_outside_the_requested_page_and_propagates_invalid_text() {
    let bytes = frame(&[value(0), value(1)]);
    let mut query = page();
    query.offset = 2;
    query.sort = Some(Sort {
        column: Column::Id,
        direction: Direction::Ascending,
    });
    assert!(open(bytes.clone()).page(&query).unwrap().rows.is_empty());
    for slot in [32, 92] {
        let mut broken = bytes.clone();
        broken[4 * word(&bytes, slot) + 4] = 255;
        assert_eq!(
            open(broken).page(&query).unwrap_err(),
            "Invalid solved table"
        );
    }
    let mut search = page();
    search.filter.text = "\u{0085}".into();
    assert_eq!(open(bytes).page(&search).unwrap().total, 0);
}

#[test]
fn sorting_a_table_checks_both_off_page_keys_before_writing_any_csv() {
    let mut rows = [value(0), value(1)];
    for index in 0..2 {
        for direction in [Direction::Ascending, Direction::Descending] {
            for (column, field) in [
                (Column::Quantity, 36),
                (Column::SiUnit, 36),
                (Column::SiUnit, 40),
            ] {
                let mut query = page();
                query.offset = 2;
                query.sort = Some(Sort { column, direction });
                let mut bytes = frame(&rows);
                // Why: Interned keys share storage, so change only one row's reference.
                let offset = field + 60 * index;
                bytes[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
                let broken = open(bytes);
                assert_eq!(
                    broken.table(&query, DisplayUnits::Si).unwrap_err(),
                    "Invalid solved table"
                );
                let mut csv = Vec::new();
                assert_eq!(
                    broken
                        .write_csv(&query, DisplayUnits::Si, &mut csv)
                        .unwrap_err(),
                    "Invalid solved table"
                );
                assert!(csv.is_empty());
            }
        }
        for (column, invalid_unit, reason) in [
            (Column::Quantity, false, "Undeclared result kind missing"),
            (Column::SiUnit, false, "Undeclared result kind missing"),
            (
                Column::SiUnit,
                true,
                "Undeclared unit missing for support_reaction_component_v2",
            ),
        ] {
            let mut query = page();
            query.offset = 2;
            query.sort = Some(Sort {
                column,
                direction: Direction::Ascending,
            });
            if invalid_unit {
                rows[index].unit = "missing".to_owned();
            } else {
                rows[index].kind = "missing".to_owned();
            }
            assert_eq!(
                open(frame(&rows))
                    .table(&query, DisplayUnits::Si)
                    .unwrap_err(),
                reason
            );
            rows[index] = value(index);
        }
    }
}

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_installed_kind_set_refuses_an_unreadable_file_a_directory_and_an_unregistered_suffix() {
    let root = std::env::temp_dir().join(format!("result-files-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let folder = Folder(root);
    let root = &folder.0;
    let path = root.join("force.json");
    let absent = fs::read_dir(&path).unwrap_err().to_string();
    assert_eq!(Kinds::discover(&path).unwrap_err(), absent);
    fs::write(&path, [255]).unwrap();
    let malformed = fs::read_to_string(&path).unwrap_err().to_string();
    assert_eq!(Kinds::discover(root).unwrap_err(), malformed);
    let entry = serde_json::to_vec(kinds().get("global_nodal_displacement_y").unwrap()).unwrap();
    fs::write(&path, &entry).unwrap();
    fs::write(root.join(".DS_Store"), "").unwrap();
    assert_eq!(Kinds::discover(root).unwrap().declarations().len(), 1);
    let other = root.join("extra.txt");
    fs::write(&other, b"{}").unwrap();
    assert!(Kinds::discover(root)
        .unwrap_err()
        .starts_with("Unexpected result declaration "));
    fs::remove_file(other).unwrap();
    fs::create_dir(root.join("extra.json")).unwrap();
    assert!(Kinds::discover(root)
        .unwrap_err()
        .starts_with("Unexpected result declaration "));
}
