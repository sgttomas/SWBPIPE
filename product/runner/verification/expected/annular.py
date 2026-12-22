"""Replay the original public annular frames and check independently calculated reactions."""

from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
import math
from pathlib import Path

from product.reference.archive import encode, identity
from product.reference.comparison import compare_expected

from . import alternate, live
from .population import require

NAMES = "f1d60a5a03d984b9b710e90c2d69d5de6e22c8ea77019272f81d8ac90c826a41"
SOURCES = "adf30aad123e14111cae747739e85ff0969552d161e065e1a371897f723ba760"
FOLDER = Path("validation/references/annular_bend_elasticity")
CONTRACTS = {"eb": "preview-physics-2", "timoshenko": "preview-physics-timoshenko-1"}
MODES = ("sparse_interactive", "dense_scrutiny")
COMPONENTS = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")


def frames(root):
    names = json.loads((root / FOLDER / "figures.json").read_bytes())["inputs"]["models"]
    require(identity(names) == NAMES, "changed annular frame list")
    documents = {name: (root / "validation/caepipe_benchmark/models" / name).read_bytes() for name in names}
    require(identity({n: sha256(v).hexdigest() for n, v in documents.items()}) == SOURCES,
            "changed annular frame documents")
    return {name: json.loads(data)["model"] for name, data in documents.items()}


def request(model, straight):
    require(straight in CONTRACTS and "model_settings" not in model and "pressure_contract" not in model,
            "unexpected annular model options")
    body = dict(model=deepcopy(model), materials=[])
    if straight == "timoshenko":
        body["model"]["model_settings"] = dict(shear_model="timoshenko_annulus_energy_v1")
    return body


def inventory():
    return [dict(name=name, request=identity(dict(model=model, materials=[])),
                 cases=[c["id"] for c in model["load_cases"]])
            for name, model in frames(Path("product/reference")).items()]


def reconcile(before, after, transfer):
    """Check each trial against the inputs, including an omission common to both runs."""
    expected = {(name, straight, mode): identity(request(model, straight))
                for name, model in frames(Path("product/reference")).items()
                for straight, mode in product(CONTRACTS, MODES)}
    outputs = []
    for report in (before, after):
        rows = report["runs"]
        requests = {(r["name"], r["straight"], r["mode"]): r["request"] for r in rows}
        require(len(rows) == len(expected) and requests == expected, "incomplete annular comparisons")
        require(all(0 <= r["maximum_use"] <= 1 and len(bytes.fromhex(r["response"])) == 32 for r in rows),
                "missing annular evidence")
        outputs.append({(r["name"], r["straight"], r["mode"]): r["response"] for r in rows})
    if transfer:
        require(outputs[0] == outputs[1], "annular admission or publication changed during transfer")
    return len(expected) * 24


def reactions(envelope, model, straight, mode, *, product_route=False):
    if product_route:
        from ..route_replay import exact

        exact(envelope, "annular " + straight)
        return reaction_rows(envelope, model, mode)
    contract = "openpipestress.result_semantics/0.3.0/" + CONTRACTS[straight]
    require(envelope["producer"]["semantic_contract_id"] == contract, "wrong annular shear model")
    return reaction_rows(envelope, model, mode)


def reaction_rows(envelope, model, mode):
    """Read both load cases after the caller checks its entry's semantic contract."""
    require(envelope["status"]["mechanics"] == "MECHANICS_SOLVED"
            and not any(d["severity"] == "blocking" for d in envelope["diagnostics"]), "annular solve blocked")
    cases = {case["id"] for case in model["load_cases"]}
    supports = {s["id"] for s in model["supports"]}
    require(len(cases) == len(supports) == 2, "wrong annular frame population")
    modes, found = set(), {}
    for row in envelope["results"]:
        if row["kind"] not in ("linear_solver_mode_basis", "support_reaction_component_v2"):
            continue
        basis, meta = row["basis_ref"], row["metadata"]
        case = basis["ref_id"]
        require(basis["ref_type"] == "load_case" and case in cases, "wrong annular load case")
        if row["kind"] == "linear_solver_mode_basis":
            require(case not in modes and "solver_mode=" + mode + ";" in meta["basis"]
                    and "dense_fallback=false;" in meta["basis"], "wrong annular solver mode")
            modes.add(case)
            continue
        component = meta["component"]
        key = case, row["entity_ref"], component
        require(key not in found and meta["coordinate_system"] == "global"
                and row["unit"] == ("N" if component.startswith("F") else "N*m")
                and type(row["value"]) in (int, float) and math.isfinite(row["value"]), "invalid annular reaction")
        found[key] = row["value"]
    require(modes == cases and found.keys() == set(product(cases, supports, COMPONENTS)),
            "incomplete annular response")
    return found


def comparison(body, case, reference, observed):
    """Use the agreement allowance per case without adding generated values to the carried set."""
    address = dict(reference=str(FOLDER), case=case, request=identity(body), states={}, solved=True)
    wanted, measured = [], []
    nodes = {s["id"]: s["node"] for s in body["model"]["supports"]}
    require(reference.keys() == nodes.keys(), "unexpected reference support")
    for support, entries in reference.items():
        require(set(entries) == {*COMPONENTS, "node"} and entries["node"] == nodes[support],
                "unexpected reference components or node")
        for component in COMPONENTS:
            kind, unit = ("force", "N") if component.startswith("F") else ("moment", "N*m")
            attrs = dict(id=support + "/" + component, kind=kind, unit=unit)
            wanted.append(dict(**attrs, value=float(entries[component])))
            measured.append(dict(**attrs, value=observed[case, support, component]))
    return compare_expected(dict(**address, values=wanted), dict(**address, values=measured))


def compare(body, case, reference, observed):
    result = comparison(body, case, reference, observed)
    require(result.passed and len(result.measurements) == 12, f"{case}: annular thin-frame calculation disagrees")
    return max(float(m.error / m.allowance) for m in result.measurements)


def check(inputs, *, product_route=False):
    from ..route_bindings import direct_entries

    for builds, product in direct_entries(live.builds):
        report = _check(inputs, builds, product or product_route)
    return report


def _check(inputs, builds, product_route):
    from product.reference.validation.references.annular_bend_elasticity.generators import frame_solver

    models = frames(Path("product/reference"))
    for tool in builds:
        frames(tool.root if tool.earlier else tool.root / "product/reference")
    metadata = live.metadata()
    runs = []
    for item in inputs:
        name = item["name"]
        model = models[name]
        for straight in CONTRACTS:
            body = request(model, straight)
            if straight == "eb":
                require(identity(body) == item["request"], "substituted original annular document")
            truth = frame_solver.solve(deepcopy(model), straight=straight, arc="thin")["cases"]
            require(set(item["cases"]) == truth.keys(), "incomplete annular reference")
            for mode in MODES:
                responses = []
                for tool in builds:
                    raw = tool.invoke("value", mode, data=encode(body))
                    admission, solve = json.loads(raw)
                    require("Ok" in admission and "Ok" in solve, name + " refused")
                    envelope = solve["Ok"]
                    trial = dict(request=body, reason="direct reference")
                    require(encode(envelope) == alternate.replay(trial, tool, mode, metadata),
                            name + " differs at the runner")
                    observed = reactions(envelope, model, straight, mode, product_route=product_route)
                    use = max(compare(body, case, reference["reactions"], observed) for case, reference in truth.items())
                    responses.append(raw)
                require(live.agreed(responses), name + " changed during transfer")
                runs.append(dict(name=name, straight=straight, mode=mode, request=identity(body),
                                 response=sha256(raw).hexdigest(), maximum_use=use))
    expected = set(product(models, CONTRACTS, MODES))
    require(len(runs) == len(expected) == 136 and {(r["name"], r["straight"], r["mode"]) for r in runs} == expected,
            "missing or duplicate annular trial")
    return dict(documents=len(models), cases=sum(len(item["cases"]) for item in inputs),
                supplemental_reactions=len(runs) * 24, runs=runs)
