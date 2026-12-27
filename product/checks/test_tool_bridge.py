"""Controls for the native tool path and the checks of the two personal files."""
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

import pytest

from product.checks import engine_revision as engine, selection, tool_bridge as bridge

ROOT = Path(__file__).resolve().parents[2]
TOOLS = Path("product/crates/assistant-tools")


def test_the_scripted_run_uses_only_its_own_home_temp_and_node(tmp_path, monkeypatch):
    monkeypatch.setenv("INVENTED_PROVIDER_SETTING", "test-marker")
    node = Path(shutil.which("node")).resolve()
    env = bridge.session_env(tmp_path)
    assert env == {
        "PATH": str(tmp_path / "bin"),
        "HOME": str(tmp_path / "home"),
        "CFFIXED_USER_HOME": str(tmp_path / "home"),
        "TMPDIR": str(tmp_path / "tmp"),
    }
    assert all(Path(directory).is_dir() for directory in env.values())
    assert list((tmp_path / "bin").iterdir()) == [tmp_path / "bin/node"]
    assert (tmp_path / "bin/node").resolve() == node


@pytest.fixture
def declared(tmp_path):
    for file in (TOOLS / "Cargo.toml", Path("product/Cargo.lock")):
        copy = tmp_path / file
        copy.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(ROOT / file, copy)
    graph = {"packages": [{"name": name, "source": engine.SOURCE} for name in engine.PACKAGES]}
    product = tmp_path / "product"
    assert len(engine.check_pin(product, graph)) == 2
    return product, graph


@pytest.mark.parametrize("where", ["manifest", "alias", "patch", "submodule", "second-lock", "resolved", "local"])
def test_a_second_engine_source_is_rejected_even_in_an_inactive_target(declared, where):
    product, graph = declared
    extra = product / "other"
    extra.mkdir()
    dependency = ('another = { package = "chirality-engine-core", git = "' + engine.UPSTREAM
                  + '", rev = "' + engine.EARLIER + '" }\n')
    if where == "manifest":
        file = product.parent / TOOLS / "Cargo.toml"
        file.write_text(file.read_text().replace(engine.PIN, engine.EARLIER, 1))
    elif where == "submodule":
        (product.parent / ".gitmodules").write_text('[submodule "another"]\nurl = ' + engine.UPSTREAM + '\n')
    elif where == "local":
        (extra / "Cargo.toml").write_text('[package]\nname = "chirality-engine-core"\n')
    elif where == "second-lock":
        (extra / "Cargo.lock").write_text((product / "Cargo.lock").read_text().replace(engine.PIN, engine.EARLIER))
    elif where == "resolved":
        graph["packages"][0]["source"] = engine.SOURCE.replace(engine.PIN, engine.EARLIER)
    else:
        section = "[target.'cfg(windows)'.dev-dependencies]" if where == "alias" else "[patch.crates-io]"
        (extra / "Cargo.toml").write_text(section + "\n" + dependency)
    with pytest.raises(ValueError, match="Engine"):
        engine.check_pin(product, graph)


def test_an_identical_file_under_another_name_is_detected_in_the_product_index(tmp_path, monkeypatch):
    def repository(name):
        folder = tmp_path / name
        subprocess.run(["git", "init", "-q", str(folder)], check=True)
        return folder
    upstream, product = repository("other"), repository("product")
    definition = upstream / "native.rs"
    definition.write_text("pub fn invented_tool() {}\n")
    engine.git(upstream, "add", "native.rs")
    engine.git(upstream, "-c", "user.name=Example", "-c", "user.email=example@example.invalid",
               "-c", "commit.gpgsign=false", "commit", "-qm", "A test fixture")
    monkeypatch.setattr(engine, "PIN", engine.git(upstream, "rev-parse", "HEAD"))
    candidate = product / "renamed.rs"
    candidate.write_text("pub fn another_tool() {}\n")
    engine.git(product, "add", "renamed.rs")
    engine.copied_sources(product, upstream)
    shutil.copyfile(definition, candidate)
    engine.git(product, "add", "renamed.rs")
    with pytest.raises(ValueError, match="copied into product at renamed.rs"):
        engine.copied_sources(product, upstream)


def test_engine_history_and_manifests_have_a_reader_on_changes_outside_the_tools_crate():
    path = TOOLS / "swbpipe-checks.json"
    checks = selection.parse(str(path), (ROOT / path).read_text())
    pin, = [check for check in checks if check.id == "native-tools.engine"]
    for changed in [".gitmodules", "product/Cargo.lock", "product/Cargo.toml", "product/crates/elsewhere/Cargo.toml",
                    "product/app/src/moved.rs", "product/runner/bindings/new/Cargo.lock",
                    "product/window/shell/renamed-source.data"]:
        assert pin.matches(changed), changed


@pytest.fixture
def saved(tmp_path):
    data = b'{"model":"trial"}'
    state = hashlib.sha256(data).hexdigest()
    (tmp_path / "Prepared model.json").write_bytes(data)
    original = [f"column {i}" for i in range(11)]
    columns = [(name, name) for name in original] + [("sign_convention", "Sign convention")]
    names = [label for _, label in columns]
    identity = dict(solve="held", state=state, revision=3)
    ids = [f"result:disp:{node}:u{axis}" for node in "ba" for axis in "yz"]
    rows = []
    for i, amount in enumerate((4, -3, 0, 0)):
        cells = ["disp", "place", "load_case:tip-load", "joint", "global", "axis", str(amount), "m", "raw", "kind", ids[i]]
        sign = f"Positive along model {'YZYZ'[i]}."
        rows.append(dict(ordinal=i, cells=[*cells, sign], value=amount, sign=sign))
    with (tmp_path / "Selected displacements.csv").open("w", newline="", encoding="utf-8-sig") as stream:
        csv.writer(stream).writerows([["Solve", "held"], ["State", state], ["Revision", "3"], names,
                                      *(r["cells"] for r in rows)])
    pages = [dict(identity=identity, offset=i, columns=columns.copy(), total=4, rows=rows[i:i+2])
             for i in (0, 2)]
    reply = dict(prepared=dict(canonical=data.decode(), sha256=state), pages=pages)
    assert bridge.compare_files(tmp_path, reply) == 4
    return reply


@pytest.mark.parametrize("fault", ["hash", "model", "reorder", "later-cell", "heading", "missing", "sign", "convention", "offset"])
def test_the_personal_file_comparison_rejects_drift(tmp_path, saved, fault):
    page = saved["pages"][1]
    if fault == "hash":
        saved["prepared"]["sha256"] = "a" * 64
    elif fault == "model":
        (tmp_path / "Prepared model.json").write_bytes(b"{}")
    elif fault == "reorder":
        page["rows"].reverse()
    elif fault == "later-cell":
        page["rows"][1]["cells"][3] = "changed"
    elif fault == "heading":
        page["columns"][7] = ("raw", "wrong unit")
    elif fault == "missing":
        page["rows"].pop()
    elif fault == "sign":
        saved["pages"][0]["rows"][1]["value"] = 3
    elif fault == "convention":
        # Why: The grid and file can agree while both give the wrong sense.
        row = page["rows"][0]
        path = tmp_path / "Selected displacements.csv"
        altered = path.read_bytes().replace(row["sign"].encode(), b"Unsigned magnitude.")
        path.write_bytes(altered)
        for other in saved["pages"]:
            other["rows"][0]["sign"] = other["rows"][0]["cells"][11] = "Unsigned magnitude."
    elif fault == "offset":
        page["offset"] = 1
    with pytest.raises(ValueError):
        bridge.compare_files(tmp_path, saved)


def segment(identifier, ordinal, entity, component, source, si, unit, *, support=False):
    axis = component[-1].lower()
    kind = "support_reaction_component_v2" if support else "global_nodal_displacement_" + axis
    convention = "support-on-pipe; positive global force" if support else "positive along the global axis"
    metadata = dict(location="node", coordinate_system="global", sign_convention=convention,
                    component=component if support else "nodal_displacement_" + axis)
    shown = unit if support else "mm"
    row = dict(id=identifier, kind=kind, unit=shown, entity_ref=entity, basis_ref=bridge.BASIS,
               value=source, metadata=metadata)
    return dict(ordinal=ordinal, row=row, shown=f"{source:.5f} {shown}", si_value=si,
                si_shown=f"{si:.8f} {unit}" if si and not support else f"{si:.5f} {unit}", si_unit=unit)


@pytest.mark.parametrize("fault", ["body", "axis", "case", "member", "unit", "component", "value", "anchor",
                                    "display", "si_display", "ordinal", "place", "absent", "repeated",
                                    "quantity", "direction"])
def test_an_accurate_si_number_cannot_hide_a_mislabelled_engine_reading(fault):
    identity = dict(solve="preview", revision=8, state="held")
    def group(place, rows):
        kind = rows[0]["row"]["kind"]
        spec = json.loads((ROOT / "product/crates/results/kinds" / (kind + ".json")).read_bytes())
        return dict(identity=identity, current=True, combine="signed_component", place=place, entries=rows,
                    quantity=spec["label"], sign=spec["sign"])
    data = []
    for i, axis in enumerate("xyz"):
        data.append(group("node", [segment(f"result:disp:{entity}:u{axis}", i*2+j, entity,
                                          "U"+axis, j, j*.001, "m") for j, entity in enumerate("ab")]))
    data.append(group("support", [segment("result:support-action:8:tip-load:5:fixed:"+name, i+6, "fixed",
                                         name, -1, -1, unit, support=True)
                                  for i, (name, unit) in enumerate(zip(("Fx", "Fy", "Fz", "Mx", "My", "Mz"),
                                                                     ("N",)*3+("N*m",)*3, strict=True))]))
    assert bridge.signed_arrays(data, identity) == [.001]*3 + [-1]*6
    support = data[-1]["entries"][1]
    row = support["row"]
    if fault == "body":
        row["metadata"]["sign_convention"] = "pipe-on-support"
    elif fault == "quantity":
        data[1]["quantity"] = data[2]["quantity"]
    elif fault == "direction":
        data[-1]["sign"] = "Pipe acts on the support"
    elif fault == "axis":
        row["metadata"]["coordinate_system"] = "local"
    elif fault == "case":
        row["basis_ref"] = dict(ref_type="load_case", ref_id="other")
    elif fault == "member":
        row["entity_ref"] = "b"
    elif fault == "component":
        row["metadata"]["component"] = "Fx"
    elif fault == "unit":
        row["unit"] = "kN"
    elif fault == "value":
        row["value"] = 1
    elif fault == "anchor":
        data[1]["entries"][0]["si_value"] = .001
    elif fault == "display":
        support["shown"] = "1.00000 N"
    elif fault == "si_display":
        support["si_shown"] = "1.00000 N"
    elif fault == "ordinal":
        support["ordinal"] = data[0]["entries"][0]["ordinal"]
    elif fault == "place":
        data[-1]["place"] = "node"
    elif fault == "absent":
        data[0]["entries"].pop(0)
    else:
        data.append(data[-1])
    with pytest.raises(ValueError):
        bridge.signed_arrays(data, identity)
