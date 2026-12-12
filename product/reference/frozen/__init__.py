"""DEL-02-02 frozen inputs. No solver, admission or comparison runs here."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from product.reference.archive import DATA, encode, identity, lines
from product.reference.raw.sources import CE_TEST, MODES, _current

from .pins import PINS


PACKAGES = Path(__file__).resolve().parents[1] / "validation/references"
BASE = "base result (static; also the expected result of every variant)"
CE = "rt_a3_constant_effort"
SNUBBER = "snubber_static"


def check_bytes(packages):
    """These pins include both current and historical manifests as data."""
    for path, digest in PINS.items():
        file = packages / path
        if file.is_symlink() or not file.is_file() or sha256(file.read_bytes()).hexdigest() != digest:
            raise ValueError(f"changed or missing frozen source {path}")


def _quantities(name, source, model):
    """Enumerate quantities from geometry and restraint IDs independently of the rows."""
    if set(source["nodes_m"]) != {n["id"] for n in model["nodes"]}:
        raise ValueError(f"{name} node mismatch")
    members = {m["id"]: (m["from"], m["to"]) for m in model["pipe_segments"]}
    if members != {mid: (i, j) for mid, i, j, _ in source["members"]}:
        raise ValueError(f"{name} member mismatch")
    supports = {s["id"]: s for s in model["supports"]}
    for node in source["nodes_m"]:
        for axis in "XYZ":
            yield f"u.{node}.U{axis}", "translation", node
            yield f"th.{node}.R{axis}", "rotation", node
    for node, group in source["supports"].items():
        rigid = f"rigid:{node}"
        if group["rigid"]:
            support = supports.pop(rigid)
            if support["node"] != node or set(support["restraints"]) != set(group["rigid"]):
                raise ValueError(f"{name} changed restraint {rigid}")
        for dof in group["rigid"]:
            yield f"R.{node}.{dof}", "force" if dof[0] == "U" else "moment", rigid
        for ordinal, spring in enumerate(group["springs"]):
            sid = f"spring:{node}:{ordinal}"
            support = supports.pop(sid)
            if spring["kind"] != "rotation" or support["node"] != node or support["family"] != "spring":
                raise ValueError(f"{name} changed rotational spring {sid}")
            for axis in "XYZ":
                yield f"S.{node}.{ordinal}.M{axis}", "moment", sid
    if supports:
        raise ValueError(f"{name} unexpected supports {list(supports)}")
    for member in members:
        yield f"N.{member}", "force", member
        yield f"T.{member}", "moment", member
        for station in ("i", "mid", "j"):
            yield f"Mb.{member}.{station}", "moment", member
        yield f"tw.{member}", "twist", member
        yield f"ext.{member}", "extension", member


def _rows(name, source, model):
    if source["basis"] != "intended":
        raise ValueError(f"{name} unexpected reference basis")
    original = source["expected"]
    rows = {row[0]: row for row in original}
    if len(rows) != len(original) or len(rows) != source["counts"]["values"]:
        raise ValueError(f"{name} duplicate or missing source row")
    units = {"translation": "length", "extension": "length", "twist": "rotation"}
    result = {}
    for key, kind, entity in _quantities(name, source["model"], model):
        row = rows.pop(key, None)
        if row is None or row[2] != kind:
            raise ValueError(f"{name} missing or incompatible quantity {key}")
        # Keep complete rows, including decimal strings and cancellation diagnostics.
        result[key] = {
            "entity": entity, "unit": source["units"][units.get(kind, kind)],
            "source_row": row,
            "use": "derived relative motion" if kind in {"extension", "twist"} else "result",
        }
    if rows:
        raise ValueError(f"{name} unmapped source quantities {list(rows)}")
    return result


def _j7(t3, census, calls, inputs):
    old = census["t3_r1"]["cases"]
    cases = {c["id"]: c for c in census["j7_inputs"]["cases"]}
    modes = {(e["id"], e["mode"]): e["public"]["error"] for e in census["j7_expected"]["entries"]
             if e["public"]["outcome"] == "refused_before_envelope"}
    if set(modes) != {(name, mode) for name in old for mode in MODES.values()}:
        raise ValueError("J7 frozen inputs and refusal outcomes disagree")
    result = {}
    for event in calls:
        if (event["request"] is not None or "t3_r1" not in event["packages"]
                or not event["test"].split("::")[-1].startswith("j7_rf_census_rf_")):
            continue
        name, mode, key = event["source"]["id"], event["mode"], event["input"]
        expected = modes.pop((name, MODES[mode]), None)
        if (not expected or event["entry"] != "value" or event["outcome"] != {"error": expected}
                or key not in inputs or identity(inputs[key]) != key):
            raise ValueError(f"{name} changed pre-parse refusal in {mode}")
        case = cases[name]
        source = t3["cases"][name]
        if (encode(source) != encode(old[name]) or identity(_current(case["request"])) != key
                or event["source"] != {"package": "t3_r1", "family": source["family"], "id": name}
                or case["family"] != source["family"] or case["basis"] != source["basis"]):
            raise ValueError(f"{name} J7 source mismatch")
        if name not in result:
            model = inputs[key]["model"]
            load, = model["load_cases"]
            if load["label"] != name:
                raise ValueError(f"{name} J7 load case mismatch")
            result[name] = {
                "input": key, "load_case": load["id"], "family": source["family"],
                "basis": source["basis"], "original_value_refusals": {},
                "rows": _rows(name, source, model),
            }
        result[name]["original_value_refusals"][mode] = expected
    if modes:
        raise ValueError(f"missing J7 refusal {sorted(modes)}")
    families = Counter(item["family"] for item in result.values())
    if (families != {"RF-RANGE": 19, "RF-CANCEL": 10}
            or len({item["input"] for item in result.values()}) != 29
            or sum(len(item["rows"]) for item in result.values()) != 2007):
        raise ValueError("incomplete J7 case or quantity population")
    return result


def _snubbers(source):
    """Only unmarked uses. Marked two-step cases belong to DEL-02-03."""
    result = {}
    for case in source["cases"]:
        variants = {}
        for variant in case["variants"]:
            names = [s["id"] for s in variant["snubbers"]]
            variants[variant["id"]] = {
                "marked": False, "blocking": False, "expected": case[BASE],
                "snubbers": {name: source["snubbers"][name] for name in names},
                "acted": {name: False for name in names},
            }
        result[case["id"]] = {"loads": case["loads"], "model": case["model"], "variants": variants}
    return result


def _effort(package, census, calls, inputs):
    case = package["cases"][10]
    combo = case["results"]["combinations"][8]
    # Compare the historical wording as evidence, then omit the obsolete gate
    # from the combination a consumer must exercise under REQ-018.
    captured = {"case": 10, "label": case["label"], "model": package["model"],
                "inputs": case["inputs"], "combination": 8, "stated": combo}
    if encode(captured) != encode(census[CE]) or combo["combination"] != "2^53*A - 2^53*B":
        raise ValueError("changed constant-effort case 10 combination 8")
    captured["stated"] = {k: v for k, v in combo.items() if k != "gate"}
    observed = {"value": {}, "typed": {}}
    for call in calls:
        if call["test"] != CE_TEST:
            continue
        entry, mode = call["entry"], call["mode"]
        if call["source"] != {"package": CE, "case": 10, "combination": 8} or mode in observed[entry]:
            raise ValueError("wrong or duplicate CE2 call")
        if entry == "value":
            raw = inputs[call["input"]]
            authored, = raw["model"]["combinations"]
            terms = [{"load_case": "case:A", "factor": float(2**53)},
                     {"load_case": "case:B", "factor": -float(2**53)}]
            if (call["request"] is not None or identity(raw) != call["input"]
                    or authored["id"] != "combination:ce2-p53" or encode(authored["terms"]) != encode(terms)):
                raise ValueError("changed large-factor input")
        elif call["request"] != call["input"]:
            raise ValueError("changed CE2 typed call")
        observed[entry][mode] = call["input"]
    if any(set(records) != set(MODES) or len(set(records.values())) != 1 for records in observed.values()):
        raise ValueError("missing CE2 call")
    return dict(captured, original_inputs=observed)


def inventory(packages=None, data=DATA):
    """Index frozen sources and the original pre-parse inputs by identity."""
    packages = PACKAGES if packages is None else packages
    check_bytes(packages)
    census, = lines(data / "sources.jsonl.gz")
    calls = [event for event in lines(data / "calls.jsonl.gz")
             if "t3_r1" in event["packages"] or event["test"] == CE_TEST]
    raw = {event["input"] for event in calls if event["request"] is None}
    inputs = {row["id"]: row["input"] for row in lines(data / "inputs.jsonl.gz") if row["id"] in raw}
    t3 = json.loads((packages / "t3_r1/REFERENCES/references.json").read_bytes())
    ce = json.loads((packages / CE / "references.json").read_bytes())
    snubber = json.loads((packages / SNUBBER / "references.json").read_bytes())
    return {
        "j7": _j7(t3, census, calls, inputs),
        "conventions": t3["conventions"],
        CE: _effort(ce, census, calls, inputs),
        SNUBBER: _snubbers(snubber),
        "snubber_model": snubber["model"],
        "snubber_conventions": snubber["conventions"],
    }
