import json
import os
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

import pytest

from software_workflow_common import contained_path, matches
from compare_structured import flatten
from validate_change_scope import contained
from select_affected_checks import select_checks


def test_containment_and_globs(tmp_path: Path) -> None:
    assert contained_path(tmp_path, "src/a.ts") == tmp_path / "src/a.ts"
    assert matches("src/a.ts", ["src/**/*.ts", "src/*.ts"])
    assert contained("src/a.ts", "src")
    assert not contained("scripts/a.ts", "src")


def test_specific_document_rules_exclude_overlapping_source_rules():
    profile = {
        'checks': {'source': {}, 'documents': {}},
        'path_rules': [
            {'paths': ['tools/**'], 'exclude_paths': ['tools/*.md'], 'checks': ['source']},
            {'paths': ['tools/*.md'], 'checks': ['documents']},
        ],
    }
    assert select_checks(profile, ['tools/a/README.md'])['checks'] == ['documents']
    assert select_checks(profile, ['tools/a/check.py'])['checks'] == ['source']


def test_flatten_structured_values() -> None:
    assert flatten({"a": [1, {"b": 2}]}) == {"$.a[0]": 1, "$.a[1].b": 2}


def test_change_scope_includes_untracked_files(tmp_path: Path) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / "allowed").mkdir()
    (tmp_path / "allowed" / "tracked.txt").write_text("tracked\n", encoding="utf-8")
    subprocess.run(["git", "-C", str(tmp_path), "add", "allowed/tracked.txt"], check=True)
    subprocess.run(
        [
            "git", "-C", str(tmp_path), "-c", "user.name=Test", "-c",
            "user.email=test@example.com", "commit", "-qm", "base"
        ],
        check=True,
    )
    (tmp_path / "outside.txt").write_text("untracked\n", encoding="utf-8")
    script = Path(__file__).with_name("validate_change_scope.py")
    completed = subprocess.run(
        [sys.executable, str(script), str(tmp_path), "--allowed", "allowed"],
        text=True,
        capture_output=True,
        check=False,
    )
    assert completed.returncode == 1
    report = json.loads(completed.stdout)
    assert "outside.txt" in report["paths"]
    assert report["violations"] == ["outside.txt"]


def test_registered_checks_timeout_and_contain_output(tmp_path: Path) -> None:
    profile = tmp_path / "software-workflow.json"
    profile.write_text(
        json.dumps({
            "schema": "chirality-software-workflow/v1",
            "project_root": ".",
            "workspace_root": ".",
            "checks": {
                "slow": {
                    "cwd": ".",
                    "command": [sys.executable, "-c", "import time; time.sleep(1)"],
                    "timeout_seconds": 0.01,
                }
            },
        }),
        encoding="utf-8",
    )
    script = Path(__file__).with_name("run_registered_checks.py")
    result = subprocess.run(
        [sys.executable, str(script), str(profile), "--check", "slow", "--output", "evidence.json"],
        text=True,
        capture_output=True,
        check=False,
    )
    assert result.returncode == 1
    report = json.loads((tmp_path / "evidence.json").read_text(encoding="utf-8"))
    assert report["results"][0]["exit_code"] == 124

    outside_path = tmp_path.parent / f"{tmp_path.name}-outside.json"
    outside = subprocess.run(
        [sys.executable, str(script), str(profile), "--check", "slow", "--output", str(outside_path)],
        text=True,
        capture_output=True,
        check=False,
    )
    assert outside.returncode != 0
    assert not outside_path.exists()


# HTTPServer calls getfqdn before listen, which can consume the entire
# readiness deadline. These lifecycle checks require only numeric loopback.
LOOPBACK_SERVER = """
import sys
from http.server import SimpleHTTPRequestHandler
from socketserver import TCPServer
from unittest.mock import patch

with patch("socket.getfqdn", side_effect=AssertionError("unexpected hostname lookup")):
    with TCPServer(("127.0.0.1", int(sys.argv[1])), SimpleHTTPRequestHandler) as server:
        server.serve_forever()
"""


def service_diagnostic(result: dict) -> str:
    service = result.get("service", {})
    return (
        f"check exit={result['exit_code']} service={service.get('status')} "
        f"service exit={service.get('exit_code')} stopped={service.get('stopped_after_run')} "
        f"error={result['stderr'][-500:]} server error={service.get('stderr_tail', '')[-500:]}"
    )


def test_registered_check_owns_service_lifecycle(tmp_path: Path) -> None:
    (tmp_path / "index.html").write_bytes(b"ready")
    profile = tmp_path / "software-workflow.json"
    profile.write_text(
        json.dumps({
            "schema": "chirality-software-workflow/v1",
            "project_root": ".",
            "workspace_root": ".",
            "checks": {
                "self-contained": {
                    "cwd": ".",
                    "command": [
                        sys.executable,
                        "-c",
                        "import os, urllib.request, sys; "
                        "sys.exit(urllib.request.urlopen(os.environ['TEST_URL']).read() != b'ready')",
                    ],
                    "service": {
                        "command": [sys.executable, "-I", "-c", LOOPBACK_SERVER, "{port}"],
                        "ready_url": "http://127.0.0.1:{port}",
                        "check_env": {"TEST_URL": "http://127.0.0.1:{port}"},
                        "startup_timeout_seconds": 5,
                    },
                }
            },
        }),
        encoding="utf-8",
    )
    script = Path(__file__).with_name("run_registered_checks.py")
    completed = subprocess.run(
        [sys.executable, str(script), str(profile), "--check", "self-contained", "--output", "evidence.json"],
        text=True,
        env={**os.environ, "no_proxy": "127.0.0.1"},
        capture_output=True,
        check=False,
    )
    report = json.loads((tmp_path / "evidence.json").read_text(encoding="utf-8"))
    result = report["results"][0]
    assert completed.returncode == 0, service_diagnostic(result)
    assert result["exit_code"] == 0, service_diagnostic(result)
    assert result["status"] == "PASS"
    assert result["service"]["status"] == "READY"
    assert result["service"]["stopped_after_run"] is True
    assert str(tmp_path) not in json.dumps(report)
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.settimeout(0.5)
        assert probe.connect_ex(("127.0.0.1", result["service"]["port"])) != 0


def test_registered_check_stops_service_after_check_failure(tmp_path: Path) -> None:
    profile = tmp_path / "software-workflow.json"
    profile.write_text(
        json.dumps({
            "schema": "chirality-software-workflow/v1",
            "project_root": ".",
            "workspace_root": ".",
            "checks": {
                "failing": {
                    "cwd": ".",
                    "command": [sys.executable, "-c", "raise SystemExit(7)"],
                    "service": {
                        "command": [sys.executable, "-I", "-c", LOOPBACK_SERVER, "{port}"],
                        "ready_url": "http://127.0.0.1:{port}",
                        "startup_timeout_seconds": 5,
                    },
                }
            },
        }),
        encoding="utf-8",
    )
    script = Path(__file__).with_name("run_registered_checks.py")
    completed = subprocess.run(
        [sys.executable, str(script), str(profile), "--check", "failing", "--output", "evidence.json"],
        text=True,
        env={**os.environ, "no_proxy": "127.0.0.1"},
        capture_output=True,
        check=False,
    )
    report = json.loads((tmp_path / "evidence.json").read_text(encoding="utf-8"))
    result = report["results"][0]
    assert completed.returncode == 1, service_diagnostic(result)
    assert result["exit_code"] == 7, service_diagnostic(result)
    assert result["service"]["status"] == "READY"
    assert result["service"]["stopped_after_run"] is True
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.settimeout(0.5)
        assert probe.connect_ex(("127.0.0.1", result["service"]["port"])) != 0


def test_registered_defaults_include_safety_and_leave_full_run_explicit(tmp_path):
    profile = tmp_path / "software-workflow.json"
    output = tmp_path / "observed.json"
    data = {
        "schema": "chirality-software-workflow/v1",
        "checks": {name: {"command": [sys.executable, "-c", f"print('{name}')"]}
                   for name in ("safety", "focus", "full")},
        "default_checks": ["safety", "focus"], "always_checks": ["safety"],
    }
    cli = [sys.executable, str(Path(__file__).with_name("run_registered_checks.py")), str(profile),
           "--output", str(output)]
    for defaults, options, expected in [
        (["safety", "focus"], [], ["safety", "focus"]),
        (["safety", "focus"], ["--check", "full"], ["full"]),
        (["focus"], [], None), ([], ["--check", "full"], None), ([], [], None), (["safety", "unknown"], [], None),
    ]:
        profile.write_text(json.dumps(dict(data, default_checks=defaults)))
        output.unlink(missing_ok=True)
        result = subprocess.run(cli + options, capture_output=True)
        if expected is None:
            assert result.returncode and not output.exists()
        else:
            assert result.returncode == 0
            assert [r["id"] for r in json.loads(output.read_text())["results"]] == expected


@pytest.mark.parametrize("stop", [signal.SIGTERM, signal.SIGHUP])
def test_registered_check_stops_when_supervisor_or_terminal_exits(tmp_path, stop):
    marker = tmp_path / "ready"
    profile = tmp_path / "software-workflow.json"
    check = ("import os, pathlib, time; pathlib.Path('ready').write_text(str(os.getpid())); "
             "time.sleep(15)")
    profile.write_text(json.dumps({"schema": "chirality-software-workflow/v1",
                                   "checks": {"trial": {"command": [sys.executable, "-c", check]}}}))
    script = Path(__file__).with_name("run_registered_checks.py")
    # Why: Exercise a foreground runner even if the test suite itself was started under nohup.
    foreground = ("import os, signal, sys; signal.signal(signal.SIGHUP, signal.SIG_DFL); "
                  "os.execv(sys.executable, [sys.executable, *sys.argv[1:]])")
    runner = subprocess.Popen([sys.executable, "-c", foreground, str(script), str(profile), "--output", "result.json"],
                              cwd=tmp_path, start_new_session=True)
    try:
        deadline = time.monotonic() + 10
        while not marker.exists() or not marker.read_text():
            assert runner.poll() is None and time.monotonic() < deadline
            time.sleep(0.03)
        pid = int(marker.read_text())
        os.killpg(runner.pid, stop)
        assert runner.wait(timeout=10) == 130
        with pytest.raises(ProcessLookupError):
            os.kill(pid, 0)
        assert not (tmp_path / "result.json").exists()
    finally:
        if runner.poll() is None:
            runner.terminate()
            runner.wait(timeout=10)
