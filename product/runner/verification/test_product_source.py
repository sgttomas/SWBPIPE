"""Adverse controls for replies that did not come from the ordinary build."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

from product.reference.archive import encode
from . import four_entries, four_kinds, numerical, product_source, replay, worker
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
        with self.assertRaisesRegex(ValueError, "differ from their build"):
            ProductBuild(build)
        ProductBuild(build, measurement=True)
        target = Path(self.enterContext(TemporaryDirectory())).resolve()
        profile = target / "release"
        profile.mkdir()
        for name in product_source.ENTRIES:
            (profile / name).write_bytes(name.encode())
        product_source.bind(target, target)
        build = Mock(root=target, bin=profile)
        tool = ProductBuild(build)
        for name, attempt in [
            ("weight", lambda: tool.invoke("weight", data=b"{}")),
            ("units", lambda: tool.call("units", b"{}")),
            ("documents", lambda: tool.invoke("documents", data=b"{}")),
            ("weight", lambda: tool.generate({}, {})),
            ("openpipestress-runner", lambda: tool.suite("nonlinear", {})),
            ("openpipestress-runner", lambda: tool.command("solve", {})),
            ("value", lambda: tool.invoke(Path("value"), data=b"{}")),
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

    def test_linked_libraries_and_probe_must_belong_to_this_build(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        profile = root / "release"
        deps = profile / "deps"
        deps.mkdir(parents=True)
        for name in product_source.ENTRIES:
            (profile / name).write_bytes(name.encode())
        lib = deps / "libtest-a.rlib"
        lib.write_bytes(b"one")
        product_source.bind(root, root)
        build = Mock(root=root, bin=profile)
        tool = ProductBuild(build)
        exe = root / "probe"
        exe.write_bytes(b"observed")
        build.probe.return_value = exe
        for file in (lib, deps / "libextra-b.rlib"):
            file.write_bytes(b"two")
            with self.assertRaisesRegex(ValueError, "differ from their build"):
                tool.probe(Path("src"), ["test"], exe)
            file.unlink()
            lib.write_bytes(b"one")
        build.probe.assert_not_called()
        with self.assertRaisesRegex(ValueError, "unbound solver program"):
            tool.invoke(exe)
        tool.invoke(tool.probe(Path("src"), ["test"], exe))
        exe.write_bytes(b"altered")
        with self.assertRaisesRegex(ValueError, "changed solver program"):
            tool.invoke(exe)
        build.invoke.assert_called_once()

    def test_probe_accepts_a_temporary_directory_alias_but_not_a_redirected_output(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        profile = root / "release"
        profile.mkdir()
        for name in product_source.ENTRIES:
            (profile / name).write_bytes(name.encode())
        product_source.bind(root, root)
        directory = root / "physical"
        directory.mkdir()
        alias = root / "alias"
        alias.symlink_to(directory, target_is_directory=True)
        target = alias / "probe"
        binary = directory / target.name
        build = Mock(root=root, bin=profile)
        tool = ProductBuild(build)

        def compile_probe(source, crates, output):
            output.write_bytes(b"probe")
            return output

        build.probe.side_effect = compile_probe
        linked = tool.probe(Path("src"), [], target)
        self.assertEqual(linked, binary)
        build.probe.assert_called_once_with(Path("src"), [], binary)
        tool.invoke(linked)
        tool.invoke(target)
        for call in build.invoke.call_args_list:
            self.assertEqual(call.args[0], binary)
        binary.rename(root / "other")
        binary.symlink_to(root / "other")
        with self.assertRaisesRegex(ValueError, "changed solver program"):
            tool.invoke(target)
        with self.assertRaisesRegex(ValueError, "wrong probe output"):
            tool.probe(Path("src"), [], target)
        build.probe.assert_called_once()
        alias.unlink()
        alias.symlink_to(root, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "unbound solver program"):
            tool.invoke(target)
        self.assertEqual(build.invoke.call_count, 2)

    def test_recorded_calls_cannot_use_a_measurement_runner(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        profile = root / "release"
        profile.mkdir()
        for name in product_source.ENTRIES:
            (profile / name).write_bytes(name.encode())
        product_source.bind(root, root, measurement=True)
        tool = Mock(root=root, bin=profile)
        with patch.object(replay, "recorded") as record, patch.object(numerical.os, "chdir"):
            for call in (lambda: numerical.observe(tool, True, None), lambda: numerical.observe_reader(tool, None),
                         lambda: worker.recorded_sessions(tool, Mock(regular=[]))):
                with self.assertRaisesRegex(ValueError, "differ from their build"):
                    call()
            record.assert_not_called()


class ProductSource(unittest.TestCase):
    def setUp(self):
        self.profile = Path(self.enterContext(TemporaryDirectory())).resolve()
        for name in product_source.ENTRIES:
            (self.profile / name).write_bytes(name.encode())
        files = tuple((self.profile / name, product_source.binary_digest(self.profile / name))
                      for name in product_source.ENTRIES)
        self.enterContext(patch.object(product_source, "verify", return_value=files))

    def replies(self, body, env):
        """The same envelope through every way a comparison reads the solver."""
        data = encode(body)
        for entry, reply in (("typed", env), ("value", [dict(Ok=[[], []]), dict(Ok=env)])):
            build = Mock(bin=self.profile)
            build.invoke.return_value = build.call.return_value = encode(reply)
            tool = ProductBuild(build)
            yield entry + " invoke", lambda t=tool, e=entry: t.invoke(e, "dense_scrutiny", data=data)
            yield entry + " call", lambda t=tool, e=entry: t.call(e, data, "dense_scrutiny")
        build = Mock(bin=self.profile)
        build.runner_solve.return_value = env
        yield "runner", lambda: ProductBuild(build).runner_solve(body, "dense_scrutiny", {})
        code = 0 if env["status"]["mechanics"] == "MECHANICS_SOLVED" else 1
        build.command.return_value = (code, dict(mechanics_envelope=env))
        payload = dict(solve=dict(preview_model=body))
        for data in (payload, encode(payload)):
            yield "solve " + type(data).__name__, lambda d=data: ProductBuild(build).command(
                "solve", d, "--solver-mode", "dense_scrutiny")

    def test_command_distinguishes_a_blocked_input_from_a_missing_reply(self):
        build = Mock(bin=self.profile)
        tool = ProductBuild(build)
        blocked = [dict(severity="blocking", code="HEADLESS_RUNNER_CLI_INPUT_JSON_INVALID")]
        error = dict(mechanics_envelope=None, runner_result=None, diagnostics=blocked)
        for code, body, reply in ((2, b"not json", error),
                                  (1, {}, dict(error, diagnostics=[], request_validation=dict(diagnostics=blocked)))):
            build.command.return_value = (code, reply)
            self.assertEqual(tool.command("solve", body), (code, reply))
        for code, reply in ((0, error), (1, dict(error, diagnostics=[])), (1, dict(error, runner_result={}))):
            build.command.return_value = (code, reply)
            with self.assertRaisesRegex(ValueError, "no envelope"):
                tool.command("solve", {})
        build.command.return_value = (1, dict(mechanics_envelope={}))
        with self.assertRaisesRegex(ValueError, "no producer"):
            tool.command("solve", dict(solve=dict(preview_model=request())))
        build.command.return_value = (0, dict(suite_run={}))
        self.assertEqual(tool.command("run-benchmark", {}), build.command.return_value)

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
        build, data = Mock(bin=self.profile), encode(request())
        tool = ProductBuild(ProductBuild(build))
        self.assertIs(tool.build, build)
        error = encode([dict(Err="CHECKED-JSON"), dict(Err="CHECKED-JSON")])
        build.invoke.return_value = error
        self.assertEqual(tool.invoke("value", "dense_scrutiny", data=b"not json"), error)
        env = envelope(PRESSURE, False)
        for entry, reply, message in (("typed", dict(status={}), "no producer"), ("typed", dict(a=env, b=env), "2 producers"),
                                      ("value", [dict(Ok=[]), dict(Ok={})], "no producer"),
                                      ("value", [dict(Ok=[]), dict(Err="invalid")], "no producer"),
                                      ("value", [dict(Err="one"), dict(Err="two")], "no producer")):
            build.invoke.return_value = encode(reply)
            with self.assertRaisesRegex(ValueError, message):
                tool.invoke(entry, "dense_scrutiny", data=data)
        # Why: Probes and the unit reader answer in their own forms.
        tool.invoke("units", data=b"")
        with self.assertRaisesRegex(ValueError, "unbound solver program"):
            tool.invoke(Path("probe"), data=b"")

    def test_each_restored_reader_takes_the_checked_build(self):
        seen = []

        def trial(tool, **_):
            seen.append(tool)
            return {}

        patches = [patch.object(owner, name, side_effect=trial) for owner, name in (
            (four_kinds.condition_trials, "check"), (four_kinds.refusal_trials, "check"),
            (four_kinds.restored_controls, "verify"), (four_kinds.four_direct, "check"))]
        build = Mock(bin=self.profile)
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
