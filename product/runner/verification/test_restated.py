"""Every figure in a short gap warning must follow from the report the base printed whole."""
import json
import unittest

from product.reference.archive import encode
from . import restated

REQUEST = dict(model=dict(nodes=[dict(id="A"), dict(id="B")]))


def row(dof, ratio, target):
    return (f"ResidualRow {{ global_dof: {dof}, residual: 0.0, denominator: 2.0, normalization_basis: \"radix\", "
            f"operation_count: 9, evaluation_allowance: 0.0, guarded_ratio: {ratio}, target: {target}, passed: true }}")


# Why: B:UZ has the largest ratio, and B:UY uses more of its own allowance.
REPORT = (f"StructuralReport {{ policy: \"M03-INTEGRITY-v1\", quality: Passed, pivots: [], reciprocal_condition_estimate: "
          f"0.0012345678901234567, residual_rows: [{row(6, 1e-15, 1e-13)}, {row(7, 4e-15, 1e-13)}], refinement_attempts: 1, "
          f"intended_residual_rows: [{row(8, 3e-14, 2e-12)}], symmetry_basis: None }}")
FINAL = (f"ProductEquilibriumReport {{ policy: \"M03-PRODUCT-PREVIEW-EQUILIBRIUM-v1\", rows: [{row(9, 5e-15, 1e-13)}], "
         "work_rows: [], observed_governing_work_dof: Some(9), passed: true }")
WHOLE = dict(
    exact="Load case c selected represented-exact-ratio global displacement and reactions. Ordinary structural precondition: "
          f"{REPORT}; selected-public-displacement equilibrium: {FINAL}",
    unproven="Load case c retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable "
             f"(budget (all) spent). Ordinary original-system equilibrium passed. Ordinary structural report: {REPORT}; "
             f"ordinary selected-state equilibrium: {FINAL}",
)


def reply(message, value=1.5):
    finding = dict(id="diagnostic:numerical-integrity:c", code="X", message=message)
    return encode(dict(diagnostics=[finding], results=[dict(value=value)]))


class Restated(unittest.TestCase):
    def test_the_figures_come_from_the_whole_report(self):
        for name, whole in WHOLE.items():
            with self.subTest(name):
                short = restated.message(whole, ["A", "B"])
                self.assertIn("quality: Passed. Reciprocal condition estimate: 0.0012345678901234567,", short)
                self.assertIn("Equation nearest its allowance: residual ratio 4.00e-15 of 1.00e-13 allowed, at B:UY. Refinement steps: 1.", short)
                self.assertTrue(short.endswith("Equilibrium in the final support states, equation nearest its allowance: "
                                               "residual ratio 5.00e-15 of 1.00e-13 allowed, at B:RX."))
                self.assertLess(len(short), 1_000)
        self.assertIn("(budget (all) spent). The ordinary checks", restated.message(WHOLE["unproven"], ["A", "B"]))

    def test_only_that_text_may_change(self):
        for name, whole in WHOLE.items():
            before, short = reply(whole), restated.message(whole, ["A", "B"])
            restated.same(REQUEST, before, reply(short), name)
            restated.same(REQUEST, reply(short), reply(short), name)
            for wrong in (reply(short, 1.5000000000000002), reply(short.replace("4.00e-15", "4.01e-15")),
                          reply(short.replace("B:UY", "B:UZ")), reply(short + " "), before, None):
                with self.subTest(name, wrong=wrong), self.assertRaisesRegex(ValueError, name):
                    restated.same(REQUEST, before, wrong, name)

    def test_text_beside_the_report_must_stay(self):
        for name, whole in WHOLE.items():
            short = restated.message(whole, ["A", "B"])
            self.assertEqual(restated.message("Lead. " + whole + " More.", ["A", "B"]), "Lead. " + short + " More.")
            with self.subTest(name), self.assertRaisesRegex(ValueError, name):
                restated.same(REQUEST, reply(whole + " More."), reply(short), name)
            other = dict(id="diagnostic:other:c", code="Y", message=whole)
            both = [encode(dict(json.loads(reply(text)), note=dict(other, message=text))) for text in (whole, short)]
            with self.subTest(name + " elsewhere"), self.assertRaisesRegex(ValueError, "outside its finding"):
                restated.same(REQUEST, *both, name)
            finding = json.loads(reply(whole))["diagnostics"][0]
            both = [encode([dict(Ok=[[], [dict(finding, message=text)]]), json.loads(reply(text))]) for text in (whole, short)]
            with self.subTest(name + " in admission"), self.assertRaisesRegex(ValueError, "outside its finding"):
                restated.same(REQUEST, *both, name)

    def test_long_names_do_not_make_a_long_warning(self):
        long = "n" * 5_000
        short = restated.message(WHOLE["exact"].replace("Load case c", "Load case " + long), ["A", long])
        self.assertLess(len(short), 1_200)
        self.assertEqual(restated.clip("\u20ac" * 30), "\u20ac" * 20 + "...")

    def test_a_reply_without_a_whole_report_must_be_identical(self):
        with self.assertRaisesRegex(ValueError, "label"):
            restated.same(REQUEST, reply("same"), reply("other"), "label")
        self.assertEqual(json.loads(reply("same"))["results"], [dict(value=1.5)])


if __name__ == "__main__":
    unittest.main()
