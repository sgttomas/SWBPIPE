"""Compare current engineering inputs at both release builds and expose remaining work."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from product.reference.archive import encode, identity
from ..expected.population import require
from ..product_source import ProductBuild, product_refusal
from . import component_weight, direct, loading, models, uniform
from .judge import judge
from .published import Published

MODES = ("sparse_interactive", "dense_scrutiny")
REFERENCE = Path("product/reference/engineering")
DATA = "bb95e39a2666932d824a8fef503b45da81ce0c20503bc91f68f936c3258a192d"
REQUESTS = "953db123dbeaa257fbabb61641d72c9f37a328348ed3892fc295b1c5c6e90282"
DIRECT = "b1ab682a410da0808ae3c6727cb3f0c07b18b9f1f082fd4ab2013db6e7903b4b"

REMAINING = {
    "cancellation": "DEL-03-02 value number admission and repeat with certifying contributions disabled",
    "span": "DEL-03-12 public station mapping and Timoshenko, DEL-03-09 applied readings",
    "balance": "DEL-03-09 solve-bound applied sources, DEL-07-02 totals",
    "contact": ("DEL-03-09 support frames and applied rows, DEL-03-03 off and override, "
                "DEL-03-04 directed anchor and compliant inclined shoe, including slide, hold and lift"),
    "springs": "DEL-03-03 installed and hot load metadata, travel, states, maintenance and reversed",
    "lifted": "DEL-03-06 finite-rate source, own and dependent target with omission by identity",
    "restraints": "DEL-03-04 four range directions, paired stops, all 13 mixed models with nonlinear arms",
    "snubber": "DEL-03-05 marked, reverse and unmarked with compliant contacts, DEL-07-02 balance",
    "sizing": "DEL-03-10 actual devices and schedules, DEL-03-06 lifted dependency, DEL-03-02 large value",
    "conditions": "DEL-03-03 line, standalone, wide, locked spring and friction switch, DEL-04-01 difference",
    "wind": "DEL-03-07 both signed elevations, multiple wind pressures and gravity on the same line",
    "weight": "DEL-03-07 bare sources, layers, fill and seismic generation, DEL-05-05 weight and centre",
    "stress": ("DEL-03-12 interior force, DEL-03-08 pressured A/B, missing parts and extrema, "
               "DEL-04-01 sums and DEL-04-02 envelopes"),
    "combinations": ("DEL-04-01 graph and sums, DEL-04-02 envelopes, DEL-03-04 directed anchor and shoe, "
                     "DEL-03-05 live snubbers"),
    "omissions": ("DEL-03-03 spring choices and DEL-03-06 lifted rests, DEL-04-01 exclusion arithmetic, "
                  "DEL-04-02 extrema, DEL-07-02 summary"),
}
EXACT = "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED"
RECORD = "SUPPORT_DIRECTION_RECORD_UNSUPPORTED"
STIFFNESS = "SUPPORT_STIFFNESS_FAMILY_UNSUPPORTED"
FLOAT = "CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT"
INTEGER = "CHECKED-JSON-UNSAFE-INTEGER"


# Why: An absent directory alone cannot distinguish introduction from a deleted package.
PRE_COMPONENT_CHECK = "941b30195a32c5adb7520beffd3790723f28313cc63241cdc6261af978b25ed9"


def references(root, *, base=False):
    folder = root / REFERENCE
    files = folder.glob("*/expected.json")
    packages = {path.parent.name: json.loads(path.read_bytes()) for path in files}
    component = packages.pop("component_weight", None)
    require(packages.keys() == REMAINING.keys() and identity(packages) == DATA,
            "engineering reference population or original values changed")
    if base and not (folder / "component_weight").exists():
        require(sha256((folder / "check.py").read_bytes()).hexdigest() == PRE_COMPONENT_CHECK,
                "base lost registered component weight package")
    else:
        require(identity(component) == component_weight.DATA, "missing or changed component weight reference")
        packages["component_weight"] = component
    return packages


def allowed(pkg, key, entry, head):
    """Only the observed pre-existing stops can defer a comparison."""
    if entry == "value":
        if pkg == "cancellation" or key in ("range_scaled_underflow", "range_max_finite", "overflow"):
            return {FLOAT}
        if pkg == "sizing" and key == "large":
            return {INTEGER}
    if pkg == "restraints":
        later = "SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED" if key == "overflow" else "SUPPORT_DIRECTION_RANGE_UNSUPPORTED"
        return {later} if head else {later, EXACT}
    if pkg == "combinations" or key == "directed-anchor":
        return {RECORD}
    if pkg == "lifted" or key.startswith("confined/"):
        return {STIFFNESS}
    if key.startswith("gap/"):
        return {RECORD, STIFFNESS}
    if key.startswith("vertical/"):
        return {"CONSTANT_EFFORT_TRAVEL_MISSING" if "/constant_load/" in key else "SPRING_HANGER_LOAD_MISSING"}
    if pkg == "springs":
        return {"SPRING_HANGER_LOAD_MISSING", "SPRING_HANGER_TRAVEL_MISSING", "CONSTANT_EFFORT_TRAVEL_MISSING"}
    if not head and key in ("skew", "skew-down", "inclined", "large"):
        return {EXACT}
    return set()


def blocks(items):
    return sorted((d["code"], tuple(d["affected_refs"])) for d in items if d["severity"] == "blocking")


def attempt(build, request, mode, entry):
    raw = encode(request)
    if entry == "value":
        check, solve = json.loads(build.invoke("value", mode, data=raw))
        if "Err" in solve:
            require(check == solve and solve["Err"], "mismatched number admission and solve")
            return None, [(solve["Err"].split(":")[0], (solve["Err"],))]
        env = solve["Ok"]
        checked = blocks(d for stage in check["Ok"] for d in stage)
        require(checked == blocks(env["diagnostics"]), "different admission and solve findings")
    else:
        env = json.loads(build.invoke("typed", mode, data=raw))
    findings = blocks(env["diagnostics"])
    if env["status"]["mechanics"] == "MECHANICS_SOLVED":
        require(not findings, "solved with blocking findings")
        return env, []
    require(findings and not env["results"], "unexplained or partial solve")
    product_refusal(request["model"], env, "engineering")
    return None, findings


def check_stop(pkg, key, entry, head, findings):
    codes = {code for code, _ in findings}
    permitted = allowed(pkg, key, entry, head)
    if pkg == "restraints" and not head and codes == {EXACT}:
        return
    if pkg == "restraints":
        permitted.discard(EXACT)
    require(codes == permitted and codes, f"unexpected refusal {pkg}/{key}/{entry}: {findings}")


def publication(data, pkg, key, case, envelope, formed):
    rows = Published(envelope, case)
    if pkg == "cancellation":
        rows.cancellation(data[pkg]["cases"][case], formed[key])
        count = 5 if key.startswith("tip") else 17
    elif pkg == "balance":
        rows.balance(data[pkg])
        count = 9
    elif pkg == "contact" and key in ("skew", "skew-down", "parallel", "antiparallel", "up-X"):
        rows.contact(data[pkg], key)
        count = 49 if key.startswith("skew") else 48
    elif pkg == "stress":
        rows.bend(data[pkg])
        count = 40
    elif pkg == "sizing":
        rows.sizing(data[pkg], key)
        count = 2 if key == "vertical" else 3
    else:
        raise ValueError(f"newly available {pkg}/{key} needs independent readings at {REMAINING[pkg]}")
    return rows.group, count


def observe(build, binary, data, requests, mode, head, *, read=publication):
    results, stopped, solved = {}, {}, {}
    for pkg, key, request in requests:
        for entry in ("value", "typed"):
            address = (pkg, key, entry)
            env, findings = attempt(build, request, mode, entry)
            if findings:
                check_stop(pkg, key, entry, head, findings)
                stopped[address] = findings
            else:
                solved[address] = (request, env)
    _, envelope = solved["sizing", "vertical", "value"]
    rigid = Published(envelope, "W").components("rigid-H", "F")[1]
    for entry in ("value", "typed"):
        _, envelope = solved["sizing", "vertical", entry]
        reading = Published(envelope, "W").components("rigid-H", "F")[1]
        for pkg, key, request in models.hanger_requests(data, reading):
            _, findings = attempt(build, request, mode, entry)
            check_stop(pkg, key, entry, head, findings)
            stopped[pkg, key, entry] = findings
    jobs = direct.inputs(data, requests, rigid)
    formed = direct.observe(binary, mode, jobs)
    stopped["span", "Timoshenko", "kernel"] = [(formed["Timoshenko"]["refusal"], ())]
    for (pkg, key, entry), (request, env) in solved.items():
        case = request["model"]["load_cases"][0]["id"]
        rows, count = read(data, pkg, key, case, env, formed)
        results[pkg, key, entry] = case, rows, count
    for pkg, key, request in loading.requests(data, formed):
        for entry in ("value", "typed"):
            env, findings = attempt(build, request, mode, entry)
            require(not findings, f"lost {pkg} action control {key} {entry}: {findings}")
            address = (pkg, key, "resolved-actions/" + entry)
            require(address not in results, f"duplicate load control {address}")
            results[address] = key, loading.reactions(pkg, key, data[pkg], request, env), 9
    require(sum(k[2].startswith("resolved-actions/") for k in results) == 76, "missing resolved case")
    for pkg, key, rows, count in direct.cases(data, formed):
        address = (pkg, key, "direct")
        require(address not in results, f"duplicate direct result {address}")
        results[address] = key, rows, count
    require(sum(k[2] == "direct" for k in results) == 15, "missing direct comparison")
    return results, stopped


def reconcile(old, new, mode):
    before, refused = old
    after, deferred = new
    require(before.keys() <= after.keys(), f"lost engineering solve {before.keys() - after.keys()}")
    require(before.keys() | refused.keys() == after.keys() | deferred.keys(), "changed engineering inventory")
    require(not (before.keys() & refused.keys() or after.keys() & deferred.keys()), "ambiguous engineering result")
    for address, findings in deferred.items():
        original = refused[address]
        if address[0] == "restraints" and {code for code, _ in original} == {EXACT}:
            continue
        require(original == findings, f"changed refusal {address}: {original} -> {findings}")
    misses, added, counts = [], [], Counter()
    for address, (case, group, count) in after.items():
        pkg, key, entry = address
        if pkg == "cancellation":
            # Why: A unit residual can disappear within the case scale of the two opposing actions.
            term = "B.Fy_N" if key.startswith("tip.") else "B.Mz_Nm"
            require(group.actual[term]["value"] == group.expected[term]["value"],
                    f"{mode} lost signed ledger residual at {key}")
        earlier = None
        if address in before:
            old_case, earlier, old_count = before[address]
            require((case, count) == (old_case, old_count), f"changed case {address}")
        else:
            added.append("/".join(address))
        label = dict(reference="engineering/" + pkg, request=key, case=case, entry=entry,
                     mode=mode, combination=pkg == "combinations" and entry == "direct")
        misses.extend(judge(label, earlier, group, count))
        counts[pkg + "/" + entry] += count
    return dict(measurements=dict(counts), newly_solved=added, misses=misses,
                base_refusals={"/".join(k): v for k, v in refused.items()},
                head_refusals={"/".join(k): v for k, v in deferred.items()})


def check_cancellation(comparison, mode):
    require(comparison["measurements"].get("cancellation/typed") == 88,
            f"{mode} incomplete cancellation comparisons")
    require(all(m["met"] for m in comparison["misses"] if m["reference"] == "engineering/cancellation"),
            f"{mode} failed cancellation response")


def component_results(build, data, mode):
    results = {}
    for name, request in component_weight.requests(build, data):
        count = 87 if name.startswith("SCW-CANT-") else 93
        for entry in ("value", "typed"):
            env, findings = attempt(build, request, mode, entry)
            require(env and not findings, f"component weight refused {name} {entry} {mode}: {findings}")
            group = component_weight.readings(data, name, env)
            results["component_weight", name, entry] = name, group, count
    require(len(results) == 32, "incomplete component weight comparisons")
    return results


def check_component_weight(comparison, mode):
    for entry in ("value", "typed"):
        require(comparison["measurements"].get("component_weight/" + entry) == 1440,
                f"{mode} incomplete component weight comparisons at {entry}")
    for miss in comparison["misses"]:
        if miss["reference"] == "engineering/component_weight":
            require(miss["met"], f"{mode} failed component weight response {miss}")


def verify(tools, folder):
    """Use numerical.verify's two existing release builds and its private work directory."""
    left, right = tools
    require(not left.earlier and not right.earlier and left.root != right.root and left.bin != right.bin,
            "independent product builds required")
    for command in ("value", "typed", "weight"):
        require(not (left.bin / command).samefile(right.bin / command), "shared engineering entry " + command)
    tools = left, right = tuple(map(ProductBuild, tools))
    data = references(right.root)
    references(left.root, base=True)
    requests = [*models.requests(data), *models.support_requests(data)]
    require(identity([requests, list(models.hanger_requests(data, None))]) == REQUESTS
            and identity(direct.inputs(data, requests, None)) == DIRECT,
            "changed engineering requests or direct selectors")
    report = {"outstanding": REMAINING}
    with TemporaryDirectory(dir=folder) as work:
        binaries = [direct.link(build, Path(work) / name) for build, name in zip(tools, ("base", "head"), strict=True)]
        for mode in MODES:
            old = observe(left, binaries[0], data, requests, mode, (left.root / "product/runner/verification/four_kinds.py").is_file())
            new = observe(right, binaries[1], data, requests, mode, (right.root / "product/runner/verification/four_kinds.py").is_file())
            for build, (results, _) in zip(tools, (old, new), strict=True):
                results.update(component_results(build, data["component_weight"], mode))
            report[mode] = reconcile(old, new, mode)
            check_component_weight(report[mode], mode)
            check_cancellation(report[mode], mode)
            report[mode]["uniform"] = uniform.check(tools, mode)
    report["unmet"] = sum(not m["met"] for mode in MODES for m in report[mode]["misses"])
    return report
