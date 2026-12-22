"""Dry source controls keep every receipt field in the comparison."""
from copy import deepcopy
import unittest

from product.reference.archive import encode, identity

from .source_dry import MODES, PROFILE, paired


def digest(domain, payload):
    return identity(dict(domain=domain, payload=payload))


def example(declared):
    request = dict(model=dict(load_cases=[dict(id="case")]))
    if declared:
        request["model"]["pressure_contract"] = dict(version="3.0.0")
    mode = MODES[0]
    invocation = digest("source_blocks_invocation_v1", dict(request=request, solver_mode=mode))
    payload = dict(invocation_sha256=invocation, case_id="case", frames=["frame"])
    normalized = digest("source_blocks_normalized_source_v1", payload)
    plan = dict(normalized_source_sha256=normalized, functions=["function"])
    functional = digest("source_blocks_functional_plan_v1", plan)
    evidence = dict(exact_cases=[dict(load_case_id="case")], pressure=[])
    publication = dict(producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/pressure-source-1"),
                       status=dict(mechanics="MECHANICS_SOLVED"), results=[dict(value=1.)], contract_evidence=evidence)
    work = len(encode(request)) * 24
    proof = dict(exact_case=evidence["exact_cases"][0], pressure=[])
    case = dict(outcome="qualified", requested_mode=mode, selected_method="retained_source_blocks_exact_v1",
                basis_ref=dict(ref_id="case", ref_type="load_case"),
                source=dict(normalized_source_sha256=normalized, functional_plan_sha256=functional),
                physical_evidence_sha256=digest("pressure_source_case_evidence_v1", proof),
                work=dict(charged=work, limit=10000, reserved_unobserved_failure=0))
    body = dict(status="qualified", cases=[case],
                invocation=dict(value=invocation, algorithm="sha256", canonicalization=PROFILE,
                                payload_scope="source_blocks_invocation_v1"),
                publication_sha256=digest("source_blocks_publication_v1", publication),
                invocation_work=dict(charged=2 * work, limit=20000, publication_charged=work))
    receipt = dict(body=body, receipt_sha256=digest("source_blocks_receipt_v1", body))
    return request, [{"Ok": [[], []]}, {"Ok": dict(publication, source_block_recovery=receipt)}], [payload, plan]


class DrySourceTests(unittest.TestCase):
    def test_chain_and_exact_delta(self):
        plain, declared = example(False), example(True)
        result = paired(encode, MODES[0], plain, declared)
        self.assertEqual(len(result["changed_receipt_fields"]), 7)
        for fault in ("absent", "swapped", "value", "source", "plan", "outer", "unexpected", "work"):
            trial = deepcopy(declared)
            envelope = trial[1][1]["Ok"]
            receipt = envelope["source_block_recovery"]
            body = receipt["body"]
            if fault == "absent":
                del envelope["source_block_recovery"]
            elif fault == "swapped":
                envelope["source_block_recovery"] = plain[1][1]["Ok"]["source_block_recovery"]
            elif fault == "value":
                envelope["results"][0]["value"] *= -1
            elif fault == "source":
                trial[2][0]["frames"].clear()
            elif fault == "plan":
                trial[2][1]["functions"].clear()
            elif fault == "outer":
                receipt["receipt_sha256"] = "0" * 64
            else:
                if fault == "unexpected":
                    body["cases"][0]["work"]["limit"] += 1
                else:
                    body["cases"][0]["work"]["charged"] += 1
                    body["invocation_work"]["charged"] += 1
                receipt["receipt_sha256"] = digest("source_blocks_receipt_v1", body)
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                paired(encode, MODES[0], plain, trial)
