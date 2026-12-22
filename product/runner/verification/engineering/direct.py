"""Exercise native formation, straight members, linear boundaries, stress and supplied sums."""

import json
import math
from pathlib import Path
import subprocess

from product.reference.archive import encode
from ..expected.population import require
from . import loading
from .judge import Reading
from .models import ZERO

LIBRARIES = ("open_pipe_stress_frame_kernel", "open_pipe_stress_stress_recovery",
             "open_pipe_stress_load_case_algebra", "open_pipe_stress_primitive_loads", "serde_json")


def beam(p, tip, force=ZERO, moment=ZERO, y=(0, 1, 0), *, rate=0, cold=0, fraction=0, **fields):
    return dict(section=p, tip=tip, F=force, M=moment, y=y, rate=rate, cold=cold, fraction=fraction,
                stations=fields.pop("stations", {}), **fields)


def ledger(request):
    model = request["model"]
    member = model["pipe_segments"][0]["section"]
    material, = model["materials"]
    od = member["outside_diameter"]["value"]
    section = dict(OD_m=od, ID_m=od-2*member["wall_thickness"]["value"],
                   nu=material["poisson_ratio"]["value"], E_Pa=material["elastic_modulus"]["value"])
    terms = []
    for load in model["load_cases"][0]["primitive_loads"]:
        value = load["magnitude"]["value"]
        if load["dimension"] == "force_per_length":
            terms.append(dict(id=load["id"], type="uniform", pipe=load["target"]["pipe"], q=value))
        else:
            terms.append(dict(id=load["id"], type=load["dimension"], v=value))
    return beam(section, [model["nodes"][1]["position"]["x"], 0, 0], cancellation=terms)


def dry_line(data):
    p, line = data["pipe"], data["line"]
    section = dict(p, ID_m=p["OD_m"] - 2*p["wall_m"], loss=p["mill_m"] + p["corrosion_m"])
    length, x, z = line["length_m"], line["x"], line["z"]
    y = [-x[1], x[0], 0]
    n, f, q, point, torsion, moment, pressure = line["cases"]["dry"]
    require(pressure == 0, "dry line pressure")

    def xyz(i, j, k):
        return [i*a + j*b + k*c for a, b, c in zip(x, y, z, strict=True)]

    h = line["jump_m"] / length
    stations = dict(i=0, before=h, after=h, j=1, first=1+(f+point)/(q*length), second=1+f/(q*length))
    return beam(section, xyz(length, 0, 0), xyz(n, f, .75*f), xyz(torsion, -.75*moment, moment), y,
                fraction=h, point=xyz(0, point, .75*point), point_local=[point, .75*point],
                uniform=xyz(0, q, .75*q), uniform_local=[q, .75*q], stations=stations)


def operands(data):
    """Only the explicitly supplied readings enter arithmetic. None enter a solve."""
    for name, item in data["large"].items():
        yield "large/" + name, dict(operands=item["operands_Fx_N"], factors=item["factors"],
                                    unit="N", method="algebraic")
    for name, item in data["supplied"].items():
        factors = item["factors"]
        for col in item["rows"][next(iter(factors))]:
            for method in ("algebraic", "absolute", "rss"):
                for j in range(3 if method == "algebraic" else 4):
                    values = [item["rows"][key][col][j] for key in factors]
                    yield f"{name}/{method}/{col}/{j}", dict(operands=values, factors=list(factors.values()),
                                                            method=method, unit=col.split("_")[-1])


def inputs(data, requests, rigid):
    jobs = {key: ledger(request) for pkg, key, request in requests if pkg == "cancellation"}
    for name, case in data["span"]["cases"].items():
        p = data["span"]["models"][name]
        h = case["x_from_A_m"] / p["B_m"][0]
        v = case["Fy_N"]
        jobs[name] = beam(dict(p, ID_m=p["bore_m"]), p["B_m"], shear=name == "Timoshenko",
                          fraction=h, point=[0, v, 0], point_local=[v, 0], stations=dict(i=0, before=h, after=h, j=1))
    jobs["dry"] = dry_line(data["stress"])
    springs = data["springs"]
    for node, arm in springs["arms"].items():
        jobs[node] = beam(springs["section"], arm["tip_xyz_m"], [0, arm["tip_Fy_N"], 0],
                          rate=arm["rate_N_per_m"], cold=arm["cold_Fy_N"])
    hanger = data["sizing"]["models"]["vertical"]
    for case, load in hanger["loads"].items():
        for stage, rate in (("constant_load", 0), ("installed", hanger["hardware"]["rate_N_per_m"])):
            jobs[stage + "/" + case] = beam(hanger["section"], hanger["H"]["tip_xyz_m"], load["tip_xyz_N"],
                                           rate=rate, cold=rigid)
    jobs.update(loading.inputs(data))
    jobs.update(operands(data["combinations"]))
    return jobs


def span(data, raw):
    group = Reading()
    u, f, stations = raw["u"], raw["force"], raw["stations"]
    target = data["cases"]["Euler-Bernoulli"]["expected"]
    length = data["models"]["Euler-Bernoulli"]["B_m"][0]
    observed = {
        "A.uy_m": u[1], "A.rz_rad": u[5], "B.uy_m": u[7], "B.rz_rad": u[11],
        "A.Ry_N": -stations["i"]["cut"][1], "A.Rz_Nm": -stations["i"]["cut"][5],
        "applied.Fy_N": f[1]+f[7], "applied.Mz_about_A_Nm": f[5]+f[11]+length*f[7],
    }
    for label, station in (("A+", "i"), ("B-", "j"), ("load-", "before"), ("load+", "after")):
        observed[f"AB.{label}.Fy_N"] = stations[station]["cut"][1]
        observed[f"AB.{label}.Mz_Nm"] = stations[station]["cut"][5]
    require(target.keys() == observed.keys(), "incomplete span")
    for key, value in target.items():
        group.add(key, key.split("_")[-1].replace("Nm", "N*m"), value, observed[key], source=raw)
    return group


def dry(data, raw):
    group = Reading()
    target = data["tables"]["dry"]
    for station, result in raw["stations"].items():
        cuts = target["signed_cuts"][station]
        group.vector(station + "/F", "N", cuts[1:4], result["cut"][:3], source=result)
        group.vector(station + "/M", "N*m", cuts[4:], result["cut"][3:], source=result)
        for basis in ("nominal", "reduced"):
            for index, value in zip((3, 4, 5, 6, 8), result[basis], strict=True):
                key = f"{station}/{basis}/" + data["stress_columns_Pa"][index]
                group.add(key, "Pa", target[basis]["Pa"][station][index], value, source=result)
    return group


def cases(data, raw):
    yield "span", "Euler-Bernoulli", span(data["span"], raw["Euler-Bernoulli"]), 16
    yield "stress", "dry", dry(data["stress"], raw["dry"]), 96
    group = Reading()
    for n, expected in data["springs"]["cases"]["service"].items():
        require(expected["state"] == data["springs"]["settings"]["service"][n] == "as designed",
                "wrong spring law for direct control")
        group.add(n + "/y", "m", expected["tip_y_m"], raw[n]["u"][7], source=raw[n])
        group.add(n + "/Fy", "N", expected["support_Fy_N"], raw[n]["seat_Fy"], source=raw[n])
    yield "springs", "service/linear-mechanics", group, 12
    for stage in ("constant_load", "installed"):
        for case in ("W", "O"):
            name = stage + "/" + case
            target = data["sizing"]["schedules"]["vertical"][stage][case]
            group = Reading()
            group.add("position", "m", target["H_position_m"], raw[name]["u"][7], source=raw[name])
            group.add("force", "N", target["H_force_N"], raw[name]["seat_Fy"], source=raw[name])
            yield "sizing", "vertical/" + name, group, 2
    for name, item in data["combinations"]["large"].items():
        group = Reading()
        group.add("Fx", "N", item["algebraic_Fx_N"], raw["large/" + name], origin="supplied_cases")
        yield "combinations", "large/" + name, group, 1
    for name, item in data["combinations"]["supplied"].items():
        for method in ("algebraic", "absolute", "rss"):
            group = Reading()
            for col, target in item["rows"][method].items():
                values = [raw[f"{name}/{method}/{col}/{j}"] for j in range(3 if method == "algebraic" else 4)]
                if method == "algebraic":
                    values.append(math.hypot(*values))
                for j, (wanted, observed) in enumerate(zip(target, values, strict=True)):
                    group.add(f"{col}/{j}", col.split("_")[-1].replace("Nm", "N*m"), wanted, observed,
                              origin="supplied_cases", source=values)
            yield "combinations", name + "/" + method, group, 16


def observe(binary, mode, jobs):
    raw = json.loads(subprocess.check_output([binary, mode], input=encode(jobs), timeout=120))
    require(raw.keys() == jobs.keys(), "missing kernel result")
    refusal = raw["Timoshenko"].get("refusal", "")
    require(refusal.startswith("UnsupportedLoadForBeamTheory") and "point member force" in refusal,
            f"re-examine Timoshenko point response at DEL-03-12: {refusal}")
    return raw


def link(build, path):
    return build.probe(Path(__file__).with_name("direct.rs"), LIBRARIES, path)
