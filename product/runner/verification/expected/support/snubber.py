"""Preserve the refusals with snubbers in place. Solve the separate static controls without them."""

from copy import deepcopy
from itertools import product

from product.reference.archive import identity
from product.reference.comparison import compare_expected

from ..annular import MODES
from ..combination.check import reference
from ..population import require
from . import contact_model as contact
from .base import Rows, SUP, displacement, unit, value

ACTIONS = ("FX", "FY", "FZ", "MX", "MY", "MZ")
CODE = "SNUBBER_DYNAMIC_ONLY_UNSUPPORTED"


def control(source, case, declared, poisson):
    layout = source["model"]
    require(layout["shear_model"] == "euler_bernoulli" and layout["plane"].startswith("X-Z")
            and layout["pressure"].startswith("none"), "unexpected snubber controls")
    supports = []
    if case["model"] == "nonlinear":
        supports.append(dict(id="rest S", node="S", kind="one_way", dof="UZ", s=1))
    else:
        require(case["model"] == "linear", "unknown snubber support")
    model = dict(nodes=layout["nodes"], members=list(layout["members"].values()), supports=supports, anchor="A")
    constants = dict(E=layout["material"]["E"], nu=poisson, section=layout["section"])
    loads = [dict(**load["value"], node=load["node"], component=load["component"]) for load in case["loads"]]
    body = contact.request(contact.LIFT, dict(model=model, constants=constants),
                           dict(inputs={}, primitive_loads=loads), declared)
    body["model"]["project"]["id"] = "project:snubber_static"
    if case["model"] == "linear":
        body["model"]["supports"].append(dict(id=contact.REST, family="line_stop", node="node:S",
                                              restraints=["UZ"], provenance="invented"))
    return body


def installed(source, body, variant):
    sample = deepcopy(body)
    for item in variant["snubbers"]:
        spec = source["snubbers"][item["id"]]
        vector = [contact.number(v, "1") for v in spec["direction"]]
        axis = next("U" + k for k, v in zip("XYZ", vector, strict=True) if v)
        support = dict(id=item["id"], node="node:" + spec["node"], family="snubber", restraints=[axis],
                       direction=dict(zip("xyz", vector, strict=True)), provenance="invented")
        if spec["stiffness"] != "rigid":
            stiffness = contact.number(spec["stiffness"], "N/m")
            support["stiffness"] = dict(dof=axis, value=contact.quantity(stiffness, "N/m"))
        sample["model"]["supports"].append(support)
    return sample


def refused(variant, body, admission, reply):
    names = [s["id"] for s in variant["snubbers"]]
    installed_ids = [s["id"] for s in body["model"]["supports"] if s["family"] == "snubber"]
    require(installed_ids == names == variant["expected disclosure"]["snubbers named"]
            and len(set(names)) == len(names) > 0, "wrong snubber installation")
    envelope = reply["Ok"]
    blocked = [d for d in envelope["diagnostics"] if d["severity"] == "blocking"]
    require(envelope["status"]["mechanics"] == "MODEL_INCOMPLETE" and not envelope["results"]
            and admission == {"Ok": [blocked, []]}, "missing snubber admission or inconsistent refusal")
    require(all(d["code"] == CODE for d in blocked)
            and sorted(d["affected_refs"] for d in blocked) == sorted([name] for name in names),
            "missing, duplicate or substituted snubber refusal")
    return len(names)


def compare(case, body, envelope):
    truth = case["base result (static; also the expected result of every variant)"]
    rows = Rows(envelope, contact.CASE)
    states = {contact.REST: truth["one-way support S state"]} if case["model"] == "nonlinear" else {}
    address = dict(reference="snubber_static/" + case["id"], request=identity(body), case=contact.CASE)
    expected = dict(**address, values=[], states=states)
    actual = dict(**address, solved=True, values=[], states=rows.states)

    def add(name, component, target, *locator):
        units = unit(component)
        expected["values"].append(value(name, units, target.get(component, 0.0)))
        actual["values"].append(value(name, units, rows.get(units, *locator)))

    for node, positions in truth["displacements"].items():
        for dof in contact.DOFS:
            add(f"u/{node}/{dof}", dof, positions, displacement(dof), "node:" + node)
    for label, support in (("anchor A", contact.ANCHOR), ("support S", contact.REST)):
        for component in ACTIONS:
            add(f"{label}/{component}", component, truth["reactions"][label], SUP, support, component.capitalize())
    for member, actions in truth["member_end_actions"].items():
        for node, end in zip(member.split("-"), ("end_i", "end_j"), strict=True):
            for component in ACTIONS:
                kind = "element_global_end_" + ("force" if component[0] == "F" else "moment") + "_v1"
                add(f"{member}/{node}/{component}", component, actions[node], kind,
                    "pipe:" + member.replace("-", ""), component.capitalize(), end)
    result = compare_expected(expected, actual)
    require(result.passed and len(result.measurements) == 66, case["id"] + " stripped control failed")
    return len(result.measurements)


def check(trials):
    source = reference("snubber_static")
    counts = dict(controls=0, control_values=0, refusals=0, snubbers_identified=0)
    for case, declared, poisson in product(source["cases"], (True, False), ("1/4", "3/10")):
        name = f"snubber/{case['id']}/{declared}/{poisson}/"
        body = control(source, case, declared, poisson)
        for mode in MODES:
            envelope = trials.solve(name + "without", body, mode)
            counts["control_values"] += compare(case, body, envelope)
            counts["controls"] += 1
            for variant in case["variants"]:
                sample = installed(source, body, variant)
                response = trials.observe(name + variant["id"], sample, mode)
                counts["snubbers_identified"] += refused(variant, sample, *response)
                counts["refusals"] += 1
    require(counts == dict(controls=24, control_values=1584, refusals=120, snubbers_identified=192),
            "incomplete snubber trials")
    return dict(**counts, static_entry="DEL-03-05")
