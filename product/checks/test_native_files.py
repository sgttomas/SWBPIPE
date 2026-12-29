"""File Activity has to resolve each successful writable open on the named process."""
import os
from pathlib import Path
import signal
import subprocess
from threading import Event
from unittest.mock import MagicMock, Mock

import pytest

from product.checks import native_files as files
from product.checks import native_recording as recording


def events(path, call="open", flags=os.O_WRONLY):
    syscall = {"call": call, "start": "101", "return": "0x4", "errno": "0",
               "arg2": "0" if "at" in call else hex(flags), "arg3": hex(flags) if "at" in call else "0"}
    entry = {"syscall": call, "start": "101", "return": "4", "errno": "0x0", "file-mode": "Write Only",
             "type": "Create File Descriptor", "path": str(path)}
    return syscall, entry


@pytest.mark.parametrize("name", ["open", "open_nocancel", "openat", "openat_nocancel", "open_dprotected_np"])
@pytest.mark.parametrize("mode", [os.O_WRONLY, os.O_RDWR, os.O_CREAT, os.O_TRUNC])
def test_a_writable_open_alone_is_enough(tmp_path, name, mode):
    home = tmp_path / "home"
    home.mkdir()
    alias = home / "alias"
    alias.symlink_to(tmp_path, target_is_directory=True)
    call, entry = events(home / "allowed", name, mode)
    assert files.inspect([call], [entry], home) == [home / "allowed"]
    for outside in (tmp_path / "home-two/out", home / "../out", alias / "out"):
        with pytest.raises(ValueError, match="outside the test home"):
            files.inspect([call], [dict(entry, path=str(outside))], home)


def test_mismatched_events_wrong_targets_and_missing_paths_fail(tmp_path):
    call, entry = events(tmp_path / "allowed")
    for observed in ([], [entry, entry], [dict(entry, start="102")], [dict(entry, **{"return": "5"})],
                     [dict(entry, **{"file-mode": "Read Only"})]):
        with pytest.raises(ValueError, match="Incomplete"):
            files.inspect([call], observed, tmp_path)
    with pytest.raises(ValueError, match="Missing path"):
        files.inspect([call], [dict(entry, path="Unknown Path")], tmp_path)
    with pytest.raises(ValueError, match="Unmeasured"):
        files.inspect([dict(call, call="other_open")], [entry], tmp_path)
    for spawn in ["posix_spawn", "fork", "vfork", "execve"]:
        with pytest.raises(ValueError, match="Unexpected process"):
            files.inspect([call, dict(call, call=spawn)], [entry], tmp_path)
    worker = tmp_path / "worker"
    with pytest.raises(ValueError, match="did not load"):
        files.inspect([call, dict(call, call="execve")], [entry], tmp_path, worker=worker)
    device, record = events(Path("/dev/null"))
    assert files.inspect([device], [record], tmp_path) == []


def test_table_resolves_references_without_rounding_off_the_event_time(tmp_path):
    table = tmp_path / "trace.xml"
    table.write_text('''<table><schema><col><mnemonic>start</mnemonic></col>
        <col><mnemonic>process</mnemonic></col></schema>
        <row><time fmt="00.001">1000000</time><process id="5" fmt="test (501)"/></row>
        <row><time fmt="00.001">1000001</time><process ref="5"/></row></table>''')
    assert [row["start"] for row in files.rows(table, 501)] == ["1000000", "1000001"]
    with pytest.raises(ValueError, match="Unexpected process"):
        list(files.rows(table, 1))
    table.write_text("<table/>")
    with pytest.raises(ValueError, match="Empty"):
        list(files.rows(table, 501))


@pytest.mark.parametrize(("stop", "error"), [
    ("launch", KeyboardInterrupt), ("submitted", KeyboardInterrupt), ("repeat", KeyboardInterrupt),
    ("finishing", RuntimeError), ("normal exit", KeyboardInterrupt), ("unattributed", ValueError),
    ("timeout", subprocess.TimeoutExpired),
])
def test_recorder_finishes_before_cleanup(tmp_path, monkeypatch, stop, error):
    raw = tmp_path / "instruments-test.ktrace"
    observed = Event()
    process = MagicMock(pid=1234)
    process.poll.return_value = None
    process.__enter__.return_value = process
    imported = False

    def launch(*args, **options):
        raw.touch()
        if stop == "launch":
            signal.getsignal(signal.SIGTERM)(signal.SIGTERM, None)
        return process

    def holders(path, group=0):
        assert path == raw
        if group:
            observed.set()
            return [] if stop == "unattributed" else [process.pid]
        assert imported
        return []

    class Pool(recording.ThreadPoolExecutor):
        finished = None

        def submit(self, function, *args):
            self.finished = args[-1]
            job = super().submit(function, *args)
            assert observed.wait(2)
            if stop == "submitted":
                signal.getsignal(signal.SIGQUIT)(signal.SIGQUIT, None)
            return job

        def __exit__(self, *exc):
            # Why: A stranded observer would hang the test runner on a regression.
            stranded = self.finished is not None and not self.finished.is_set()
            if stranded:
                self.finished.set()
            super().__exit__(*exc)
            assert not stranded

    def wait(timeout=None):
        nonlocal imported
        if timeout == 30:
            if stop == "timeout":
                raise subprocess.TimeoutExpired("recorder", timeout)
            if stop in ("finishing", "normal exit", "unattributed", "repeat"):
                signal.raise_signal(signal.SIGINT)
        else:
            process.kill.assert_called_once_with()
        imported = True

    process.wait.side_effect = wait
    monkeypatch.setattr(recording, "user_temp", lambda: tmp_path)
    monkeypatch.setattr(recording, "holders", holders)
    monkeypatch.setattr(recording, "ThreadPoolExecutor", Pool)
    monkeypatch.setattr(subprocess, "Popen", launch)
    monkeypatch.setattr(os, "O_EVTONLY", os.O_RDONLY, raising=False)
    with files.handle_stops():
        signals = (signal.SIGINT, signal.SIGTERM, signal.SIGQUIT, signal.SIGHUP)
        original = [signal.getsignal(sig) for sig in signals]
        with pytest.raises(error) as caught:
            with recording.record(tmp_path / "test.trace", []):
                assert stop not in ("launch", "submitted")
                if stop == "repeat":
                    signal.raise_signal(signal.SIGINT)
                if stop != "normal exit":
                    raise RuntimeError("failed trial")
        assert [signal.getsignal(sig) for sig in signals] == original
    process.send_signal.assert_called_once_with(signal.SIGINT)
    assert imported
    if stop == "unattributed":
        assert str(raw) in str(caught.value) and raw.exists()
    else:
        assert not raw.exists()


@pytest.mark.parametrize("case", ["other", "owner", "lost", "brief", "linked", "replaced", "busy", "ours"])
def test_recorder_only_removes_its_own_unchanged_closed_file(tmp_path, monkeypatch, case):
    existing = tmp_path / "instruments-existing.ktrace"
    existing.touch()
    before = recording.recordings(tmp_path)
    assert before == {existing}
    (tmp_path / "instruments-alias.ktrace").symlink_to(existing)
    assert recording.recordings(tmp_path) == before
    raw = tmp_path / "instruments-new.ktrace"
    raw.touch()
    alias = tmp_path / "alias"
    if case == "linked":
        alias.hardlink_to(raw)
    if case == "owner":
        monkeypatch.setattr(os, "geteuid", lambda: raw.stat().st_uid + 1)
    monkeypatch.setattr(os, "O_EVTONLY", os.O_RDONLY, raising=False)
    finished = Event()
    if case == "brief":
        finished.set()
    checks = 0

    def holders(path, group=0):
        nonlocal checks
        assert path == raw
        if not group:
            if case == "busy":
                monkeypatch.setattr(recording, "time", Mock(monotonic=lambda: float("inf")))
                return [4321]
            return []
        checks += 1
        finished.set()
        if checks == 2 and case == "replaced":
            raw.rename(alias)
            raw.write_text("replacement")
        if case == "other" or (case == "lost" and checks == 2):
            return [4321]
        return [1234]

    monkeypatch.setattr(recording, "holders", holders)
    if case == "ours":
        recording.follow(1234, tmp_path, before, finished)
        assert not raw.exists()
    else:
        with pytest.raises(ValueError) as caught:
            recording.follow(1234, tmp_path, before, finished)
        assert str(raw) in str(caught.value) and raw.exists()
        if case == "replaced":
            assert raw.read_text() == "replacement"
    assert existing.exists() and (tmp_path / "instruments-alias.ktrace").is_symlink()
