"""Every component of the headless reading belongs to a specified case and model axis."""
from copy import deepcopy
import unittest

from . import straight


def envelope():
    result = []
    for i, (name, v) in enumerate(zip(straight.NAMES, straight.hand(1), strict=True)):
        prefix = "result:disp:tip:" if i < 3 else "result:support-action:4:case:6:anchor:"
        result.append(dict(id=prefix+name, value=v*1000 if i < 3 else v, unit=("mm","N","N*m")[i//3],
                           metadata=dict(coordinate_system="global", sign_convention="support-on-pipe"),
                           entity_ref="tip" if i < 3 else "anchor",
                           basis_ref=dict(ref_type="load_case", ref_id="case")))
    return dict(model_ref="cantilever", status=dict(mechanics="MECHANICS_SOLVED"), diagnostics=[],
                producer=dict(semantic_contract_id="exact_pressure_v3"),results=result)


class StraightTests(unittest.TestCase):
    def test_the_malformed_assignment_is_read_from_the_preserved_request(self):
        model, original = straight.original_hanger(straight.prepare.ROOT)
        self.assertIn(original, model["supports"])
        self.assertEqual(original["id"], "support:K18")
        self.assertEqual(original["hanger"], {"hanger_type": "\ufeff"})

    def test_hand_values_require_opposite_signed_transverse_forces_and_unequal_deflections(self):
        x, y, z, *loads = straight.hand(1)
        self.assertEqual(x,0.)
        self.assertGreater(y,0.)
        self.assertLess(z,0.)
        self.assertGreater(y,-z)
        self.assertEqual(loads,[0.,-1000.,400.,0.,-800.,-2000.])
        seen = straight.observed(envelope())
        self.assertTrue(straight.comparison("one",1,seen).passed)
        failures = straight.comparison("two",-1,seen).failures
        self.assertEqual([f.result for f in failures],["uy","Fy","Mz"])
        for i in (1,2,4,5,7,8):
            wrong = list(seen)
            wrong[i] *= -1
            self.assertEqual([f.result for f in straight.comparison("one",1,wrong).failures],[straight.NAMES[i]])

    def test_every_reading_carries_the_right_source_axis_and_action(self):
        answer=envelope()
        for field, value in (("model_ref","other"),("status",{"mechanics":"refused"}),
                             ("producer",{"semantic_contract_id":"other"}),("results",answer["results"]*2)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                straight.observed(dict(answer,**{field:value}))
        for index in range(9):
            for field, value in (("entity_ref","other"),("basis_ref",{"ref_id":"other"}),
                                 ("unit","wrong"),("metadata",{"coordinate_system":"local"})):
                changed=deepcopy(answer)
                changed["results"][index][field]=value
                with self.subTest(index=index,field=field), self.assertRaises(ValueError):
                    straight.observed(changed)
        for index in range(3,9):
            changed=deepcopy(answer)
            changed["results"][index]["metadata"]["sign_convention"]="pipe-on-support"
            with self.assertRaisesRegex(ValueError,"action convention"):
                straight.observed(changed)
