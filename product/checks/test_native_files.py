"""File Activity has to resolve each successful writable open on the named process."""
import os
from pathlib import Path

import pytest

from product.checks import native_files as files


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
