thread_local! {
    static STAGES: std::cell::RefCell<Vec<(String, Vec<String>)>> = Default::default();
}

fn observe_stage(stage: &str, findings: &[Diagnostic]) {
    let codes = findings
        .iter()
        .filter(|d| d.severity == "blocking")
        .map(|d| d.code.clone())
        .collect();
    STAGES.with(|s| s.borrow_mut().push((stage.to_string(), codes)));
}

fn observed_formation(result: PreFormation) -> PreFormation {
    match &result {
        PreFormation::Blocked(_, ds) => observe_stage("blocked", ds),
        PreFormation::Formable(_, ds) => observe_stage("formable", ds),
    }
    result
}

pub fn take_stages() -> Vec<(String, Vec<String>)> {
    STAGES.with(|s| s.take())
}
