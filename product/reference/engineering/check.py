"""Reproduce the independent engineering packages without any product inputs."""
import ast
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parent
# Independent population from DEL-02-03 REQ-006, including cross-set (i).
SUPPORTS = {
    "contact": "abgh", "snubber": "ci", "lifted": "d", "springs": "ef",
    "restraints": "i", "sizing": "j",
}
PACKAGES = ("cancellation", "span", "balance", *SUPPORTS,
            "conditions", "wind", "weight", "stress", "combinations")
MODULES = {"fractions", "itertools", "json", "math", "pathlib"}


def coverage(declarations):
    for name, subjects in SUPPORTS.items():
        for subject in subjects:
            if subject not in declarations.get(name, ()):
                raise ValueError(f"DEL-02-03 ({subject}) missing from {name}")
    if set().union(*declarations.values()) != set("abcdefghij"):
        raise ValueError("incomplete DEL-02-03 subject inventory")


def shared_rows(records):
    """Check independently generated operands after both reproductions."""
    data = records["combinations"]
    for label, state in data["exclusions"].items():
        package, case, support = label.split(".")
        row = records[package]["cases"][case][support]
        if row["state"] != state or "support_Fy_N" in row:
            raise ValueError(f"{label} must be explicitly left out")
    for model in ("contact", "snubber"):
        group = data["supplied"][model]
        for name in group["factors"]:
            for key, values in group["rows"][name].items():
                node, frame, _ = key.split(".")
                if model == "contact":
                    row = records[model]["cases"]["inclined"][name]["supports"][node]["force_N"]
                    components = row["local" if frame == "local" else "model"]
                    magnitude = row["magnitude"]
                else:
                    row = records[model]["cases"][name]["supports"][node]
                    components = row["local_F_N" if frame == "local" else "F_N"]
                    magnitude = row["magnitude_N"]
                if values != [*components, magnitude]:
                    raise ValueError(f"{model}.{name}.{key} supplied load differs")


def inventory(records):
    shared_rows(records)
    declarations = {name: row.get("subjects", []) for name, row in records.items()}
    coverage(declarations)
    for name in SUPPORTS:
        try:
            coverage({k: v for k, v in declarations.items() if k != name})
        except ValueError as error:
            if name not in str(error):
                raise
        else:
            raise ValueError(f"removing {name} did not fail")
    required = {
        ("contact", "models"): "gap inclined confined skew skew-down parallel antiparallel",
        ("restraints", "mixed"): "anchor guide stop linear variable constant gap rest friction "
                                "pair imposed prescribed unmarked",
        ("restraints", "overflow"): "B C",
        ("snubber", "cases"): "marked reverse unmarked",
        ("sizing", "schedules"): "inclined vertical large own dependent",
        ("lifted", "cases"): "source target own",
        ("springs", "cases"): "service maintenance reversed",
    }
    for (name, group), keys in required.items():
        for key in keys.split():
            if key not in records[name][group]:
                raise ValueError(f"missing {name}.{group}.{key}")
    for kind in ("linear spring", "variable spring", "constant-effort hanger"):
        if sum(row["kind"] == kind for row in records["springs"]["arms"].values()) != 2:
            raise ValueError(f"missing pair of {kind} supports")


# The temporary copy has no input files. Check direct file access as well
# as imports, so an absolute path cannot silently supply another input.
RUN = """
import os, sys, sysconfig
library = os.path.realpath(sysconfig.get_path("stdlib")) + os.sep
with open("generate.py", "rb") as f:
    script = compile(f.read(), "generate.py", "exec")
def audit(event, args):
    if event != "open":
        return
    path, mode, flags = args
    if path == "expected.json" and mode == "w":
        return
    if isinstance(path, str) and os.path.realpath(path).startswith(library):
        if mode in ("r", "rb") and path.endswith((".py", ".pyc")):
            return
    raise ValueError(f"unexpected file access {args}")
sys.addaudithook(audit)
exec(script, {"__name__": "__main__", "__file__": "generate.py"})
"""


def inspect_source(source):
    forbidden = re.search(
        r"product[/\\.]|core/solver|recorded_results|caepipe|a47e75ffc9|"
        r"baseline/|capture/|\.read_(?:bytes|text)\(", source, re.I)
    if forbidden:
        raise ValueError(f"outside dependency {forbidden[0]}")
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Import):
            names = [alias.name for alias in node.names]
        elif isinstance(node, ast.ImportFrom):
            names = [node.module if not node.level else None]
        elif isinstance(node, ast.Name) and node.id in {"__import__", "eval", "exec", "compile"}:
            raise ValueError(f"dynamic execution {node.id}")
        else:
            continue
        for name in names:
            if name not in MODULES:
                raise ValueError(f"outside import {name}")


def leaves(value, place):
    if isinstance(value, dict):
        for key, item in value.items():
            yield from leaves(item, f"{place}.{key}")
    elif isinstance(value, list):
        for index, item in enumerate(value):
            yield from leaves(item, f"{place}[{index}]")
    else:
        if isinstance(value, float) and not math.isfinite(value):
            raise ValueError(f"nonfinite {place}")
        yield place, value


def compare(actual, expected, name):
    left = dict(leaves(json.loads(actual), name))
    right = dict(leaves(json.loads(expected), name))
    for key in left.keys() | right.keys():
        if key not in left or key not in right or left[key] != right[key]:
            raise ValueError(f"{key} differs from generator")
    if actual != expected:
        raise ValueError(f"{name} bytes differ from generator")


def check(name):
    folder = ROOT / name
    readme = (folder / "README.md").read_text()
    if "generate.py" not in readme or "CON-02" not in readme:
        raise ValueError(f"{name} missing reproduction or agreement basis")
    source = (folder / "generate.py").read_text()
    inspect_source(source)
    try:
        inspect_source("import product\n" + source)
    except ValueError as error:
        if str(error) != "outside import product":
            raise
    else:
        raise ValueError(f"{name} allowed planted import")

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        if ROOT.parents[2] in work.parents:
            raise ValueError("use a temporary directory outside the repository")
        (work / "generate.py").write_text(source)
        subprocess.run([sys.executable, "-I", "-S", "-B", "-c", RUN], cwd=work,
                       env={}, check=True, timeout=30)
        generated = (work / "expected.json").read_bytes()
    committed = (folder / "expected.json").read_bytes()
    compare(generated, committed, name)
    data = json.loads(committed)
    # Disturb one actual numerical leaf in memory, retaining its full identity.
    numbers = [(key, x) for key, x in leaves(data, name) if type(x) in (int, float)]
    key = next((k for k, _ in reversed(numbers) if ".cases." in k), numbers[-1][0])
    def disturb(value, place):
        if place == key:
            return 0 if value else 1
        if isinstance(value, dict):
            return {k: disturb(v, f"{place}.{k}") for k, v in value.items()}
        if isinstance(value, list):
            return [disturb(v, f"{place}[{i}]") for i, v in enumerate(value)]
        return value

    try:
        compare(generated, json.dumps(disturb(data, name)).encode(), name)
    except ValueError as error:
        if key not in str(error):
            raise
    else:
        raise ValueError(f"{name} accepted manual change to {key}")
    print(f"{name} reproduced, {len(numbers)} numeric inputs and results, controls passed")
    return data


if __name__ == "__main__":
    records = {}
    for package in sys.argv[1:] or PACKAGES:
        if package not in PACKAGES:
            raise SystemExit(f"unknown package {package}")
        records[package] = check(package)
    if len(sys.argv) == 1:
        inventory(records)
