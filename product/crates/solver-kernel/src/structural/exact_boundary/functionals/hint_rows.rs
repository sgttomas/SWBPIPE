use super::{build_hints, AttemptBudget, Error, HintRule, Limits, WorkReport};

const STATIONS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn rule(nodal_start: usize) -> HintRule<'static> {
    HintRule::MemberRows {
        nodal_start,
        stations: &STATIONS,
    }
}

#[test]
fn member_candidates_stop_at_the_first_nodal_row() {
    let mut expected = Vec::new();
    for base in [0, 42] {
        expected.extend([None; 12]);
        for _ in STATIONS {
            expected.extend((base..base + 6).map(Some));
        }
    }
    expected.extend([None; 18]);
    let mut budget = AttemptBudget::new(Limits::default());
    let actual = build_hints(rule(84), 102, &mut budget.work).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(budget.report().charged, 204);
    assert_eq!(rule(12).hint(12), None);
    assert_eq!(rule(13).hint(12), Some(0));
}

#[test]
fn hint_reservation_is_all_or_nothing_even_without_candidates() {
    let mut budget = AttemptBudget::new(Limits {
        operations: 3,
        ..Limits::default()
    });
    assert_eq!(build_hints(rule(0), 1, &mut budget.work).unwrap(), [None]);
    assert_eq!(
        build_hints(rule(0), 1, &mut budget.work),
        Err(Error::Budget)
    );
    assert_eq!(budget.report(), WorkReport::new(2, 2, 3));
}

#[test]
fn an_end_row_too_large_for_a_hint_is_not_truncated() {
    let member = (u32::MAX as usize / 42 + 1) * 42;
    assert_eq!(rule(usize::MAX).hint(member + 12), None);
}
