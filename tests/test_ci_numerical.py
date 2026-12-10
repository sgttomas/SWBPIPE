"""Numerical CI contracts, without executing Cargo or browser tools."""
import errno
import os
import importlib.util
import io
from contextlib import contextmanager
from functools import cache
import hashlib
import json
import re
from pathlib import Path
import subprocess
import tempfile
import sys
import unittest
from unittest.mock import patch, Mock

import pytest

from tests.public_export import PUBLIC_EXPORT
from tools.repository_history import resolve_revision

if PUBLIC_EXPORT:
    # The hosted router lives at the repository root, outside the export.
    pytest.skip("public export: reads the repository's tools/software_workflow, which the export leaves out",
                allow_module_level=True)

MODULE = Path(__file__).resolve().parents[1] / 'tools/ci/numerical_ci.py'
spec = importlib.util.spec_from_file_location('numerical_ci', MODULE)
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)

ROOT = MODULE.parents[2]
sys.path.insert(0, str(ROOT / 'tools/software_workflow'))
import hosted_ci
from software_workflow_common import load_profile


COMMITTED_READS = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]['piping_runtime_reads']
INDEX = ci.runtime_read_index


def declared_index(project, manifests, declarations=None):
    """`runtime_read_index`, reading this repository's committed attestations as confirmed.

    A stale committed attestation fails `test_runtime_read_attestations_match_their_sources`, which names
    it; the other routing tests of this tree check what its declarations select, so they leave that
    staleness out rather than fail with it. A declaration a test alters keeps its own."""
    resources, stale, derived = INDEX(project, manifests, declarations)
    if Path(project).resolve() == ROOT.resolve():
        reads = COMMITTED_READS if declarations is None else declarations
        stale = {source: entry for source, entry in stale.items()
                 if reads['reads'].get(source) != COMMITTED_READS['reads'].get(source)}
    return resources, stale, derived


@pytest.fixture(autouse=True)
def committed_reads_as_refreshed(monkeypatch):
    monkeypatch.setattr(ci, 'runtime_read_index', declared_index)
    monkeypatch.setattr(hosted_ci, 'numerical_module', lambda root: ci)


@cache
def real_graph():
    project = MODULE.parents[2]
    manifests = ci.readiness.discover_cargo_manifests(project)
    return declared_index(project, manifests), ci.cargo_dependencies(project, manifests)


def tracked_paths(root):
    """Every path Git tracks under root, whole. NUL-delimited: a tracked path may hold spaces, and a whitespace
    split would cut it into pieces that are not paths."""
    listed = subprocess.run(['git', '-C', str(root), 'ls-files', '-z'], capture_output=True, text=True, check=True).stdout
    return [path for path in listed.split('\0') if path]


@cache
def real_artifact_derivation():
    """The artifact-reader derivation of the real profile's declaration on this snapshot: (readers, inputs, result)."""
    project = MODULE.parents[2]
    section = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]['piping_artifact_readers']
    readers, inputs = section['readers'], section['inputs']
    return readers, inputs, ci.artifact_producers(project, ci.readiness.discover_cargo_manifests(project), readers, inputs)


EMPTY_READS = {'source_trees': {}, 'reads': {}}


def wrapped_reads(reads):
    trees = {}
    for entry in reads.values():
        trees.update(entry['source_trees'])
        entry['source_trees'] = sorted(entry['source_trees'])
    return {'source_trees': trees, 'reads': reads}


@contextmanager
def real_snapshot():
    """Route against this immutable repository snapshot reusing its verified graph and its artifact-reader derivation
    (about a second each to compute, and some tests route hundreds of paths), while exercising routing for each path.
    Only the real declaration's derivation on this snapshot's root is reused; any other declaration or root is derived
    afresh, and tests that build or change a tree call the selector directly, outside this helper."""
    index, dependencies = real_graph()
    readers, inputs, derivation = real_artifact_derivation()
    derive = ci.artifact_producers
    def producers(project, manifests, declared_readers, declared_inputs=ci.UNDECLARED):
        if Path(project).resolve() == ROOT.resolve() and (declared_readers, declared_inputs) == (readers, inputs):
            return derivation
        return derive(project, manifests, declared_readers, declared_inputs)
    with patch.object(hosted_ci, 'numerical_module', return_value=ci), \
         patch.object(ci, 'runtime_read_index', return_value=index), \
         patch.object(ci, 'cargo_dependencies', return_value=dependencies), \
         patch.object(ci, 'artifact_producers', side_effect=producers):
        yield


def numerical_input(path):
    # These exhaustive existing assertions inspect one immutable repository snapshot.
    with real_snapshot():
        return hosted_ci.select_paths([path], load_profile(ROOT / 'tools/hosted-ci-routing.json')[1])['modes']['piping-numerical'] == 'full'


def numerical_manifests(path):
    """The crates a change to `path` runs on this snapshot (every crate on a fallback)."""
    with real_snapshot():
        return hosted_ci.select_paths([path], load_profile(ROOT / 'tools/hosted-ci-routing.json')[1])['piping_numerical_selection']['manifests']


RESOURCE_ROOTS = ('fixtures/', 'schemas/', 'examples/', 'validation/')


def literal_selection_gaps(project, manifests, declarations, select=None):
    """[(source, path, missing crates)]: each existing file a Rust string literal names (normalized, `./` and
    `../` resolved, from the project, the crate or the source directory, and lying under a resource root) whose
    change does not select the crate whose source names it and every crate in that crate's Cargo dependency
    closure that holds a runtime-read declaration: the literal may be passed to any such reader, whatever its
    declaration lists. `select(path)` gives the crates a change to `path` runs; by default the selector's own
    answer, every crate on a fallback."""
    project = Path(project).resolve()
    select = select or (lambda path: ci.numerical_selection(project, manifests, [path], declarations)['manifests'])
    dependencies = ci.cargo_dependencies(project, manifests)
    def owner(path):
        return max((m for m in manifests if path.is_relative_to(project / m.parent)), key=lambda m: len(m.parts), default=None)
    declared = {owner(project / local) for local in declarations['reads']} - {None}
    gaps, references, selections = [], set(), {}
    for source in sorted(p for p in project.rglob('*.rs') if not {'target', 'node_modules', '.git'} & set(p.relative_to(project).parts)):
        crate = owner(source)
        if crate is None:
            continue
        reach, pending = set(), [crate]
        while pending:
            current = pending.pop()
            if current not in reach:
                reach.add(current)
                pending.extend(dependencies.get(current, ()))
        required_crates = {crate} | (reach - {crate}) & declared
        text = source.read_text()
        values = set()
        for match in re.finditer(r'"((?:\\[\s\S]|[^"\\])*)"', text):
            try:
                values.add(json.loads('"' + re.sub(r'\\\r?\n\s*', '', match.group(1)) + '"'))
            except ValueError:
                pass
        values |= {ci.rust_literal(m.group()) for m in ci.RUST_STRING.finditer(ci.rust_source(text))}
        for value in values:
            if '/' not in value or '\0' in value or len(value) > 4096:
                continue
            for base in (project, source.parent, project / crate.parent):
                path = Path(os.path.normpath(base / value))
                try:
                    present = path.is_relative_to(project) and path.is_file()
                except OSError as error:  # a prose literal longer than a path component
                    if error.errno != errno.ENAMETOOLONG:
                        raise
                    present = False
                relative = path.relative_to(project).as_posix() if present else ''
                if not relative.startswith(RESOURCE_ROOTS):
                    continue
                references.add(relative)
                if relative not in selections:
                    selections[relative] = {Path(m) for m in select(relative)}
                missing = sorted(m.as_posix() for m in required_crates - selections[relative])
                if missing:
                    gaps.append((source.relative_to(project).as_posix(), relative, missing))
    literal_selection_gaps.references = references
    return [(s, p, list(m)) for s, p, m in sorted({(s, p, tuple(m)) for s, p, m in gaps})]


class NumericalTests(unittest.TestCase):
    def fixture(self, root):
        crate = root / 'core/new_crate'
        crate.mkdir(parents=True)
        (crate / 'Cargo.toml').write_text('[package]\nname="failure_control"\nversion="0.1.0"\n')
        (crate / 'Cargo.lock').write_text('version = 4\n')
        return crate

    def test_discovery_requires_nonempty_manifests_and_locks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaisesRegex(ValueError, 'No cargo'): ci.cargo_plan(root)
            crate = self.fixture(root)
            manifests, commands = ci.cargo_plan(root)
            self.assertEqual(manifests, [Path('core/new_crate/Cargo.toml')])
            self.assertEqual(commands[0], ['cargo', 'fetch', '--locked', '--manifest-path', manifests[0].as_posix()])
            self.assertEqual(commands[1], ['cargo', 'test', '--offline', '--manifest-path', manifests[0].as_posix(), '--locked'])
            for file in ['Cargo.toml', 'Cargo.lock']:
                path = crate / file
                original = path.read_text()
                path.write_text('')
                with self.assertRaisesRegex(ValueError, 'empty cargo input'): ci.cargo_plan(root)
                path.write_text(original)
            (crate / 'Cargo.lock').unlink()
            with self.assertRaises(ValueError): ci.cargo_plan(root)

    def assert_partition(self, project, selection):
        from collections import Counter
        manifests, commands = ci.cargo_plan(project, selection=selection)
        partitions = [ci.cargo_plan(project, selection=selection, shard=shard) for shard in ci.SHARDS]
        self.assertEqual(Counter(m for ms, _ in partitions for m in ms), Counter(manifests))
        self.assertEqual(Counter(tuple(c) for _, cs in partitions for c in cs), Counter(tuple(c) for c in commands))
        for shard, (members, actual) in zip(ci.SHARDS, partitions):
            expected = [c for c in commands if ci.manifest_shard(c[c.index('--manifest-path') + 1]) == shard]
            self.assertEqual(actual, expected)
            self.assertTrue(all(ci.manifest_shard(m) == shard for m in members))

    def test_real_plan_partitions_preserve_every_command_and_witness(self):
        manifests = ci.readiness.discover_cargo_manifests(ROOT)
        # Full coverage and each possible singleton reduced selection, with
        # actual discovery, readiness commands and all profile special cases.
        for members in [manifests, [], *[[m] for m in manifests]]:
            self.assert_partition(ROOT, {'manifests': [str(m) for m in members]})

    def test_synthetic_partition_is_total_disjoint_and_unknown_crates_run(self):
        from itertools import combinations
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            names = ['core/product_physics', 'core/reporting/result_export',
                     'core/runner/headless', 'core/new_crate']
            for name in names:
                crate = root / name
                crate.mkdir(parents=True)
                (crate / 'Cargo.toml').write_text('[package]\nname="fixture"\nversion="0.1.0"\n')
                (crate / 'Cargo.lock').write_text('version = 4\n')
            for count in range(len(names) + 1):
                for subset in combinations(names, count):
                    self.assert_partition(root, {'manifests': [n + '/Cargo.toml' for n in subset]})
            self.assertEqual(ci.manifest_shard('core/new_crate/Cargo.toml'), 'other')
            with self.assertRaisesRegex(ValueError, 'Unknown numerical shard'):
                ci.cargo_plan(root, shard='typo')
            # Filtering must not hide an invalid selection in another shard.
            with self.assertRaisesRegex(ValueError, 'duplicate or unknown'):
                ci.cargo_plan(root, selection={'manifests': ['missing/Cargo.toml']}, shard='physics')

    def test_empty_shard_validates_and_records_without_invoking_cargo(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.fixture(root)
            plan = {'piping_numerical_selection': {'manifests': ['core/new_crate/Cargo.toml']}}
            with patch.object(ci, 'validate_plan') as validate, patch.object(ci, 'execute_commands') as execute, patch.object(ci, 'execute_cargo') as cargo:
                self.assertEqual(ci.run(root, plan, root / 'evidence', shard='physics'), 0)
                validate.assert_called_once_with(root.resolve(), plan)
                execute.assert_not_called()
                cargo.assert_not_called()
            evidence = json.loads((root / 'evidence/numerical.json').read_text())
            self.assertEqual((evidence['shard'], evidence['status'], evidence['empty']), ('physics', 'success', True))
            self.assertTrue(evidence['plan_validated'])
            self.assertEqual(evidence['planned_commands'], [])
            with patch.object(ci, 'validate_plan', side_effect=ValueError('wrong candidate')):
                self.assertEqual(ci.run(root, plan, root / 'evidence', shard='physics'), 1)

    def test_dry_run_records_commands_without_claiming_verification(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.fixture(root)
            plan = {'piping_numerical_selection': {'manifests': ['core/new_crate/Cargo.toml']}}
            with patch.object(ci, 'validate_plan'), patch.object(ci, 'execute_commands') as execute:
                self.assertEqual(ci.run(root, plan, root / 'evidence', shard='other', dry_run=True), 0)
                execute.assert_not_called()
            evidence = json.loads((root / 'evidence/numerical.json').read_text())
            self.assertEqual(evidence['status'], 'planned')
            self.assertEqual(len(evidence['planned_commands']), 2)
            self.assertEqual(evidence['commands'], [])

    def test_all_fetches_precede_tests(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            self.fixture(project)
            second = project / 'validation/benchmarks/new_benchmark'
            second.mkdir(parents=True)
            (second / 'Cargo.toml').write_text('[package]\nname="benchmark"\nversion="0.1.0"\n')
            (second / 'Cargo.lock').write_text('version = 4\n')
            manifests, commands = ci.cargo_plan(project)
            self.assertEqual(len(manifests), 2)
            self.assertTrue(all(c[:2] == ['cargo', 'fetch'] and '--locked' in c for c in commands[:len(manifests)]))
            self.assertTrue(all(c[:2] == ['cargo', 'test'] and '--locked' in c and '--offline' in c for c in commands[len(manifests):]))

    def test_frame_kernel_preserves_all_test_classes_and_integration_profile(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            source = self.fixture(project)
            destination = project / 'core/solver/frame_kernel'
            destination.parent.mkdir(parents=True)
            source.rename(destination)
            manifests, commands = ci.cargo_plan(project)
            tests = commands[len(manifests):]
            self.assertEqual(len(tests), 3)
            self.assertIn('--lib', tests[0])
            self.assertIn('profile.test.opt-level=2', tests[0])
            self.assertIn('profile.test.debug-assertions=true', tests[0])
            self.assertIn('profile.test.overflow-checks=true', tests[0])
            self.assertIn('--test', tests[1])
            self.assertEqual(tests[1][tests[1].index('--test')+1], '*')
            self.assertNotIn('--config', tests[1])
            self.assertIn('--bins', tests[1])
            self.assertIn('--examples', tests[1])
            self.assertIn('--doc', tests[2])
            self.assertNotIn('--config', tests[2])

    def test_result_export_keeps_every_target_with_optimized_safety_checks(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            source = self.fixture(project)
            destination = project / 'core/reporting/result_export'
            destination.parent.mkdir(parents=True)
            source.rename(destination)
            manifests, commands = ci.cargo_plan(project)
            tests = commands[len(manifests):]
            self.assertEqual(len(tests), 1)
            self.assertIn('profile.test.opt-level=2', tests[0])
            self.assertIn('profile.test.debug-assertions=true', tests[0])
            self.assertIn('profile.test.overflow-checks=true', tests[0])
            self.assertFalse(any(flag in tests[0] for flag in ('--lib', '--test', '--skip')))

    def test_product_physics_keeps_every_target_with_optimized_safety_checks(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            source = self.fixture(project)
            destination = project / 'core/product_physics'
            destination.parent.mkdir(parents=True, exist_ok=True)
            source.rename(destination)
            manifests, commands = ci.cargo_plan(project)
            tests = commands[len(manifests):]
            self.assertEqual(len(tests), 2)
            self.assertIn('profile.test.opt-level=2', tests[0])
            self.assertIn('profile.test.debug-assertions=true', tests[0])
            self.assertIn('profile.test.overflow-checks=true', tests[0])
            self.assertFalse(any(flag in tests[0] for flag in ('--lib', '--test', '--skip', '--ignored', '--include-ignored')))
            # The support law gate's reviewer entry, with its feature, in the optimized profile.
            probe = tests[-1]
            self.assertEqual(probe[probe.index('--features'):probe.index('--features') + 4], ['--features', 'support-law-probe', '--test', 'support_law_probe'])
            for setting in ('profile.test.opt-level=2', 'profile.test.debug-assertions=true', 'profile.test.overflow-checks=true'):
                self.assertIn(setting, probe)
            build = [b for b in ci.build_commands(commands) if b[:2] == ['cargo', 'test']]
            self.assertEqual(build, [tests[0] + ['--no-run'], probe + ['--no-run']])

    def test_build_only_retains_profiles_without_executing_tests_or_doctests(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            source = self.fixture(project)
            destination = project / 'core/solver/frame_kernel'
            destination.parent.mkdir(parents=True)
            source.rename(destination)
            _, commands = ci.cargo_plan(project)
            build = ci.build_commands(commands)
            self.assertEqual(build[0], commands[0])
            self.assertEqual(len(build), 3)
            self.assertIn('profile.test.opt-level=2', build[1])
            self.assertNotIn('--config', build[2])
            self.assertTrue(all('--no-run' in argv for argv in build[1:]))
            self.assertTrue(all('--doc' not in argv for argv in build))

    def test_cargo_timing_separates_compile_test_and_ignores_ansi(self):
        timings = ci.cargo_timings('\x1b[32mFinished `test` profile [unoptimized] target(s) in 1m 02.5s\x1b[0m\n'
            'test result: ok. 3 passed; finished in 9.75s\n'
            'test result: ok. 2 passed; finished in 1.25s\n')
        self.assertEqual(timings, {'compile_seconds': 62.5, 'test_seconds': 11.0})

    def test_build_only_uses_bound_selection_and_preserves_result_export_profile(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            project = root / ci.PROJECT
            source = self.fixture(project)
            destination = project / 'core/reporting/result_export'
            destination.parent.mkdir(parents=True)
            source.rename(destination)
            self.fixture(project)
            selected = {'manifests': ['core/reporting/result_export/Cargo.toml']}
            plan = {'piping_numerical_selection': selected, 'event': 'pull_request',
                    'paths': [ci.PROJECT + 'core/new_crate/src/lib.rs']}
            def compiled(project, commands, evidence, evidence_dir, env):
                evidence['commands'].append({'compile_seconds': 12.0, 'test_seconds': 0.0, 'elapsed_seconds': 14.0})
                return 0
            with patch.object(ci, 'validate_plan'), patch.object(ci, 'execute_commands', return_value=0), \
                 patch.object(ci, 'execute_cargo', side_effect=compiled) as cargo:
                self.assertEqual(ci.run(root, plan, root / 'evidence', build_only=True), 0)
            commands = cargo.call_args.args[1]
            self.assertEqual(len(commands), 2)
            self.assertEqual(commands[0][:2], ['cargo', 'fetch'])
            self.assertIn('--no-run', commands[1])
            for setting in ('profile.test.opt-level=2', 'profile.test.debug-assertions=true', 'profile.test.overflow-checks=true'):
                self.assertIn(setting, commands[1])
            evidence = json.loads((root / 'evidence/numerical.json').read_text())
            self.assertEqual(evidence['manifests'], selected['manifests'])
            self.assertEqual(evidence['execution'], 'build-only')
            self.assertEqual(evidence['timing'], {'compile_seconds': 12.0, 'test_seconds': 0.0, 'elapsed_seconds': 14.0})

    def test_command_keeps_completed_wall_timing_and_cargo_compile_test_fields(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = {'commands': []}
            def completed(argv, **kwargs):
                kwargs['stdout'].write('Finished `test` profile target(s) in 2.0s\n'
                    'test result: ok. 1 passed; finished in 1.25s\n')
                return subprocess.CompletedProcess(argv, 0)
            output = io.StringIO()
            with patch.object(ci.subprocess, 'run', side_effect=completed), \
                 patch.object(ci.time, 'perf_counter', side_effect=[10.0, 15.0]), \
                 patch('sys.stdout', output):
                self.assertEqual(ci.execute_commands(Path(tmp), [['cargo', 'test']], evidence, Path(tmp)), 0)
            row = evidence['commands'][0]
            self.assertEqual(row['elapsed_seconds'], 5.0)
            self.assertEqual(row['compile_seconds'], 2.0)
            self.assertEqual(row['test_seconds'], 1.25)
            self.assertIn('Completed in 5.000s (exit 0): cargo test', output.getvalue())


    def test_subprocess_failure_is_recorded_and_stops(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = {'commands': []}
            with patch.object(ci.subprocess, 'run', return_value=subprocess.CompletedProcess([], 101)) as run:
                code = ci.execute_commands(Path(tmp), [['cargo', 'test'], ['must-not-run']], evidence, Path(tmp))
            self.assertEqual(code, 101)
            self.assertEqual(run.call_count, 1)
            self.assertEqual(evidence['commands'][0]['exit_code'], 101)
            self.assertGreaterEqual(evidence['commands'][0]['elapsed_seconds'], 0)
            self.assertTrue((Path(tmp) / evidence['commands'][0]['output']).exists())

    def test_invalid_candidate_still_writes_failure_evidence(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(ci, 'validate_plan', side_effect=ValueError('wrong candidate')):
            self.assertEqual(ci.run(tmp, {'head': 'wrong'}, tmp), 1)
            evidence = json.loads((Path(tmp) / 'numerical.json').read_text())
            self.assertFalse(evidence['plan_validated'])
            self.assertEqual(evidence['status'], 'failed')
            self.assertEqual(evidence['commands'], [])

    def test_cargo_launch_exception_after_version_success_is_nonzero(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.fixture(root / ci.PROJECT)
            with patch.object(ci, 'validate_plan'), patch.object(ci, 'execute_commands', return_value=0), patch.object(ci, 'execute_cargo', side_effect=OSError('launch failed')):
                self.assertEqual(ci.run(root, {'piping_numerical_selection': {'manifests': ['core/new_crate/Cargo.toml']}}, root / 'evidence'), 1)
            evidence = json.loads((root / 'evidence/numerical.json').read_text())
            self.assertEqual(evidence['exit_code'], 1)
            self.assertEqual(evidence['status'], 'failed')

    def rust_sources(self):
        project = MODULE.parents[2]
        sources = sorted(path for search in ci.readiness.CARGO_SEARCH_ROOTS
                         for path in (project / search).rglob('*.rs')
                         if 'target' not in path.relative_to(project).parts)
        self.assertTrue(sources, 'Real Rust source discovery must be nonempty')
        return project, sources

    def rust_path_literal(self, text):
        # Rust removes escaped newline and following whitespace. JSON handles
        # the remaining ordinary path escapes and rejects unsupported ones.
        text = re.sub(r'\\\r?\n\s*', '', text)
        try:
            return json.loads('"' + text + '"')
        except ValueError as exc:
            self.fail(f'Unsupported Rust path literal {text!r}: {exc}')

    def test_real_rust_literal_includes_require_numerical(self):
        project, sources = self.rust_sources()
        repo = project
        references = set()
        literal = re.compile(r'\s*"((?:\\[\s\S]|[^"\\])*)"\s*,?\s*\)')
        for source in sources:
            # As the selector does: comments removed and string literals blanked,
            # so include text quoted inside a test string is not a real include.
            body = ci.rust_source(source.read_text())
            syntax = ci.RUST_STRING.sub(lambda m: ' ' * len(m.group()), body)
            for include in re.finditer(r'\binclude_(?:str|bytes)\s*!\s*\(', syntax):
                match = literal.match(body, include.end())
                self.assertIsNotNone(match, f'Unsupported include syntax in {source}: {body[include.start():include.start()+160]}')
                path = (source.parent / self.rust_path_literal(match.group(1))).resolve()
                self.assertTrue(path.is_file(), f'Unresolved Rust include: {source} -> {path}')
                relative = path.relative_to(repo).as_posix()
                self.assertTrue(numerical_input(relative), f'Rust include omitted by numerical policy: {source} -> {relative}')
                references.add(relative)
        self.assertTrue(references, 'Real include coverage must be nonempty')
        self.assertIn(ci.PROJECT + 'validation/evidence/comparison_measurement/DEL0904_VD_20260811/CURRENT_25_FIXTURE_RUNNER_OUTPUT.json', references)

    def test_real_rust_runtime_resource_literals_require_numerical(self):
        # Every file a Rust literal names selects the crate whose source names it, and each declared reader
        # (in that crate or one it depends on) whose anchor covers it: a caller that names a new fixture for a
        # reader fails on its own pull request. Paths assembled from fragments or the environment are the
        # named limit (docs/CI_STRATEGY.md).
        profile = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]
        manifests = ci.readiness.discover_cargo_manifests(ROOT)
        gaps = literal_selection_gaps(ROOT, manifests, profile['piping_runtime_reads'], numerical_manifests)
        self.assertEqual(gaps, [], 'Rust-named files whose change misses the naming or reading crate')
        references = literal_selection_gaps.references
        self.assertTrue(references, 'Real runtime resource coverage must be nonempty')
        for prefix in ('fixtures/', 'schemas/', 'examples/', 'validation/'):
            self.assertTrue(any(path.startswith(ci.PROJECT + prefix) for path in references), prefix)

    def test_runtime_read_attestations_match_their_sources(self):
        # A pull request that changes a declared reader or anchor source updates that declaration's
        # sha256 or source_sha256 after confirming its inputs; until then this fails (its own selection
        # widens to the reader and callers meanwhile).
        _, stale, derived = INDEX(ROOT, ci.readiness.discover_cargo_manifests(ROOT), COMMITTED_READS)
        self.assertEqual({source: (entry['reasons'], derived['reads'][source]['sha256'])
                          for source, entry in stale.items()}, {},
                         'Confirm each listed declaration\'s inputs, then set its attestation to the current hash')

    def test_gate_requires_exact_numerical_state(self):
        for mode, expected in [('full', 'success'), ('not-applicable', 'skipped')]:
            self.assertTrue(hosted_ci.aggregate('piping-numerical', mode, 'success', expected))
            for state in {'failure', 'cancelled', '', 'unknown', 'skipped', 'success'} - {expected}:
                self.assertFalse(hosted_ci.aggregate('piping-numerical', mode, 'success', state))
        for mode in ['', 'unknown', None]:
            self.assertFalse(hosted_ci.aggregate('piping-numerical', mode, 'success', 'skipped'))

    def test_plan_must_name_exact_selected_candidate(self):
        plan = {'schema': 'chirality-hosted-ci/v1', 'head': 'abc', 'modes': {'piping-numerical': 'full'}}
        with patch.object(ci.subprocess, 'check_output', return_value='abc\n'), patch.object(ci, 'load_module', return_value=Mock()):
            ci.validate_plan(Path('.'), plan)
            with self.assertRaises(ValueError):
                ci.validate_plan(Path('.'), dict(plan, head='other'))
            with self.assertRaises(ValueError):
                ci.validate_plan(Path('.'), dict(plan, modes={'piping-numerical': 'not-applicable'}))


if __name__ == '__main__':
    unittest.main()


class AffectedCratesTests(unittest.TestCase):
    def test_changed_dependency_selects_transitive_consumers_not_unrelated_crates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifests = []
            for name, supplier in [('a', None), ('b', 'a'), ('c', 'b'), ('unrelated', None)]:
                manifest = Path('core') / name / 'Cargo.toml'
                (root / manifest).parent.mkdir(parents=True)
                text = f'[package]\nname="{name}"\nversion="0.1.0"\n'
                if supplier:
                    text += f'[dependencies]\n{supplier}={{path="../{supplier}"}}\n'
                (root / manifest).write_text(text)
                (root / manifest.with_name('Cargo.lock')).write_text('version = 4\n')
                manifests.append(manifest)
            chosen = ci.affected_manifests(root, manifests, [ci.PROJECT + 'core/a/src/lib.rs'])
            self.assertEqual(chosen, manifests[:3])
            self.assertEqual(ci.affected_manifests(root, manifests, [ci.PROJECT + 'core/c/src/lib.rs']), [manifests[2]])
            self.assertEqual(ci.affected_manifests(root, manifests, [ci.PROJECT + 'tests/test_schema.py']), [])
            self.assertEqual(ci.affected_manifests(root, manifests, ['tools/shared.py']), manifests)
            self.assertEqual(ci.affected_manifests(root, manifests, [ci.PROJECT + 'core/deleted/lib.rs']), manifests)


class SourceReadTests(unittest.TestCase):
    def test_cross_crate_literals_add_edges_without_cargo_dependencies(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests = []
            for name in ['supplier', 'reader', 'consumer', 'unrelated']:
                manifest = Path('core') / name / 'Cargo.toml'
                (project / manifest).parent.mkdir(parents=True)
                text = f'[package]\nname="{name}"\nversion="0.1.0"\n'
                if name == 'consumer':
                    text += '[dependencies]\nreader={path="../reader"}\n'
                (project / manifest).write_text(text)
                (project / manifest.with_name('Cargo.lock')).write_text('version = 4\n')
                manifests.append(manifest)
            source = project / 'core/reader/tests/read.rs'
            source.parent.mkdir()
            supplier_source = project / 'core/supplier/src/lib.rs'
            supplier_source.parent.mkdir()
            supplier_source.write_text('pub fn value() {}')
            fixture = project / 'core/supplier/fixture.json'
            fixture.write_text('{}')
            source.write_text('include_str!("../../supplier/src/lib.rs")')
            self.assertEqual(ci.affected_manifests(project, manifests,
                [ci.PROJECT + 'core/supplier/src/lib.rs']), sorted(manifests[:3]))
            source.write_text('let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../supplier/fixture.json"); fs::read_to_string(path);')
            declaration = {source.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                'source_trees': {manifests[1].as_posix(): ci.rust_tree_digest(project, manifests[1])},
                'inputs': [{'anchor': '../supplier/fixture.json', 'base': 'manifest',
                            'files': ['core/supplier/fixture.json']}]}}
            declaration = wrapped_reads(declaration)
            self.assertEqual(ci.affected_manifests(project, manifests,
                [ci.PROJECT + 'core/supplier/fixture.json'], declaration), sorted(manifests[1:3]))
            # A fixture read does not make unrelated supplier Rust source an API.
            self.assertEqual(ci.affected_manifests(project, manifests,
                [ci.PROJECT + 'core/supplier/src/lib.rs'], declaration), [manifests[0]])

    def test_repository_cross_crate_examples_select_readers(self):
        project = MODULE.parents[2]
        manifests = ci.readiness.discover_cargo_manifests(project)
        cases = [
            ('core/solver/nonlinear_integration/src/lib.rs', 'core/solver/frame_kernel/Cargo.toml'),
            ('core/solver/straight_pipe/src/lib.rs', 'core/solver/frame_kernel/Cargo.toml'),
            ('core/solver/curved_bend/src/lib.rs', 'core/solver/frame_kernel/Cargo.toml'),
            ('core/loads/load_case_algebra/src/lib.rs', 'core/solver/frame_kernel/Cargo.toml'),
            ('core/reporting/result_export/tests/fixtures/load_reference_fallback_uz.request.json', 'core/product_physics/Cargo.toml'),
            ('core/product_physics/tests/fixtures/exact_pressure_connected_request.json', 'core/reporting/result_export/Cargo.toml'),
            ('core/loads/self_weight_wasm/tests/fixtures/applied_self_weight_v1.json', 'core/model_operations/operation_applier/Cargo.toml'),
        ]
        for changed, reader in cases:
            with self.subTest(changed=changed):
                self.assertIn(Path(reader), ci.affected_manifests(project, manifests, [ci.PROJECT + changed]))



class ReachabilitySafetyTests(unittest.TestCase):
    def crate(self, project, name, dependencies=''):
        manifest = Path('core') / name / 'Cargo.toml'
        (project / manifest).parent.mkdir(parents=True)
        (project / manifest).write_text(f'[package]\nname="{name}"\nversion="0.1.0"\n' + dependencies)
        (project / manifest.with_name('Cargo.lock')).write_text('version = 4\n')
        (project / manifest.parent / 'src').mkdir()
        (project / manifest.parent / 'src/lib.rs').write_text('pub fn value() {}')
        return manifest

    def test_dev_build_target_and_workspace_dependencies_are_transitive(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            a = self.crate(project, 'a')
            b = self.crate(project, 'b', '[dev-dependencies]\na={path="../a"}\n')
            c = self.crate(project, 'c', '[build-dependencies]\nb={path="../b"}\n')
            d = self.crate(project, 'd', '[target.\'cfg(windows)\'.dependencies]\nc={path="../c"}\n')
            e = self.crate(project, 'e', '[dependencies]\nd={workspace=true}\nserde={workspace=true}\n')
            unrelated = self.crate(project, 'unrelated')
            (project / 'Cargo.toml').write_text('[workspace]\nmembers=["core/e"]\n[workspace.dependencies]\nd={path="core/d"}\nserde="1"\n')
            manifests = [a, b, c, d, e, unrelated]
            self.assertEqual(ci.affected_manifests(project, manifests, [ci.PROJECT + 'core/a/src/lib.rs'], EMPTY_READS), manifests[:5])

    def test_missing_or_uncontained_local_dependencies_and_inputs_select_full(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            a = self.crate(project, 'a')
            b = self.crate(project, 'b')
            for spec in ['missing={path="../missing"}', 'external={path="../../../outside"}', 'missing={workspace=true}']:
                (project / b).write_text('[package]\nname="b"\nversion="0.1.0"\n[dependencies]\n' + spec)
                result = ci.numerical_selection(project, [a, b], [ci.PROJECT + 'core/a/src/lib.rs'], EMPTY_READS)
                self.assertEqual(result['classification'], 'full-fallback')
                self.assertEqual(result['manifests'], [a.as_posix(), b.as_posix()])
            (project / b).write_text('[package]\nname="b"\nversion="0.1.0"\n')
            (project / b.with_name('Cargo.lock')).unlink()
            result = ci.numerical_selection(project, [a, b], [ci.PROJECT + 'core/a/src/lib.rs'], EMPTY_READS)
            self.assertIn('Missing or empty cargo input', result['fallback_reasons'][0])

    def test_literal_compile_reads_are_exact_and_ignore_comments(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            supplier = self.crate(project, 'supplier')
            reader = self.crate(project, 'reader')
            unrelated = self.crate(project, 'unrelated')
            fixture = project / 'fixtures/case.json'
            fixture.parent.mkdir()
            fixture.write_text('{}')
            helper = project / 'fixtures/shared.rs'
            helper.write_text('pub fn shared() {}')
            source = project / reader.parent / 'src/lib.rs'
            source.write_text('// include_str!("missing.json")\n/* nested /* include!("missing.rs") */ comment */\nconst X: &[u8] = include_bytes!(r##"../../../fixtures/case.json"##);\n#[path = "../../../fixtures/shared.rs"] mod shared;\n')
            resources = ci.source_read_dependencies(project, [supplier, reader, unrelated], EMPTY_READS)
            self.assertEqual(resources['fixtures/case.json'], {reader})
            self.assertEqual(resources['fixtures/shared.rs'], {reader})
            self.assertEqual(ci.affected_manifests(project, [supplier, reader, unrelated], [ci.PROJECT + 'fixtures/case.json'], EMPTY_READS), [reader])
            self.assertEqual(ci.rust_literal('"a\\\n  b\\u{2f}c"'), 'ab/c')
            helper.write_text('mod indirect;')
            result = ci.numerical_selection(project, [supplier, reader, unrelated], [ci.PROJECT + 'fixtures/case.json'], EMPTY_READS)
            self.assertIn('external Rust module tree', result['fallback_reasons'][0])
            helper.write_text('pub fn shared() {}')
            fixture.unlink()
            result = ci.numerical_selection(project, [supplier, reader, unrelated], [ci.PROJECT + 'fixtures/case.json'], EMPTY_READS)
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('Unresolved Rust read', result['fallback_reasons'][0])

    def test_dynamic_read_requires_source_grounded_declaration_and_caller_boundaries(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            reader = self.crate(project, 'reader')
            consumer = self.crate(project, 'consumer', '[dependencies]\nreader={path="../reader"}\n')
            unrelated = self.crate(project, 'unrelated')
            source = project / reader.parent / 'src/lib.rs'
            source.write_text('pub fn read(path: &str) { std::fs::read_to_string(path); }\nconst FIXTURE: &str = "../../../fixtures/shared.json";\n')
            fixture = project / 'fixtures/shared.json'
            fixture.parent.mkdir()
            fixture.write_text('{}')
            manifests = [reader, consumer, unrelated]
            path = ci.PROJECT + 'fixtures/shared.json'
            self.assertEqual(ci.numerical_selection(project, manifests, [path], EMPTY_READS)['classification'], 'full-fallback')
            declaration = {source.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                'source_trees': {m.as_posix(): ci.rust_tree_digest(project, m) for m in [reader, consumer]},
                'inputs': [{'anchor': '../../../fixtures/shared.json', 'base': 'source', 'files': ['fixtures/shared.json']}]}}
            declaration = wrapped_reads(declaration)
            result = ci.numerical_selection(project, manifests, [path], declaration)
            self.assertEqual(result['classification'], 'reachability')
            self.assertEqual(result['manifests'], sorted([reader.as_posix(), consumer.as_posix()]))
            original = (project / consumer.parent / 'src/lib.rs').read_text()
            (project / consumer.parent / 'src/lib.rs').write_text(original + '\nfn new_caller() { reader::read("../../../fixtures/new.json"); }')
            # Callers come from the tree: a caller's change selects that caller, and its literals are
            # checked by the literal-coverage test, not by a committed caller digest.
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'core/unrelated/src/lib.rs'], declaration)
            self.assertEqual((result['classification'], result['manifests']), ('reachability', [unrelated.as_posix()]))
            (project / consumer.parent / 'src/lib.rs').write_text(original)
            declaration['reads'][source.relative_to(project).as_posix()]['inputs'][0]['anchor'] = 'absent-from-source.json'
            result = ci.numerical_selection(project, manifests, [path], declaration)
            self.assertIn('anchor absent', result['fallback_reasons'][0])

    def runtime_fixture(self, project):
        """A src reader with a Rust caller, two crates outside it, a scanned fixture directory and a test reader."""
        reader = self.crate(project, 'reader')
        consumer = self.crate(project, 'consumer', '[dependencies]\nreader={path="../reader"}\n')
        unrelated = self.crate(project, 'unrelated')
        other = self.crate(project, 'other')
        source = project / reader.parent / 'src/lib.rs'
        source.write_text('pub fn read(name: &str) { std::fs::read_to_string(format!("../../fixtures/cases/{name}.json")); }\n')
        (project / 'fixtures/cases').mkdir(parents=True)
        (project / 'fixtures/cases/a.json').write_text('{}')
        (project / 'fixtures/single.json').write_text('{}')
        test = project / other.parent / 'tests/read.rs'
        test.parent.mkdir()
        test.write_text('#[test] fn t() { std::fs::read("../../fixtures/single.json"); }\n')
        local, test_local = source.relative_to(project).as_posix(), test.relative_to(project).as_posix()
        declaration = {'reads': {
            local: {'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                    'inputs': [{'anchor': '../../fixtures/cases/{name}.json', 'base': 'manifest',
                                'scan': {'suffix': '.json'}, 'audit': 'every case'}]},
            test_local: {'sha256': hashlib.sha256(test.read_bytes()).hexdigest(),
                         'inputs': [{'anchor': '../../fixtures/single.json', 'base': 'manifest',
                                     'files': ['fixtures/single.json']}]}}}
        return [reader, consumer, unrelated, other], source, declaration

    def test_a_stale_per_file_attestation_selects_its_reader_and_callers_and_never_every_crate(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, source, declaration = self.runtime_fixture(project)
            reader, consumer, unrelated, other = manifests
            local = source.relative_to(project).as_posix()
            change = [ci.PROJECT + 'core/unrelated/src/lib.rs']
            result = ci.numerical_selection(project, manifests, change, declaration)
            self.assertEqual((result['classification'], result['manifests']), ('reachability', [unrelated.as_posix()]))
            self.assertEqual(ci.runtime_read_index(project, manifests, declaration)[1], {})
            # The authoring PR edits the reader without confirming its declaration: the reader and its
            # callers run on that PR (the attestation test fails it), never every crate.
            source.write_text(source.read_text() + 'pub fn also() { std::fs::read("../../fixtures/undeclared.json"); }\n')
            result = ci.numerical_selection(project, manifests, change, declaration)
            self.assertEqual((result['classification'], result['fallback_reasons']), ('reachability', []))
            self.assertEqual(result['manifests'], sorted([reader.as_posix(), consumer.as_posix(), unrelated.as_posix()]))
            self.assertIn({'kind': 'stale-runtime-read', 'source': local, 'manifests': [reader.as_posix()],
                           'stale': ['reader source changed']}, result['reasons'])
            self.assertIn({'kind': 'cargo-consumer', 'manifest': consumer.as_posix(), 'dependencies': [reader.as_posix()]},
                          result['reasons'])
            # Confirming it (the author updates the hash) clears it.
            declaration['reads'][local]['sha256'] = hashlib.sha256(source.read_bytes()).hexdigest()
            self.assertEqual(ci.numerical_selection(project, manifests, change, declaration)['manifests'], [unrelated.as_posix()])
            # A crate's own test reader reaches its crate only.
            test = project / other.parent / 'tests/read.rs'
            test.write_text(test.read_text() + '// edited\n')
            result = ci.numerical_selection(project, manifests, change, declaration)
            self.assertEqual(result['manifests'], sorted([other.as_posix(), unrelated.as_posix()]))
            # A missing attestation is stale too, not an error.
            del declaration['reads'][local]['sha256']
            self.assertIn(reader.as_posix(), ci.numerical_selection(project, manifests, change, declaration)['manifests'])

    def test_caller_trees_and_inventories_are_computed_and_need_no_record_edit(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, source, declaration = self.runtime_fixture(project)
            reader, consumer, unrelated, other = manifests
            local = source.relative_to(project).as_posix()
            # Callers change, crates gain Rust files, and retained digests or inventories are wrong: nothing is stale.
            (project / consumer.parent / 'src/lib.rs').write_text('pub fn call() { reader::read("a"); }')
            (project / reader.parent / 'src/extra.rs').write_text('pub fn extra() {}')
            declaration['source_trees'] = {reader.as_posix(): '0' * 64}
            declaration['reads'][local]['source_trees'] = ['core/gone/Cargo.toml']
            declaration['reads'][local]['inputs'][0]['files'] = ['fixtures/cases/gone.json']
            resources, stale, _ = ci.runtime_read_index(project, manifests, declaration)
            self.assertEqual(stale, {})
            self.assertEqual(resources['fixtures/cases/a.json'], {reader})
            self.assertNotIn('fixtures/cases/gone.json', resources)
            # A new fixture under the scan selects the reader and its callers at once.
            (project / 'fixtures/cases/b.json').write_text('{}')
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'fixtures/cases/b.json'], declaration)
            self.assertEqual((result['classification'], result['manifests']), ('reachability', sorted([reader.as_posix(), consumer.as_posix()])))
            # Deleting a scanned fixture selects every crate, as before.
            (project / 'fixtures/cases/a.json').unlink()
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'fixtures/cases/a.json'], declaration)
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('deleted path a runtime read covers', result['fallback_reasons'][0])
            # A scan that finds nothing has lost its boundary or rule: a semantic error.
            (project / 'fixtures/cases/b.json').unlink()
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'core/unrelated/src/lib.rs'], declaration)
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('scan finds no files', result['fallback_reasons'][0])

    def test_new_rust_file_under_a_scan_selects_its_readers(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            reader = self.crate(project, 'reader')
            unrelated = self.crate(project, 'unrelated')
            source = project / reader.parent / 'tests/walk.rs'
            source.parent.mkdir()
            source.write_text('#[test] fn t() { std::fs::read_dir("../../core"); }\n')
            declaration = {'reads': {source.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                'inputs': [{'anchor': '../../core', 'base': 'manifest', 'scan': {'suffix': '.rs'}, 'audit': 'walks every Rust file'}]}}}
            new = project / unrelated.parent / 'src/new.rs'
            new.write_text('pub fn new() {}')
            path = ci.PROJECT + new.relative_to(project).as_posix()
            result = ci.numerical_selection(project, [reader, unrelated], [path], declaration)
            self.assertEqual(result['classification'], 'reachability')
            self.assertIn({'path': path, 'kind': 'exact-file-reader', 'manifest': reader.as_posix()}, result['reasons'])

    def test_anchor_moved_without_a_declaration_update_selects_every_crate(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, _, declaration = self.runtime_fixture(project)
            (project / 'fixtures/moved.json').write_text('{}')
            (project / 'core/other/tests/read.rs').write_text('#[test] fn t() { std::fs::read("../../fixtures/moved.json"); }\n')
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'core/unrelated/src/lib.rs'], declaration)
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('anchor absent', result['fallback_reasons'][0])

    def test_a_cargo_library_outside_src_reaches_its_consumers(self):
        # Review of #611, finding 2: library membership follows Cargo targets and module edges, not directories.
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            library = self.crate(project, 'library')
            caller = self.crate(project, 'caller', '[dev-dependencies]\nlibrary={path="../library"}\n')
            unrelated = self.crate(project, 'unrelated')
            manifests = [library, caller, unrelated]
            (project / 'fixtures').mkdir()
            (project / 'fixtures/one.json').write_text('{}')
            change = [ci.PROJECT + 'core/unrelated/src/lib.rs']
            def check(reader, library_source):
                local = reader.relative_to(project).as_posix()
                anchor = '../../../../fixtures/one.json' if 'support' in local else '../../fixtures/one.json'
                declaration = {'reads': {local: {'sha256': hashlib.sha256(reader.read_bytes()).hexdigest(),
                                                 'inputs': [{'anchor': anchor, 'base': 'source' if 'support' in local else 'manifest',
                                                             'files': ['fixtures/one.json']}]}}}
                _, stale, derived = ci.runtime_read_index(project, manifests, declaration)
                self.assertEqual((stale, derived['reads'][local]['library']), ({}, library_source))
                # The fixture selects the reader and its consumers; a stale attestation widens the same way.
                result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'fixtures/one.json'], declaration)
                self.assertIn(caller.as_posix(), result['manifests'])
                reader.write_text(reader.read_text() + '// edited\n')
                result = ci.numerical_selection(project, manifests, change, declaration)
                self.assertEqual(caller.as_posix() in result['manifests'], library_source, local)
            # A `[lib] path` under tests/.
            (project / library).write_text('[package]\nname="library"\nversion="0.1.0"\n[lib]\npath="tests/runtime.rs"\n')
            runtime = project / library.parent / 'tests/runtime.rs'
            runtime.parent.mkdir()
            runtime.write_text('pub fn one() { std::fs::read("../../fixtures/one.json"); }\n')
            check(runtime, True)
            # A plain test file is its crate's alone.
            (project / library).write_text('[package]\nname="library"\nversion="0.1.0"\n')
            runtime.write_text('#[test] fn one() { std::fs::read("../../fixtures/one.json"); }\n')
            check(runtime, False)
            runtime.unlink()
            # A #[path] library module under tests/ with an ordinary child module that reads.
            (project / library.parent / 'src/lib.rs').write_text('#[path = "../tests/support/mod.rs"] mod support;\n')
            (project / library.parent / 'tests/support').mkdir()
            (project / library.parent / 'tests/support/mod.rs').write_text('mod child;\n')
            child = project / library.parent / 'tests/support/child.rs'
            child.write_text('pub fn one() { std::fs::read("../../../../fixtures/one.json"); }\n')
            check(child, True)

    def test_a_crate_whose_module_edges_do_not_resolve_counts_every_source_as_a_library(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            library = self.crate(project, 'library')
            (project / library.parent / 'src/lib.rs').write_text('mod missing;\n')
            self.assertFalse(ci.compile_graph(project, library)[3])
            caller = self.crate(project, 'caller', '[dev-dependencies]\nlibrary={path="../library"}\n')
            (project / 'fixtures').mkdir()
            (project / 'fixtures/one.json').write_text('{}')
            test = project / library.parent / 'tests/read.rs'
            test.parent.mkdir()
            test.write_text('#[test] fn one() { std::fs::read("../../fixtures/one.json"); }\n')
            local = test.relative_to(project).as_posix()
            declaration = {'reads': {local: {'sha256': '0' * 64, 'inputs': [
                {'anchor': '../../fixtures/one.json', 'base': 'manifest', 'files': ['fixtures/one.json']}]}}}
            result = ci.numerical_selection(project, [library, caller], [ci.PROJECT + 'README.md'], declaration)
            self.assertIn(caller.as_posix(), result['manifests'])

    def test_compile_graph_follows_inline_path_and_include_edges_in_any_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            crate = self.crate(project, 'graph')
            root = project / crate.parent
            (root / 'src/lib.rs').write_text('pub mod outer { pub mod inner; }\n#[path = "../shared/helper.rs"] mod helper;\n'
                                             'const DATA: &str = include_str!("../data.txt");\n')
            (root / 'src/outer').mkdir()
            (root / 'src/outer/inner.rs').write_text('mod leaf;\n')
            (root / 'src/outer/inner').mkdir()
            (root / 'src/outer/inner/leaf.rs').write_text('include!("../../../generated/code.rs");\n')
            (root / 'generated').mkdir()
            (root / 'generated/code.rs').write_text('pub fn code() {}')
            (root / 'shared').mkdir()
            (root / 'shared/helper.rs').write_text('mod child;\n')
            (root / 'shared/child.rs').write_text('pub fn child() {}')
            (root / 'data.txt').write_text('x')
            (root / 'build.rs').write_text('fn main() {}')
            compiled, test_only, data, certain = ci.compile_graph(project, crate)
            self.assertTrue(certain)
            self.assertEqual({p.relative_to(project.resolve()).as_posix() for p in compiled},
                             {'core/graph/' + p for p in ('src/lib.rs', 'src/outer/inner.rs', 'src/outer/inner/leaf.rs',
                                                          'generated/code.rs', 'shared/helper.rs', 'shared/child.rs', 'build.rs')})
            self.assertEqual({p.name for p in data}, {'data.txt'})

    def test_only_a_test_cfg_predicate_confines_a_module_to_unit_tests(self):
        # Review of #611, round 3, finding 4: `cfg(test_support)` matched the test-only pattern.
        for attributes, test_only in (('#[cfg(test)]', True), ('# [ cfg ( test ) ]', True), ('#[cfg(all(test, feature = "x"))]', True),
                                      ('#[cfg(all(feature = "x", test))]', True), ('#[allow(dead_code)]\n#[cfg(test)]', True),
                                      ('#[cfg(test_support)]', False), ('#[cfg(feature = "test")]', False),
                                      ('#[cfg(any(test, feature = "x"))]', False), ('#[cfg(not(test))]', False),
                                      ('#[cfg(all(test_support, x))]', False), ('#[cfg(all(any(test, x), y))]', False),
                                      ('#[cfg_attr(test, path = "a.rs")]', False), ('#[cfg(test', False), ('', False)):
            with self.subTest(attributes=attributes):
                self.assertEqual(ci.test_only_attributes(attributes), test_only)
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            crate = self.crate(project, 'graph')
            root = project / crate.parent
            (root / 'src/lib.rs').write_text('#[cfg(test_support)] mod support;\n#[cfg(test)] mod tests;\n'
                                             '#[cfg(feature = "x")] mod inline { mod leaf; }\n')
            for name in ('support.rs', 'tests.rs'):
                (root / 'src' / name).write_text('')
            (root / 'src/inline').mkdir()
            (root / 'src/inline/leaf.rs').write_text('')
            compiled, test_only, _, certain = ci.compile_graph(project, crate)
            self.assertTrue(certain)
            self.assertEqual({p.name for p in test_only}, {'tests.rs'})
            self.assertTrue({'support.rs', 'leaf.rs'} <= {p.name for p in compiled})

    def test_misspelt_or_malformed_scan_or_key_is_a_semantic_error(self):
        # Review of #611, finding 4: an authored scan's shape is checked strictly, as before.
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, source, declaration = self.runtime_fixture(project)
            local = source.relative_to(project).as_posix()
            change = [ci.PROJECT + 'core/unrelated/src/lib.rs']
            for scan in ({'sufix': '.json'}, {'suffix': 'json'}, {'suffix': '.json', 'name': 'a.json'}, {},
                         {'suffix': '.json', 'exclude': 'target'}, {'suffix': '.json', 'hidden': 'yes'}, ['.json'], None):
                with self.subTest(scan=scan):
                    broken = json.loads(json.dumps(declaration))
                    broken['reads'][local]['inputs'][0]['scan'] = scan
                    result = ci.numerical_selection(project, manifests, change, broken)
                    self.assertEqual(result['classification'], 'full-fallback')
                    self.assertIn('runtime source scan', result['fallback_reasons'][0])
            for key, where in (('surprise', 'inputs'), ('sha265', 'declaration'), ('unread_paths', 'declaration')):
                broken = json.loads(json.dumps(declaration))
                (broken['reads'][local]['inputs'][0] if where == 'inputs' else broken['reads'][local])[key] = 'x'
                self.assertEqual(ci.numerical_selection(project, manifests, change, broken)['classification'], 'full-fallback')

    def test_literal_coverage_requires_the_readers_crate_for_a_callers_literal(self):
        # Round-2 finding: a caller passes a new literal fixture to an unchanged reader in another crate.
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, source, declaration = self.runtime_fixture(project)
            reader, consumer, unrelated, other = manifests
            # The scanned directory: any fixture there is the reader's. Make the anchor an exact list instead.
            local = source.relative_to(project).as_posix()
            declaration['reads'][local]['inputs'][0] = {'anchor': '../../fixtures/cases/{name}.json', 'base': 'manifest',
                                                        'files': ['fixtures/cases/a.json']}
            (project / 'fixtures/cases/b.json').write_text('{}')
            # The fixture is one path rules give to other checks, so the numerical selector sees no reader of it.
            def select(path):
                return ci.numerical_selection(project, manifests, [path], declaration, ignored_paths=[path])['manifests']
            self.assertEqual(literal_selection_gaps(project, manifests, declaration, select), [])
            (project / consumer.parent / 'tests').mkdir()
            (project / consumer.parent / 'tests/call.rs').write_text('#[test] fn t() { reader::read_path("fixtures/cases/b.json"); }\n')
            # The check names what a selector that ignored the literal would miss; the selector does not.
            self.assertIn(('core/consumer/tests/call.rs', 'fixtures/cases/b.json', [consumer.as_posix(), reader.as_posix()]),
                          literal_selection_gaps(project, manifests, declaration, lambda path: []))
            self.assertEqual(literal_selection_gaps(project, manifests, declaration, select), [])
            declaration['reads'][local]['inputs'][0]['files'].append('fixtures/cases/b.json')
            self.assertEqual(literal_selection_gaps(project, manifests, declaration, select), [])

    def test_deleting_a_file_under_a_populated_scan_selects_every_crate(self):
        # Review of #611, round 3, finding 1: a deleted Rust file under a crate's populated `.rs` scan selected
        # its crate and consumers only, omitting the scan's reader. A deleted path that any scan covers, or
        # that a declaration lists, selects every crate, as on main.
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            reader = self.crate(project, 'reader')
            physics = self.crate(project, 'physics')
            consumer = self.crate(project, 'consumer', '[dependencies]\nphysics={path="../physics"}\n')
            unrelated = self.crate(project, 'unrelated')
            manifests = [reader, physics, consumer, unrelated]
            source = project / reader.parent / 'tests/walk.rs'
            source.parent.mkdir()
            source.write_text('#[test] fn t() { std::fs::read_dir("../physics/src"); }\n')
            declaration = {'reads': {source.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                'inputs': [{'anchor': '../physics/src', 'base': 'manifest', 'scan': {'suffix': '.rs'}, 'audit': 'walks its sources'}]}}}
            deleted = ci.PROJECT + physics.parent.as_posix() + '/src/review611_delete.rs'
            # Present, the file selects its reader, its crate and their consumers.
            (project / deleted).write_text('pub fn gone() {}')
            result = ci.numerical_selection(project, manifests, [deleted], declaration)
            self.assertEqual(result['manifests'], sorted(m.as_posix() for m in (reader, physics, consumer)))
            (project / deleted).unlink()
            result = ci.numerical_selection(project, manifests, [deleted], declaration)
            self.assertEqual((result['classification'], result['manifests']), ('full-fallback', sorted(m.as_posix() for m in manifests)))
            self.assertEqual(result['fallback_reasons'], ['A deleted path a runtime read covers: ' + deleted])
            # A deleted path outside every scan and list keeps its ordinary routing.
            (project / unrelated.parent / 'src/old.rs').write_text('')
            (project / unrelated.parent / 'src/old.rs').unlink()
            result = ci.numerical_selection(project, manifests, [ci.PROJECT + 'core/unrelated/src/old.rs'], declaration)
            self.assertEqual((result['classification'], result['manifests']), ('reachability', [unrelated.as_posix()]))

    def test_real_deleted_file_under_a_populated_scan_selects_every_crate(self):
        # Review of #611, round 3, finding 1, on this tree: core/product_physics/src is scanned.
        manifests = ci.readiness.discover_cargo_manifests(ROOT)
        self.assertEqual(numerical_manifests(ci.PROJECT + 'core/product_physics/src/review611_delete.rs'),
                         sorted(m.as_posix() for m in manifests))

    def literal_fixture(self, project):
        """An unchanged library reader with an exact anchor, a declared caller crate that depends on it, a
        consumer of the reader, and an unrelated crate."""
        reader = self.crate(project, 'canonical_json')
        manifest = Path('core/rules/rule_pack_lifecycle/Cargo.toml')
        (project / manifest).parent.mkdir(parents=True)
        (project / manifest).write_text('[package]\nname="rule_pack_lifecycle"\nversion="0.1.0"\n'
                                        '[dependencies]\ncanonical_json={path="../../canonical_json"}\n')
        (project / manifest.with_name('Cargo.lock')).write_text('version = 4\n')
        (project / manifest.parent / 'src').mkdir()
        other = self.crate(project, 'other_consumer', '[dependencies]\ncanonical_json={path="../canonical_json"}\n')
        unrelated = self.crate(project, 'unrelated')
        (project / 'fixtures/review611').mkdir(parents=True)
        (project / 'fixtures/review611/a.json').write_text('{}')
        source = project / reader.parent / 'src/lib.rs'
        source.write_text('pub const DEFAULT: &str = "fixtures/review611/a.json";\n'
                          'pub fn read(path: &str) -> Vec<u8> { std::fs::read(path).unwrap() }\n')
        caller = project / manifest.parent / 'src/lib.rs'
        caller.write_text('pub fn load() -> Vec<u8> { std::fs::read("../../../fixtures/review611/a.json").unwrap(); '
                          'canonical_json::read("fixtures/review611/a.json") }\n')
        declaration = {'reads': {
            source.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                'inputs': [{'anchor': 'fixtures/review611/a.json', 'base': 'project', 'files': ['fixtures/review611/a.json']}]},
            caller.relative_to(project).as_posix(): {
                'sha256': hashlib.sha256(caller.read_bytes()).hexdigest(),
                'inputs': [{'anchor': '../../../fixtures/review611/a.json', 'base': 'manifest',
                            'files': ['fixtures/review611/a.json']}]}}}
        return [reader, manifest, other, unrelated], caller, declaration

    def assert_literal_caller_selects_its_reader(self, literal):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, caller, declaration = self.literal_fixture(project)
            reader, lifecycle, other, unrelated = manifests
            (project / 'fixtures/review611/b.json').write_text('{}')
            # The caller changes the literal it passes; only its own attestation is updated, so nothing is stale.
            caller.write_text(caller.read_text().replace('canonical_json::read("fixtures/review611/a.json")',
                                                         f'canonical_json::read("{literal}")'))
            declaration['reads'][caller.relative_to(project).as_posix()]['sha256'] = hashlib.sha256(caller.read_bytes()).hexdigest()
            self.assertEqual(ci.runtime_read_index(project, manifests, declaration)[1], {})
            fixture = ci.PROJECT + 'fixtures/review611/b.json'
            source = ci.PROJECT + caller.relative_to(project).as_posix()
            # Path rules give the fixture to other checks, so no declared reader lists it.
            for plan in ([source, fixture], [fixture]):  # the authoring plan, then a later fixture-only plan
                with self.subTest(literal=literal, plan=plan):
                    result = ci.numerical_selection(project, manifests, plan, declaration, ignored_paths=[fixture])
                    self.assertEqual(result['classification'], 'reachability')
                    self.assertEqual(result['manifests'], sorted([reader.as_posix(), lifecycle.as_posix()]))
                    self.assertIn({'path': fixture, 'kind': 'literal-reader-dependency', 'manifest': reader.as_posix()},
                                  result['reasons'])
            select = lambda path: ci.numerical_selection(project, manifests, [path], declaration, ignored_paths=[path])['manifests']
            self.assertEqual(literal_selection_gaps(project, manifests, declaration, select), [])
            self.assertIn('fixtures/review611/b.json', literal_selection_gaps.references)

    def test_a_callers_new_literal_for_an_exact_anchor_reader_selects_the_reader(self):
        # Review of #611, round 3, finding 2: an unchanged library reader with the exact anchor a.json; a caller
        # in another crate changes its literal from fixtures/review611/a.json to b.json. Later fixture-only plans
        # omitted the reader's crate.
        self.assert_literal_caller_selects_its_reader('fixtures/review611/b.json')

    def test_a_dot_slash_literal_selects_the_reader(self):
        # Review of #611, round 3, finding 3: `./` evaded the literal check.
        self.assert_literal_caller_selects_its_reader('./fixtures/review611/b.json')

    def test_a_parent_relative_literal_selects_the_reader(self):
        # Review of #611, round 3, finding 3: `./../../../` from the crate evaded the literal check.
        self.assert_literal_caller_selects_its_reader('./../../../fixtures/review611/b.json')

    def test_semantic_runtime_read_errors_still_select_every_crate(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            manifests, source, declaration = self.runtime_fixture(project)
            change = [ci.PROJECT + 'core/unrelated/src/lib.rs']
            test_local = 'core/other/tests/read.rs'
            def fallback(reads, message):
                result = ci.numerical_selection(project, manifests, change, reads)
                self.assertEqual(result['classification'], 'full-fallback')
                self.assertEqual(result['manifests'], sorted(m.as_posix() for m in manifests))
                self.assertIn(message, result['fallback_reasons'][0])
            # A missing exact input file.
            (project / 'fixtures/single.json').unlink()
            fallback(declaration, 'Unresolved Rust read')
            (project / 'fixtures/single.json').write_text('{}')
            # An escaping path.
            escaping = json.loads(json.dumps(declaration))
            escaping['reads'][test_local]['inputs'][0]['files'] = ['../outside.json']
            fallback(escaping, 'escapes')
            # An undeclared reader, an unused or unknown declaration, an absent anchor, a malformed shape.
            undeclared = json.loads(json.dumps(declaration))
            del undeclared['reads'][test_local]
            fallback(undeclared, 'Missing runtime read declaration')
            unknown = json.loads(json.dumps(declaration))
            unknown['reads']['core/other/tests/gone.rs'] = unknown['reads'][test_local]
            fallback(unknown, 'Unknown runtime read declarations')
            absent = json.loads(json.dumps(declaration))
            absent['reads'][test_local]['inputs'][0]['anchor'] = 'absent.json'
            fallback(absent, 'anchor absent')
            fallback({'source_trees': {}}, 'declaration shape')
            (project / 'core/other/tests/read.rs').write_text('#[test] fn t() {}\n')
            fallback(declaration, 'Unused runtime read declaration')

    def test_unsupported_compiled_and_aliased_runtime_reads_select_full(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            a = self.crate(project, 'a')
            b = self.crate(project, 'b')
            for code in ['include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/fixture.json"));',
                         'use std::fs::{read_to_string}; fn read() { read_to_string("fixture.json"); }',
                         'use std::fs as files; fn read() { files::read("fixture.json"); }']:
                (project / a.parent / 'src/lib.rs').write_text(code)
                self.assertEqual(ci.numerical_selection(project, [a, b], [ci.PROJECT + 'core/a/src/lib.rs'], EMPTY_READS)['classification'], 'full-fallback')

    def test_empty_diff_unknown_resource_tool_and_removed_crate_select_full(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            a = self.crate(project, 'a')
            b = self.crate(project, 'b')
            for paths in [None, [], [ci.PROJECT + 'fixtures/new.json'], [ci.PROJECT + 'tools/new.py'], [ci.PROJECT + 'core/removed/src/lib.rs']]:
                result = ci.numerical_selection(project, [a, b], paths, EMPTY_READS)
                self.assertEqual(result['classification'], 'full-fallback')
                self.assertTrue(result['fallback_reasons'])

    def test_actual_complete_desktop_pr_diffs_retain_every_reader_and_controls_select_all(self):
        profile = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]
        # Each selection below is its named direct readers plus every crate that depends on
        # one of them or on product_physics, computed from the Cargo graph: a new caller joins
        # without an edited count (report_standing depends on result_export and not on
        # product_physics), and an omitted reader or caller still fails. A crate beyond those is
        # only a declared reader that a crate naming a changed file by a literal depends on.
        manifests = ci.readiness.discover_cargo_manifests(ROOT)
        dependencies = ci.cargo_dependencies(ROOT, manifests)
        declared = {max((m for m in manifests if (ROOT / local).is_relative_to(ROOT / m.parent)), key=lambda m: len(m.parts)).as_posix()
                    for local in profile['piping_runtime_reads']['reads']}
        def assert_readers_and_product_callers(selected, readers):
            expected = readers_and_product_callers(readers)
            extra = sorted(set(selected['manifests']) - set(expected))
            literal = {r['manifest'] for r in selected['reasons'] if r.get('kind') == 'literal-reader-dependency'}
            self.assertEqual(sorted(set(expected) - set(selected['manifests'])), [])
            self.assertEqual([m for m in extra if m not in literal or m not in declared], [])
        def readers_and_product_callers(readers):
            callers = {Path('core/product_physics/Cargo.toml')} | {Path(r) for r in readers}
            while True:
                enlarged = callers | {m for m, deps in dependencies.items() if deps & callers}
                if enlarged == callers:
                    break
                callers = enlarged
            return sorted(set(readers) | {c.as_posix() for c in callers})
        readers = ['core/product_physics/Cargo.toml', 'core/reporting/report_package/Cargo.toml',
                   'core/reporting/result_export/Cargo.toml', 'validation/benchmarks/mechanics/Cargo.toml']
        for base, head in [('a467a1f03799f12ebd02df82a0145cfc958f9dcb','c986759b21605293e29383dd2b660ab5acb7c3fb'),
                           ('2844f2b32d4b9f30effc41b4b387a302417697dc','b137b9c46a0a848a9284e5147391641845c83815'),
                           ('e2055cb35fe71af03caae2c386bd8055fb0afd81','a9524745a3227ff229e22bf6aba9b307e0382701')]:
            # Historical source identities resolve through the extraction table.
            plan = hosted_ci.make_plan(ROOT, profile, 'pull_request', resolve_revision(ROOT, base), resolve_revision(ROOT, head))
            selected = plan['piping_numerical_selection']
            self.assertEqual(selected['classification'], 'reachability', selected['fallback_reasons'])
            # #1246 also edits the desktop manifest that VR's feature guard read; the guard left with the
            # retained kernel method (R-1), so no crate reads that manifest now.
            assert_readers_and_product_callers(selected, readers)
            self.assertIn('core/reporting/result_export/Cargo.toml', selected['manifests'])
            # Named literally, not only through the Cargo graph the planner also reads: a
            # dependent of result_export outside product_physics' callers (#328's review).
            self.assertIn('core/reporting/report_standing/Cargo.toml', selected['manifests'])
        for path in ['fixtures/unknown-new-input.json','tools/unknown-new-input.py']:
            selected = hosted_ci.select_paths([ci.PROJECT + path], profile)['piping_numerical_selection']
            self.assertEqual(selected['classification'], 'full-fallback')
            # Fallback must retain every actual crate, including newly added ones,
            # with neither omissions nor duplicates.
            discovered = ci.readiness.discover_cargo_manifests(ROOT)
            self.assertEqual(sorted(selected['manifests']), sorted(m.as_posix() for m in discovered))
        # D8's one current corpus retains its exact reader reachability.
        selected = hosted_ci.select_paths([ci.PROJECT + 'fixtures/results/retained_precision_cases.json'], profile)['piping_numerical_selection']
        self.assertEqual(selected['classification'], 'reachability')
        # Its readers, and every caller of product_physics, one of them.
        assert_readers_and_product_callers(selected, readers)
        self.assertIn('core/reporting/result_export/Cargo.toml', selected['manifests'])
        # The retired snapshot has no current reader edge; unknown reads stay full.
        retired = hosted_ci.select_paths([ci.PROJECT + 'fixtures/results/retained_precision_cases_07o.json'], profile)['piping_numerical_selection']
        self.assertEqual(retired['classification'], 'full-fallback')
        self.assertEqual(sorted(retired['manifests']), sorted(m.as_posix() for m in discovered))

    def test_python_and_browser_checks_are_independent_of_cargo(self):
        profile = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]
        # A path starts the Python job when a Python test reads it (tools/ci/python_test_reads.py). The derivation
        # fails toward over-selection, and a test whose reads the code does not show reads every path, so every path
        # starts it; none of them selects Cargo.
        for path, piping, python in [('tests/test_persistence_schema.py', 'full', 'full'),
                                     ('apps/desktop/src/App.tsx', 'full', 'full'),
                                     ('docs/PRD.md', 'not-applicable', 'full'),
                                     ('init-prompt.md', 'not-applicable', 'full')]:
            result = hosted_ci.select_paths([ci.PROJECT + path], profile)
            self.assertEqual(result['modes']['piping'], piping)
            self.assertEqual(result['modes']['piping-python'], python)
            self.assertEqual(result['modes']['piping-numerical'], 'not-applicable')
            self.assertEqual(result['piping_numerical_selection']['manifests'], [])

    def artifact_reader_project(self, project):
        """A git project whose declared reader imports a helper chain and a top-level module, under a conftest."""
        producer = self.crate(project, 'producer')
        unrelated = self.crate(project, 'unrelated')
        files = {
            'tests/conftest.py': 'from tests.helpers import session\n',
            'tests/test_reads_artifacts.py': 'import top_helper\nfrom tests.helpers.reading import read\nfrom tests.pkg.mod import value\n',
            'tests/pkg/__init__.py': '',
            'tests/pkg/mod.py': 'value = 1\n',
            'tests/sub/test_sub_reader.py': 'import json\n',
            'tests/top_helper.py': ('import json\nfrom pathlib import Path\nTABLE = Path("fixtures/table.json")\n'
                                    'SCHEMAS = sorted(Path("schemas").glob("*.schema.json"))\n'),
            'fixtures/table.json': '{}',
            'fixtures/unread.json': '{}',
            'schemas/a.schema.json': '{}',
            'tests/helpers/__init__.py': '',
            'tests/helpers/reading.py': 'from tests.helpers import deeper\ndef read(): pass\n',
            'tests/helpers/deeper.py': '',
            'tests/helpers/session.py': '',
            'tests/helpers/unused.py': '',
            'tests/init_only_helper.py': 'marker = 1\n',
            'tests/test_other.py': '',
            'requirements.txt': 'pytest\n',
            'tests/test_ci_selector.py': '',
            'tools/x.py': '',
        }
        for local, text in files.items():
            (project / local).parent.mkdir(parents=True, exist_ok=True)
            (project / local).write_text(text)
        (project / 'tests/untracked.py').write_text('')
        subprocess.run(['git', 'init', '-q', str(project)], check=True)
        subprocess.run(['git', '-C', str(project), 'add', '--', 'core', *files], check=True)
        return producer, unrelated

    def test_declared_artifact_reader_its_conftest_and_their_test_imports_select_the_crate_that_writes_its_artifacts(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            producer, unrelated = self.artifact_reader_project(project)
            manifests = [producer, unrelated]
            readers = {'tests/test_reads_artifacts.py': [producer.as_posix()]}
            def select(local, declaration=readers):
                return ci.numerical_selection(project, manifests, [ci.PROJECT + local], EMPTY_READS, (), declaration)
            # The reader, the conftest pytest loads for it, and each tests/ file they import, transitively, select
            # the producer; the rule adds its reason to the path's own Python-check reason.
            for local in ('tests/test_reads_artifacts.py', 'tests/conftest.py', 'tests/helpers/session.py',
                          'tests/top_helper.py', 'tests/helpers/reading.py', 'tests/helpers/deeper.py'):
                result = select(local)
                self.assertEqual(result['classification'], 'reachability', local)
                self.assertEqual(result['manifests'], [producer.as_posix()], local)
                self.assertEqual(result['reasons'], [{'path': ci.PROJECT + local, 'kind': 'artifact-reader', 'manifest': producer.as_posix()},
                                                     {'path': ci.PROJECT + local, 'kind': 'python-checks'}], local)
            # A tests/ file they do not load, or no declaration, keeps today's behaviour.
            for local in ('tests/test_other.py', 'tests/helpers/unused.py'):
                self.assertEqual(select(local)['manifests'], [], local)
            self.assertEqual(ci.numerical_selection(project, manifests, [ci.PROJECT + 'tests/test_reads_artifacts.py'], EMPTY_READS)['manifests'], [])
            self.assertEqual(select('tests/test_reads_artifacts.py', {})['manifests'], [])
            # The rule only adds: a declared path that falls back to every crate keeps that fallback.
            self.assertEqual(select('tests/test_ci_selector.py', {'tests/test_ci_selector.py': [producer.as_posix()]})['classification'],
                             'full-fallback')
            # An invalid or null declaration, an absent, untracked or non-test reader, or an undiscovered or missing
            # producer rejects reduced selection.
            for bad in (None, [], {'tests/absent.py': [producer.as_posix()]}, {'tests/untracked.py': [producer.as_posix()]},
                        {'tools/x.py': [producer.as_posix()]}, {'tests/test_reads_artifacts.py': ['core/absent/Cargo.toml']},
                        {'tests/test_reads_artifacts.py': []}, {'tests/test_reads_artifacts.py': producer.as_posix()}):
                self.assertEqual(select('tests/test_other.py', bad)['classification'], 'full-fallback', bad)

    def test_artifact_reader_whose_loaded_files_cannot_be_derived_or_are_missing_selects_every_crate(self):
        def remove(project, local):
            subprocess.run(['git', '-C', str(project), 'rm', '-q', '-f', '--', local], check=True)
        cases = [
            # An imported project module that no longer resolves, whatever the diff.
            ('tests/helpers/deeper.py', 'tests/test_other.py', 'Unresolved local import tests.helpers.deeper'),
            # A deleted module imported by a top-level name, and a deleted conftest, are refused when the diff deletes them.
            ('tests/top_helper.py', 'tests/top_helper.py', 'missing: tests/top_helper.py'),
            ('tests/conftest.py', 'tests/conftest.py', 'missing: tests/conftest.py'),
        ]
        for deleted, changed, reason in cases:
            with tempfile.TemporaryDirectory() as tmp:
                project = Path(tmp)
                producer, unrelated = self.artifact_reader_project(project)
                remove(project, deleted)
                result = ci.numerical_selection(project, [producer, unrelated], [ci.PROJECT + changed], EMPTY_READS, (),
                                                {'tests/test_reads_artifacts.py': [producer.as_posix()]})
                self.assertEqual(result['classification'], 'full-fallback', deleted)
                self.assertIn(reason, result['fallback_reasons'][0])
        # So does an import that cannot be derived at all.
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            producer, unrelated = self.artifact_reader_project(project)
            (project / 'tests/helpers/reading.py').write_text('def read(:\n')
            result = ci.numerical_selection(project, [producer, unrelated], [ci.PROJECT + 'tests/test_other.py'], EMPTY_READS, (),
                                            {'tests/test_reads_artifacts.py': [producer.as_posix()]})
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('cannot be derived', result['fallback_reasons'][0])

    def test_package_initializers_an_artifact_reader_runs_select_its_producer_when_added_edited_or_deleted(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            producer, unrelated = self.artifact_reader_project(project)
            readers = {'tests/test_reads_artifacts.py': [producer.as_posix()], 'tests/sub/test_sub_reader.py': [producer.as_posix()]}
            def select(local):
                return ci.numerical_selection(project, [producer, unrelated], [ci.PROJECT + local], EMPTY_READS, (), readers)
            # Edit: the initializer of a package an import only passes through (`from tests.pkg.mod import value`).
            self.assertEqual(select('tests/pkg/__init__.py')['manifests'], [producer.as_posix()])
            # Addition: an initializer in a reader's own directory, which pytest runs and no import names.
            (project / 'tests/sub/__init__.py').write_text('')
            subprocess.run(['git', '-C', str(project), 'add', '--', 'tests/sub/__init__.py'], check=True)
            self.assertEqual(select('tests/sub/__init__.py')['manifests'], [producer.as_posix()])
            # Before the addition, a helper nothing loads is a Python check only.
            self.assertEqual(select('tests/init_only_helper.py')['manifests'], [])
            # Addition: tests/__init__.py, which pytest and the reader's dotted imports run, importing that helper.
            (project / 'tests/__init__.py').write_text('from tests.init_only_helper import marker\n')
            subprocess.run(['git', '-C', str(project), 'add', '--', 'tests/__init__.py'], check=True)
            for local in ('tests/__init__.py', 'tests/init_only_helper.py'):
                result = select(local)
                self.assertEqual(result['manifests'], [producer.as_posix()], local)
                self.assertIn({'path': ci.PROJECT + local, 'kind': 'artifact-reader', 'manifest': producer.as_posix()}, result['reasons'])
            # Deletion: a diff that removes an initializer selects every crate, even where the imports still resolve.
            for local in ('tests/__init__.py', 'tests/pkg/__init__.py', 'tests/sub/__init__.py'):
                subprocess.run(['git', '-C', str(project), 'rm', '-q', '-f', '--', local], check=True)
                result = select(local)
                self.assertEqual(result['classification'], 'full-fallback', local)
                self.assertIn('missing: ' + local, result['fallback_reasons'][0])

    def test_resources_an_artifact_reader_reads_select_its_producer_when_added_edited_or_deleted(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            producer, unrelated = self.artifact_reader_project(project)
            readers = {'tests/test_reads_artifacts.py': [producer.as_posix()]}
            def select(local):
                return ci.numerical_selection(project, [producer, unrelated], [ci.PROJECT + local], EMPTY_READS, (local,), readers)
            added = project / 'schemas/b.schema.json'
            added.write_text('{}')
            subprocess.run(['git', '-C', str(project), 'add', '--', 'schemas/b.schema.json'], check=True)
            # Edited (a literal path), added (under a directory scan) and, below, deleted: each adds the producer to the
            # path's own route (here mapped to other checks).
            for local in ('fixtures/table.json', 'schemas/a.schema.json', 'schemas/b.schema.json'):
                result = select(local)
                self.assertEqual(result['manifests'], [producer.as_posix()], local)
                self.assertEqual(result['reasons'], [{'path': local, 'kind': 'artifact-reader', 'manifest': producer.as_posix()},
                                                     {'path': local, 'kind': 'mapped-other-checks'}], local)
            subprocess.run(['git', '-C', str(project), 'rm', '-q', '-f', '--', 'fixtures/table.json'], check=True)
            self.assertEqual(select('fixtures/table.json')['manifests'], [producer.as_posix()])
            # A file the readers do not read keeps its own route only.
            self.assertEqual(select('fixtures/unread.json')['manifests'], [])

    def test_declared_artifact_input_adds_its_producer_to_the_path_s_own_selection(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            producer, unrelated = self.artifact_reader_project(project)
            readers = {'tests/test_reads_artifacts.py': [producer.as_posix()]}
            def select(local, inputs, ignored=('requirements.txt',)):
                return ci.numerical_selection(project, [producer, unrelated], [ci.PROJECT + local], EMPTY_READS, ignored, readers, inputs)
            result = select('requirements.txt', {'requirements.txt': [producer.as_posix()]})
            self.assertEqual((result['classification'], result['manifests']), ('reachability', [producer.as_posix()]))
            # The input keeps its own route: here mapped to other checks.
            self.assertEqual(result['reasons'], [{'path': 'requirements.txt', 'kind': 'artifact-reader', 'manifest': producer.as_posix()},
                                                 {'path': 'requirements.txt', 'kind': 'mapped-other-checks'}])
            self.assertEqual(select('requirements.txt', {})['manifests'], [])
            for bad in (None, [], {'absent.txt': [producer.as_posix()]}, {'tests/untracked.py': [producer.as_posix()]},
                        {'requirements.txt': []}, {'requirements.txt': ['core/absent/Cargo.toml']}):
                self.assertEqual(select('tests/test_other.py', bad)['classification'], 'full-fallback', bad)

    def test_the_reused_artifact_derivation_is_a_fresh_one_and_stays_on_its_snapshot(self):
        readers, inputs, (producers, missing, resource_crates) = real_artifact_derivation()
        fresh_producers, fresh_missing, fresh_resources = ci.artifact_producers(
            ROOT, ci.readiness.discover_cargo_manifests(ROOT), readers, inputs)
        self.assertEqual(producers, fresh_producers)
        self.assertEqual(missing, fresh_missing)
        # The listing keeps a tracked path with spaces whole, whether or not this tree holds one.
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(['git', 'init', '-q', tmp], check=True)
            planted = 'has space/planted table.json'
            Path(tmp, 'has space').mkdir()
            Path(tmp, planted).write_text('{}\n')
            subprocess.run(['git', '-C', tmp, 'add', '--', planted], check=True)
            self.assertEqual(tracked_paths(tmp), [planted], 'the tracked-path listing cuts a path with spaces')
        tracked = tracked_paths(ROOT)
        # Tracked paths need not hold a space, so each also gets a spaced sibling under the same directory.
        spaced = [f'{path.rpartition("/")[0]}/with space/{path.rpartition("/")[2]}' for path in tracked if '/' in path]
        self.assertTrue(any(resource_crates(p) for p in spaced), 'expected a spaced path under a resource root')
        answers = [(p, resource_crates(p), fresh_resources(p)) for p in tracked + spaced]
        differing = [answer for answer in answers if answer[1] != answer[2]]
        if differing:
            path, reused, fresh = differing[0]
            self.fail(f'the reused and fresh derivations differ on {len(differing)} path(s), first {path!r}: '
                      f'{sorted(map(str, reused))} against {sorted(map(str, fresh))}')
        # Inside the snapshot helper, another declaration or another root is derived afresh.
        with real_snapshot():
            manifests = ci.readiness.discover_cargo_manifests(ROOT)
            self.assertIs(ci.artifact_producers(ROOT, manifests, readers, inputs)[0], producers)
            self.assertEqual(ci.artifact_producers(ROOT, manifests, {}, {})[:2], ({}, frozenset()))
            with tempfile.TemporaryDirectory() as tmp:
                with self.assertRaises(ValueError):
                    ci.artifact_producers(Path(tmp), manifests, readers, inputs)

    def test_headless_artifact_readers_their_conftest_and_their_test_imports_select_the_headless_runner(self):
        # Every call routes on this snapshot's graph; altered declarations below are derived afresh.
        with real_snapshot():
            profile = load_profile(ROOT / 'tools/hosted-ci-routing.json')[1]
            headless = 'core/runner/headless/Cargo.toml'
            self.assertEqual(ci.manifest_shard(headless), 'reporting-runner')
            for path in ('tests/test_pressure_headless_artifacts.py', 'tests/test_load_reference_headless_artifacts.py',
                         'tests/verifiers/pressure_3.py', 'tests/schema_validation.py', 'tests/conftest.py'):
                result = hosted_ci.select_paths([ci.PROJECT + path], profile)
                self.assertEqual(result['modes']['piping-numerical'], 'full', path)
                self.assertEqual(result['piping_numerical_selection']['manifests'], [headless], path)
                self.assertIn({'path': path, 'kind': 'artifact-reader', 'manifest': headless}, result['piping_numerical_selection']['reasons'])
            # A schema tests/schema_validation.py loads into its registry: its Rust readers, and the producer.
            result = hosted_ci.select_paths([ci.PROJECT + 'schemas/constraint.schema.json'], profile)['piping_numerical_selection']
            self.assertIn(headless, result['manifests'])
            self.assertIn({'path': 'schemas/constraint.schema.json', 'kind': 'artifact-reader', 'manifest': headless}, result['reasons'])
            self.assertIn('exact-file-reader', {r['kind'] for r in result['reasons']})
            # The dependency list the artifact-fed step installs adds the producer and keeps its Python selection.
            result = hosted_ci.select_paths([ci.PROJECT + 'requirements-dev.txt'], profile)
            self.assertEqual((result['modes']['piping-numerical'], result['modes']['piping-python']), ('full', 'full'))
            self.assertEqual(result['piping_numerical_selection']['manifests'], [headless])
            self.assertIn('piping-python', result['reasons'])
            self.assertIn({'path': 'requirements-dev.txt', 'kind': 'artifact-reader', 'manifest': headless}, result['piping_numerical_selection']['reasons'])
            self.assertIn({'path': 'requirements-dev.txt', 'kind': 'mapped-other-checks'}, result['piping_numerical_selection']['reasons'])
            # A tests/ file neither reader loads stays a Python check.
            result = hosted_ci.select_paths([ci.PROJECT + 'tests/test_persistence_schema.py'], profile)
            self.assertEqual(result['modes']['piping-numerical'], 'not-applicable')
            self.assertEqual(result['piping_numerical_selection']['manifests'], [])
            # An explicit null declaration selects every crate.
            nulled = json.loads(json.dumps(profile))
            nulled['piping_artifact_readers']['readers'] = None
            result = hosted_ci.select_paths([ci.PROJECT + 'tests/test_persistence_schema.py'], nulled)
            self.assertEqual(result['piping_numerical_selection']['classification'], 'full-fallback')
            nulled = json.loads(json.dumps(profile))
            nulled['piping_artifact_readers']['inputs'] = None
            result = hosted_ci.select_paths([ci.PROJECT + 'tests/test_persistence_schema.py'], nulled)
            self.assertEqual(result['piping_numerical_selection']['classification'], 'full-fallback')
            # Declaring a path never narrows its selection: tests/test_ci_numerical.py keeps every crate.
            widened = json.loads(json.dumps(profile))
            widened['piping_artifact_readers']['readers']['tests/test_ci_numerical.py'] = [headless]
            before = hosted_ci.select_paths([ci.PROJECT + 'tests/test_ci_numerical.py'], profile)['piping_numerical_selection']
            after = hosted_ci.select_paths([ci.PROJECT + 'tests/test_ci_numerical.py'], widened)['piping_numerical_selection']
            self.assertEqual(before['classification'], 'full-fallback')
            self.assertEqual((after['classification'], after['manifests']), (before['classification'], before['manifests']))


    def test_known_fixture_keeps_second_reader_with_unmodeled_filesystem_imports(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            known = self.crate(project, 'known_reader')
            second = self.crate(project, 'second_reader')
            fixture = project / 'fixtures/known.json'
            fixture.parent.mkdir()
            fixture.write_text('{}')
            (project / known.parent / 'src/lib.rs').write_text('include_str!("../../../fixtures/known.json");')
            for body in [
                'use std::fs::{OpenOptions}; fn read() { OpenOptions::new().read(true).open("../../../fixtures/known.json"); }',
                'use std::fs::{read_to_string as text}; fn read() { text("../../../fixtures/known.json"); }',
                'use std::fs::{File as LocalFile}; fn read() { LocalFile::open("../../../fixtures/known.json"); }',
                'use std::fs::*; fn read() { read_to_string("../../../fixtures/known.json"); }',
                'use std::{fs as files}; fn read() { files::read("../../../fixtures/known.json"); }',
            ]:
                (project / second.parent / 'src/lib.rs').write_text(body)
                result = ci.numerical_selection(project, [known, second], [ci.PROJECT + 'fixtures/known.json'], EMPTY_READS)
                self.assertEqual(result['classification'], 'full-fallback', body)
                self.assertEqual(result['manifests'], [known.as_posix(), second.as_posix()])
                self.assertIn('filesystem', result['fallback_reasons'][0])


    def test_external_input_audits_require_explicit_shape_and_reason(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            reader = self.crate(project, 'reader')
            unrelated = self.crate(project, 'unrelated')
            source = project / reader.parent / 'src/lib.rs'
            source.write_text('fn main() { std::fs::read_to_string(std::env::args().nth(1).unwrap()); }')
            local = source.relative_to(project).as_posix()
            declaration = {'source_trees': {reader.as_posix(): ci.rust_tree_digest(project, reader)},
                           'reads': {local: {'sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                               'source_trees': [reader.as_posix()], 'inputs': []}}}
            for audit in [None, True, 'arbitrary truthy string', {'kind': 'unknown', 'reason': 'claim'},
                          {'kind': 'audited-external-inputs', 'reason': True},
                          {'kind': 'audited-external-inputs', 'reason': ' '}]:
                declaration['reads'][local]['external_reads'] = audit
                result = ci.numerical_selection(project, [reader, unrelated], [ci.PROJECT + 'core/reader/src/lib.rs'], declaration)
                self.assertEqual(result['classification'], 'full-fallback')
                self.assertIn('Malformed external-input audit', result['fallback_reasons'][0])
            declaration['reads'][local]['external_reads'] = {'kind': 'audited-external-inputs',
                'reason': 'The executable reads only its user-supplied CLI argument; no repository fixture callers.'}
            self.assertEqual(ci.numerical_selection(project, [reader, unrelated],
                [ci.PROJECT + 'core/reader/src/lib.rs'], declaration)['classification'], 'reachability')

    def test_spaced_compile_macros_keep_second_reader_of_known_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            known = self.crate(project, 'known_reader')
            second = self.crate(project, 'second_reader')
            unrelated = self.crate(project, 'unrelated')
            fixture = project / 'fixtures/known.json'
            fixture.parent.mkdir()
            fixture.write_text('{}')
            shared = project / 'fixtures/shared.rs'
            shared.write_text('pub fn shared() {}')
            for expression, resource in [('include_str ! ("../../../fixtures/known.json");', 'fixtures/known.json'),
                                         ('include_bytes \n! ("../../../fixtures/known.json");', 'fixtures/known.json'),
                                         ('include ! ("../../../fixtures/shared.rs");', 'fixtures/shared.rs')]:
                (project / known.parent / 'src/lib.rs').write_text(f'include_str!("../../../{resource}");')
                (project / second.parent / 'src/lib.rs').write_text(expression)
                result = ci.numerical_selection(project, [known, second, unrelated], [ci.PROJECT + resource], EMPTY_READS)
                self.assertEqual(result['classification'], 'reachability', expression)
                self.assertEqual(result['manifests'], [known.as_posix(), second.as_posix()])
            (project / second.parent / 'src/lib.rs').write_text('include_str ! (concat!("../../../fixtures/known.json"));')
            result = ci.numerical_selection(project, [known, second, unrelated], [ci.PROJECT + 'fixtures/known.json'], EMPTY_READS)
            self.assertEqual(result['classification'], 'full-fallback')
            self.assertIn('Unresolved compiled Rust read', result['fallback_reasons'][0])

    def test_imported_compile_macro_alias_keeps_known_fixture_reader_by_full_fallback(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            known = self.crate(project, 'known_reader')
            second = self.crate(project, 'second_reader')
            unrelated = self.crate(project, 'unrelated')
            fixture = project / 'fixtures/known.json'
            fixture.parent.mkdir()
            fixture.write_text('{}')
            (project / known.parent / 'src/lib.rs').write_text('include_str!("../../../fixtures/known.json");')
            for name in ['include', 'include_str', 'include_bytes']:
                (project / second.parent / 'src/lib.rs').write_text(
                    f'use std::{name} as read_fixture; read_fixture!("../../../fixtures/known.json");')
                result = ci.numerical_selection(project, [known, second, unrelated], [ci.PROJECT + 'fixtures/known.json'], EMPTY_READS)
                self.assertEqual(result['classification'], 'full-fallback')
                self.assertEqual(result['manifests'], [known.as_posix(), second.as_posix(), unrelated.as_posix()])
                self.assertIn('Unresolved compiled Rust macro import', result['fallback_reasons'][0])
