"""Negative controls for the exact-route and historical entry comparisons."""
from copy import deepcopy
import json
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import encode
from product.reference.raw.sources import MODES
from . import held, replay, restated, route_replay as routes
from .product_source import EARLIER
from .test_restated import REQUEST, WHOLE


def envelope():
    return dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[dict(value=0.0)],
                producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/pressure-3"))


class RouteTests(unittest.TestCase):
    def test_input_and_mode_are_fixed_including_attempts_outside_the_sparse_solves(self):
        rows = list(replay.population(Path(".")))
        calls = routes.entries(Path("."), rows)
        self.assertEqual(len(calls), 3786)
        self.assertEqual(sum(len(entries) for entries in calls.values()), 8096)
        for row in rows:
            key = row["id"]
            if row.get("reason") == "typed only":
                self.assertNotIn(key, calls)
            elif "pressure_contract" not in row["request"]["model"]:
                self.assertTrue({("value", mode) for mode in MODES} <= calls[key])
            elif row.get("reason") == "dense only":
                self.assertIn(("value", "DenseScrutiny"), calls[key])
            elif row.get("group"):
                self.assertIn(("value", "SparseInteractive"), calls[key])
        with patch.object(routes, "attempts", return_value=[]), self.assertRaisesRegex(ValueError, "entries and modes"):
            routes.entries(Path("."), rows)

    def test_route_specific_bytes_and_no_comparison_of_matching_exact_refusals(self):
        for declared in (False, True):
            request = dict(model={"pressure_contract": {}} if declared else {})
            pair = (dict(request=request, id="case"), request)
            base, product, historical = Mock(), Mock(), Mock()
            target, other = (product, historical) if declared else (historical, product)
            for entry in ("value", "typed"):
                def run():
                    return routes.check(pair, {"case": {(entry, "SparseInteractive")}}, base, product, historical)

                payload = envelope()
                data = [dict(Ok=[[], []]), dict(Ok=payload)] if entry == "value" else payload
                base.call.return_value = target.call.return_value = encode(data)
                self.assertEqual(run()["translated"], 1)
                other.call.assert_not_called()
                target.call.assert_called_with(entry, encode(request), "sparse_interactive")
                payload["results"][0]["value"] = -0.0
                target.call.return_value = encode(data)
                with self.assertRaisesRegex(ValueError, "result bytes"):
                    run()
                if declared:
                    payload["status"]["mechanics"] = "MODEL_INCOMPLETE"
                    base.call.return_value = target.call.return_value = encode(data)
                    with self.assertRaisesRegex(ValueError, "missing exact solve"):
                        run()
            with self.assertRaisesRegex(ValueError, "translated request"):
                routes.check((pair[0], dict(request, materials=[])), {}, base, product, historical)

    def test_replay_must_print_the_whole_gap_report(self):
        for declared in (False, True):
            request = dict(model=dict(nodes=REQUEST["model"]["nodes"], **({"pressure_contract": {}} if declared else {})))
            replies = [dict(envelope(), diagnostics=[dict(id="diagnostic:numerical-integrity:c", message=text)])
                       for text in (WHOLE["exact"], restated.message(WHOLE["exact"], ["A", "B"]))]
            for reply, allowed in zip(replies, (not declared, declared), strict=True):
                base, target = Mock(), Mock()
                base.call.return_value, target.call.return_value = encode(replies[0]), encode(reply)
                builds = (target, Mock()) if declared else (Mock(), target)
                run = lambda: routes.check((dict(request=request, id="case"), request), {"case": {("typed", "SparseInteractive")}}, base, *builds)
                if allowed:
                    self.assertEqual(run()["translated"], 1)
                else:
                    with self.subTest(declared=declared), self.assertRaisesRegex(ValueError, "result bytes"):
                        run()

    def test_compiled_fallback_is_rejected_even_with_identical_results(self):
        product = b"run_linear_static_preview_observed_inner"
        old = b"solve_held_combinations held_status10held_solve preview_physics6render"
        with patch.object(routes.subprocess, "check_output") as inspect:
            inspect.return_value = product
            routes.symbols("value", False)
            with self.assertRaisesRegex(ValueError, "replay linkage"):
                routes.symbols("value", True)
            inspect.return_value = product + old
            routes.symbols("value", True)
            for symbol in old.split():
                inspect.return_value = product + symbol
                with self.assertRaisesRegex(ValueError, "replay linkage"):
                    routes.symbols("value", False)
            inspect.return_value = b""
            with self.assertRaisesRegex(ValueError, "missing solve symbols"):
                routes.symbols("typed", False)

    def test_a_pressureless_member_reaches_each_product_entry_in_both_modes(self):
        plain = dict(model=dict(load_cases=[dict(id="case")]))
        for fault in (None, "typed", "value", "admission", "runner", "fallback"):
            calls = []
            build = Mock()

            def run(entry, data, mode):
                declared = "pressure_contract" in json.loads(data)["model"]
                calls.append((entry, mode, declared))
                result = envelope()
                if fault == "fallback":
                    result["producer"]["semantic_contract_id"] = "preview-physics-2"
                if not declared and fault == entry:
                    result["results"][0]["value"] = -1.0
                findings = [{"severity": "blocking"}] if fault == "admission" else []
                return encode([dict(Ok=[findings, []]), dict(Ok=result)] if entry == "value" else result)

            def runner(verb, body, flag, mode):
                self.assertEqual((verb, flag), ("solve", "--solver-mode"))
                return 0, dict(mechanics_envelope=json.loads(run("runner", encode(body["solve"]["preview_model"]), mode)))

            build.call.side_effect = run
            build.command.side_effect = runner
            with self.subTest(fault=fault):
                if fault:
                    with self.assertRaises(ValueError):
                        routes.paired(build, plain)
                else:
                    routes.paired(build, plain)
                    self.assertEqual(calls, [(entry, mode, declared) for mode in MODES.values()
                                             for declared in (False, True) for entry in ("value", "typed", "runner")])

    def test_held_comparison_observes_actual_solve_and_standing_even_if_bytes_match(self):
        row = dict(origin="none", id="held",
                   request=dict(model=dict(combinations=[dict(subtrahend_support_state="minuend_final")])))
        build = Mock()
        build.call.return_value = b"unchanged"

        def response(trace):
            return SimpleNamespace(stdout=b"unchanged",
                                   stderr="".join(f"held route: {name}\n" for name in trace).encode())

        with patch.object(held, "instrument"), patch.object(held.subprocess, "run") as run:
            for site in held.ROUTE:
                missing = response([name for name in held.ROUTE if name != site])
                for left in (response(held.ROUTE), missing):
                    run.side_effect = [left, missing]
                    with self.subTest(site=site), self.assertRaisesRegex(ValueError, "differs|incomplete"):
                        held.verify([row] * 7, (build, build))
            full = response(held.ROUTE)
            run.side_effect = [full, full, full]
            with self.assertRaisesRegex(ValueError, "undetected missing held"):
                held.verify([row] * 7, (build, build), isolated=True)

    def test_nonfinite_controls_cannot_lose_diagnostics_or_publish(self):
        rows = [r for r in replay.population(Path(".")) if r.get("reason") == "typed only"]
        undeclared = [r for r in rows if "pressure_contract" not in r["request"]["model"]]
        self.assertEqual((len(undeclared), sum(len(r["replay"]) for r in undeclared)), (3, 4))
        for row in undeclared:
            for mode, recorded in row["replay"].items():
                result = dict(status=dict(mechanics="MODEL_INCOMPLETE"), diagnostics=recorded["diagnostics"], results=[])
                callers = [(Path("."), path) for path in ("old", "replay")]
                with patch.object(replay.subprocess, "check_output") as probe:
                    probe.return_value = encode(result)
                    self.assertEqual(replay.typed_refusal(row, mode, callers), encode(result))
                    for changed in (dict(result, diagnostics=result["diagnostics"][:-1]), dict(result, results=[{}])):
                        probe.return_value = encode(changed)
                        with self.assertRaisesRegex(ValueError, "typed refusal"):
                            replay.typed_refusal(row, mode, callers)
                    probe.side_effect = [encode(result), encode(result) + b" "]
                    with self.assertRaisesRegex(ValueError, "typed refusal"):
                        replay.typed_refusal(row, mode, callers)
        row = deepcopy(undeclared[0])
        row["replay"].popitem()
        with patch("product.runner.verification.admission.cases.inventory", return_value=[row]):
            with self.assertRaisesRegex(ValueError, "wrong original modes"):
                list(replay.population(Path(".")))

        current = Mock()
        self.enterContext(patch("product.runner.verification.programs.product"))
        def reply(producer, **changes):
            return encode(dict(dict(status=dict(mechanics="MODEL_INCOMPLETE"), diagnostics=[dict(severity="blocking")],
                                    results=[], producer=dict(component_name="solver", component_version="1",
                                                              semantic_contract_id=producer)), **changes))

        product = "openpipestress.result_semantics/0.3.0/pressure-3"
        current.call.return_value = reply(product)
        self.assertEqual(routes.product_nonfinite(current, undeclared), 4)
        self.assertEqual(current.call.call_count, 4)
        # Why: Historical replay refuses these inputs too, under its own name.
        current.call.return_value = reply(EARLIER)
        with self.assertRaisesRegex(ValueError, "not the product's"):
            routes.product_nonfinite(current, undeclared)
        for changed in (dict(diagnostics=[]), dict(results=[{}])):
            current.call.return_value = reply(product, **changed)
            with self.assertRaisesRegex(ValueError, "missing product nonfinite refusal"):
                routes.product_nonfinite(current, undeclared)
