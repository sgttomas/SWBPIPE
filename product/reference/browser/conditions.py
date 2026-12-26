"""Compare the window preview with what case solving actually applied in a disposable build."""
from collections import Counter
from contextlib import contextmanager
from copy import deepcopy
import json
import os
from pathlib import Path
import shutil
import subprocess

from product.checks import verdict, workspace
from product.reference.archive import lines
from product.reference.capture.suites import ROOT
from .compare import DATA, HERE, encode, require, text_index, window
from .preview import current


def observer(product, target):
    """Place observers in an external export, on either side of the actual call to lower."""
    product = product.resolve()
    require(not product.is_relative_to(ROOT), "use a disposable external product export")
    source = product / "crates/case-solving/src/lib.rs"
    helper = source.with_name("observed_conditions.rs")
    probe = source.parent.parent / "tests/condition_probe.rs"
    before = source.read_text()
    lower = ("    let operating_conditions::Lowered { added: condition_added, unused: unused_conditions }"
             " = operating_conditions::lower(&mut model, &mut diagnostics);")
    profile = "    pressure_runtime::validate_profile(&model, &mut diagnostics);"
    marker = lower + "\n" + profile
    require(before.count(marker) == 1 and not helper.exists() and not probe.exists(), "check the condition application site")
    call = "\n".join(["    let boundary = observed_conditions::before(&model);", lower,
                      "    let split = diagnostics.len();", profile,
                      "    observed_conditions::after(&model, boundary, &diagnostics, split);"])
    try:
        shutil.copyfile(HERE / "lowering.rs", helper)
        # Why: Only the integration target links the ordinary solver. The unit test enables replay.
        source.write_text(before.replace(marker, call) + "\npub mod observed_conditions;\n")
        probe.parent.mkdir(exist_ok=True)
        probe.write_text("mod observed_conditions { #[test] fn actual_case_inputs() { "
                         "open_pipe_stress_product_physics::observed_conditions::actual_case_inputs(); } }")
        command = ["cargo", "test", "--lib", "--test", "condition_probe",
                   "--offline", "--locked", "--no-run", "--message-format=json",
                   "-p", "open_pipe_stress_product_physics", "--target-dir", str(target),
                   *workspace.CHECKED, *workspace.ORDINARY]
        result = subprocess.run(command, cwd=product, capture_output=True, text=True,
                                env=verdict.isolate_cargo(dict(os.environ), command))
        records = [json.loads(line) for line in result.stdout.splitlines()]
        if result.returncode:
            errors = [row["message"]["rendered"] for row in records if row.get("message", {}).get("level") == "error"]
            raise ValueError(result.stderr[-1200:] + "".join(errors)[:2900])

        def executable(name):
            path, = [row["executable"] for row in records if row.get("executable") and row["target"]["name"] == name]
            return path

        return executable("condition_probe"), executable("open_pipe_stress_product_physics")
    finally:
        source.write_text(before)
        helper.unlink(missing_ok=True)
        probe.unlink(missing_ok=True)


@contextmanager
def stages(exe, *, replay=False):
    command = [exe, "observed_conditions::actual_case_inputs", "--nocapture", "--exact", "--quiet", "--test-threads=1"]
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            for row in child.stdout:
                if row.strip().startswith(b"SWBPIPE-ADMISSION-"):
                    route = b"REPLAY" if replay else b"PRODUCT"
                    require(row.strip() == b"SWBPIPE-ADMISSION-" + route, "wrong condition observer route")
                    break
            else:
                raise ValueError("no condition observer")

            def apply(model):
                child.stdin.write(encode(model).encode() + b"\n")
                child.stdin.flush()
                return json.loads(child.stdout.readline())

            yield apply
            child.stdin.close()
            output = child.stdout.read()
            require(child.wait() == 0 and b"1 passed; 0 failed; 0 ignored" in output, "empty condition trial")
        finally:
            if child.poll() is None:
                child.kill()


def decisions(snapshot, findings):
    """Separate profile and document refusals from later checks on physical inputs."""
    namespace = snapshot["profile"] + [d for d in findings if d["code"] in {
        "PREVIEW_DOCUMENT_KIND_INVALID", "PREVIEW_SCHEMA_VERSION_MISSING",
    }]
    return namespace if any(d["severity"] == "blocking" for d in namespace) else snapshot["lower"]


def compare_stage(preview, response, snapshots, stage):
    if "refusal" in preview:
        require(response == {"Err": preview["refusal"]} and not snapshots, f"{stage}: different input rejection")
        require(preview["resolved"] is False and not preview["cases"] and not preview["diagnostics"],
                f"{stage}: resolution reported on refused input")
        return
    require("Ok" in response, f"{stage}: unexpected refusal")
    actual = response["Ok"]
    findings = actual["diagnostics"] if isinstance(actual, dict) else actual
    require(snapshots, f"{stage}: missing condition resolution")
    for snapshot in snapshots:
        expected = decisions(snapshot, findings)
        resolved = not any(d["severity"] == "blocking" for d in expected)
        require(preview["resolved"] is resolved, f"{stage}: condition resolution disagrees with the solver")
        require(preview["diagnostics"] == expected, f"{stage}: different condition diagnostics")
        for item in expected:
            require(item in findings, f"{stage}: missing {item['code']}")
    if preview["resolved"]:
        require(all(snapshot["cases"] == preview["cases"] for snapshot in snapshots),
                f"{stage}: generated primitives, exposure or case identity changed")
    else:
        require(preview["diagnostics"] and not preview["cases"], f"{stage}: incomplete refusal")
        require(any(d["severity"] == "blocking" for d in findings), f"{stage}: stale refusal")
        if isinstance(actual, dict):
            require(actual["status"] != "MECHANICS_SOLVED", f"{stage}: solved after condition refusal")


def inspect(report, preview, label):
    observed, checks, applied, outcomes = report
    require(len(outcomes) == 2, f"{label}: missing solver mode")
    compare_stage(preview, checks, applied, f"{label} admission")
    for mode, (answer, snapshots) in zip(["sparse", "dense"], outcomes, strict=True):
        compare_stage(preview, answer, snapshots, f"{label} {mode}")
    require(observed == preview, f"{label}: condition preview disagrees with observed resolution")


def variants(controls):
    base = controls["/rows/0/model"]
    for suffix, member, refusal in [
        ("pressure", "pressure", "LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT"),
        ("contents", "contents_density", "LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED"),
    ]:
        model = deepcopy(base)
        model["load_cases"][1]["condition_use"][member] = "OPE1"
        yield suffix, model, refusal
    exact = deepcopy(controls["/rows/6/model"])
    exact["load_cases"][0]["condition_use"] = {"added_weight": True}
    yield "exact", exact, "OPERATING_CONDITION_SET_MISSING"
    large = deepcopy(base)
    large["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = 1e80
    yield "large", large, "CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT"
    warm = deepcopy(base)
    warm["condition_sets"][0]["conditions"][0]["temperature"] = {"unit": "K", "value": 483.15}
    yield "higher temperature", warm, None
    yield "no snubber", base, None
    snubber = next(s for s in controls["/cases/18/base_model"]["supports"] if s["family"] == "snubber")
    fitted = deepcopy(base)
    fitted["supports"].append(snubber)
    yield "with snubber", fitted, "SNUBBER_DYNAMIC_ONLY_UNSUPPORTED"


def variant_check(report, preview, label, refusal):
    inspect(report, preview, label)
    if refusal:
        require(not preview["resolved"] and (refusal in preview.get("refusal", "") or
                any(d["code"] == refusal for d in preview["diagnostics"])), f"{label}: no {refusal} in {preview}")
    else:
        require(preview["resolved"] and preview["cases"], f"{label}: unexpected refusal")


def compare_all(program, historical, binary, folder=DATA):
    texts = text_index(folder)
    counts = Counter()
    controls = {}
    with stages(program) as apply, stages(historical, replay=True) as held, window(binary) as query:
        for row in lines(folder / "documents.jsonl.gz"):
            if "preview" not in row:
                continue
            key = row["path"] + row["pointer"]
            model = json.loads(texts[row["text"]])
            preview = row["preview"]
            if row["kind"] == "condition":
                controls[row["pointer"]] = model
            prior = held(model)
            inspect(prior, current(row, replay=True), key + " replay")
            expected = current(row)
            inspect(apply(model), expected, key + " production")
            if expected != preview:
                if row["pointer"] == "/rows/4/model":
                    requirement = "DEL-03-13 PRD/REQ-012"
                elif row["pointer"] in {"/cases/14/base_model", "/cases/19/base_model"}:
                    requirement = "DEL-03-11 PRD/REQ-012"
                else:
                    requirement = "DEL-03-11 REQ-004"
                print(requirement, key, "original", encode(preview), "current", encode(expected), flush=True)
                counts["changed"] += 1
            counts["exercised"] += 1
            if preview["resolved"]:
                counts["resolved"] += 1
                counts["cases"] += len(preview["cases"])
                counts["loads"] += sum(len(case["generated_primitive_loads"]) for case in preview["cases"])
        for label, model, refusal in variants(controls):
            prior = held(model)
            variant_check(prior, prior[0], label + " replay", refusal)
            preview = query("preview_condition_source", text=encode(model))["Ok"]
            variant_check(apply(model), preview, label + " production", refusal)
            counts["variants"] += 1
    return counts
