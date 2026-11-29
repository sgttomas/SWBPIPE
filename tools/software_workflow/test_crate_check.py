"""The crate check of `harness` (tools/ci/crate_check.py; DEL-10-04 REQ-012): which manifests are roots for an
invented change, and what each root runs. The expected roots are REQ-012's rule ("compile-checks the desktop host,
the headless runner and every other crate the change touches"), written here for each case."""
import importlib.util
from pathlib import Path
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('crate_check', ROOT / 'tools/ci/crate_check.py')
crate_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(crate_check)

CANONICAL = 'core/serialization/canonical_json/Cargo.toml'
BASE = ['cargo', 'check', '--locked', '--manifest-path']


def roots(paths):
    return crate_check.select_roots(ROOT, paths)


@pytest.mark.parametrize('path', [
    # Round-1 finding T3: the desktop host compiles canonical_json as a library only, so its feature-gated
    # command-line binaries and its own lock were never checked.
    'core/serialization/canonical_json/src/bin/openpipestress_jcs_ijson.rs',
    'core/serialization/canonical_json/src/bin/openpipestress_jcs_binary64.rs',
    'core/serialization/canonical_json/Cargo.lock',
    'core/serialization/canonical_json/src/lib.rs',
    'core/serialization/canonical_json/tests/x.rs'])
def test_a_touched_crate_the_desktop_compiles_is_a_root_with_its_lock_targets_and_feature_sets(path):
    selected = roots([path])
    assert CANONICAL in selected['manifests'], selected['reasons']
    mine = [command for command in selected['commands'] if command[4] == CANONICAL]
    assert mine == [[*BASE, CANONICAL, '--all-targets'],
                    [*BASE, CANONICAL, '--all-targets', '--features', 'checked-cli']]


def test_every_required_feature_set_is_checked():
    assert crate_check.feature_sets(ROOT, CANONICAL) == [('checked-cli',)]
    assert crate_check.feature_sets(ROOT, 'core/units/Cargo.toml') == [('cli',)]
    assert crate_check.feature_sets(ROOT, crate_check.HEADLESS) == []


def test_an_unrelated_change_checks_the_headless_runner_alone():
    selected = roots(['docs/CI_STRATEGY.md'])
    assert selected['manifests'] == [crate_check.HEADLESS]
    assert selected['commands'] == [[*BASE, crate_check.HEADLESS, '--all-targets']]


def test_a_crate_outside_every_other_job_is_a_root_when_touched_and_cargo_configuration_reaches_down():
    assert 'core/units/Cargo.toml' in roots(['core/units/src/lib.rs'])['manifests']
    # A lock or toolchain file above a crate is Cargo configuration for it.
    assert 'core/units/Cargo.toml' in roots(['core/Cargo.lock'])['manifests']
    assert 'core/units/Cargo.toml' in roots(['rust-toolchain.toml'])['manifests']
    # The desktop host has its own job, and is never a root here.
    assert crate_check.DESKTOP not in roots(['apps/desktop/src-tauri/src/lib.rs'])['manifests']


def test_no_diff_or_the_job_s_own_definition_makes_every_manifest_a_root():
    head = subprocess.check_output(['git', '-C', str(ROOT), 'rev-parse', 'HEAD'], text=True).strip()
    every = set(crate_check.manifests(ROOT)) - {crate_check.DESKTOP}
    for event, base in (('workflow_dispatch', ''), ('pull_request', ''), ('pull_request', 'f' * 40), ('push', '0' * 40)):
        plan = crate_check.plan(ROOT, event, base, head)
        assert set(plan['manifests']) == every, (event, base)
    assert set(crate_check.select_roots(ROOT, [], every="the change touches this job's definition")['manifests']) == every
    assert {'tools/ci/crate_check.py', '.github/workflows/governance-harness.yml'} <= set(crate_check.JOB_DEFINITION)


def test_a_manifest_whose_inputs_cannot_be_established_is_a_root(tmp_path, monkeypatch):
    def broken(*_args, **_kwargs):
        raise ValueError('unresolved')
    monkeypatch.setattr(crate_check.hosted_ci, 'compiled_crate_inputs', broken)
    assert set(roots(['docs/CI_STRATEGY.md'])['manifests']) == set(crate_check.manifests(ROOT)) - {crate_check.DESKTOP}
