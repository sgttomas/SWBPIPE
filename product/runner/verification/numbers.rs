use open_pipe_stress_canonical_json::binary64::canonical_json_binary64_v1_text;
use std::io::{self, BufRead};

#[cfg(engineering)]
fn record(input: &str) -> serde_json::Value {
    use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
    let stored = Canonical::parse(input).unwrap();
    assert_eq!(Canonical::parse(stored.text()).unwrap(), stored);
    let restored = open_pipe_stress_canonical_json::records::replay_request(&stored).unwrap();
    let transport = restored.to_string();
    assert_eq!(Canonical::parse(&transport).unwrap(), stored);
    serde_json::json!([stored.text(), stored.sha256(), transport])
}

#[cfg(not(engineering))]
fn record(_: &str) -> serde_json::Value {
    serde_json::Value::Null
}

fn main() {
    for line in io::stdin().lock().lines() {
        let input = line.unwrap();
        let receipt = canonical_json_binary64_v1_text(&input);
        println!("{}", serde_json::json!([receipt, record(&input)]));
    }
}
