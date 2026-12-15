"""Check the straight-pipe model through the typed solve and the real headless runner."""
from hashlib import sha256
import json
import math
from pathlib import Path
import tempfile

from product.checks import changeset
from product.reference.archive import encode, identity, inventory
from product.reference.comparison import compare_expected
from . import prepare, replay
from .expected.live import present_metadata
from .expected.population import require

NAMES = ("ux", "uy", "uz", "Fx", "Fy", "Fz", "Mx", "My", "Mz")
MODES = ("sparse_interactive", "dense_scrutiny")


def hand(sign):
    """Support on pipe. F is at (L, 0, 0) in metres, with unequal transverse components."""
    length, diameter, wall, modulus = 2., .2, .01, 200e9
    y, z = sign * 1000., -400.
    inertia = math.pi * (diameter**4 - (diameter - 2 * wall)**4) / 64
    compliance = length**3 / (3 * modulus * inertia)
    return [0., y * compliance, z * compliance, 0., -y, -z, 0., z * length, -y * length]


def observed(answer):
    require(answer["model_ref"] == "cantilever" and answer["status"]["mechanics"] == "MECHANICS_SOLVED",
            f"cantilever not solved: {answer['diagnostics'][:3]}")
    require("pressure" in answer["producer"]["semantic_contract_id"], "cantilever on wrong route")
    rows = {r["id"]: r for r in answer["results"]}
    require(len(rows) == len(answer["results"]), "repeated result identity")
    readings = []
    for i, name in enumerate(NAMES):
        prefix = "result:disp:tip:" if i < 3 else "result:support-action:4:case:6:anchor:"
        row = rows[prefix + name]
        require(row["basis_ref"] == dict(ref_id="case", ref_type="load_case")
                and row["entity_ref"] == ("tip" if i < 3 else "anchor")
                and row["metadata"]["coordinate_system"] == "global", f"wrong cantilever association {name}")
        if i >= 3:
            require(row["metadata"]["sign_convention"].startswith("support-on-pipe"),
                    f"wrong action convention {name}")
        require(row["unit"] == ("mm", "N", "N*m")[i // 3], f"wrong unit for {name}")
        readings.append(row["value"] * (.001 if i < 3 else 1))
    return readings


def comparison(key, sign, actual):
    def reading(values):
        return dict(reference="cantilever", solved=True, states={}, request=key, case="case",
                    values=[dict(id=name, kind=("displacement", "force", "moment")[i // 3],
                                 unit=("m", "N", "N*m")[i // 3], value=value)
                            for i, (name, value) in enumerate(zip(NAMES, values, strict=True))])
    return compare_expected(reading(hand(sign)), reading(actual))


def original_hanger(root):
    key = "f989b4980985efffb0a555d373397866343c7c2afb13359b7cccb3e972c65357"
    item, = (row for row in inventory(root / "product/reference/baseline") if row["id"] == key)
    require(identity(item["request"]) == key, "changed original hanger request")
    support, = (row for row in item["request"]["model"]["supports"] if row["id"] == "support:K18")
    require(support["restraints"] == ["UZ"] and support["family"] == "spring_hanger"
            and support["hanger"]["hanger_type"] == "\ufeff", "changed historical hanger assignment")
    return item["request"]["model"], support


def run(build):
    crates = {name: prepare.library(build.profile, name)
              for name in ("open_pipe_stress_product_physics", "open_pipe_stress_canonical_json", "serde_json")}
    prepare.compile_rust(build.profile, Path(__file__).with_suffix(".rs"), build.profile / "straight", crates)
    results = {}
    for line in build.call("straight", encode(original_hanger(build.root))).splitlines():
        trial = json.loads(line)
        system, sign, mode, key = (trial[name] for name in ("system", "sign", "mode", "identity"))
        tag = (system, sign, mode)
        require(tag not in results and key == sha256(trial["text"].encode()).hexdigest(),
                f"duplicate or misbound model {tag}")
        body = dict(request=present_metadata(), solve=dict(preview_model=trial["request"]))
        code, response = build.command("solve", body, "--solver-mode", mode)
        answer = response["mechanics_envelope"]
        require(code == 0 and encode(answer) == encode(trial["answer"]), f"typed and runner answers disagree {tag}")
        answers = observed(answer)
        checked = comparison(key, sign, answers)
        require(checked.passed and len(checked.measurements) == 9, f"cantilever {tag}: {checked.failures}")
        for position in (1, 2, 4, 5, 7, 8):
            altered = list(answers)
            altered[position] *= -1
            require(not comparison(key, sign, altered).passed, f"reversed {NAMES[position]} went undetected")
        results[tag] = key, answers
        print("Cantilever", *tag, key, answers, flush=True)
    require(set(results) == {(system, sign, mode) for system in ("SI", "mixed", "US")
                             for sign in (1, -1) for mode in MODES}, "incomplete cantilever trials")
    require(len({key for key, _ in results.values()}) == 6, "input identity changed across modes or collapsed")
    for (system, sign, mode), (key, _) in results.items():
        require(key == results[system, sign, MODES[1]][0], "solver mode changed model identity")
        other, stale = results[system, -sign, mode]
        fail = comparison(key, sign, stale)
        require(key != other and [f.result for f in fail.failures] == ["uy", "Fy", "Mz"],
                "stale cantilever response not distinguished from the new state")
    return dict(solves=len(results), checked=9 * len(results), sign_controls=6 * len(results),
                stale_controls=len(results))


if __name__ == "__main__":
    root = prepare.ROOT
    revision = changeset.commit(root, "HEAD")
    with tempfile.TemporaryDirectory(prefix="straight-model-") as tmp:
        work = Path(tmp).resolve()
        source = work / "source"
        prepare.export(root, revision, source)
        profile = prepare.compile_runner(source, work / "objects")
        print(revision, run(replay.Build(source, profile, False)))
