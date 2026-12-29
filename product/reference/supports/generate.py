#!/usr/bin/env python3
"""Independent support calculations from three frozen generators.

motion.json and skew.json use a section where every tie is exact. skew_bounds.json
uses the original dimensions and rounds each annulus operation before the
rational calculation of the support, so the bounds refer to the solved section.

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


def member_forces(generator, model, u, groups):
    """Signed forces and moments of each pipe at its ends and three stations, in its own axes.

    At an end the node acts on the pipe. At a station the part toward end j acts on the part toward end i.
    """
    result = {}
    for pipe, stiffness, turn, length, dofs in model.members:
        nodal = [sum(a * u[d] for a, d in zip(row, dofs)) for row in stiffness]
        ends = [sum(a * b for a, b in zip(row, nodal)) for row in turn]
        places = {"end_i": ends[:6], "end_j": ends[6:]}
        for name, part in (("quarter_1", F(1, 4)), ("midspan", F(1, 2)), ("quarter_3", F(3, 4))):
            cut = [-value for value in ends[:6]]
            cut[4] -= part * length * ends[2]
            cut[5] += part * length * ends[1]
            places[name] = cut
        for name, values in places.items():
            for kind, part in (("axial", values[:1]), ("shear", values[1:3]), ("torsion", values[3:4]), ("bending", values[4:])):
                if generator.sqrt_bounds(sum(value * value for value in part)) != groups[pipe][name][kind]:
                    raise SystemExit(f"{pipe} {name} {kind} differs from the frozen generator")
        result[pipe] = {name: [generator.bounds(value) for value in values] for name, values in places.items()}
    return result


def motion(diameter, wall):
    area, second, torsion = properties(diameter, wall)
    leaves = f'{area!r}, "I_m4": {second!r}, "J_m4": {torsion!r}'
    generator, names = load(MOTION, [(OLD_LEAVES, leaves), ("OD, WALL = 0.206, 0.011", f"OD, WALL = {diameter}, {wall}")])
    enumerate_case, published, rows = generator.enumerate_case, generator.published, []

    def keeping_rows(*arguments):
        rows.append(published(*arguments))
        return rows[-1]

    def with_members_and_ties(model, case):
        """The admitted states of a tie give one answer, down to each support's own force."""
        rows.clear()
        oracle, states = enumerate_case(model, case)
        answers = []
        for (kind, _, u, _), (groups, signed, displacements) in zip(states, rows, strict=True):
            answers.append((kind, {
                "displacements": displacements, "members": member_forces(generator, model, u, groups),
                "signed": {support: {"components": row["components"]} for support, row in signed.items()}}))
        strict = [answer for kind, answer in answers if kind == "strict"]
        for state, answer in zip(oracle["strict_states"], strict, strict=True):
            state["members"] = answer["members"]
        ties = [answer for kind, answer in answers if kind == "weak"]
        if ties:
            if strict or any(answer != ties[0] for answer in ties):
                raise SystemExit(f"{case['id']} is not a tie with one answer")
            oracle["tie"] = ties[0]
        return oracle, states

    names["enumerate_case"], names["published"] = with_members_and_ties, keeping_rows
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
    row["applied_force"] = {}
    for case in model.cases:
        def solve(scale):
            cold = law.preloads(model, row["document"], F(scale))
            oracle, exact, base = law.enumerate_case_law(model, case, cold)
            (state,), ((_, _, u, _, _),) = oracle["strict_states"], exact
            state["members"] = member_forces(generator, model, u, state["groups"])
            return cold, oracle, exact, base
        _, without, _, _ = solve(0)
        law.check(f"c1_hanger {case['id']}: no cold load gives the motion generator's rows",
                  json.loads(json.dumps(without)) == row["cases"][case["id"]])
        cold, oracle, exact, base = solve(1)
        law.closed_form(model, case["id"], exact, base, cold)
        row["cases"][case["id"]] = oracle
        row["applied_force"][case["id"]] = generator.bounds(cold["support:K"][1])
    return agree(law.CROSS)


def skew(diameter, wall, *, section=None):
    area, second, torsion = section or properties(diameter, wall)
    generator, names = load(SKEW, [
        (OLD_LEAVES, f'{area!r}, "I_m4": {second!r}, "J_m4": {torsion!r}'),
        ("OD 0.206 m, wall 0.011 m", f"OD {diameter} m, wall {wall} m")])
    models = []

    class Kept(generator.Model):
        def __init__(self, *arguments):
            super().__init__(*arguments)
            models.append(self)

    names["Model"] = Kept
    spec, cases = generator.product_cases()
    for case, model in zip(cases, models, strict=True):
        case["supports_at_B"] = supports = {}
        for record in model.records[2:]:
            (row, movement), = record["rows"]
            supports[record["name"]] = {"movement": generator.num(movement), **(
                {"direction": generator.vec(record["direction"])} if record["direction"] else {"axis": "XYZ"[row.index(1) - 6]})}
        for spring in model.springs:
            supports[spring["name"]] = {"direction": generator.vec(spring["c"]), "stiffness": generator.num(spring["k"])}
    return {"spec": spec, "cases": cases}


def skew_bounds():
    """Five original support models on the entered dimensions for the displacement and force bounds."""
    names = {"P_R1_stop", "P_S1_spring", "P_RS_stop_and_spring", "P_R4_guide_plus_stop",
             "P_R4_tiny_restricted_direction"}
    diameter, wall = 0.206, 0.011
    outer = diameter / 2
    inner = outer - wall
    area = float(pi()) * wall * (diameter - wall)
    second = area * (outer**2 + inner**2) / 4
    data = skew(diameter, wall, section=(area, second, 2 * second))
    cases = [case for case in data["cases"] if case["name"] in names]
    assert len(cases) == len(names)
    for case in cases:
        expected = case["expect"]
        expected["records"] = {name: row for name, row in expected["records"].items()
                               if row["kind"] in ("skew_stop", "skew_spring")}
    return {"cases": cases}


def build(diameter=OUTSIDE_DIAMETER, wall=WALL):
    return {name: (json.dumps(data, indent=1, sort_keys=True) + "\n").encode()
            for name, data in (("motion.json", motion(diameter, wall)), ("skew.json", skew(diameter, wall)),
                              ("skew_bounds.json", skew_bounds()))}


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
