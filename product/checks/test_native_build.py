"""Adverse trials for browser bindings, moved units and packaged window assets."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from product.checks import native_build as build, window_assets


def put(file, data):
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(data if isinstance(data, bytes) else data.encode())


def metadata(product):
    packages, nodes = [], []
    for name, dependencies in {
        build.EDITOR: [], build.PLAN: [], "app": [build.EDITOR, build.PLAN],
        "runner": ["app"], "adapter": ["runner"], "helper": [],
    }.items():
        packages.append({"id": name, "name": name, "manifest_path": str(product / name / "Cargo.toml"),
                         "dependencies": [], "targets": [{"crate_types": ["lib"]}], "features": {}})
        nodes.append({"id": name, "dependencies": dependencies, "deps": []})
    return {"packages": packages, "workspace_members": [p["id"] for p in packages], "resolve": {"nodes": nodes}}


@pytest.fixture
def product(tmp_path):
    root = tmp_path / "product"
    for unit in metadata(root)["workspace_members"]:
        put(root / unit / "Cargo.toml", "[package]\nname='fixture'\n")
    return root


def check(product, data=None):
    return build.build_units(product.parent, "HEAD", product, data or metadata(product), metadata(product))


@pytest.mark.parametrize("unit", [build.EDITOR, build.PLAN])
@pytest.mark.parametrize("entry,reason", [
    ("[features]\nwasm=[]", "wasm feature"),
    ("[lib]\ncrate-type=['rlib','cdylib']", "cdylib"),
    ("[dependencies]\nwasm-bindgen='1'", "wasm-bindgen"),
    ("[dev-dependencies]\nalias={package='wasm-bindgen',version='1'}", "wasm-bindgen"),
    ("[target.'cfg(unix)'.build-dependencies]\nwasm-bindgen='1'", "wasm-bindgen"),
])
def test_the_two_libraries_have_no_browser_build(product, unit, entry, reason):
    assert check(product) == {}
    put(product / unit / "Cargo.toml", entry)
    with pytest.raises(ValueError, match=reason):
        check(product)


@pytest.mark.parametrize("entry", [
    "mod wasm_api {}",
    "pub mod wasm_api;",
    "#[wasm_bindgen]\npub fn renamed() {}",
    '#[cfg_attr(feature="renamed", wasm_bindgen::prelude::wasm_bindgen)]\npub fn export() {}',
    '#![crate_type = "cdylib"]',
])
def test_browser_exports_in_nested_sources(product, entry):
    put(product / build.PLAN / "src/other/module.rs", entry)
    with pytest.raises(ValueError, match="browser export"):
        check(product)


def test_inherited_and_installed_bindings_are_checked(product):
    data = metadata(product)
    data["packages"][0]["dependencies"].append({"name": "wasm-bindgen", "rename": "hidden"})
    with pytest.raises(ValueError, match="wasm-bindgen"):
        check(product, data)
    data = metadata(product)
    data["packages"].append({"id": "dep", "name": "wasm-bindgen", "manifest_path": str(product.parent / "external/Cargo.toml")})
    data["resolve"]["nodes"].append({"id": "dep", "dependencies": []})
    data["resolve"]["nodes"][0]["dependencies"].append("dep")
    with pytest.raises(ValueError, match="wasm-bindgen"):
        check(product, data)
    data = metadata(product)
    data["workspace_members"].append("unobserved")
    with pytest.raises(ValueError, match="Incomplete"):
        check(product, data)


def test_local_consumers_include_target_gated_rust_and_indirect_window_imports(product):
    put(product / "extra/Cargo.toml", "[target.'cfg(windows)'.dependencies]\nnative={path='../app'}")
    put(product / "extra/build.rs", 'fn build() { command.arg("wasm32v1-none"); }')
    with pytest.raises(ValueError, match="consumer"):
        check(product)
    (product / "extra/build.rs").unlink()
    put(product / "app/package.json", '{"name":"@local/host"}')
    put(product / "client/package.json", '{"name":"client","dependencies":{"@local/host":"*"}}')
    put(product / "panel/package.json", '{"name":"panel","devDependencies":{"client":"*"},"scripts":{"build":"wasm-pack build"}}')
    with pytest.raises(ValueError, match="panel: native unit or consumer"):
        check(product)


@pytest.mark.parametrize("section", ["", "[dev-dependencies]", "[build-dependencies]",
                                      "[target.'cfg(windows)'.dependencies]"])
def test_a_binding_before_a_native_dependency_cannot_hide_it(product, monkeypatch, section):
    monkeypatch.setattr(build, "original", lambda *args: None)
    put(product / "extra/Cargo.toml",
        f"[dependencies]\nwasm-bindgen='1'\n{section}\nnative={{path='../app'}}")
    with pytest.raises(ValueError, match="extra: native unit or consumer"):
        check(product)


@pytest.mark.parametrize("predicate", ['target_arch = "wasm32"', 'target_family = "wasm"'])
def test_web_target_specific_dependencies_are_checked_transitively(product, predicate):
    target = f"cfg({predicate})"
    put(product / build.EDITOR / "Cargo.toml", f"[target.'{target}'.dependencies]\njs-sys='1'")
    browser = metadata(product)
    for name, dependencies in [("js-sys", ["wasm-bindgen"]), ("wasm-bindgen", [])]:
        browser["packages"].append({"id": name, "name": name,
                                    "manifest_path": str(product.parent / name / "Cargo.toml")})
        browser["resolve"]["nodes"].append({"id": name, "dependencies": dependencies, "deps": []})
    node = browser["resolve"]["nodes"][0]
    node["deps"].append({"pkg": "js-sys", "dep_kinds": [{"target": target}]})
    node["dependencies"].append("js-sys")
    with pytest.raises(ValueError, match="wasm-bindgen"):
        build.build_units(product.parent, "HEAD", product, metadata(product), browser)
    node["deps"][0]["dep_kinds"][0]["target"] = None
    assert build.build_units(product.parent, "HEAD", product, metadata(product), browser) == {}
    browser["workspace_members"].remove(build.EDITOR)
    with pytest.raises(ValueError, match="workspace members"):
        build.build_units(product.parent, "HEAD", product, metadata(product), browser)


@pytest.mark.parametrize("name,request_feature", [
    ("wasm-bindgen", "dep:wasm-bindgen"),
    ("browser-binding", "dep:browser-binding"),
    ("binding", "binding/std"),
])
def test_an_unconditional_dependency_can_enable_a_browser_binding_by_feature(product, name, request_feature):
    browser = metadata(product)
    browser["packages"].extend([
        {"id": "random", "name": "getrandom", "manifest_path": str(product.parent / "random/Cargo.toml"),
         "features": {"wasm_js": [request_feature], "std": [name + "?/std"]}},
        {"id": "binding", "name": "wasm-bindgen", "manifest_path": str(product.parent / "binding/Cargo.toml")},
    ])
    nodes = browser["resolve"]["nodes"]
    nodes[0].update(dependencies=["random"], deps=[{"pkg": "random", "dep_kinds": [{"target": None}]}])
    provider = {"id": "random", "features": ["wasm_js"], "dependencies": ["binding"],
                "deps": [{"name": name.replace("-", "_"), "pkg": "binding"}]}
    nodes.extend([provider, {"id": "binding", "dependencies": [], "deps": []}])
    with pytest.raises(ValueError, match="wasm-bindgen"):
        build.build_units(product.parent, "HEAD", product, metadata(product), browser)
    provider["features"] = ["std"]
    assert build.build_units(product.parent, "HEAD", product, metadata(product), browser) == {}
    provider["features"] = ["wasm_js"]
    provider.update(dependencies=[], deps=[])
    assert build.build_units(product.parent, "HEAD", product, metadata(product), browser) == {}


@pytest.mark.parametrize("forward,library", [(False, "adapter"), (True, "adapter"), (False, "other_lib")])
@pytest.mark.parametrize("gate_adapter", [True, False])
@pytest.mark.parametrize("feature", ["dep:adapter", "adapter/std"])
def test_feature_forwarding_uses_the_resolved_libraries_and_packages(tmp_path, forward, library, gate_adapter, feature):
    root = tmp_path / "product"

    def crate(folder, name, body=""):
        put(folder / "src/lib.rs", "")
        put(folder / "Cargo.toml", f'[package]\nname="{name}"\nversion="1.0.0"\nedition="2021"\n' + body)

    put(root / "Cargo.toml", '[workspace]\nresolver="2"\nmembers=["app","crates/*"]')
    crate(root / build.EDITOR, "operations")
    crate(root / build.PLAN, "plan")
    crate(tmp_path / "binding", "wasm-bindgen")
    gated = """[target.'cfg(target_arch = "wasm32")'.dependencies]"""
    crate(tmp_path / "adapter", "adapter",
          f'[lib]\nname="{library}"\n[features]\nstd = []\n' + ("[dependencies]" if gate_adapter else gated)
          + '\nwasm-bindgen={path="../binding"}')
    crate(tmp_path / "provider", "provider", f"""
[features]
browser = ["{feature}"]
weak = ["adapter?/std"]
{gated if gate_adapter else "[dependencies]"}
adapter = {{path = "../adapter", optional = true}}
""")
    crate(tmp_path / "forwarder", "forwarder", """
[features]
browser = ["provider/browser"]
[dependencies]
provider = {path = "../provider"}
""")
    dependency = "forwarder" if forward else "provider"

    def observe(features):
        crate(root / "app", "app", f'[dependencies.{dependency}]\npath="../../{dependency}"\nfeatures={features}')
        query = ["cargo", "metadata", "--offline", "--format-version=1", "--all-features", "--filter-platform"]
        native, browser = [json.loads(subprocess.check_output([*query, platform], cwd=root))
                           for platform in ("aarch64-apple-darwin", "wasm32-unknown-unknown")]
        return build.build_units(tmp_path, "HEAD", root, native, browser)

    assert observe("[]") == {}
    if not forward:
        assert observe('["weak"]') == {}
    with pytest.raises(ValueError, match="app: native unit or consumer uses wasm-bindgen"):
        observe('["browser"]')


@pytest.mark.parametrize("path,entry", [
    ("package.json", {"dependencies": {"alias": "file:../app"}}),
    ("package.json", {"dependencies": {"alias": "file://../app"}}),
    ("package.json", {"optionalDependencies": {"alias": "file:../host"}}),
    ("package.json", {"devDependencies": {"alias": "npm:@local/app@0.0.0"}}),
    ("package.json", {"dependencies": {"alias": "npm:@local/app"}}),
    ("package.json", {"peerDependencies": {"alias": "npm:host@^1"}}),
    ("tsconfig.json", {"references": [{"path": "../app"}]}),
    ("tsconfig.json", {"references": [{"path": "../host/tsconfig.json"}]}),
])
def test_aliases_and_project_references_identify_native_consumers(product, monkeypatch, path, entry):
    monkeypatch.setattr(build, "original", lambda *args: None)
    put(product / "app/package.json", '{"name":"@local/app"}')
    put(product / "host/package.json", '{"name":"host","dependencies":{"external":"file:../app"}}')
    put(product / "panel/package.json", '{"name":"panel"}')
    put(product / "panel" / path, json.dumps(entry))
    put(product / "panel/build.mjs", "spawn('wasm-pack', ['build'])")
    with pytest.raises(ValueError, match="panel: native unit or consumer"):
        check(product)


def test_metadata_follows_the_physical_path_of_a_linked_temporary_directory(product):
    alias = product.parent / "short"
    alias.symlink_to(product, target_is_directory=True)
    edges, bindings = build.cargo_units(alias, metadata(product))
    assert build.PLAN in edges["adapter"]
    assert not bindings


@pytest.mark.parametrize("path,source", [
    (".cargo/config.toml", "[build]\ntarget='wasm32-unknown-unknown'"),
    ("runner/build.rs", 'fn build() { command.arg("wasm64-unknown-unknown"); }'),
    ("adapter/package.json", '{"scripts":{"build":"cargo build --target=wasm32-wasip1"}}'),
    ("app/compile.mjs", 'spawn("wasm-pack", ["build"])'),
    ("app/tauri.conf.json", '{"build":{"beforeBuildCommand":"wasm-pack build ../crates/operations"}}'),
    ("app/tauri.macos.conf.json", '{"build":{"beforeDevCommand":{"script":"wasm-pack build"}}}'),
    ("app/scripts/build.ts", 'spawn("wasm-pack", ["build"])'),
    ("app/scripts/build.mts", 'spawn("wasm-pack", ["build"])'),
    ("app/scripts/build.cts", 'spawn("wasm-pack", ["build"])'),
    ("app/scripts/build.py", 'command = ["cargo", "build", "--target", "wasm32-unknown-unknown"]'),
])
def test_build_targets_include_transitive_consumers(product, path, source):
    put(product / path, source)
    with pytest.raises(ValueError, match="wasm"):
        check(product)


def test_a_renamed_source_is_still_native_and_an_independent_unit_is_listed(product, monkeypatch):
    def git(*args):
        return subprocess.check_output(["git", "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid",
                                        "-c", "commit.gpgsign=false", *args], cwd=product.parent, text=True).strip()

    git("init", "-q")
    old = "core/handoff/caepipe_mbf_wasm/src/lib.rs"
    put(product.parent / old, "pub fn earlier() {}\n")
    git("add", ".")
    git("commit", "-qm", "Original")
    monkeypatch.setattr(build.lineage, "BASELINE", git("rev-parse", "HEAD"))
    put(product / "helper/Cargo.toml", "[dependencies]\nwasm-bindgen = '1'")
    git("add", ".")
    git("commit", "-qm", "Separate module")
    assert check(product) == {"helper": "wasm-bindgen"}
    git("mv", old, "product/helper/renamed.rs")
    git("commit", "-qm", "Moved module")
    with pytest.raises(ValueError, match=old):
        check(product)
    git("rm", "-q", "product/helper/renamed.rs")
    git("commit", "-qm", "Deleted module")
    put(product / "helper/renamed.rs", "pub fn earlier() {}\n// back\n")
    git("add", ".")
    git("commit", "-qm", "Restored with a comment")
    with pytest.raises(ValueError, match=old):
        check(product)
    git("reset", "-q", "--hard", "HEAD~2")
    # Why: From one later date on, git log --follow of Git 2.56 loses the original of a file another line deleted.
    shared = git("rev-parse", "HEAD")
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2099-01-01T00:00:00Z")
    put(product / "helper/renamed.rs", "pub fn earlier() {}\npub fn later() {}\n")
    git("commit", "-qam", "Edited module")
    git("rm", "-q", "product/helper/renamed.rs")
    git("commit", "-qm", "Deleted module")
    deleted = git("rev-parse", "HEAD")
    git("reset", "-q", "--hard", shared)
    git("mv", "product/helper/renamed.rs", "product/helper/again.rs")
    git("commit", "-qm", "Moved again")
    git("reset", "-q", "--hard", git("commit-tree", "HEAD^{tree}", "-p", deleted, "-p", "HEAD", "-m", "Merge"))
    with pytest.raises(ValueError, match=old):
        check(product)


def test_the_native_history_check_distinguishes_earlier_editor_state_from_the_window_menu(product, monkeypatch):
    prefix = "apps/desktop/src/features/workspace/"
    for name in ("operationsSessionState.ts", "sessionModel.ts", "workspaceSession.ts", "contextMenu/ContextMenu.tsx"):
        original = prefix + name
        monkeypatch.setattr(build.changeset, "commit", lambda *args: "head")
        monkeypatch.setattr(build.changeset, "earlier_names", lambda *args: {original})
        expected = None if name.startswith("contextMenu/") else original
        assert build.original(product.parent, "HEAD", "product/helper/view.ts") == expected


HEADER = b"\x00asm\x01\x00\x00\x00"
ENCODED = base64.b64encode(HEADER)


def window(product, data, filename="bootstrap/other.js"):
    put(product / "app/tauri.conf.json", '{"build":{"frontendDist":["bootstrap","services"]}}')
    put(product / "app/bootstrap/index.html", "<title>Window</title>")
    put(product / "app/services/sample.json", "{}")
    put(product / "app" / filename, data)
    put(product / "package-lock.json", '{"packages":{}}')


@pytest.mark.parametrize("asset", [
    HEADER, b"preamble" + HEADER, b'"' + ENCODED + b'"',
    b"data:application/octet-stream;base64," + ENCODED,
    b"data:application/wasm,%00%61sm%01%00%00%00",
    b"url(data:application/wasm;BASE64,%41GFzbQEAAAA%3D)",
    b"'" + ENCODED[:4] + b"\n " + ENCODED[4:] + b"'",
    base64.b64encode(b"x" + HEADER), base64.b64encode(b"xy" + HEADER).rstrip(b"="),
])
def test_a_module_cannot_hide_in_a_different_file_type(product, asset):
    window(product, asset)
    with pytest.raises(ValueError, match="WebAssembly of unknown origin"):
        window_assets.inspect(product)


def test_check_every_asset_and_reject_lost_directories(product):
    window(product, b'const text = "asm";')
    assert window_assets.inspect(product) == []
    file = product / "app/services/sub/module.wasm"
    put(file, HEADER)
    with pytest.raises(ValueError, match="module.wasm"):
        window_assets.inspect(product)
    file.unlink()
    file.symlink_to(product / "app/bootstrap/index.html")
    with pytest.raises(ValueError, match="Linked"):
        window_assets.inspect(product)
    file.unlink()
    (product / "app/services").rename(product / "other")
    with pytest.raises(ValueError, match="Missing"):
        window_assets.inspect(product)


def test_platform_assets_are_scanned_alongside_the_default_window(product):
    window(product, "clean")
    override = product / "app/tauri.macos.conf.json"
    put(override, '{"build":{"frontendDist":"mac"}}')
    put(product / "app/mac/picture.dat", HEADER)
    with pytest.raises(ValueError, match="picture.dat"):
        window_assets.inspect(product)
    put(override, '{"build":{"frontendDist":"../../elsewhere"}}')
    with pytest.raises(ValueError, match="outside"):
        window_assets.inspect(product)


def test_window_assets_can_use_a_sibling_directory_but_cannot_traverse_a_link_or_leave_the_product(product):
    window(product, "clean")
    destination = product / "window/shell/dist/index.html"
    put(destination, "<title>Shell</title>")
    config = product / "app/tauri.conf.json"
    put(config, '{"build":{"frontendDist":"../window/shell/dist"}}')
    assert list(window_assets.assets(product / "app")) == [destination]
    (product / "link").symlink_to(destination.parent, target_is_directory=True)
    for path in ("../link", "../link/../dist", "../../product/window/shell/dist"):
        put(config, json.dumps({"build": {"frontendDist": path}}))
        with pytest.raises(ValueError, match="outside|link"):
            window_assets.inspect(product)


def test_an_asset_added_by_the_packager_must_be_identified_before_the_application_build(product, monkeypatch):
    window(product, "clean")
    monkeypatch.setattr(window_assets.workspace, "install_window", lambda stage: None)
    calls = []

    def assemble(command, *, cwd, check):
        assert check and cwd == product
        calls.append(command)
        if len(calls) == 2:
            put(cwd / "app/bootstrap/window.js", b"const module = '" + ENCODED + b"'")

    monkeypatch.setattr(window_assets.subprocess, "run", assemble)
    with pytest.raises(ValueError, match="window.js"):
        window_assets.assemble(product)
    assert calls == [
        ["node", "node_modules/typescript/bin/tsc", "--build", "window/shell"],
        ["node", "window/shell/scripts/window.mjs", "app/bootstrap"],
    ]


def test_separate_plan_retains_the_original_detached_test(product):
    root = Path(__file__).resolve().parents[2]
    head = build.changeset.commit(root, "HEAD")
    original = "core/loads/self_weight_wasm/tests/applied_self_weight.rs"
    target = product / build.PLAN / "tests/applied_self_weight.rs"
    put(target, build.changeset.git(root, "show", f"{build.lineage.BASELINE}:{original}"))
    build.check_plan(root, head, product)
    put(target, "fn replacement() {}")
    with pytest.raises(ValueError, match="detached"):
        build.check_plan(root, head, product)
    (product / build.PLAN / "Cargo.toml").unlink()
    with pytest.raises(ValueError, match="Missing separate"):
        build.check_plan(root, head, product)


def test_wrapped_module_ignores_only_ascii_whitespace():
    for byte in range(256):
        raw = ENCODED[:4] + bytes([byte]) + ENCODED[4:]
        assert (("base64", HEADER) in window_assets.payloads(raw)) == (byte in b" \t\r\n\v\f")


def test_repeated_scans_read_new_bytes_and_recheck_the_supplier(product, monkeypatch):
    monkeypatch.setattr(window_assets, "_empty_inputs", set())
    folder = "node_modules/example"
    metadata = {"version": "1", "integrity": "sha512-example",
                "resolved": "https://registry.npmjs.org/example/-/example-1.tgz"}
    path = product / folder / "raw.bin"
    lock = product / "package-lock.json"
    put(lock, json.dumps({"packages": {folder: metadata}}))
    put(path, b"abcdefgh")
    assert list(window_assets.installed_modules(product)) == []
    assert list(window_assets.installed_modules(product)) == []
    assert len(window_assets._empty_inputs) == 1
    put(path, HEADER)
    expected = [(HEADER, "node_modules/example@1 (raw.bin)")]
    assert list(window_assets.installed_modules(product)) == expected
    assert list(window_assets.installed_modules(product)) == expected
    put(lock, json.dumps({"packages": {folder: {**metadata, "link": True}}}))
    assert list(window_assets.installed_modules(product)) == []


def test_outside_provenance_requires_matching_bytes_and_an_installed_locked_supplier(product):
    window(product, b"'" + ENCODED + b"'")
    folder = "node_modules/example"
    metadata = {"version": "1", "integrity": "sha512-example", "resolved": "https://registry.npmjs.org/example/-/example-1.tgz"}
    lock = product / "package-lock.json"
    put(product / folder / "lib/raw.bin", HEADER)
    for invalid in [{}, {**metadata, "link": True}, {**metadata, "resolved": "file:app"}]:
        put(lock, json.dumps({"packages": {folder: invalid}}))
        with pytest.raises(ValueError, match="unknown origin"):
            window_assets.inspect(product)
    put(lock, json.dumps({"packages": {folder: metadata}}))
    report, = window_assets.inspect(product)
    assert report["asset"] == "app/bootstrap/other.js"
    assert report["source"] == "node_modules/example@1 (lib/raw.bin)"
    put(product / folder / "lib/raw.bin", HEADER + b"extra")
    with pytest.raises(ValueError, match="unknown origin"):
        window_assets.inspect(product)


@pytest.mark.parametrize("asset,data", [
    ("bootstrap/index.html", "<!doctype html><script></script>"),
    ("icons/bad.icns", b"icns"),
])
def test_native_command_rejects_bad_committed_assets_without_site_packages(tmp_path, asset, data):
    def git(*args):
        return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                        "-c", "commit.gpgsign=false", *args], cwd=tmp_path, text=True).strip()

    git("init", "-q")
    file = tmp_path / "product/app" / asset
    put(file, data)
    git("add", "product")
    git("commit", "-qm", "bad asset")
    file.unlink()
    env = dict(os.environ, PYTHONPATH=str(Path(__file__).resolve().parents[2]), GIT_NO_LAZY_FETCH="1")
    result = subprocess.run([sys.executable, "-B", "-S", "-m", "product.checks.native_build",
                             "--head", git("rev-parse", "HEAD")], cwd=tmp_path, env=env, text=True, capture_output=True)
    assert result.returncode != 0
    assert f"unsupported or executable desktop asset product/app/{asset}" in result.stderr
