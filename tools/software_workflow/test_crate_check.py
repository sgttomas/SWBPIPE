"""The crate check of `harness` (tools/ci/crate_check.py; DEL-10-04 REQ-012): every manifest git tracks is a root,
with its own lock, every target and each required-feature set. The expectation is REQ-012's "every crate", read
here from git itself rather than from the tool."""
import importlib.util
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('crate_check', ROOT / 'tools/ci/crate_check.py')
crate_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(crate_check)

BASE = ['cargo', 'check', '--locked', '--manifest-path']


def test_the_roots_are_every_manifest_git_tracks_but_the_desktop_host_s():
    listed = subprocess.check_output(['git', '-C', str(ROOT), 'ls-files', '--', '*Cargo.toml'], text=True).split()
    tracked = {path for path in listed if Path(path).name == 'Cargo.toml' and not path.startswith('execution/')}
    plan = crate_check.plan(ROOT)
    assert set(plan['manifests']) == tracked - {crate_check.DESKTOP}
    assert len(plan['manifests']) == len(set(plan['manifests']))
    # The desktop host is checked by its own macOS job (test_hosted_ci_workflows.py).
    assert crate_check.DESKTOP in tracked


def test_each_root_checks_every_target_and_each_required_feature_set():
    plan = crate_check.plan(ROOT)
    for manifest in plan['manifests']:
        mine = [command for command in plan['commands'] if command[4] == manifest]
        assert mine[0] == [*BASE, manifest, '--all-targets'], manifest
        assert mine[1:] == [[*BASE, manifest, '--all-targets', '--features', ','.join(features)]
                            for features in crate_check.feature_sets(ROOT, manifest)]
    # Round-1 finding T3's case: canonical_json's binaries need `checked-cli`, which no other build enables.
    canonical = 'core/serialization/canonical_json/Cargo.toml'
    assert [*BASE, canonical, '--all-targets', '--features', 'checked-cli'] in plan['commands']
    assert crate_check.feature_sets(ROOT, 'core/units/Cargo.toml') == [('cli',)]
