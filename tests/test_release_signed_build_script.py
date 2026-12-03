"""Focused tests for the identity-safe signed-build wrapper (nothing is built or signed)."""

from __future__ import annotations

import importlib.util
import io
import threading

import pytest
from types import SimpleNamespace
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MODULE_PATH = ROOT / "tools" / "release" / "build_signed_app.py"


def load_module():
    spec = importlib.util.spec_from_file_location("build_signed_app", MODULE_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


FIND_IDENTITY = """  1) 0123456789ABCDEF0123456789ABCDEF01234567 "Apple Development: Example Person (ABCDE12345)"
  2) 89ABCDEF0123456789ABCDEF0123456789ABCDEF "Developer ID Application: Example Person (ABCDE12345)"
     2 valid identities found
"""


def test_redact_masks_identity_names_teams_and_hashes():
    build = load_module()
    for line in (
        'Signing with identity "Developer ID Application: Example Person (ABCDE12345)"',
        "error: Developer ID Application: Example Person (ABCDE12345): ambiguous (matches 89ABCDEF0123456789ABCDEF0123456789ABCDEF)",
        "TeamIdentifier=ABCDE12345",
        "Apple Distribution: Example Person (ABCDE12345)",
        'error: ambiguous (matches "Developer ID Application: Example "Research" Ltd (ABCDE12345)" and "Developer ID Application: Other Ltd (FGHIJ67890)")',
    ):
        masked = build.redact(line)
        assert "Example Person" not in masked and "ABCDE12345" not in masked
        assert "Research" not in masked and "Other Ltd" not in masked
        assert "89ABCDEF0123456789ABCDEF0123456789ABCDEF" not in masked
    assert build.redact('Signing with identity "Developer ID Application"') == 'Signing with identity "Developer ID Application"'


def test_identity_count_and_refusal(monkeypatch, capsys):
    build = load_module()
    assert build.count_identities(FIND_IDENTITY) == 1
    assert build.count_identities(FIND_IDENTITY + FIND_IDENTITY) == 2
    assert build.count_identities("     0 valid identities found\n") == 0
    for count in (0, 2, None):
        monkeypatch.setattr(build, "keychain_identity_count", lambda count=count: count)
        assert build.main(["--execute"]) == 2
    assert "Example Person" not in capsys.readouterr().err


def test_build_environment_names_the_kind_and_drops_tauri_notarization():
    build = load_module()
    env = build.build_environment({"PATH": "/usr/bin", "APPLE_ID": "x", "APPLE_PASSWORD": "y", "APPLE_API_KEY": "z"})
    assert env["APPLE_SIGNING_IDENTITY"] == "Developer ID Application"
    assert not {"APPLE_ID", "APPLE_PASSWORD", "APPLE_API_KEY"} & set(env)
    assert env["PATH"] == "/usr/bin"


def test_dry_run_has_no_keychain_or_build_effects(monkeypatch):
    build = load_module()
    def forbidden(*args, **kwargs):
        raise AssertionError("side effect")
    monkeypatch.setattr(build, "keychain_identity_count", forbidden)
    monkeypatch.setattr(build.subprocess, "Popen", forbidden)
    assert build.main([]) == 0


def test_explicit_target_and_native_target_directory():
    build = load_module()
    assert build.BUILD_COMMAND[-2:] == ("--target", "aarch64-apple-darwin")
    suffix = Path("aarch64-apple-darwin/release/bundle/macos/SWBPIPE.app/Contents/Resources")
    assert build.built_resources({}) == build.DESKTOP / "src-tauri/target" / suffix
    assert build.built_resources({"CARGO_TARGET_DIR": "custom"}) == build.DESKTOP / "src-tauri/custom" / suffix
    assert build.built_resources({"CARGO_TARGET_DIR": "/explicit/target"}) == Path("/explicit/target") / suffix


def mock_pipeline(build, monkeypatch, *, build_status=0, complete_notice=True):
    monkeypatch.setattr(build, "keychain_identity_count", lambda: 1)
    monkeypatch.setattr(build, "notice_matches", lambda resources: complete_notice)
    def popen(command, **kwargs):
        assert command == build.BUILD_COMMAND
        assert kwargs["env"]["APPLE_SIGNING_IDENTITY"] == build.IDENTITY_KIND
        assert not set(build.TAURI_NOTARIZATION_VARIABLES) & set(kwargs["env"])
        return SimpleNamespace(stdout=io.StringIO(
            "Developer ID Application: Example Person (ABCDE12345)\n"), wait=lambda: build_status)
    monkeypatch.setattr(build.subprocess, "Popen", popen)


def test_original_notice_is_packaged(tmp_path):
    build = load_module()
    notice = tmp_path / "THIRD_PARTY_NOTICES.md"
    assert not build.notice_matches(tmp_path)
    notice.write_bytes((ROOT / "docs" / notice.name).read_bytes())
    assert build.notice_matches(tmp_path)
    notice.write_bytes(b"x" * notice.stat().st_size)
    assert not build.notice_matches(tmp_path)


def test_signed_build_redacts_output(monkeypatch, capsys):
    build = load_module()
    monkeypatch.setenv("APPLE_PASSWORD", "private")
    mock_pipeline(build, monkeypatch)
    assert build.main(["--execute"]) == 0
    output = capsys.readouterr()
    for private in ("Example Person", "ABCDE12345"):
        assert private not in output.out + output.err
    assert "signed build completed" in output.out


def test_build_or_notice_failure_never_claims_success(monkeypatch, capsys):
    build = load_module()
    for build_status, complete_notice, expected in [(7, True, 7), (0, False, 2)]:
        mock_pipeline(build, monkeypatch, build_status=build_status, complete_notice=complete_notice)
        assert build.main(["--execute"]) == expected
        assert "build completed" not in capsys.readouterr().out


@pytest.mark.skipif(sys.platform == 'win32', reason='POSIX self-bounded build-output child')
def test_failed_forwarding_drains_real_child_before_waiting(monkeypatch, tmp_path):
    build = load_module()
    real_popen = build.subprocess.Popen
    mock_pipeline(build, monkeypatch)
    children = []

    def popen(*args, **kwargs):
        # SIGALRM bounds the synthetic child even against the old deadlocking
        # wrapper. No saved PID, stock supplier, signing or Keychain operation.
        child = real_popen([sys.executable, '-c',
            "import signal,sys; signal.signal(signal.SIGALRM,signal.SIG_DFL); signal.alarm(8); print('SYNTHETIC-BUILD-OUTPUT',flush=True); "
            "sys.stdout.write('x' * (2 * 1024 * 1024)); sys.stdout.flush()"],
            stdout=build.subprocess.PIPE, stderr=build.subprocess.STDOUT, text=True)
        children.append(child)
        def wait():
            return child.wait(timeout=6)
        return SimpleNamespace(stdout=child.stdout, wait=wait)

    class BrokenDestination(io.StringIO):
        def write(self, text):
            if 'SYNTHETIC-BUILD-OUTPUT' in text:
                raise BrokenPipeError('synthetic downstream closure')
            return super().write(text)

    monkeypatch.setattr(build.subprocess, 'Popen', popen)
    monkeypatch.setattr(build.sys, 'stdout', BrokenDestination())
    results = []
    runner = threading.Thread(target=lambda: results.append(build.main(['--execute'])))
    runner.start()
    runner.join(timeout=4)
    drained = not runner.is_alive()
    # The child's own alarm releases a baseline failure without signaling any
    # discovered PID. Keep fixtures alive until both original owners finish.
    runner.join(timeout=10)
    assert not runner.is_alive(), 'self-bounded synthetic build did not finish'
    for child in children:
        child.wait(timeout=1)
        child.stdout.close()
    assert drained, 'forwarding failure stopped draining a live build pipe'
    assert results == [2]
    assert children[0].returncode == 0, 'build should finish before its safety alarm'
