"""Adverse controls for replies that did not come from the ordinary build."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import encode
from . import four_entries, four_kinds, product_source
from .product_source import EARLIER, EXACT, ProductBuild

PRESSURE = "openpipestress.result_semantics/0.3.0/pressure-3"
CURRENT = dict(version="3.0.0", mode="exact_pressure_v3")


def request(schema="0.9.0", **model):
    return dict(model=dict(model, schema_version=schema))


def envelope(producer, solved):
    return dict(status=dict(mechanics="MECHANICS_SOLVED" if solved else "MODEL_INCOMPLETE"),
                producer=dict(component_name="solver", component_version="1", semantic_contract_id=producer))


class BuildIdentity(unittest.TestCase):
    def test_only_the_bound_programs_and_sources_may_answer(self):
        target = Path(self.enterContext(TemporaryDirectory())).resolve()
        profile = target / "release"
        profile.mkdir()
        for name in product_source.ENTRIES:
            (profile / name).write_bytes(name.encode())
        product_source.bind(target, target, measurement=True)
        with self.assertRaisesRegex(ValueError, "differ from their build"):
            product_source.verify(target, profile, measurement=False)
        with self.assertRaisesRegex(ValueError, "differ from their build"):
            product_source.verify(target.parent, profile)
        build = Mock(root=target, bin=profile)
        tool = ProductBuild(build)
        for name, attempt in [
            ("typed", lambda: tool.call("typed", b"{}")),
            ("value", lambda: tool.invoke("value", data=b"{}")),
            ("openpipestress-runner", lambda: tool.runner_solve(request(), "dense_scrutiny", {})),
        ]:
            file = profile / name
            file.write_bytes(name.upper().encode())
            with self.assertRaisesRegex(ValueError, "differ from their build"):
                ProductBuild(build)
            with self.assertRaisesRegex(ValueError, "changed solver program"):
                attempt()
            file.write_bytes(name.encode())
        self.assertFalse(build.mock_calls)


class ProductSource(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(product_source, "verify", return_value=()))

    def replies(self, body, env):
        """The same envelope through every way a comparison reads the solver."""
        data = encode(body)
        for entry, reply in (("typed", env), ("value", [dict(Ok=[[], []]), dict(Ok=env)])):
            build = Mock()
            build.invoke.return_value = build.call.return_value = encode(reply)
            tool = ProductBuild(build)
            yield entry + " invoke", lambda t=tool, e=entry: t.invoke(e, "dense_scrutiny", data=data)
            yield entry + " call", lambda t=tool, e=entry: t.call(e, data, "dense_scrutiny")
        build = Mock()
        build.runner_solve.return_value = env
        yield "runner", lambda: ProductBuild(build).runner_solve(body, "dense_scrutiny", {})

    def test_replay_is_rejected_on_every_entry_whether_it_solved_or_refused(self):
        for solved in (True, False):
            for producer, accepted in [(p, True) for p in sorted(EXACT)] + [(EARLIER, False), ("other", False)]:
                for name, read in self.replies(request(), envelope(producer, solved)):
                    with self.subTest(name, solved=solved, producer=producer):
                        if accepted:
                            read()
                        else:
                            with self.assertRaisesRegex(ValueError, "not the product's"):
                                read()

    def test_the_expected_producer_follows_the_input(self):
        for body, producer in ((request(pressure_contract=CURRENT), PRESSURE), (request("0.8.0"), EARLIER), (request(""), EARLIER),
                               (request(pressure_contract=dict(CURRENT, version="2.0.0")), EARLIER),
                               (request(pressure_contract=dict(CURRENT, mode="unknown")), EARLIER)):
            other, = {PRESSURE, EARLIER} - {producer}
            for name, read in self.replies(body, envelope(producer, False)):
                read()
            for name, read in self.replies(body, envelope(other, False)):
                with self.subTest(name, body=body), self.assertRaisesRegex(ValueError, "not the product's"):
                    read()

    def test_a_missing_or_second_producer_fails_and_an_input_error_does_not(self):
        build, data = Mock(), encode(request())
        tool = ProductBuild(ProductBuild(build))
        self.assertIs(tool.build, build)
        error = encode([dict(Err="CHECKED-JSON"), dict(Err="CHECKED-JSON")])
        build.invoke.return_value = error
        self.assertEqual(tool.invoke("value", "dense_scrutiny", data=b"not json"), error)
        env = envelope(PRESSURE, False)
        for entry, reply, message in (("typed", dict(status={}), "no producer"), ("typed", dict(a=env, b=env), "2 producers"),
                                      ("value", [dict(Ok=[]), dict(Ok={})], "no producer")):
            build.invoke.return_value = encode(reply)
            with self.assertRaisesRegex(ValueError, message):
                tool.invoke(entry, "dense_scrutiny", data=data)
        # Why: Probes and the unit reader answer in their own forms.
        for command in ("units", Path("probe")):
            tool.invoke(command, data=b"")

    def test_each_restored_reader_takes_the_checked_build(self):
        seen = []

        def trial(tool, **_):
            seen.append(tool)
            return {}

        patches = [patch.object(owner, name, side_effect=trial) for owner, name in (
            (four_kinds.condition_trials, "check"), (four_kinds.refusal_trials, "check"),
            (four_kinds.restored_controls, "verify"), (four_kinds.four_direct, "check"))]
        build = Mock()
        for change in patches:
            change.start()
            self.addCleanup(change.stop)
        four_kinds.side(build, False)
        self.assertEqual([type(t) for t in seen], [ProductBuild] * 4)
        self.assertTrue(all(t.build is build for t in seen))

        taken = []
        with patch.object(four_entries, "inputs", side_effect=lambda *b: taken.extend(b) or 1 / 0), \
                patch.object(four_entries.replay, "Build", side_effect=lambda root, bin, original: Mock(root=root, bin=bin)), \
                self.assertRaises(ZeroDivisionError):
            tools = [Mock(root=name, bin=Path(name) / "release") for name in ("old", "new")]
            four_entries.compare(tools, dict(outside_con01={}))
        self.assertEqual([isinstance(b, ProductBuild) for b in taken], [True, True])
