#!/usr/bin/env python3
"""Exact support references on a section where every tie is exact.

Three frozen generators form the values. This file changes their section and nothing else.

  python3 -I product/reference/supports/generate.py          compare the committed files
  python3 -I product/reference/supports/generate.py --write  write them
"""
from fractions import Fraction as F
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace
import json
import sys

HERE = Path(__file__).resolve().parent
FROZEN = HERE.parent / "validation/references"
OUTSIDE_DIAMETER, WALL = 0.213, 0.0287

MOTION = "w16_nonlinear_motion/generators/w16_nl_reference.py", "1ce9d122b07cf6490113fe1b2d1d01f7890eb0a6137ce4e171838b2e8796b7be"
PRELOAD = "w16_nonlinear_motion_preload/generators/w16_nl_preload_reference.py", "f3402fb28d6efe92e03536fd868448e6d5eb2af41c7039cb63907f1f1b999d6d"
SKEW = "skew_restraints/generators/skew_reference.py", "51550d41c9959344eaff3d12e7f52ec0ad58552ddadca35aa771aa3805c5a498"
OLD_LEAVES = '0.0067387162419501045, "I_m4": 3.213188372067858e-05, "J_m4": 6.426376744135716e-05'


def pi():
    """Machin's formula, to well beyond the digits that a rounded section property needs."""
    def arctan(n):
        return sum(F((-1) ** k, (2 * k + 1) * n ** (2 * k + 1)) for k in range(60))
    return 16 * arctan(5) - 4 * arctan(239)


def properties(diameter, wall):
    """Area, second moment and torsion constant of the annulus, each rounded once."""
    outer = F(diameter) / 2
    inner = outer - F(wall)
    second = pi() * (outer**4 - inner**4) / 4
    return float(pi() * (outer**2 - inner**2)), float(second), float(2 * second)


def load(frozen, replacements, **names):
    """A frozen generator with the stated text replaced. Any other change to it stops here."""
    name, digest = frozen
    source = (FROZEN / name).read_bytes()
    if sha256(source).hexdigest() != digest:
        raise SystemExit(f"{name} is not the frozen generator")
    text = source.decode()
    for old, new in replacements:
        if text.count(old) != 1:
            raise SystemExit(f"{name} does not state {old!r} once")
        text = text.replace(old, new)
    module = {"__name__": Path(name).stem, "__file__": str(FROZEN / name), **names}
    exec(compile(text, name, "exec"), module)
    return SimpleNamespace(**module), module


def agree(checks):
    failed = [row["check"] for row in checks if not row["agrees"]]
    if failed or not checks:
        raise SystemExit(f"closed forms disagree: {failed}")
    return checks


def motion(diameter, wall):
    area, second, torsion = properties(diameter, wall)
    leaves = f'{area!r}, "I_m4": {second!r}, "J_m4": {torsion!r}'
    generator, names = load(MOTION, [(OLD_LEAVES, leaves), ("OD, WALL = 0.206, 0.011", f"OD, WALL = {diameter}, {wall}")])
    enumerate_case, ties = generator.enumerate_case, {}

    def with_ties(model, case):
        """The permitted states of a tie share one equilibrium, so one point serves them all."""
        oracle, states = enumerate_case(model, case)
        weak = [(u, r) for kind, _, u, r in states if kind == "weak"]
        if weak:
            if oracle["strict_states"] or any(point != weak[0] for point in weak):
                raise SystemExit(f"{case['id']} is not a tie")
            oracle["tie"] = {
                kind: {node: [generator.bounds(v) for v in values[6 * i:6 * i + 6]] for i, node in enumerate(model.nodes)}
                for kind, values in zip(("displacements", "reactions"), weak[0])}
        return oracle, states

    names["enumerate_case"] = with_ties
    # Why: The frozen generator would read its own guide only to hash it.
    names["FIXED_FILES"] = ()
    files = generator.build()
    built = json.loads(files["references.json"])
    requests = built["requests"]
    for name, row in requests.items():
        row["document"] = json.loads(files[row.pop("request")])
        del row["request_sha256"]
    checks = agree(built["crosscheck"]) + hanger(generator, requests["c1_hanger"])
    kept = "units", "normalized_section", "elastic_modulus_pa", "shear_modulus_pa", "a3_reduced_closed_form", "requests"
    return {**{key: built[key] for key in kept}, "closed_forms": checks}


def hanger(generator, row):
    """The frozen motion generator omits the hanger's cold load. The frozen preload generator adds it."""
    text = ('_spec = importlib.util.spec_from_file_location("w16_nl_reference_frozen", FROZEN_GEN)\n'
            "ref = importlib.util.module_from_spec(_spec)\n_spec.loader.exec_module(ref)\n")
    law, _ = load(PRELOAD, [(text, "")], ref=generator)
    model = generator.Model(row["document"])
    row["applied_force"], row["support_force"] = {}, {}
    for case in model.cases:
        without, _, _ = law.enumerate_case_law(model, case, law.preloads(model, row["document"], F(0)))
        law.check(f"c1_hanger {case['id']}: no cold load gives the motion generator's rows",
                  json.loads(json.dumps(without)) == row["cases"][case["id"]])
        cold = law.preloads(model, row["document"], F(1))
        oracle, exact, base = law.enumerate_case_law(model, case, cold)
        force = law.closed_form(model, case["id"], exact, base, cold)
        row["cases"][case["id"]] = oracle
        row["applied_force"][case["id"]] = generator.bounds(cold["support:K"][1])
        row["support_force"][case["id"]] = generator.bounds(force)
    return agree(law.CROSS)


def skew(diameter, wall):
    area, second, torsion = properties(diameter, wall)
    generator, _ = load(SKEW, [
        (OLD_LEAVES, f'{area!r}, "I_m4": {second!r}, "J_m4": {torsion!r}'),
        ("OD 0.206 m, wall 0.011 m", f"OD {diameter} m, wall {wall} m")])
    spec, cases = generator.product_cases()
    return {"spec": spec, "cases": cases}


def build(diameter=OUTSIDE_DIAMETER, wall=WALL):
    return {name: (json.dumps(data, indent=1, sort_keys=True) + "\n").encode()
            for name, data in (("motion.json", motion(diameter, wall)), ("skew.json", skew(diameter, wall)))}


def difference(kept, made, place):
    """The first value that differs, by its place in the file."""
    if type(kept) is type(made) and isinstance(kept, (dict, list)) and len(kept) == len(made):
        keys = kept if isinstance(kept, dict) else range(len(kept))
        if isinstance(kept, list) or kept.keys() == made.keys():
            return next(filter(None, (difference(kept[k], made[k], f"{place}.{k}") for k in keys)), None)
    return None if kept == made else f"{place} is {kept!r} and its generator gives {made!r}"


def main():
    for name, data in build().items():
        file = HERE / name
        if "--write" in sys.argv[1:]:
            file.write_bytes(data)
        elif file.read_bytes() != data:
            found = difference(json.loads(file.read_bytes()), json.loads(data), name)
            raise SystemExit(found or f"{name} is not written as its generator writes it")
        print(name, "written" if "--write" in sys.argv[1:] else "reproduced")


if __name__ == "__main__":
    main()
