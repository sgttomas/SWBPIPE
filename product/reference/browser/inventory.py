"""Bind the captured inputs to the earlier Git tree independently of the window client."""
from collections import Counter
from fractions import Fraction
from hashlib import sha1, sha256
import json
import math
import subprocess

from product.reference.archive import identity, lines
from product.reference.capture.suites import ROOT, REVISION
from product.reference.raw.sources import MODES
from .compare import DATA, HERE, bits, number, require, text_index
from .solves import ROOTS, embedded, issued


def git(*args):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT)


def pinned(folder):
    original = json.loads((HERE / "answers.json").read_text())
    require(original["revision"] == REVISION, "wrong capture revision")
    actual = {file.name: sha256(file.read_bytes()).hexdigest() for file in folder.iterdir()}
    require(actual == original["files"], "missing, extra or altered browser capture member")


def pointer(item, location=""):
    yield location, item
    if isinstance(item, list):
        for i, value in enumerate(item):
            yield from pointer(value, f"{location}/{i}")
    elif isinstance(item, dict):
        for key, value in item.items():
            token = key.replace("~", "~0").replace("/", "~1")
            yield from pointer(value, location + "/" + token)


def evidence_files():
    files = {}
    for entry in git("ls-tree", "-r", "-z", REVISION, "--", *ROOTS).decode().split("\0"):
        if entry.endswith(".json"):
            info, name = entry.split("\t")
            mode, kind, identifier = info.split()
            require(mode == "100644" and kind == "blob", f"unexpected evidence file {name}")
            files[name] = identifier
    require(len(files) == 395, "incomplete earlier file inventory")
    return files


def controls(documents, texts, numbers, shear):
    cases = "fixtures/canonical_hash/cases.json"
    hashes = json.loads(git("show", f"{REVISION}:{cases}"))["cases"]
    require(len(hashes) == 20, "missing canonical hash controls")
    for i, example in enumerate(hashes):
        row = documents.pop(("hash", cases, f"/cases/{i}/input_json"))
        require(texts[row["text"]] == example["input_json"], "wrong hash input")
        require(texts[row["old"]["bytes"]] == example["expected_canonical"] and
                row["old"]["sha256"] == example["expected_sha256"], "unexpected earlier hash")
    for raw in ["-0", "-0.0", "9007199254740991", "9007199254740992", "9007199254740993",
                "9007199254740993.0", "9007199254740992.5", "1e80", "-1e80", "1.00000000000000001"]:
        row = documents.pop(("hash", "controls", raw))
        require(texts[row["text"]] == raw, "changed boundary input")
    for path, key, member, total in (
        ("fixtures/operating_conditions/preview_parity.json", "rows", "model", 14),
        ("fixtures/model_operations/condition_set_contract_corpus.json", "cases", "base_model", 25),
    ):
        examples = json.loads(git("show", f"{REVISION}:{path}"), parse_int=float)[key]
        require(len(examples) == total, f"missing condition controls in {path}")
        for i, example in enumerate(examples):
            row = documents.pop(("condition", path, f"/{key}/{i}/{member}"))
            require(json.loads(texts[row["text"]], parse_int=float) == example[member], "wrong condition model")
            if key == "rows":
                require(row["preview"] == example["preview"], f"changed fixture preview {i}")
    numbers.update(bits(n) for n in [1000000000000000.25, -0., 0., 1e-7, 1e21, 1e80,
                                     2 ** 53 - 1, 2 ** 53, math.ulp(0.)])
    for unit in ("Pa", "kPa", "MPa", "GPa", "bar", "psi", "ksi"):
        for ratio in (-1., math.nextafter(-1., 0.), 0., .3, math.nextafter(.5, 0.), .5):
            shear["controls", unit + "/" + bits(ratio)] = bits(200.), unit, bits(ratio)
    for key, value, unit in (("zero", 0., "Pa"), ("invalid-unit", 200., "m"), ("subnormal", math.ulp(0.), "Pa")):
        shear["controls", key] = bits(value), unit, bits(.3)


def scalar(value, unit):
    if isinstance(value, dict):
        require(value.get("unit", unit) == unit, f"unexpected material unit {value}")
        value = next(value[key] for key in ("value", "binary64", "exact") if key in value)
    if isinstance(value, str):
        coefficient, scale, power = value.removesuffix(" " + unit).partition("*2^")
        value = Fraction(coefficient)
        if scale:
            value *= Fraction(2) ** int(power)
    return bits(float(value))


def material_fields(item):
    """Pair the reference and section fields using the source's Pa and dimensionless units."""
    for key, value in item.items():
        if key in ("elastic_modulus_Pa", "elastic_modulus_pa", "point0_E_Pa", "point1_E_Pa"):
            ratio = "poisson_ratio" if "poisson_ratio" in item else "poisson_ratio_exact_route"
        elif key in ("E", "E_Pa", "E_pa", "E_installation", "E_operating"):
            ratio = "nu" if "nu" in item else "nu_derived"
        elif key == "selected_E":
            ratio = "selected_nu"
        else:
            continue
        if item.get(ratio) is not None:
            yield key, value, ratio
    if "poisson_ratio" in item and "points" in item:
        for temperature, point in item["points"].items():
            yield f"points/{temperature}/E", point["E"], "poisson_ratio"


def inspect_file(name, oid, documents, texts, numbers, shear, results, requests):
    row = documents.pop(("file", name, ""))
    data = texts[row["text"]].encode()
    blob = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
    require(blob == oid, f"input does not match the original file {name}")
    raw = json.loads(data, parse_int=float)
    wire = documents.pop(("window", name, ""))
    require(json.loads(texts[wire["text"]], parse_int=float) == raw, f"changed window input {name}")
    found = Counter()
    for where, item in pointer(raw):
        if isinstance(item, float):
            found["numbers"] += 1
            numbers[bits(item)] += 1
        if not isinstance(item, dict):
            continue
        if item.get("document_kind") == "openpipestress.product_preview.model":
            found["models"] += 1
            if where:
                nested = documents.pop(("model", name, where))
                require(json.loads(texts[nested["text"]], parse_int=float) == item, f"wrong nested model {name}{where}")
        if item.get("document_kind") == "openpipestress.product_preview.mechanics_result":
            found["results"] += 1
            results[name, where] = item
        e, ratio = item.get("elastic_modulus"), item.get("poisson_ratio")
        if isinstance(e, dict) and isinstance(ratio, dict):
            require(ratio["unit"] == "1", f"unsupported ratio in {name}")
            shear[name, where] = bits(e["value"]), e["unit"], bits(ratio["value"])
            found["materials"] += 1
        elif isinstance(e, float) and isinstance(ratio, float):
            shear[name, where] = bits(e), raw["units"]["elastic_modulus"], bits(ratio)
            found["materials"] += 1
        for field, modulus, key in material_fields(item):
            shear[name, f"{where}/{field}", f"{where}/{key}"] = scalar(modulus, "Pa"), "Pa", scalar(item[key], "1")
    for where, request in embedded(json.loads(data)):
        requests[name, where] = identity(request)
    require(found == Counter(row["census"]), f"wrong input counts {name}")
    return found


def check_shear(shear, folder):
    for row in lines(folder / "shear.jsonl.gz"):
        expected = shear.pop((row["path"], row["pointer"]))
        require(expected == (row["modulus"], row["unit"], row["ratio"]), "wrong shear inputs")
    require(len(shear) == 1211, "missing additional material inputs")
    for row in lines(folder / "material-shear.jsonl.gz"):
        key = (row["path"], row["pointer"], row["ratioPointer"])
        expected = shear.pop(key, None)
        require(expected == (row["modulus"], row["unit"], row["ratio"]), f"wrong material inputs {key}")
    require(not shear, "missing shear computation")


def check_inputs(folder):
    texts = text_index(folder)
    documents, numbers, shear, results, requests = {}, Counter(), {}, {}, {}
    used = set()
    for row in lines(folder / "documents.jsonl.gz"):
        key = tuple(row[field] for field in ("kind", "path", "pointer"))
        require(key not in documents, f"repeated input {key}")
        documents[key] = row
        used.add(row["text"])
        for name in ("old", "checked"):
            if "refusal" not in row[name]:
                require(row[name]["sha256"] == row[name]["bytes"], f"unbound canonical bytes {key}")
                used.add(row[name]["bytes"])
    require(used == texts.keys(), "missing or unused text")
    totals = Counter()
    for name, oid in evidence_files().items():
        totals.update(inspect_file(name, oid, documents, texts, numbers, shear, results, requests))
    require(totals == Counter(numbers=711019, materials=274, models=352, results=3), "missing evidence inputs")
    controls(documents, texts, numbers, shear)
    require(not documents, "unexpected document")
    for row in lines(folder / "display.jsonl.gz"):
        require(numbers.pop(row["input"]) == row["uses"], "wrong number of occurrences")
    require(not numbers, "missing number")
    check_shear(shear, folder)
    return results, requests


def indices(file):
    for i, (key, value) in enumerate(lines(file)):
        require(i == key, f"missing or repeated index {key}")
        yield value


def result_inputs(folder, sources, models):
    previous = {(origin, entry, MODES[mode]): identity(request) for origin, entry, mode, request, _ in issued()}
    require(len(previous) == 8082, "changed coverage of original calls")
    rows = list(indices(folder / "rows.jsonl.gz"))
    readings = list(indices(folder / "readings.jsonl.gz"))
    row_ids, answer_ids = set(), set()
    found = Counter()
    for call in lines(folder / "solves.jsonl.gz"):
        key = tuple(call["origin"])
        actual = None
        if "entry" not in call:
            actual = sources.pop(key)["results"]
        elif key[0] in ("archive", "refusal"):
            expected = previous.pop((key, call["entry"], call["mode"]))
            require(call["request"] == expected, f"wrong archived input {key}")
        else:
            require(call["entry"] == "value" and call["mode"] == "sparse_interactive" and
                    call["request"] == models.pop(key), f"wrong evidence input {key}")
        if "refusal" in call:
            require("values" not in call and actual is None, "rows from a refused call")
            found["refused"] += 1
            continue
        if actual is not None:
            require(len(actual) == len(call["values"]), f"missing original rows {key}")
        found["sources"] += 1
        for i, (location, scalar, semantic) in enumerate(call["values"]):
            row_ids.add(location)
            answer_ids.add(semantic)
            require(math.isfinite(number(scalar)), "invalid reading")
            if actual is not None:
                original = actual[i].copy()
                require(bits(original.pop("value")) == scalar and rows[location] == original,
                        f"changed witness value or location {key} {i}")
            answer = readings[semantic]
            require(("recorded" in answer) == bool(call["binding"]), "wrong reader binding")
            found["rows"] += 1
            found["recorded"] += int("recorded" in answer)
            found["rejected"] += int(not answer["live"]["ok"])
    require(not previous and not models and not sources, "incomplete result coverage")
    require(row_ids == set(range(len(rows))) and answer_ids == set(range(len(readings))), "unused or missing entries")
    require(found == Counter(sources=8294, rows=3609964, rejected=1644, refused=143, recorded=3608320),
            f"result inventory differs {found}")
    return found


def check(folder=DATA):
    pinned(folder)
    return result_inputs(folder, *check_inputs(folder))
