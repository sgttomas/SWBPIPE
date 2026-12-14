import copy
import json
import subprocess as sp
from pathlib import Path

from product.reference.archive import encode, identity, inventory

from . import live
from .binding import published
from .live import bins, roots


def check_all():
    path = Path("validation/benchmarks/numerical_integrity/fixtures.json")
    data = json.loads((Path("product/reference") / path).read_bytes())
    if live.builds[0].earlier:
        historical = json.loads(
            sp.check_output(
                ["git", "--no-replace-objects", "-C", roots[0], "show", "a47e75ffc9:" + str(path)]
            )
        )
        assert historical["N"] == data["N"] and historical["NP"]["A"] == data["NP"]["A"]
    names = [
        "N01",
        "N03",
        "N05",
        "N08-positive",
        "N08-negative",
        "N08-small",
        "N08-small-negative",
        "N09-bending",
        "N09-torsion",
    ]
    failures = []
    controls = 0
    catalog = []
    seen = set()
    for item in inventory():
        if "numerical_integrity" not in item["packages"] or not item.get("group"):
            continue
        ident = item["id"]
        request = item["request"]
        assert identity(request) == ident
        model = request["model"]
        (case,) = model["load_cases"]
        assert case["id"] == "case"
        name = model["project"]["id"].removeprefix("reference:")
        if name == "N02-loaded":
            assert model["supports"][0]["restraints"] == ["UX", "UY", "UZ", "RX"]
            name = "N03"
        assert name not in seen
        seen.add(name)
        envs = []
        for tool, base in zip(bins, roots):
            raw = sp.check_output([tool / "value"], input=encode(request), cwd=base)
            live.record_response(ident, raw)
            env = json.loads(raw)[1]["Ok"]
            assert env["status"]["mechanics"] == "MECHANICS_SOLVED"
            envs.append(env)
        assert live.agreed(list(map(encode, envs)))
        loads = case["primitive_loads"]
        if name == "N03":
            assert data["N"][name]["extra_root_RX"]["inertia"] == [5, 0, 0]
            assert [l["magnitude"]["value"] for l in loads] == [0.6, 0.8]
            continue
        k, _, suffix = name.partition("-")
        p = data["N"][k]
        if k == "N08":
            val = {"positive": 1, "negative": -1, "small": 0.1, "small-negative": -0.1}[suffix]
            (p,) = [r for r in p["torque_cases"] if float(r["T_Nm"]) == val]
        if k == "N09":
            p = p[suffix]
        if k == "N01":
            p = {**p, **p["load"]}
        key = next(x for x in ("T_Nm", "tip_MX_Nm", "F_N", "tip_FY_N") if x in p)
        assert len(loads) == 1 and loads[0]["magnitude"]["value"] == float(p[key])
        if k == "N05":
            assert model["supports"][1]["stiffness"]["value"]["value"] == float(p["spring_RX_Nm_per_rad"])
        expected = dict(reference=f"{path}#N/{name}", request=ident, case=case["id"], values=[], states={})
        actual = [dict(expected, solved=True, values=[]) for e in envs]
        for member, oid, kind, unit, wire in [
            ("uy_m", "result:disp:tip:uy", "displacement", "mm", "global_nodal_displacement_y"),
            ("rz_rad", "result:disp:tip:rz", "rotation", "rad", "global_nodal_rotation_z"),
            (
                "root_FY_N",
                "result:support-action:4:case:6:anchor:Fy",
                "force",
                "N",
                "support_reaction_component_v2",
            ),
            (
                "root_MZ_Nm",
                "result:support-action:4:case:6:anchor:Mz",
                "moment",
                "N*m",
                "support_reaction_component_v2",
            ),
            (
                "root_MX_Nm",
                "result:support-action:4:case:6:anchor:Mx",
                "moment",
                "N*m",
                "support_reaction_component_v2",
            ),
            ("theta_root_rad", "result:disp:root:rx", "rotation", "rad", "global_nodal_rotation_x"),
            ("theta_tip_rad", "result:disp:tip:rx", "rotation", "rad", "global_nodal_rotation_x"),
            ("theta_x_rad", "result:disp:tip:rx", "rotation", "rad", "global_nodal_rotation_x"),
            (
                "spring_action_Nm",
                "result:support-action:4:case:4:soft:Mx",
                "moment",
                "N*m",
                "support_reaction_component_v2",
            ),
        ]:
            if member not in p:
                continue
            row = dict(id=oid, kind=kind, unit="m" if unit == "mm" else unit, value=p[member])
            expected["values"].append(row)
            for out, env in zip(actual, envs):
                (r,) = [
                    x for x in env["results"] if x["id"] == oid and x["basis_ref"]["ref_id"] == case["id"]
                ]
                assert r["kind"] == wire and r["unit"] == unit
                out["values"].append(dict(row, published=[published(r)],
                                          value=r["value"] / (1000 if unit == "mm" else 1)))
        report = live.compare("integrity", expected, *actual)
        assert len(report.head.measurements) == len(expected["values"]) > 0
        for idx, m in enumerate(report.head.measurements):
            assert all(m == r.measurements[idx] for r in live.reports(report))
            catalog.append(
                [
                    name,
                    ident,
                    m.result,
                    expected["values"][idx]["value"],
                    m.actual,
                    m.actual,
                    float(m.error),
                    float(m.allowance),
                    m.passed,
                ]
            )
            if not m.passed:
                failures.append(catalog[-1])
            omit = copy.deepcopy(actual[-1])
            omit["values"].pop(idx)
            assert m.result + " missing" in live.judge(expected, *actual[:-1], omit).head.issues
            wrong = copy.deepcopy(actual[-1])
            wrong["values"][idx]["value"] += 1
            assert not live.judge(expected, *actual[:-1], wrong).head.measurements[idx].passed
            controls += 2
    assert set(names) == seen and len(catalog) == 21
    return controls
