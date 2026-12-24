"""Every figure in a short numerical message must follow from the report the base printed whole."""
import json
import unittest

from product.reference.archive import encode
from . import restated

REQUEST = dict(model=dict(nodes=[dict(id="A"), dict(id="B")]))


def row(dof, ratio, target):
    return (f"ResidualRow {{ global_dof: {dof}, residual: 0.0, denominator: 2.0, normalization_basis: \"radix\", "
            f"operation_count: 9, evaluation_allowance: 0.0, guarded_ratio: {ratio}, target: {target}, passed: true }}")


REPORT = (f"StructuralReport {{ policy: \"M03-INTEGRITY-v1\", quality: Passed, pivots: [], reciprocal_condition_estimate: "
          f"0.0012345678901234567, residual_rows: [{row(6, 1e-15, 1e-13)}, {row(7, 4e-15, 1e-12)}], refinement_attempts: 1, "
          f"intended_residual_rows: [{row(8, 3e-14, 2e-12)}], symmetry_basis: None }}")
FINAL = (f"ProductEquilibriumReport {{ policy: \"M03-PRODUCT-PREVIEW-EQUILIBRIUM-v1\", rows: [{row(9, 5e-15, 1e-13)}], "
         "work_rows: [], observed_governing_work_dof: Some(9), passed: true }")
WHOLE = dict(
    linear=f"M03-INTEGRITY-v1 represented original-equation structural evidence for load case c: {REPORT}; global_dof_map=[\"A:UX\"]. "
           "The contribution audit distinguishes both. No certified inertia, or stress engineering qualification is claimed. More.",
    nonlinear=f"M03-INTEGRITY-v1 represented original-equation structural evidence for load case c: {REPORT}; global_dof_map=[]. "
              f"M03-PRODUCT-PREVIEW-EQUILIBRIUM-v1 final evidence: {FINAL}; units. No certified inertia, or qualification is claimed.",
    exact="Load case c selected represented-exact-ratio global displacement and reactions. Ordinary structural precondition: "
          f"{REPORT}; selected-public-displacement equilibrium: {FINAL}",
    unproven="Load case c retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable "
             f"(budget (all) spent). Ordinary original-system equilibrium passed. Ordinary structural report: {REPORT}; "
             f"ordinary selected-state equilibrium: {FINAL}",
)


def reply(message, value=1.5):
    finding = dict(id="diagnostic:numerical-integrity:c", code="X", message=message)
    return encode(dict(diagnostics=[finding], results=[dict(value=value)]))


def sealed(message, work, value=1.5):
    found = json.loads(reply(message, value))
    body = dict(invocation_work=dict(charged=work + 7, limit=10**9, publication_charged=work), publication_sha256="")
    found["source_block_recovery"] = dict(body=body, receipt_sha256="")
    body["publication_sha256"], _ = restated.sealed(found)
    found["source_block_recovery"]["receipt_sha256"] = restated.sealed(found)[1]
    return encode(found)


class Restated(unittest.TestCase):
    def test_the_figures_come_from_the_whole_report(self):
        for name, whole in WHOLE.items():
            with self.subTest(name):
                short = restated.message(whole, ["A", "B"])
                self.assertIn("quality: Passed. Reciprocal condition estimate: 0.0012345678901234567,", short)
                # Why: The largest share of its own allowance governs, not the largest ratio.
                self.assertIn("Equations: largest residual ratio 3.00e-14 at B:UZ, allowed 2.00e-12. Refinement steps: 1.", short)
                self.assertEqual("final support states: largest residual ratio 5.00e-15 at B:RX, allowed 1.00e-13." in short,
                                 name != "linear")
                self.assertLess(len(short), 1_000)
        self.assertTrue(restated.message(WHOLE["linear"], ["A", "B"]).endswith("stress is acceptable. More."))
        self.assertIn("(budget (all) spent). The ordinary checks", restated.message(WHOLE["unproven"], ["A", "B"]))

    def test_only_that_text_may_change(self):
        for name, whole in WHOLE.items():
            before, short = reply(whole), restated.message(whole, ["A", "B"])
            restated.same(REQUEST, before, before, name)
            restated.same(REQUEST, before, reply(short), name)
            for wrong in (reply(short, 1.5000000000000002), reply(short.replace("3.00e-14", "3.01e-14")),
                          reply(short.replace("B:UZ", "B:UY")), reply(short + " "), None):
                with self.subTest(name, wrong=wrong), self.assertRaisesRegex(ValueError, name):
                    restated.same(REQUEST, before, wrong, name)

    def test_a_source_receipt_follows_the_short_text(self):
        whole = WHOLE["linear"]
        short = restated.message(whole, ["A", "B"])
        saved = 12 * (len(whole.encode()) - len(short.encode()))
        before, after = sealed(whole, 10**6), sealed(short, 10**6 - saved)
        restated.same(REQUEST, before, after, "receipt")
        broken = json.loads(after)
        broken["source_block_recovery"]["receipt_sha256"] = "0" * 64
        for wrong in (sealed(short, 10**6), sealed(short, 10**6 - saved, 1.5000000000000002), encode(broken)):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(ValueError, "receipt changed"):
                restated.same(REQUEST, before, wrong, "receipt")
        with self.assertRaisesRegex(ValueError, "does not follow from its reply"):
            restated.same(REQUEST, before.replace(b"1.5", b"2.5"), after, "receipt")

    def test_numbers_and_members_take_their_canonical_form(self):
        # Why: RFC 8785, section 3.2.2 and appendix B, states these forms, so they do not come from this code.
        for value, text in ((333333333.33333329, "333333333.3333333"), (1e30, "1e+30"), (4.50, "4.5"), (2e-3, "0.002"),
                            (1e-27, "1e-27"), (1e21, "1e+21"), (999999999999999900000.0, "999999999999999900000"),
                            (1e-6, "0.000001"), (1e-7, "1e-7"), (-0.0, "0"), (-1.0, "-1"), (5e-324, "5e-324"), (12, "12")):
            with self.subTest(text):
                self.assertEqual(restated.canonical(value), text)
        self.assertEqual(restated.canonical({"\ufb33": 1, "\U0001f600": None, "a": ["\u20ac$\u000f\n\"", True]}),
                         '{"a":["\u20ac$\\u000f\\n\\"",true],"\U0001f600":null,"\ufb33":1}')

    def test_a_reply_without_a_whole_report_must_be_identical(self):
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(REQUEST, reply("same"), reply("other"), "label")
        self.assertEqual(json.loads(reply("same"))["results"], [dict(value=1.5)])


if __name__ == "__main__":
    unittest.main()
