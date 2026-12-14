fn rows() -> Vec<FunctionalDescriptor> {
    let (_, fixture, _) = hinted_fixture();
    let mut rows = Vec::new();
    for name in ["a", "b"] {
        for end in [MemberEnd::I, MemberEnd::J] {
            for row in 0..6 {
                let mut d = fixture[row].clone();
                d.key.quantity = FunctionalQuantity::MemberEnd {
                    member: name.into(), end, row: row as u8,
                };
                rows.push(d);
            }
        }
        for station in STATIONS {
            for component in 0..6 {
                let mut d = fixture[10 + component].clone();
                d.key.quantity = FunctionalQuantity::MemberSection {
                    member: name.into(), station_bits: station.to_bits(), component: component as u8,
                };
                rows.push(d);
            }
        }
    }
    for i in 0..18 {
        let mut d = fixture[0].clone();
        d.key.quantity = FunctionalQuantity::DeclaredAffine { label: i.to_string() };
        d.key.convention = FunctionalConvention::DeclaredAffine;
        rows.push(d);
    }
    rows
}

fn exercise(mode: &str, b: &mut AttemptBudget, plan: Option<HintRule>, current: Option<HintRule>) -> Result<(), Error> {
    let (s, _, _) = hinted_fixture();
    let _ = count::take_row_paths();
    let system = s.system();
    let mut ds = if mode == "empty" { vec![] } else { rows() };
    if mode == "mismatch" {
        ds[12].terms[0].products[0][0] += 1.0;
    }
    let c = Context::prepare_with_budget(&system, ID, s.basis(), &s.congruence, b).result?;
    let r = c.solve_with_budget(b).result?;
    let p = match plan {
        Some(rule) => FunctionalPlan::new_with_hints(&c, &ds, rule, b),
        None => FunctionalPlan::new(&c, &ds, b),
    }.result?;
    println!("PLAN {:?}", b.report());
    let set = r.evaluate_functionals(&p, b).result?;
    let leaves = (0..s.dofs()).flat_map(|i| [Quantity::Displacement, Quantity::Reaction].map(|q| (q, i)))
        .map(|(q, i)| r.project_with_budget(q, i, 1e-9, b).result).collect::<Result<Vec<_>, _>>()?;
    let projections = (0..set.len()).map(|i| set.project(i, 1e-9, b).result).collect::<Result<Vec<_>, _>>()?;
    let retained = set.retain(&[], &leaves, &projections, b).result?;
    println!("VALUES {:?} {:?}", retained.ratios(), retained.projections());
    if mode == "order" {
        ds.swap(0, 1);
    }
    let id = if mode == "source" { "different" } else { ID };
    let replay = retained.replay_against(&system, id, s.basis(), &s.congruence, &ds, current, &[], 1e-9, b).result?;
    assert_eq!(replay.functionals(), ds.len());
    let paths = count::take_row_paths();
    println!("PATHS {paths:?}");
    if !ds.is_empty() {
        assert_eq!(paths.len(), 2);
        for path in &paths {
            assert_eq!(path.len(), 102);
            let shortcut = !matches!(mode, "none" | "absent" | "mismatch");
            assert_eq!(path[12] == count::RowPath::Negated, shortcut);
        }
    }
    println!("REPLAY {:?}", b.report());
    assert_eq!(set.ratios(), r.evaluate_functionals_long(&p, b).result?.ratios());
    Ok(())
}

#[test]
fn hint_probe() {
    let mode = std::env::var("SCENARIO").unwrap();
    let operations = std::env::var("CAP").unwrap().parse().unwrap();
    let mut b = AttemptBudget::new(Limits { operations, ..Default::default() });
    let boundary = if mode == "absent" { 0 } else { 84 };
    let replay = if mode == "current" { 83 } else { boundary };
    let present = mode != "none";
    let first = rule(boundary);
    let second = rule(replay);
    let result = exercise(&mode, &mut b, present.then_some(first), present.then_some(second));
    println!("END {:?} {:?} {result:?}", b.stage(), b.report());
}
