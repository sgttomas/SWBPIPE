"""Prove that source inclusion cannot stand in for a declared dependency."""
from pathlib import Path
import subprocess

import pytest

from product.checks import departures, rust_inputs, structure, workspace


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
    'std::include!(concat!("../", "../loads/src/lib.rs"));',
    'macro_rules! add { () => { #[path = "../../loads/src/lib.rs"] mod foreign; } }',
])
def test_inactive_and_test_source_paths(product, source):
    file = product / "crates/kernel/tests/consumer.rs"
    file.parent.mkdir()
    file.write_text('#[path = "../src/lib.rs"] mod local;\nconst _: &str = include_str!("../../loads/src/lib.rs");')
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
