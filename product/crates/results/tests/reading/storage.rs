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
                (Column::SignConvention, 36),
                (Column::SignConvention, 48),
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
            (
                Column::SignConvention,
                false,
                "Undeclared result kind missing",
            ),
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

#[test]
fn a_directory_omission_cannot_look_like_a_complete_or_empty_array() {
    let source = [value(0), value(1), value(2)];
    let key = source[0].basis_ref.as_ref().unwrap();
    let kind = &source[0].kind;
    let original = frame(&source);
    let group = word(&original, 12) * 4;
    let complete = open(original.clone());
    let expected = complete.array(key, kind).unwrap();
    assert_eq!(
        expected
            .entries
            .iter()
            .map(|r| r.ordinal)
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    for keep in 0..=2 {
        let mut bytes = original.clone();
        bytes[group + 12..group + 16].copy_from_slice(&(keep as u32).to_le_bytes());
        for corrected_length in [false, true] {
            let mut shortened = bytes.clone();
            if corrected_length {
                shortened.truncate(if keep == 0 {
                    group
                } else {
                    group + 16 + keep * 4
                });
                let size = (shortened.len() as u64).to_le_bytes();
                shortened[16..24].copy_from_slice(&size);
            }
            let table = open(shortened);
            assert_eq!(table.page(&page()).unwrap().total, 3);
            assert!(
                table.array(key, kind).is_err(),
                "returned {keep} of 3 with new length {corrected_length}"
            );
        }
    }
}

#[test]
fn malformed_interned_group_labels_cannot_hide_a_matching_group() {
    let row = value(0);
    let key = row.basis_ref.as_ref().unwrap();
    let original = frame(std::slice::from_ref(&row));
    let start = word(&original, 12) * 4;
    for at in [start, start + 4, start + 8] {
        let mut broken = original.clone();
        broken[word(&original, at) * 4 + 4] = 255;
        assert_eq!(
            open(broken).array(key, &row.kind).unwrap_err(),
            "Invalid solved table"
        );
        let mut missing = original.clone();
        missing[at..at + 4].fill(0);
        assert_eq!(
            open(missing).array(key, &row.kind).unwrap_err(),
            "Invalid solved table"
        );
    }
}

#[test]
fn equal_sized_but_repeated_or_misassigned_groups_fail() {
    let first = value(0);
    let mut second = value(1);
    second.basis_ref = Some(Basis::new("load_case", "next"));
    let mut context_only = value(2);
    context_only.basis_ref = None;
    let data = frame(&[first.clone(), second.clone(), context_only]);
    let start = word(&data, 12) * 4;
    let second_group = start + 20;
    let key = second.basis_ref.as_ref().unwrap();
    let kind = &second.kind;
    let valid = open(data.clone());
    assert_eq!(valid.array(key, kind).unwrap().entries[0].ordinal, 1);
    assert_eq!(
        valid
            .array(first.basis_ref.as_ref().unwrap(), kind)
            .unwrap()
            .entries[0]
            .ordinal,
        0
    );
    assert!(valid
        .array(&Basis::new("load_case", "missing"), kind)
        .unwrap()
        .entries
        .is_empty());
    let mut repeated = data.clone();
    repeated.copy_within(start..second_group, second_group);
    assert!(open(repeated).array(key, kind).is_err());
    let mut reversed = data.clone();
    reversed[start..].rotate_left(20);
    assert!(open(reversed).array(key, kind).is_err());
    for (at, n) in [
        (start, 0),
        (start + 16, 1),
        (second_group + 16, 0),
        (second_group + 16, 2),
    ] {
        let mut bad = data.clone();
        bad[at..at + 4].copy_from_slice(&u32::to_le_bytes(n));
        assert!(open(bad).array(key, kind).is_err());
    }
}

#[test]
fn equal_groups_keep_their_order_across_pages_in_both_directions() {
    let mut rows = Vec::new();
    for i in 0..2377 {
        let mut r = value(i);
        r.value = [
            Some(7.),
            Some(-0.),
            Some(-7.),
            Some(0.),
            None,
            Some(13.),
            Some(-13.),
        ][i % 7];
        r.unit = if i % 3 == 1 { "N*m" } else { "N" }.to_owned();
        r.entity_ref = ["B", "C", "A", "C", "A"][i % 5].into();
        rows.push(r);
    }
    let data = table(rows.clone(), ("large", "before", 5));
    for (direction, magnitudes, labels) in [
        (Direction::Ascending, [0., 7., 13.], ["A", "B", "C"]),
        (Direction::Descending, [13., 7., 0.], ["C", "B", "A"]),
    ] {
        let mut amounts = Vec::new();
        for unit in ["N", "N*m"] {
            for x in magnitudes {
                amounts.extend(
                    (0..rows.len()).filter(|&i| {
                        rows[i].unit == unit && rows[i].value.map(f64::abs) == Some(x)
                    }),
                );
            }
        }
        amounts.extend((0..rows.len()).filter(|&i| rows[i].value.is_none()));
        let entities = labels
            .into_iter()
            .flat_map(|key| {
                (0..rows.len())
                    .filter(|&i| rows[i].entity_ref == key)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        for (column, wanted) in [(Column::Value, amounts), (Column::Entity, entities)] {
            assert_eq!(wanted.len(), rows.len());
            for offset in (0..rows.len()).step_by(643) {
                let request = Query {
                    offset,
                    limit: 643,
                    sort: Some(Sort { column, direction }),
                    locate: Some(1142),
                    ..page()
                };
                let answer = data.page(&request).unwrap();
                assert_eq!(answer.total, rows.len());
                assert_eq!(answer.located, wanted.iter().position(|i| *i == 1142));
                let end = rows.len().min(offset + 643);
                assert!(
                    answer
                        .rows
                        .iter()
                        .map(|r| r.ordinal)
                        .eq(wanted[offset..end].iter().copied()),
                    "wrong {column:?} tie order at {offset}, {direction:?}"
                );
            }
        }
    }
}

#[test]
fn a_damaged_label_is_refused_before_ordering_even_outside_the_viewport() {
    let rows: Vec<_> = (0..4000)
        .map(|i| Row {
            id: format!("{i:04}"),
            ..value(i)
        })
        .collect();
    let source = frame(&rows);
    for direction in [Direction::Descending, Direction::Ascending] {
        let request = Query {
            sort: Some(Sort {
                column: Column::Id,
                direction,
            }),
            offset: 3000,
            limit: 1,
            ..page()
        };
        for position in [13, 777, 2000, 0, 1, 3999] {
            let mut wrong = source.clone();
            let start = 32 + 60 * position;
            wrong[start..start + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            let data = open(wrong);
            assert_eq!(data.page(&request).unwrap_err(), "Invalid solved table");
            let mut alone = Query {
                sort: request.sort,
                offset: 1,
                limit: 1,
                ..page()
            };
            alone
                .filter
                .entities
                .push(rows[position].entity_ref.clone());
            assert_eq!(data.page(&alone).unwrap_err(), "Invalid solved table");
            alone.filter.entities[0] = rows[(position + 1) % rows.len()].entity_ref.clone();
            assert_eq!(data.page(&alone).unwrap().total, 1);
        }
    }
}

#[test]
fn a_partial_basis_or_metadata_cannot_disagree_with_a_filter_or_order() {
    let row = value(0);
    let source = frame(std::slice::from_ref(&row));
    let basis = row.basis_ref.as_ref().unwrap();
    for slot in [48, 52, 56, 60, 64, 68, 72] {
        let mut bytes = source.clone();
        bytes[slot..slot + 4].fill(0);
        let stored = open(bytes);
        assert_eq!(stored.page(&page()).unwrap_err(), "Invalid solved table");
        let mut request = page();
        request.offset = 1;
        if slot < 56 {
            request.filter.set = Some(basis.ref_id.clone());
        } else {
            request.filter.station = Some("node".to_owned());
        }
        assert_eq!(stored.page(&request).unwrap_err(), "Invalid solved table");
        let mut request = page();
        request.offset = 1;
        request.filter.text = "support".into();
        assert_eq!(stored.page(&request).unwrap_err(), "Invalid solved table");
        for column in if slot < 56 {
            vec![Column::Case, Column::Set]
        } else {
            vec![
                Column::Component,
                Column::Frame,
                Column::Station,
                Column::Sign,
                Column::Basis,
            ]
        } {
            let mut order = page();
            order.offset = 1;
            order.sort = Some(Sort {
                column,
                direction: Direction::Ascending,
            });
            assert_eq!(stored.page(&order).unwrap_err(), "Invalid solved table");
        }
    }
}

#[test]
fn an_empty_basis_type_is_present_and_matches_the_earlier_case_key() {
    let mut present = value(0);
    present.basis_ref = Some(Basis::new("", "hot"));
    let mut absent = value(1);
    absent.basis_ref = None;
    let held = open(frame(&[present, absent]));
    for (key, index) in [(":hot", 0), ("unstated", 1)] {
        let mut request = page();
        request.filter.case = Some(key.to_owned());
        assert_eq!(ordinals(&held, &request), [index]);
    }
}

#[test]
fn every_admitted_family_is_checked_even_when_no_row_would_be_displayed() {
    let mut declared = std::collections::BTreeMap::new();
    for item in kinds().declarations() {
        let family = item.unit(&item.example.unit).unwrap().family.clone();
        declared
            .entry(family)
            .or_insert_with(|| item.example.clone());
    }
    assert!(declared.len() >= 6);
    let samples: Vec<_> = declared.into_values().collect();
    for row_count in [1, 30, 4000] {
        let mut rows: Vec<_> = (0..row_count).map(|i| samples[i % 6].clone()).collect();
        for invalid_kind in [false, true] {
            let mut row = kinds()
                .get("global_nodal_displacement_x")
                .unwrap()
                .example
                .clone();
            let error = if invalid_kind {
                row.kind = "unlisted_kind".into();
                "Undeclared result kind unlisted_kind"
            } else {
                row.unit = "Pa".into();
                "Undeclared unit Pa for global_nodal_displacement_x"
            };
            rows[row_count / 2] = row;
            let data = open(frame(&rows));
            for direction in [Direction::Ascending, Direction::Descending] {
                let mut request = page();
                request.offset = row_count;
                request.sort = Some(Sort {
                    column: Column::Family,
                    direction,
                });
                assert_eq!(data.page(&request).unwrap_err(), error);
            }
        }
    }
}

#[test]
fn an_unaligned_length_or_a_repeated_directory_key_cannot_shorten_an_array() {
    let mut empty = frame(&[]);
    empty.push(0xaa);
    empty[16..24].copy_from_slice(&25u64.to_le_bytes());
    assert!(Frame::open(empty).is_err());
    let row = value(0);
    let basis = row.basis_ref.as_ref().unwrap();
    let mut data = frame(&[row.clone(), value(1)]);
    let start = word(&data, 12) * 4;
    data[start + 12..start + 16].copy_from_slice(&1u32.to_le_bytes());
    data.truncate(start + 20);
    data.extend_from_within(start..start + 16);
    data.extend_from_slice(&1u32.to_le_bytes());
    let size = data.len() as u64;
    data[16..24].copy_from_slice(&size.to_le_bytes());
    assert_eq!(
        open(data).array(basis, &row.kind).unwrap_err(),
        "Invalid solved table"
    );
}

#[test]
fn an_array_cannot_stop_at_the_first_of_two_equal_decoded_group_keys() {
    for (first, other, size) in [("A", "B", 2), ("CaseA", "CaseB", 1)] {
        let rows: Vec<_> = (0..2 * size)
            .map(|i| Row {
                basis_ref: Some(Basis::new(
                    "load_case",
                    if i < size { first } else { other },
                )),
                ..value(i)
            })
            .collect();
        let basis = rows[0].basis_ref.as_ref().unwrap();
        let kind = &rows[0].kind;
        let original = frame(&rows);
        let groups = word(&original, 12) * 4;
        let second = groups + 16 + 4 * size;
        let label = 4 * word(&original, second + 4) + 4;
        assert_eq!(&original[label..label + other.len()], other.as_bytes());
        let intact = open(original.clone());
        assert_eq!(intact.array(basis, kind).unwrap().entries.len(), size);
        let mut damaged = original.clone();
        damaged[label..label + first.len()].copy_from_slice(first.as_bytes());
        let aliased = open(damaged);
        let mut query = page();
        query.filter.case = Some(format!("load_case:{first}"));
        assert_eq!(
            ordinals(&aliased, &query),
            (0..2 * size).collect::<Vec<_>>()
        );
        assert_eq!(
            aliased.array(basis, kind).unwrap_err(),
            "Invalid solved table"
        );
    }
}

#[test]
fn a_matching_group_cannot_mask_invalid_trailing_keys_or_an_unindexed_partial_basis() {
    let mut items = [value(0), value(1)];
    items[1].basis_ref = Some(Basis::new("other", "other-case"));
    items[1].kind = "global_nodal_rotation_x".to_owned();
    items[1].unit = "rad".to_owned();
    let original = frame(&items);
    let start = 4 * word(&original, 12) + 20;
    let lookup = |data| {
        open(data)
            .array(items[0].basis_ref.as_ref().unwrap(), &items[0].kind)
            .unwrap_err()
    };
    for (key, slot) in [(0, 48), (4, 52), (8, 36)] {
        let mut damaged = original.clone();
        damaged[4 * word(&original, start + key) + 4] = 255;
        assert_eq!(lookup(damaged), "Invalid solved table");
        let mut missing = original.clone();
        missing[start + key..start + key + 4].fill(255);
        missing[60 + slot..64 + slot].fill(255);
        assert_eq!(lookup(missing), "Invalid solved table");
    }
    let mut partial = items[1].clone();
    partial.basis_ref = None;
    let mut unindexed = frame(&[items[0].clone(), partial]);
    let old = unindexed.clone();
    unindexed[112..116].copy_from_slice(&old[52..56]);
    assert_eq!(lookup(unindexed), "Invalid solved table");
}

#[test]
fn a_sign_order_checks_off_page_combination_metadata_before_writing() {
    let mut row = value(0);
    row.basis_ref = Some(Basis::new("combination", "A"));
    let source = frame(&[value(1), row]);
    let request = Query {
        sort: Some(Sort {
            column: Column::SignConvention,
            direction: Direction::Ascending,
        }),
        offset: 2,
        ..page()
    };
    for (slot, bad) in [
        (48, 0),
        (52, 0),
        (56, 0),
        (60, 0),
        (64, 0),
        (68, 0),
        (72, 0),
        (68, u32::MAX),
        (72, u32::MAX),
    ] {
        let mut bytes = source.clone();
        bytes[60 + slot..64 + slot].copy_from_slice(&bad.to_le_bytes());
        let table = open(bytes);
        assert_eq!(table.page(&request).unwrap_err(), "Invalid solved table");
        let mut output = Vec::new();
        assert_eq!(
            table
                .write_csv(&request, DisplayUnits::Stored, &mut output)
                .unwrap_err(),
            "Invalid solved table"
        );
        assert!(output.is_empty());
    }
}
