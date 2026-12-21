#[cfg(feature = "native-smoke")]
#[path = "support/attributes.rs"]
mod attributes;
#[path = "support/engineering.rs"]
mod engineering;
#[path = "support/operations.rs"]
mod operations;
#[path = "support/prepared.rs"]
mod prepared;
mod support;
use support::{Client, desktop, packet};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advertised_operations_reach_the_held_model_via_engine() {
    let names = operations::exercise().await;
    println!("Exercised {} installed operations", names.len());
}
