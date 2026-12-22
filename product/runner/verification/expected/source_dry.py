"""Bind each dry source receipt to the actual public request and its private operands."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from product.reference.archive import encode, identity, inventory
from product.reference.comparison import compare_expected
from ..admission import probes
from .population import require

PROFILE = "openpipestress_jcs_ijson_v1"
N05 = "b8152cbfd746ccabc82a0a79bdb37c6cf89fe03389039f2c05798b9551629611"
N06 = "bc11ef17c35e3d1afa0bb9c1d5bf764ca20c5f5a44ef96094c8d7385fe9782c7"
MODES = ("sparse_interactive", "dense_scrutiny")


def programs(tool, scratch):
    """Read both private preimages at their creation in an isolated, ordinary build."""
    dest = probes.copy_physics(tool.root, probes.CRATE, scratch)
    source = dest / "src/source_receipt/source.rs"
    site = 'let plan_hash = hash("source_blocks_functional_plan_v1", &plan)?;'
    source.write_text(probes.replace_once(source.read_text(), site, site + '''
    eprintln!("{}", json!([&payload, &plan]));'''))
    observed = probes.compile_physics(tool.root, probes.CRATE, tool.bin, scratch)
    caller = scratch / "observed"
    probes.compile_rust(tool.bin, Path(__file__).parents[1] / "value.rs", caller, {
        probes.PHYSICS: observed, "serde_json": probes.library(tool.bin, "serde_json"),
    })
    cli = scratch / "checked"
    source = tool.root / "product/crates/model-records/src/bin/openpipestress_jcs_ijson.rs"
    crates = {c: probes.library(tool.bin, c) for c in ("open_pipe_stress_canonical_json", "serde_json", "serde")}
    probes.compile_rust(tool.bin, source, cli, crates, "--cfg", 'feature="checked-cli"')
    return caller, cli


def canonical(cli, value):
    item = dict(id="input", json_text=encode(value).decode())
    request = dict(profile=PROFILE, protocol_version="1.0.0", items=[item])
    response = json.loads(subprocess.check_output([cli], input=encode(request)))
    require(response["profile"] == PROFILE, "wrong canonical profile")
    return response["items"][0]["canonical_json"].encode()


def verify(checked, request, mode, response, private):
    """Rebuild each digest in dependency order from this input and its observed operands."""
    def digest(domain, payload):
        return sha256(checked({"domain": domain, "payload": payload})).hexdigest()

    admission, result = response
    require(admission == {"Ok": [[], []]}, "dry source admission")
    envelope = result["Ok"]
    require(envelope["producer"]["semantic_contract_id"] == "openpipestress.result_semantics/0.3.0/pressure-source-1"
            and envelope["status"]["mechanics"] == "MECHANICS_SOLVED" and envelope["results"],
            "missing source solution")
    receipt = envelope.get("source_block_recovery")
    require(receipt and set(receipt) == {"receipt_sha256", "body"}, "missing or malformed source receipt")
    body = receipt["body"]
    case, = body["cases"]
    case_id = request["model"]["load_cases"][0]["id"]
    require(body["status"] == case["outcome"] == "qualified" and case["requested_mode"] == mode
            and case["selected_method"] == "retained_source_blocks_exact_v1"
            and case["basis_ref"] == dict(ref_id=case_id, ref_type="load_case"), "wrong source case")
    invocation = digest("source_blocks_invocation_v1", dict(request=request, solver_mode=mode))
    require(body["invocation"] == dict(value=invocation, algorithm="sha256", canonicalization=PROFILE,
                                       payload_scope="source_blocks_invocation_v1"), "wrong invocation")
    payload, plan = private
    require(payload["invocation_sha256"] == invocation and payload["case_id"] == case_id, "wrong payload")
    normalized = digest("source_blocks_normalized_source_v1", payload)
    require(case["source"]["normalized_source_sha256"] == normalized == plan["normalized_source_sha256"],
            "unbound source or functional plan")
    functional = digest("source_blocks_functional_plan_v1", plan)
    require(case["source"]["functional_plan_sha256"] == functional, "wrong functional plan")
    evidence = envelope["contract_evidence"]
    exact, = evidence["exact_cases"]
    proof = dict(exact_case=exact, pressure=evidence["pressure"])
    require(case["physical_evidence_sha256"] == digest("pressure_source_case_evidence_v1", proof),
            "physical evidence mismatch")
    publication = {k: v for k, v in envelope.items() if k != "source_block_recovery"}
    require(body["publication_sha256"] == digest("source_blocks_publication_v1", publication),
            "publication mismatch")
    require(receipt["receipt_sha256"] == digest("source_blocks_receipt_v1", body), "receipt mismatch")
    work, total = case["work"], body["invocation_work"]
    require(work["charged"] + total["publication_charged"] == total["charged"] <= total["limit"]
            and work["charged"] <= work["limit"] and work["reserved_unobserved_failure"] == 0,
            "incorrect work ledger")
    return dict(invocation=invocation, normalized_source=normalized, functional_plan=functional,
                receipt=receipt["receipt_sha256"], publication=body["publication_sha256"],
                evidence=case["physical_evidence_sha256"], request_bytes=len(checked(request)),
                case_work=work["charged"], publication_work=total["publication_charged"],
                total_work=total["charged"], result_rows=len(envelope["results"]))


def changes(left, right, path=""):
    """Compare every field, including numeric spelling and signed zero."""
    if isinstance(left, dict) and isinstance(right, dict):
        require(left.keys() == right.keys(), f"changed fields at {path}")
        return {k for name in left for k in changes(left[name], right[name], f"{path}/{name}")}
    if isinstance(left, list) and isinstance(right, list):
        return {k for i, (a, b) in enumerate(zip(left, right, strict=True)) for k in changes(a, b, f"{path}/{i}")}
    return set() if encode(left) == encode(right) else {path}


FIELDS = {
    "/receipt_sha256", "/body/invocation/value", "/body/cases/0/source/normalized_source_sha256",
    "/body/cases/0/source/functional_plan_sha256", "/body/cases/0/work/charged",
    "/body/invocation_work/charged", "/body/invocation_work/publication_charged",
}


def paired(checked, mode, plain, declared):
    left, right = (verify(checked, request, mode, reply, private) for request, reply, private in (plain, declared))
    fields = changes(plain[1], declared[1])
    require(fields == {"/1/Ok/source_block_recovery" + key for key in FIELDS}, f"unexpected dry delta {fields}")
    require(changes(plain[2], declared[2]) == {"/0/invocation_sha256", "/1/normalized_source_sha256"},
            "changed operands or recipes")
    # Why: Case finalization doubles its 12 units per byte. Publication independently charges 24.
    extra = right["request_bytes"] - left["request_bytes"]
    require(extra > 0 and right["case_work"] - left["case_work"] == 24 * extra
            and right["publication_work"] - left["publication_work"] == 24 * extra,
            "unexplained request work")
    return dict(request=N05, plain=left, declared=right, changed_receipt_fields=sorted(FIELDS))


def n06(request, reply, expected):
    """Measure the former refusal separately from the originally solvable population."""
    model = request["model"]
    require(model["project"]["id"] == "reference:N06"
            and model["supports"][1]["stiffness"]["value"]["value"] == float(expected["spring_RX_Nm_per_rad"])
            and model["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] == float(expected["tip_MX_Nm"]),
            "N06 input identity")
    rows = reply[1]["Ok"]["results"]
    address = dict(request=N06, case="case", states={},
                   reference="validation/benchmarks/numerical_integrity/fixtures.json#N/N06")
    targets, observations = [], []
    for key, result, kind, unit in (
        ("theta_root_rad", "result:disp:root:rx", "rotation", "rad"),
        ("theta_tip_rad", "result:disp:tip:rx", "rotation", "rad"),
        ("spring_action_Nm", "result:support-action:4:case:4:soft:Mx", "moment", "N*m"),
    ):
        row, = (r for r in rows if r["id"] == result)
        wire = "global_nodal_rotation_x" if kind == "rotation" else "support_reaction_component_v2"
        require(row["basis_ref"] == dict(ref_type="load_case", ref_id="case")
                and row["unit"] == unit and row["kind"] == wire,
                "N06 publication binding")
        targets.append(dict(id=result, kind=kind, unit=unit, value=expected[key]))
        observations.append(dict(targets[-1], value=row["value"]))
    report = compare_expected(dict(address, values=targets), dict(address, values=observations, solved=True))
    require(report.passed and len(report.measurements) == 3, f"N06 expected-value miss {report}")
    return dict(**address, expected=targets, observed=observations, outside_con01=True, original="undeclared control")


def check(tool):
    inputs = {r["id"]: r for r in inventory() if r["id"] in (N05, N06)}
    require(inputs[N05]["group"] == "none" and inputs[N06]["reason"] == "undeclared control"
            and all(identity(inputs[k]["request"]) == k for k in (N05, N06)), "source trial set")
    plain, control = inputs[N05]["request"], inputs[N06]["request"]
    declared = deepcopy(plain)
    declared["model"]["pressure_contract"] = dict(
        version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
    declared["model"]["load_cases"][0]["pressure_regions"] = []
    path = tool.root / "product/reference/validation/benchmarks/numerical_integrity/fixtures.json"
    expected = json.loads(path.read_bytes())["N"]["N06"]
    result = {}
    with TemporaryDirectory() as folder:
        caller, cli = programs(tool, Path(folder))

        def observe(request, mode):
            raw = encode(request)
            clean = tool.invoke("value", mode, data=raw)
            trace = subprocess.run([caller, mode], cwd=tool.root, input=raw, capture_output=True, check=True)
            require(trace.stdout == clean, "observing source commitments changed public bytes")
            return request, json.loads(clean), json.loads(trace.stderr)

        def checked(data):
            return canonical(cli, data)

        for mode in MODES:
            pair = paired(checked, mode, observe(plain, mode), observe(declared, mode))
            request, reply, private = observe(control, mode)
            result[mode] = dict(N05=pair, N06=n06(request, reply, expected),
                                control_receipt=verify(checked, request, mode, reply, private))
    return result
