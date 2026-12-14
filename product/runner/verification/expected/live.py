"""Fresh observations for one or two builds, using the captured inputs as the census."""

import json
from hashlib import sha256

from product.reference.archive import encode, identity, inventory
from product.reference.comparison import compare_change, compare_expected
from product.reference.direct.inventory import REFERENCE
from product.reference.translator import translate
from product.reference.translator.weight import materialize

from .current import Current
from .population import require

roots = []
bins = []
builds = []
observed = {}


def start(tools, result, folder):
    global work, report
    require(not builds, "start a fresh verification process")
    work = folder
    report = result
    for tool in tools:
        builds.append(tool)
        roots.append(tool.root)
        bins.append(tool.bin)


def compare(entry, expected, *observations):
    require(len(observations) == len(builds), "missing observation")
    return report.compare(entry, expected, *observations)


def judge(expected, *observations):
    require(
        len(observations) in (1, 2) and (not builds or len(observations) == len(builds)),
        "missing observation",
    )
    if len(observations) == 1:
        return Current(compare_expected(expected, observations[0]))
    return compare_change(expected, *observations)


def reports(result):
    return (result.head,) if isinstance(result, Current) else (result.base, result.head)


def agreed(values):
    require(len(values) in (1, 2), "wrong observation count")
    return len(values) == 1 or values[0] == values[1]


def regenerate(item, side=-1):
    request = item["request"]
    if request["model"]["project"]["id"] == "project:RS":
        matches = []
        for path in (REFERENCE / "models/generated").rglob("*reference_system*.jsonl"):
            for line in path.read_text().splitlines():
                if item["id"] in line:
                    row = json.loads(line)
                    if row["id"] == item["id"]:
                        matches.append(row["input"])
        require(matches and all(row == matches[0] for row in matches), "ambiguous weight recipe")

        def weight(model, instruction):
            raw = builds[side].invoke("weight", data=encode([model, instruction]))
            return json.loads(raw)

        request = materialize(matches[0], weight)
    require(identity(request) == item["id"], "wrong reconstructed request")
    return request if builds[side].earlier else translate(request)


def record_response(key, raw):
    """Keep the complete original response for comparison across independent reader processes."""
    digest = sha256(raw).hexdigest()
    require(observed.setdefault(key, digest) == digest, key + " changed public response")


def lookup(item):
    results = []
    for side, tool in enumerate(builds):
        data = encode(regenerate(item, side))
        results.append(tool.invoke("value", data=data))
    if not agreed(results):
        report.issues.append(dict(request=item["id"], reason="changed public response"))
    readings = [json.loads(b)[1]["Ok"] for b in results]
    require(
        all(r["status"]["mechanics"] == "MECHANICS_SOLVED" for r in readings),
        item["id"] + " no longer solves",
    )
    record_response(item["id"], results[-1])
    return readings


def pairs(names):
    for item in inventory():
        if item.get("group") and (names & set(item["packages"])):
            yield item, *lookup(item)


def metadata():
    if builds[0].earlier:
        from product.reference.capture.replay import Runner

        return Runner(builds[0].root).metadata

    return present_metadata()


def present_metadata():
    def ref(kind, name):
        return dict(ref_type=kind, ref_id=name)

    return dict(
        request_id="expected-values",
        operation="solve",
        operation_ref=ref("api_operation", "solve"),
        project_ref=ref("project", "invented-reference"),
        model_ref=ref("model", "invented-reference"),
        unit_system_ref=ref("unit_system", "invented-si"),
        load_basis_refs=[ref("load_case", "case:main")],
        input_manifest_ref=ref("audit_manifest", "reference-check"),
        requested_outputs=["result_envelope", "audit_manifest", "diagnostics"],
        privacy=dict(
            local_only=True,
            telemetry_allowed=False,
            private_payload_redacted=True,
            classification="public_metadata",
        ),
        provenance=dict(
            source_name="Invented solver reference",
            source_location="product/reference",
            source_license="project invented",
            contributor="OpenPipeStress",
            contributor_certification="invented non-engineering example",
            redistribution_status="invented_non_engineering_example",
            review_status="pending",
        ),
        professional_boundary=dict(
            human_review_required=True,
            software_makes_compliance_claim=False,
            software_makes_certification_claim=False,
            software_makes_sealing_claim=False,
            software_makes_approval_claim=False,
            software_makes_authentication_claim=False,
        ),
        tbd_decisions=dict(
            final_cli_command_syntax="SETTLED_DEC_065",
            package_scripts="SETTLED_DEC_065",
            process_invocation="SETTLED_DEC_065",
            network_access="SETTLED_DEC_065",
            filesystem_mutation_policy="SETTLED_DEC_065",
            ci_provider="TBD",
            release_matrix="TBD",
            public_transport_protocol="TBD",
            external_adapter_formats="TBD",
            physical_project_container="TBD",
        ),
    )
