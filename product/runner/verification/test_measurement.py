"""Each kind of effect must be reported, and a build that differs with every step on refused."""
import json
from pathlib import Path
import unittest
from unittest.mock import patch

from product.reference.archive import encode
from . import measurement


def reply(value=1.0, state=1.0, quality="checks_passed", status="MECHANICS_SOLVED", extra=()):
    support = dict(id="s", kind="nonlinear_support_active_set_state_code", value=state, unit="state_code", entity_ref="rest",
                   basis_ref=dict(ref_type="load_case", ref_id="C"))
    row = dict(id="r", kind="force", value=value, unit="N")
    return dict(Ok=dict(status=dict(mechanics=status), results=[row, support, *extra], diagnostics=[dict(code=quality)],
                        numerical_quality=dict(status=quality)))


class Measurement(unittest.TestCase):
    def test_every_effect_is_named(self):
        self.assertEqual(measurement.difference(reply(), reply(), "m"), {})
        found = measurement.difference(reply(extra=[dict(id="max", kind="stress", value=5.0, unit="MPa")]),
                                       reply(value=1.5, state=0.0, quality="sensitive"), "m")
        self.assertEqual((found["changed"], found["lost"]), (2, 1))
        self.assertEqual(found["largest"]["N"], (0.5, "r", 1.0, 1.5))
        self.assertEqual(found["quality"], ["checks_passed", "sensitive"])
        self.assertEqual([s["support"] for s in found["states"]], ["rest"])
        self.assertEqual(measurement.difference(reply(), reply(status="MODEL_INCOMPLETE"), "m"), dict(outcome=[True, False]))

    def test_the_switched_build_must_first_equal_the_product(self):
        row = dict(id="x", request={})
        for faulty in (False, True):
            def run(command, input, env):
                off = env.get("SWBPIPE_OFF")
                value = 1.0 if off is None or (off == "" and not faulty) else 2.0
                return encode([dict(Ok=[[], []]), reply(value)])
            with patch.object(measurement.subprocess, "check_output", side_effect=run), patch.object(measurement, "translate", side_effect=lambda r: r):
                if faulty:
                    with self.assertRaisesRegex(ValueError, "differs with every step on"):
                        measurement.measure(Path("product"), Path("switched"), [row], ["c"])
                else:
                    report = measurement.measure(Path("product"), Path("switched"), [row], ["c"])
                    self.assertEqual([r["off"]["c"]["changed"] for r in report], [1, 1])
                    json.dumps(report)


if __name__ == "__main__":
    unittest.main()
