fn main() {
    // Why: A new expansion module has no compiler dependency until discovery runs again.
    println!("cargo:rerun-if-changed=src/editor/expansion");
}
