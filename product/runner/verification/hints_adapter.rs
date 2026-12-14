fn check_adapter(label: &str, raw: &Value, mode: PreviewSolverMode) {
    println!("PAIR {label} {} {raw}", mode.as_str());
    let owned = match Owned::actual(raw, mode) {
        Ok(owned) => owned,
        Err(reason) => return println!("INPUT {reason}"),
    };
    let limits = exact::Limits { operations: PHYSICS_SOURCE_WORK_LIMIT, ..Default::default() };
    let _ = count::take_row_paths();
    match solve_ordinary(owned.input(), limits, ForceScale::UNSCALED) {
        Err(reason) => println!("DECLINE {reason:?}"),
        Ok(mut selected) => {
            println!("SELECT {:?} {:?} {:?}", selected.summary(), selected.retained().ratios(),
                     selected.retained().projections());
            let replay = selected.replay_against(owned.input());
            println!("REPLAY {replay:?} {:?}", selected.summary());
        }
    }
    println!("PATHS {:?}", count::take_row_paths());
}
