use super::*;
use crate::reader::{Column, Direction, Filter, Held, Identity, Kinds, Published, Query, Sort};
use std::path::Path;
use std::sync::Arc;

fn declarations() -> Arc<Kinds> {
    Arc::new(Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds")).unwrap())
}

fn frame() -> (Vec<u8>, Arc<Kinds>) {
    let registry = declarations();
    let mut builder = Builder::new(3).unwrap();
    for (i, kind) in [
        "global_nodal_displacement_x",
        "global_nodal_displacement_y",
        "global_nodal_displacement_x",
    ]
    .iter()
    .enumerate()
    {
        let mut row = registry.get(kind).unwrap().example.clone();
        row.entity_ref = format!("Node {i}");
        row.id = format!("Reading {i}");
        row.value = Some(f64::from_bits(0x3fef_763a_451b_74ea + i as u64));
        builder.push(row).unwrap();
    }
    (builder.finish().unwrap(), registry)
}

fn held(bytes: Vec<u8>, registry: Arc<Kinds>) -> Held {
    Held::new(
        Identity {
            solve: "solve".into(),
            state: "state".into(),
            revision: 8,
        },
        Frame::open(bytes).unwrap(),
        registry,
    )
    .unwrap()
}

fn request(offset: usize) -> Query {
    Query {
        offset,
        limit: 1,
        filter: Filter::default(),
        sort: None,
        locate: None,
    }
}

fn copies(bytes: &[u8], bits: u64) -> usize {
    bytes
        .windows(8)
        .filter(|w| *w == bits.to_le_bytes())
        .count()
}

#[test]
fn distinct_value_bits_occur_once_in_the_only_result_allocation() {
    let (bytes, registry) = frame();
    let before = bytes.as_ptr();
    let mut doubled = bytes.clone();
    doubled.extend_from_slice(&bytes);
    let data = held(bytes, registry);
    let single = || {
        assert_eq!(data.frame.data.as_ptr(), before);
        for n in 0..3 {
            let key = 0x3fef_763a_451b_74ea + n;
            assert_eq!(copies(data.frame.bytes(), key), 1);
            assert_eq!(copies(&doubled, key), 2);
        }
    };
    single();
    let page = data.page(&request(1)).unwrap();
    single();
    let array = data
        .array(
            &Basis::new("load_case", "Example"),
            "global_nodal_displacement_x",
        )
        .unwrap();
    single();
    assert_eq!(page.rows[0].ordinal, 1);
    assert_eq!(
        array.entries.iter().map(|r| r.ordinal).collect::<Vec<_>>(),
        [0, 2]
    );
}

#[test]
fn unrelated_inaccessible_values_do_not_affect_pages_or_an_array() {
    let (mut bytes, registry) = frame();
    let invalid = f64::INFINITY.to_le_bytes();
    bytes[HEADER + WIDTH..HEADER + WIDTH + 8].copy_from_slice(&invalid);
    let data = held(bytes, registry);
    assert!(data.page(&request(1)).is_err());
    for i in [0, 2] {
        let result = data.page(&request(i)).unwrap();
        let [Published { ordinal, .. }] = result.rows[..] else {
            panic!("missing page")
        };
        assert_eq!(ordinal, i);
        assert_eq!(result.total, 3);
    }
    let filtered = Query {
        filter: Filter {
            kinds: vec!["global_nodal_displacement_x".into()],
            ..Default::default()
        },
        ..request(0)
    };
    assert_eq!(data.page(&filtered).unwrap().total, 2);
    let mut sorted = Query {
        sort: Some(Sort {
            column: Column::Id,
            direction: Direction::Ascending,
        }),
        ..request(0)
    };
    assert_eq!(data.page(&sorted).unwrap().rows[0].ordinal, 0);
    sorted.sort.as_mut().unwrap().column = Column::Value;
    assert!(data.page(&sorted).is_err());
    let basis = Basis::new("load_case", "Example");
    assert_eq!(
        data.array(&basis, "global_nodal_displacement_x")
            .unwrap()
            .entries
            .len(),
        2
    );
    assert!(data.array(&basis, "global_nodal_displacement_y").is_err());
}

#[test]
fn a_bad_reference_fails_the_read_that_needs_it() {
    let (bytes, registry) = frame();
    for field in [Id, Kind, Unit, Entity, Body, Sources] {
        let mut broken = bytes.clone();
        let at = slot(1, field);
        broken[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
        let table = held(broken, registry.clone());
        assert!(table.page(&request(1)).is_err());
        assert!(table.page(&request(0)).is_ok());
        let ordered = Query {
            sort: Some(Sort {
                column: Column::Id,
                direction: Direction::Ascending,
            }),
            ..request(0)
        };
        assert_eq!(table.page(&ordered).is_err(), matches!(field, Id));
    }
    let mut broken = bytes.clone();
    let at = read_word(&broken, slot(0, Id)).unwrap() as usize * WORD;
    broken[at + WORD] = 0xff;
    assert!(held(broken, registry.clone()).page(&request(0)).is_err());
    let mut broken = bytes;
    broken[at..at + WORD].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(held(broken, registry).page(&request(0)).is_err());
}

#[test]
fn invalid_or_short_frames_and_wrong_array_members_fail() {
    let (bytes, registry) = frame();
    for cut in 0..HEADER {
        assert!(Frame::open(bytes[..cut].to_vec()).is_err());
    }
    let mut wrong = bytes.clone();
    wrong[0] += 1;
    assert!(Frame::open(wrong).is_err());
    for (start, number) in [
        (8, u64::MAX),
        (8, u64::MAX / (WIDTH as u64)),
        (16, 0),
        (16, 157),
        (16, u64::MAX),
    ] {
        let mut wrong = bytes.clone();
        wrong[start..start + 8].copy_from_slice(&number.to_le_bytes());
        assert!(Frame::open(wrong).is_err());
    }
    let index = address(&bytes, 16).unwrap();
    let basis = Basis::new("load_case", "Example");
    let kind = "global_nodal_displacement_x";
    for end in [index + 1, index + 12, index + 17] {
        let data = held(bytes[..end].to_vec(), registry.clone());
        assert!(data.array(&basis, kind).is_err());
    }
    for position in [1, 3, u32::MAX] {
        let mut wrong = bytes.clone();
        wrong[index + 16..index + 20].copy_from_slice(&position.to_le_bytes());
        assert!(held(wrong, registry.clone()).array(&basis, kind).is_err());
    }
}
