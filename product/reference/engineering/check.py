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
            "conditions", "wind", "weight", "stress", "combinations", "omissions")
MODULES = {"fractions", "itertools", "json", "math", "pathlib"}


def coverage(declarations):
    for name, subjects in SUPPORTS.items():
        for subject in subjects:
            if subject not in declarations.get(name, ()):
                raise ValueError(f"DEL-02-03 ({subject}) missing from {name}")
    if set().union(*declarations.values()) != set("abcdefghij"):
        raise ValueError("incomplete DEL-02-03 subject inventory")


def fields(row, keys, path):
    difference = row.keys() ^ set(keys)
    if difference:
        raise ValueError(f"{path} missing or unexpected {sorted(difference)}")


def identify_beams(name, data):
    """Require complete published quantities even if a generator is edited too."""
    if name == "cancellation":
        fields(data["cases"], ("tip.+1", "tip.-1", "joint.+1", "joint.-1"), name)
        for key, case in data["cases"].items():
            kind, sign = key.split(".")
            path = f"{name}.{key}"
            answer = case["expected"]
            required = {"A.Ry_N", "A.Rz_Nm", "B.rz_rad"}
            if kind == "tip":
                required.update(("B.Fy_N", "B.uy_m"))
            else:
                required.update(("B.Mz_Nm", "B.Ry_N", "C.Ry_N", "C.Rz_Nm"))
                required.update(f"{m}.{end}.{q}" for m in ("AB", "BC")
                                for end in ("i", "j") for q in ("Fy_N", "Mz_Nm"))
                if case["equivalent_joint_loads"] != {"AB.j.Mz_Nm": -1e80, "BC.i.Mz_Nm": 1e80}:
                    raise ValueError(f"{path} opposing moments")
            fields(answer, required, path)
            if (case["model"] != kind or data["models"][kind]["pipe"]["axis"] != "+X"
                    or case["cancelling_first"] != [1e80, -1e80, int(sign)]):
                raise ValueError(f"{path} input order, model or direction")
    elif name == "span":
        for theory, case in data["cases"].items():
            required = {"A.uy_m", "A.rz_rad", "B.uy_m", "B.rz_rad", "A.Ry_N",
                        "A.Rz_Nm", "applied.Fy_N", "applied.Mz_about_A_Nm"}
            required.update(f"AB.{station}.{q}" for station in ("A+", "B-", "load-", "load+")
                            for q in ("Fy_N", "Mz_Nm"))
            fields(case["expected"], required, theory)
            if (case["model"] != theory or data["models"][theory]["bending"] != theory
                    or case["member"] != "AB" or case["source"] != "point"
                    or case["x_from_A_m"] * case["Fy_N"] != case["expected"]["applied.Mz_about_A_Nm"]):
                raise ValueError(f"{theory} point source or placement")
    elif name == "balance":
        nodes = data["models"]["elbow"]["nodes_m"]
        for key, case in data["cases"].items():
            fields(case["applied"], ("F_N", "M_P_Nm"), key)
            fields(case["support_A"], ("F_N", "couple_Nm", "M_P_Nm"), key)
            for source, row in case["sources"].items():
                fields(row, ("node", "XYZ_m", "F_N", "couple_Nm", "M_P_Nm"), f"{key}.{source}")
                if row["XYZ_m"] != nodes[row["node"]]:
                    raise ValueError(f"{key}.{source} application point")
            for field in ("F_N", "M_P_Nm"):
                total = list(map(sum, zip(*(r[field] for r in case["sources"].values()), strict=True)))
                if total != case["applied"][field] or total != [-x for x in case["support_A"][field]]:
                    raise ValueError(f"{key} source sum {field}")


def identify_snubbers(data):
    model = data["model"]
    devices = model["snubbers"]
    fields(devices, ("B", "C"), "snubber model")
    fields(model["contact"], ("D", "E", "F"), "contact model")
    for key, case in data["cases"].items():
        marked = key != "unmarked"
        expected = {"D": "open", "E": "lifted", "F": "out of contact"}
        expected.update({node: "acted" if marked else "did not act" for node in devices})
        fields(case["states"], expected, key)
        fields(case["movement_m"], expected, key)
        fields(case["supports"], set(expected) | {"A"}, key)
        for node, state in expected.items():
            if case["marked"] != marked or case["states"][node] != state:
                raise ValueError(f"{key}.{node} expected {state}")
        for node, row in case["supports"].items():
            required = {"F_N", "couple_Nm", "M_P_Nm"}
            if node in devices:
                required.update(("local_F_N", "local_couple_Nm", "magnitude_N"))
                if marked:
                    required.add("start_m")
            fields(row, required, f"{key}.{node}")
        for source, row in case["sources"].items():
            fields(row, ("point_m", "F_N", "couple_Nm", "M_P_Nm", "resisted"), f"{key}.{source}")
            if row["resisted"] != (marked and source.startswith("occasional.")):
                raise ValueError(f"{key}.{source} occasional load identity")


def check_combinations(data):
    """Re-form each column from the published operands at their printed precision."""
    beam = data["beam"]
    groups = [(beam, beam["operations"])]
    for group in data["supplied"].values():
        groups.append((group, {method: (method, group["factors"])
                               for method in ("algebraic", "absolute", "rss")}))
    for group, sums in groups:
        rows = group["rows"]
        for name, (method, factors) in sums.items():
            for place, vector in rows[name].items():
                operands = [[k*v for v in rows[source][place]] for source, k in factors.items()]
                columns = list(zip(*operands, strict=True))
                if method == "algebraic":
                    result = [math.fsum(v) for v in columns[:3]]
                    result.append(math.hypot(*result))
                elif method == "absolute":
                    result = [math.fsum(map(abs, v)) for v in columns]
                elif method == "rss":
                    result = [math.hypot(*v) for v in columns]
                else:
                    raise ValueError(f"{name} method {method}")
                # CON-02 uses the expected combination's scale for this kind.
                unit = place.rsplit("_", 1)[1]
                floor = {"N": 1e-4, "Nm": 1e-4, "m": 1e-12, "rad": 1e-12}[unit]
                scale = max(abs(v) for key, values in rows[name].items()
                            if key.endswith("_" + unit) for v in values)
                for i, (actual, derived) in enumerate(zip(vector, result, strict=True)):
                    if abs(actual-derived) > floor + max(1e-6 * abs(actual), 1e-8 * scale):
                        raise ValueError(f"{name}.{place}[{i}] differs from published operands")


def check_omissions(records):
    """Reconcile omissions by case and support, after independent reproduction."""
    data = records["omissions"]
    originals = data["originals_Fy_N"]
    fields(originals["springs"], records["springs"]["arms"], "omitted spring population")
    fields(originals["lifted"], ("A",), "omitted rest population")
    exclusions = set()
    for package, supports in originals.items():
        for support, example in supports.items():
            names = ("source", "target", "own") if package == "lifted" else ("maintenance", "reversed")
            fields(example["cases"], names, f"{package}.{support}")
            for case, row in example["cases"].items():
                path = f"{package}.{case}.{support}"
                source = records[package]["cases"][case]
                actual = source["tips"][support] if package == "lifted" else source[support]
                expected = {"state": actual["state"]}
                if actual["state"] == "left out":
                    exclusions.add(path)
                else:
                    expected["values"] = [actual["support_Fy_N"]]
                if row != expected:
                    raise ValueError(f"{path} inconsistent state or load")
    if exclusions != {*records["combinations"]["exclusions"], "lifted.target.A"}:
        raise ValueError(f"incomplete omitted support identities {exclusions}")
    if originals["lifted"]["A"]["target_source"] != records["lifted"]["cases"]["target"]["source"]:
        raise ValueError("lifted.target.A lost source case")
    if data["columns"] != ["Fy_N", "Mz_Nm", "F1_N", "M3_Nm"] or data["rule"] != "PRD CON-02":
        raise ValueError("omissions component identification or criterion")
    seat = data["S"]
    rows = {**seat["cases"], **seat["results"]}
    # Named and automatic populations can share labels. Check both.
    summaries = data["controls"]["automatic"]
    for key, row in (*rows.items(), *summaries.items()):
        if row["state"] in ("left out", "empty") and ("values" in row or "bounds" in row):
            raise ValueError(f"{key} manufactured a load or extreme")
        for i, pair in enumerate(row.get("bounds", [])):
            for value, source in pair:
                if "values" not in rows[source] or rows[source]["values"][i] != value:
                    raise ValueError(f"{key} invalid governing source {source}")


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
    check_omissions(records)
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
    if name in ("cancellation", "span", "balance"):
        identify_beams(name, data)
    elif name == "snubber":
        identify_snubbers(data)
    elif name == "combinations":
        check_combinations(data)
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
