//! The assistant host keeps the provider key, carries the connection to the provider and limits what a harness can reach.
#[cfg(target_os = "macos")]
mod embedded_agent {
    mod keychain_native;
    mod loopback;
    mod process_scope;
    mod provider_store;
    mod relay_policy;
    mod sandbox;
}
