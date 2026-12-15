"""Prove that source inclusion cannot stand in for a declared dependency."""
import json
from pathlib import Path
import subprocess

import pytest

from product.checks import departures, order, rust_inputs, structure, workspace


@pytest.fixture
def product(tmp_path):
    root = tmp_path / "with spaces" / "product"
    root.mkdir(parents=True)
    (root / "Cargo.toml").write_text('[workspace]\nresolver="3"\nmembers=["crates/*"]\n')
    for name in ("kernel", "loads"):
        unit = root / "crates" / name
        (unit / "src").mkdir(parents=True)
        (unit / "Cargo.toml").write_text(f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2024"\n')
        (unit / "src/lib.rs").write_text("pub const VALUE: i32 = 1;\n")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True)
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    return root


def test_closed_joint_permission_is_history_only():
    root = Path(__file__).resolve().parents[2]
    text = structure.source(root)
    current = departures.parse(text)
    key = ("D-8", "DEL-03-09")
    assert current[key].state == "closed"
    previous = departures.parse(structure.source(root, "ee99bb2ec35e2d5143e38e663d7dbb2fa2f9022b"), base=True)
    assert previous[key].state == "planned"
    with pytest.raises(ValueError, match="one owner"):
        order.roots({}, [previous[key]])
    assert not departures.check({key: previous[key]}, {key: current[key]}, set())
    with pytest.raises(ValueError, match="revived"):
        departures.check({key: current[key]}, {key: previous[key]}, set())
    row = next(line for line in text.splitlines() if line.startswith("| D-8 |"))
    live = '{"unit":"product/crates/loads","paths":["product/one.rs"],"owners":"product/map.json"}'
    with pytest.raises(ValueError, match="cannot be activated"):
        departures.parse(text.replace(row, row.replace("| closed |", f"| {live} |")))


@pytest.mark.parametrize("manifest, reason", [
    ('[lib]\npath="../loads/src/lib.rs"\n', "outside its root"),
    ('[lib]\nproc-macro=true\n', "source generator"),
    ('', "source generator"),
])
def test_foreign_manifest_target_and_generators(product, manifest, reason):
    workspace.native_graph(product)
    unit = product / "crates/kernel"
    if not manifest:
        (unit / "build.rs").write_text("fn main() {}\n")
    with (unit / "Cargo.toml").open("a") as stream:
        stream.write(manifest)
    with pytest.raises(ValueError, match=reason):
        workspace.native_graph(product)


@pytest.mark.parametrize("source", [
    '#[cfg(any())]\n#[path = "../../loads/src/lib.rs"] mod foreign;',
    '#[cfg_attr(test, path = "../../loads/src/lib.rs")] mod foreign;',
    'include!("../../loads/src/lib.rs");',
    'load!(path = "../../loads/src/lib.rs");',
    'use ::{std::include};',
    '#[cfg(test)] #[path = "../"] mod up { #[path = "../loads/src/lib.rs"] pub mod foreign; }',
    '#[path = "helper.inc"] mod helper;',
    'mod inline { #[path = "../loads/src/lib.rs"] pub mod foreign; }',
    '#[path /* module */ = "../../loads/src/lib.rs"] mod foreign;',
    '#[cfg_attr(test, path /* module */ = "../../loads/src/lib.rs")] mod foreign;',
    'macro_rules! splice { () => { include /* module */ ! ("../../loads/src/lib.rs"); } }',
    'use std::include as splice; splice!("../../loads/src/lib.rs");',
    'std::include!(concat!("../", "../loads/src/lib.rs"));',
    'macro_rules! add { () => { #[path = "../../loads/src/lib.rs"] mod foreign; } }',
])
def test_inactive_and_test_source_paths(product, source):
    file = product / "crates/kernel/tests/consumer.rs"
    file.parent.mkdir()
    file.write_text('#[path = "../src/lib.rs"] mod local;\nconst _: &str = include_str!("../../loads/src/lib.rs");'
                    'fn show(p: &str) { let _ = format!("{path}", path = p); }')
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    graph = workspace.native_graph(product)
    rust_inputs.sources(product, graph)
    file.write_text(source)
    with pytest.raises(ValueError, match="path|include!"):
        rust_inputs.sources(product, graph)


def test_shared_test_support_needs_the_dependency(product):
    shared = product / "crates/loads/tests/support"
    shared.mkdir(parents=True)
    (shared / "corpus.rs").write_text("")
    file = product / "crates/kernel/src/lib.rs"
    file.write_text('#[cfg(test)]\n#[path = "../../loads/tests/support/corpus.rs"] mod corpus;')
    graph = workspace.native_graph(product)
    with pytest.raises(ValueError, match="module path"):
        rust_inputs.sources(product, graph)
    graph["crates/kernel"].add("crates/loads")
    rust_inputs.sources(product, graph)


def detached_example(product):
    path = product / "crates/kernel/tests/vocabularies/library.rs"
    path.parent.mkdir(parents=True)
    path.write_text("#[test] fn check_library() {}")
    record = structure.source(Path(__file__).resolve().parents[2])
    row = next(line for line in record.splitlines() if line.startswith("| D-9 ") and "| DEL-06-03 " in line)
    live = json.dumps({"paths": ["product/crates/kernel/tests/vocabularies/library.rs"]})
    text = record.replace(row, row.rsplit("|", 2)[0] + f"| {live} |")
    file = product.parent / structure.RECORD
    file.parent.mkdir()
    file.write_text(text)
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    return path


@pytest.mark.parametrize("feature", ["", 'required-features = ["special"]'])
def test_detached_test_never_becomes_a_cargo_target(product, feature):
    detached_example(product)
    with (product / "crates/kernel/Cargo.toml").open("a") as file:
        file.write(f'\n[features]\nspecial = []\n[[test]]\nname="extra"\npath="tests/vocabularies/library.rs"\n{feature}\n')
    with pytest.raises(ValueError, match="detached test is a Cargo target"):
        workspace.native_graph(product)


@pytest.mark.parametrize("guard", ['feature = "special"', "any()", "test"])
def test_inactive_module_cannot_pull_in_a_detached_vocabulary(product, guard):
    path = detached_example(product)
    source = product / "crates/kernel/src/lib.rs"
    with (product / "crates/kernel/Cargo.toml").open("a") as file:
        file.write("\n[features]\nspecial = []\n")
    graph = workspace.native_graph(product)
    rust_inputs.sources(product, graph)
    source.write_text(f'#[cfg({guard})]\n#[path="../tests/vocabularies/./library.rs"] mod other;')
    with pytest.raises(ValueError, match="detached test"):
        rust_inputs.sources(product, graph)
    source.write_text(f'#[cfg({guard})]\n#[path="../tests/vocabularies/mod.rs"] mod vocabulary;')
    path.with_name("mod.rs").write_text("mod library;")
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    with pytest.raises(ValueError, match="detached test"):
        rust_inputs.sources(product, graph)


@pytest.mark.parametrize("attribute", ["", "#[cfg(test)]"])
def test_detached_vocabulary_cannot_be_compiled_even_in_a_local_test(product, tmp_path, attribute):
    graph = workspace.native_graph(product)
    unit = product / "crates/kernel"
    path = detached_example(product)
    target = tmp_path / "objects"
    detached = order.detached(product.parent)
    assert path.resolve() in detached
    for code in ("", f'{attribute}\n#[path="../tests/vocabularies/library.rs"] mod vocabulary;'):
        (unit / "src/lib.rs").write_text(code)
        output = subprocess.check_output(
            ["cargo", "build", "--offline", "--locked", "--workspace", "--all-targets",
             "--message-format=json-render-diagnostics", "--target-dir", target], cwd=product)
        if code:
            with pytest.raises(ValueError, match="detached test reached the compiler"):
                rust_inputs.compiled(product, target, graph, output, detached=detached)
        else:
            rust_inputs.compiled(product, target, graph, output, detached=detached)


def test_production_inputs_and_test_data(product, tmp_path):
    graph = workspace.native_graph(product)
    source = product / "crates/kernel/src/lib.rs"
    target = tmp_path / "objects"

    def build():
        return subprocess.check_output(
            ["cargo", "build", "--offline", "--locked", "--workspace", "--all-targets",
             "--message-format=json-render-diagnostics", "--target-dir", target], cwd=product)

    source.write_text('#[cfg(test)] const _: &str = include_str!("../../loads/src/lib.rs");')
    output = build()
    rust_inputs.compiled(product, target, graph, output)
    with pytest.raises(ValueError, match="artifact inventory"):
        rust_inputs.compiled(product, target, graph, b"")
    for file in (target / "debug/deps").glob("kernel-*.d"):
        file.unlink()
    with pytest.raises(ValueError, match="Missing compiler inputs"):
        rust_inputs.compiled(product, target, graph, output)
    for code in ('const _: &str = include_str!("../../loads/src/lib.rs");',
                 '#[path = "../../loads/src/lib.rs"] pub mod foreign;'):
        source.write_text(code)
        output = build()
        assert workspace.native_graph(product) == graph
        with pytest.raises(ValueError, match="foreign compiler input"):
            rust_inputs.compiled(product, target, graph, output)


def test_app_can_build_but_cannot_export_a_procedural_macro(product):
    (product / "crates/kernel").rename(product / "app")
    manifest = product / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace('["crates/*"]', '["crates/*","app"]'))
    (product / "app/build.rs").write_text("fn main() {}")
    workspace.native_graph(product)
    with (product / "app/Cargo.toml").open("a") as stream:
        stream.write("[lib]\nproc-macro=true\n")
    with pytest.raises(ValueError, match="unsupported source generator"):
        workspace.native_graph(product)

def test_shared_root_is_rejected():
    record = structure.source(Path(__file__).resolve().parents[2])
    parts, _ = structure.parse(record)
    assert parts["MOD-03"].path != parts["MOD-05"].path
    shared = record.replace("`product/crates/loads/`", "`product/crates/solver-kernel/`")
    with pytest.raises(ValueError, match="shared root"):
        structure.parse(shared)


def test_directory_link_cannot_import_foreign_test_code(product):
    linked = product / "crates/kernel/src/inner"
    other = product / "crates/loads/src/inner"
    other.mkdir()
    (other / "mod.rs").write_text("pub const VALUE: i32 = 42;")
    linked.symlink_to("../../loads/src/inner", target_is_directory=True)
    (linked.parent / "lib.rs").write_text(
        '#[cfg(test)] mod inner;\n#[test] fn reads() { assert_eq!(inner::VALUE,42); }')
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    graph = workspace.native_graph(product)
    assert not graph["crates/kernel"]
    subprocess.run(["cargo", "test", "--offline", "--locked", "-p", "kernel"], cwd=product, check=True)
    with pytest.raises(ValueError, match="linked native input"):
        rust_inputs.sources(product, graph)


@pytest.mark.parametrize("internal", [True, False])
def test_app_assets_are_bound_to_its_own_build_output(product, tmp_path, internal):
    app = product / "app"
    (product / "crates/kernel").rename(app)
    manifest = product / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace('["crates/*"]', '["crates/*","app"]'))
    (app / "build.rs").write_text(
        'fn main(){let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());'
        'std::fs::write(dir.join("page.html"), "hello").unwrap();}')
    (app / "src/lib.rs").write_text('pub const PAGE:&[u8] = include_bytes!(concat!(env!("OUT_DIR"),"/page.html"));')
    graph = workspace.native_graph(product)
    target = (product.parent if internal else tmp_path) / "build"
    output = subprocess.check_output(
        ["cargo", "build", "--offline", "--locked", "--workspace", "--all-targets",
         "--message-format=json-render-diagnostics", "--target-dir", target], cwd=product)
    rust_inputs.compiled(product, target, graph, output)
    messages = [json.loads(line) for line in output.splitlines()]
    script, = [m for m in messages if m["reason"] == "build-script-executed"]
    script["package_id"] = "different-package"
    with pytest.raises(ValueError, match="foreign compiler input"):
        rust_inputs.compiled(product, target, graph, "\n".join(map(json.dumps, messages)).encode())


@pytest.mark.parametrize("definition", [
    'macro_rules! load { ($a:meta) => { #[$a] pub mod foreign; }; } load!(path = "../../loads/src/lib.rs");',
    'macro_rules! m { ($($t:tt)*) => { #[$($t)*] mod foreign; } } m!(path = "../../loads/src/lib.rs");',
    'macro_rules! m { ($a:ident, $p:literal) => { #[$a = $p] mod foreign; } } m!(path, "../../loads/src/lib.rs");',
    'macro_rules! m { ($m:ident) => { mod foreign { $m!("../../loads/src/lib.rs"); } } } m!(include);',
])
def test_macro_cannot_compile_another_units_source(product, tmp_path, definition):
    test = product / "crates/kernel/tests/consumer.rs"
    test.parent.mkdir()
    test.write_text(definition + '\n#[test] fn check() { assert_eq!(foreign::VALUE, 1); }')
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    graph = workspace.native_graph(product)
    assert not graph["crates/kernel"]
    target = tmp_path / "objects"
    output = subprocess.check_output(
        ["cargo", "build", "--offline", "--locked", "--workspace", "--all-targets",
         "--message-format=json-render-diagnostics", "--target-dir", target], cwd=product)
    subprocess.run(["cargo", "test", "--offline", "--locked", "-p", "kernel", "--test", "consumer",
                    "--target-dir", target], cwd=product, check=True)
    with pytest.raises(ValueError, match="foreign compiler input in test"):
        rust_inputs.compiled(product, target, graph, output)
    report, = (target / "debug/deps").glob("consumer-*.d")
    report.unlink()
    with pytest.raises(ValueError, match="Missing compiler inputs"):
        rust_inputs.compiled(product, target, graph, output)
    with pytest.raises(ValueError, match="indirect"):
        rust_inputs.sources(product, graph)
    test.write_text('#[cfg(any())]\nmod hidden { ' + definition + ' }')
    with pytest.raises(ValueError, match="indirect"):
        rust_inputs.sources(product, graph)


def test_test_input_evidence_belongs_to_the_compiled_target(product):
    owner = product / "crates/kernel"
    graph = workspace.native_graph(product)
    file = owner / "src/lib.rs"
    other = product / "crates/loads/src/lib.rs"
    literal = 'include_str!("../../loads/src/lib.rs")'
    file.write_text(f'const INPUT: &str = {literal};')
    rust_inputs._test_inputs(product, owner, graph, [file, other])
    for lookalike in [f'// {literal}', f'const X:&str = r#"{literal}"#;']:
        file.write_text(lookalike)
        with pytest.raises(ValueError, match="foreign compiler input in test"):
            rust_inputs._test_inputs(product, owner, graph, [file, other])


@pytest.mark.parametrize("nested", [False, True])
def test_a_feature_macro_cannot_execute_a_detached_test(product, tmp_path, nested):
    from product.checks.assurance_run import Commands, Suite
    from tools.ci import crate_check

    detached = detached_example(product)
    unit = product / "crates/kernel"
    target = unit / ("tests/item.rs" if nested else "tests/vocabularies/main.rs")
    body = "mod vocabularies { mod library; }" if nested else "mod library;"
    target.write_text('macro_rules! emit { ($($t:tt)*) => { $($t)* }; }\n'
                      f'#[cfg(feature="extra")] emit!({body});\n')
    with (unit / "Cargo.toml").open("a") as file:
        file.write(f'\n[features]\nextra = []\n[[test]]\nname="feature"\npath="{target.relative_to(unit)}"\n'
                   'required-features = ["extra"]\n')
    subprocess.run(["git", "add", "."], cwd=product, check=True)
    graph = workspace.native_graph(product)
    rust_inputs.sources(product, graph)
    blocked = order.detached(product.parent)
    assert detached.resolve() in blocked
    commands = workspace.cargo_tests(product, "crates/kernel", all_features=True)
    for i, argv in enumerate(commands[1:]):
        with pytest.raises(ValueError, match="detached test reached the compiler"):
            crate_check.check_features(product, tmp_path / f"build-{i}", argv, blocked)
    suite = Suite(product, Commands(), True, {"crates/kernel"}, set(), detached=blocked)
    with pytest.raises(ValueError, match="detached test reached the compiler"):
        suite.execute(product, commands[-1], "clean")
