"""Exercise the installed assistant catalogue and the no-window Engine path."""
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from product.checks import tool_access, verdict, workspace
from product.checks.engine_revision import PIN
from product.checks.view_readings import BASIS, COLUMNS, UNITS, calculation, check_model, compare, displayed, require

ROOT = Path(__file__).resolve().parents[2]
PRODUCT = ROOT / "product"


def build():
    command = ["cargo", "build", "--locked", "--message-format=json-render-diagnostics",
               "-p", "swbpipe-assistant-tools", "--example", "tool_session", "--features", "native-smoke",
               *workspace.CHECKED, *workspace.ORDINARY, "--config", "profile.dev.debug=false"]
    env = verdict.isolate_cargo(dict(os.environ), command)
    private = Path(env.get("CARGO_TARGET_DIR", PRODUCT / "target"))
    env["CARGO_TARGET_DIR"] = str(verdict.library_target(PRODUCT, private))
    lines = subprocess.check_output(command, cwd=PRODUCT, env=env).splitlines()
    programs = [record["executable"] for record in map(json.loads, lines)
                if record.get("executable") and record["target"]["name"] == "tool_session"
                and record["target"]["kind"] == ["example"] and "native-smoke" in record["features"]]
    require(len(programs) == 1, "compiled scripted host")
    return Path(programs[0]).resolve(strict=True)


def session_env(folder):
    node = shutil.which("node")
    require(node is not None, "Node is required for the scripted client")
    for name in ("bin", "home", "tmp"):
        (folder / name).mkdir()
    (folder / "bin/node").symlink_to(Path(node).resolve(strict=True))
    return dict(PATH=str(folder / "bin"), HOME=str(folder / "home"),
                CFFIXED_USER_HOME=str(folder / "home"), TMPDIR=str(folder / "tmp"))


def execute(program, action, *arguments, cwd=None, payload=None):
    # Why: The compiler needs its toolchain. The native session needs only Node for the scripted client.
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name).resolve()
        data = subprocess.check_output([program, action, *arguments], cwd=cwd or folder,
                                       env=session_env(folder), input=payload)
        return json.loads(data)


def generate(output):
    catalog = execute(build(), "--catalogue")
    text = json.dumps(catalog,sort_keys=True,indent=2,ensure_ascii=False)+"\n"
    (output/"agent-capability-catalog.json").write_text(text,encoding="utf8")


def signed_arrays(readings, identity):
    values = {}
    ordinals = set()
    displacements = ["global_nodal_displacement_" + axis for axis in "xyz"]
    kinds = [*displacements, "support_reaction_component_v2"]
    require(len(readings) == len(kinds), "expected four signed arrays")
    for kind, data in zip(kinds, readings, strict=True):
        declaration = json.loads((PRODUCT / "crates/results/kinds" / (kind + ".json")).read_bytes())
        require(data["quantity"] == declaration["label"] and data["sign"] == declaration["sign"],
                "quantity or direction " + kind)
        require(data["identity"] == identity and data["current"] is True, "solve identity")
        require(data["combine"] == "signed_component", "unsigned component")
        support = kind == "support_reaction_component_v2"
        require(data["place"] == ("support" if support else "node"), "wrong reading location")
        require(len(data["entries"]) == (6 if support else 2), "incomplete signed array")
        for entry in data["entries"]:
            row = entry["row"]
            key, entity, meta = row["id"], row["entity_ref"], row["metadata"]
            require(key not in values and entry["ordinal"] not in ordinals, "repeated reading")
            ordinals.add(entry["ordinal"])
            require(row["basis_ref"] == BASIS and row["kind"] == kind, key)
            require(meta["coordinate_system"] == "global" and meta["location"] == "node", key)
            if support:
                component = meta["component"]
                require(component in COLUMNS[3:] and entity == "fixed", key)
                require(key == "result:support-action:8:tip-load:5:fixed:" + component, key)
                require(meta["sign_convention"].startswith("support-on-pipe;"), "wrong reaction body")
                unit = UNITS[COLUMNS.index(component) // 3]
                source_unit = unit
            else:
                require(entity in ("a", "b") and key == f"result:disp:{entity}:u{kind[-1]}", key)
                require(meta["component"] == "nodal_displacement_" + kind[-1], key)
                require(entity != "a" or entry["si_value"] == 0, "displaced anchor")
                unit, source_unit = "m", "mm"
            require(row["unit"] == source_unit and entry["si_unit"] == unit, key)
            source, si = row["value"], entry["si_value"]
            require(si == (source if support else source * .001), "SI conversion " + key)
            require(entry["shown"] == displayed(source) + " " + source_unit, "shown value " + key)
            require(entry["si_shown"] == displayed(si) + " " + unit, "shown SI value " + key)
            values[key] = si
    return [values["result:disp:b:" + key.lower()] if i < 3 else values["result:support-action:8:tip-load:5:fixed:" + key]
            for i, key in enumerate(COLUMNS)]


def signed(response):
    model = response["model"]
    check_model(model)
    rows = model["document"]["records"]
    require([row["source"]["author"] for row in rows] == ["person"]*2 + ["assistant"]*6, "model attribution")
    case = PRODUCT / "checks/real-window/steps/DEL-10-03/cantilever.json"
    hand = calculation(json.loads(case.read_bytes()))
    expected = dict(solve=response["solve"], revision=model["revision"], state=model["state"])
    actual = signed_arrays(response["readings"], expected)
    compare(model["state"], hand, actual)
    return len(actual)


def compare_files(folder, answer):
    prepared = answer["prepared"]
    stored = (folder / "Prepared model.json").read_bytes()
    require(stored == prepared["canonical"].encode("utf-8"), "prepared model bytes")
    require(hashlib.sha256(stored).hexdigest() == prepared["sha256"], "prepared model hash")
    pages = answer["pages"]
    require([p["offset"] for p in pages] == [0, 2] and all(p["total"] == 4 for p in pages), "table page limits")
    key = pages[0]["identity"]
    require(key["state"] == prepared["sha256"] and pages[1]["identity"] == key, "table solution")
    headings = pages[0]["columns"]
    require(headings == pages[1]["columns"] and len(headings) == 12
            and list(headings[11]) == ["sign_convention", "Sign convention"], "table columns")
    rows = [row for page in pages for row in page["rows"]]
    require(len({row["ordinal"] for row in rows}) == len(rows) == 4, "displacement selection")
    values = [row["value"] for row in rows]
    # Why: The table orders magnitudes within a unit and keeps publication order for ties.
    require(values == sorted(values, key=abs, reverse=True) and values[0] > 0 > values[1]
            and values[2:] == [0, 0], "displacement magnitudes and signs")
    require([row["cells"][10] for row in rows] == [f"result:disp:{node}:u{axis}" for node in "ba" for axis in "yz"],
            "filtered displacements and stable tie order")
    require(all(row["cells"][7] == "m" and row["cells"][2] == "load_case:tip-load" for row in rows),
            "CSV case and displayed unit")
    require(all(len(row["cells"]) == 12 and row["cells"][11] == row["sign"] == f"Positive along model {axis}."
                for row, axis in zip(rows, "YZYZ", strict=True)), "displacement sign convention")
    with (folder / "Selected displacements.csv").open(encoding="utf-8-sig", newline="") as stream:
        records = list(csv.reader(stream, strict=True))
    require(records[:3] == [["Solve", key["solve"]], ["State", key["state"]], ["Revision", str(key["revision"])]],
            "CSV identity")
    require(records[3] == [label for _, label in headings], "CSV headings")
    require(records[4:] == [row["cells"] for row in rows], "CSV rows differ from prepared pages")
    return len(rows)


def main():
    if len(sys.argv)==2:
        generate(Path(sys.argv[1]))
        return
    original = PRODUCT / "app/tests/fixtures/cantilever-properties.json"
    before = original.read_bytes()
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name).resolve()
        os.environ["CARGO_TARGET_DIR"]=str(folder/"target")
        host = build()
        answer = execute(host, "--cantilever")
        require(original.read_bytes() == before, "tool session changed the person's source file")
        count = signed(answer)
        count += compare_files(folder, execute(host, "--file-controls", str(folder)))
        require(original.read_bytes() == before, "save controls changed the open source file")
        attempts = tool_access.exercise(execute, host, folder / "files", answer)
        require(original.read_bytes() == before, "file arguments changed the open source file")
        count += attempts + 1
    print("Chirality Engine",PIN,"contained MCP bridge, scripted client, native worker")
    print("Unopened file arguments", attempts, "across", len(answer["samples"]), "tools and one open control")
    print(json.dumps(dict(passed=count,failed=0,skipped=0)))


if __name__=="__main__":
    main()
