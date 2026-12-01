"""Measures the size of the full reference system's result; asserts nothing (DEL-09-01).

It measures the length in bytes of the compact mechanics envelope, the bytes the desktop compares with its 64 MiB
limit, and attributes each byte once, by case or combination and by table family ("What is measured" below). It is
a helper of tests/test_reference_system_full.py and a command, not a test: pytest does not collect it (no test_
prefix), and it checks nothing.

Shared by the test and by a person who wants the measurement without pytest:

    python3 tests/reference_system_full_measure.py <runner> <out-dir> [sparse_interactive|dense_scrutiny ...]

writes, per solver mode, the mechanics envelope as compact JSON (`<mode>.envelope.json`) and the size breakdown
(`<mode>.sizes.json`), and prints the breakdown. The runner's reply (`<mode>.runner.json`, pretty-printed, about
1.5 GB for this result) is written first and removed once its envelope is compacted.

**What is measured.** The desktop holds a solve's result as the bytes of `serde_json::to_string` of the mechanics
envelope (`apps/desktop/src-tauri/src/lib.rs` `solve_preview_mechanics_with_mode`) and refuses it to the web view above
64 MiB by the length of those bytes (`solve_jobs.rs` `MAX_DISPLAYABLE_RESULT_BYTES`, LIM-010). The runner prints the
same envelope inside its reply with `serde_json::to_string_pretty`. Pretty and compact `serde_json` differ only in the
whitespace outside strings (indentation, newlines and the space after a key's colon): number and string spellings are
the same. `compact_envelope` removes that whitespace from the reply's `payload.mechanics_envelope` member, so the
compact bytes it returns are the producer's own, and their length is the size the desktop compares with its limit. The
reply is read a line at a time and never loaded whole.

The breakdown attributes every byte of that compact envelope once: each `results[]` row (with the comma that follows
it) to its basis (`basis_ref.ref_id`: a load case or a combination) and its table family (`kind`); each element of
the `contract_evidence` arrays that name a case to that case; and every other byte to its top-level member.
"""
from __future__ import annotations

import json
import os
import re
from pathlib import Path
import subprocess
import sys
import time

DECODER = json.JSONDecoder()
WATCH_RSS_BYTES = 8 << 30  # the host rule for a runner started outside pytest
WATCH_SECONDS = 300
MODES = ("sparse_interactive", "dense_scrutiny")


def runner_request(model):
    """The fixture test's request (tests/test_reference_system_fixture.py), naming every load case of `model`."""
    return {
        "request_id": "reference-system-full",
        "operation": "solve",
        "operation_ref": {"ref_type": "api_operation", "ref_id": "solve"},
        "project_ref": {"ref_type": "project", "ref_id": model["project"]["id"]},
        "model_ref": {"ref_type": "model", "ref_id": "reference-system-full"},
        "unit_system_ref": {"ref_type": "unit_system", "ref_id": "invented-si"},
        "load_basis_refs": [{"ref_type": "load_case", "ref_id": case["id"]} for case in model["load_cases"]],
        "input_manifest_ref": {"ref_type": "audit_manifest", "ref_id": "reference-system-full"},
        "requested_outputs": ["result_envelope", "audit_manifest", "diagnostics"],
        "privacy": {"local_only": True, "telemetry_allowed": False, "private_payload_redacted": True,
                    "classification": "public_metadata"},
        "provenance": {"source_name": "invented reference-system full document",
                       "source_location": "fixtures/reference_system/generate_reference_system.py --full-system",
                       "source_license": "project invented", "contributor": "OpenPipeStress",
                       "contributor_certification": "invented non-engineering example",
                       "redistribution_status": "invented_non_engineering_example", "review_status": "pending"},
        "professional_boundary": {"human_review_required": True, "software_makes_compliance_claim": False,
                                  "software_makes_certification_claim": False,
                                  "software_makes_sealing_claim": False, "software_makes_approval_claim": False,
                                  "software_makes_authentication_claim": False},
        "tbd_decisions": {"final_cli_command_syntax": "SETTLED_DEC_065", "package_scripts": "SETTLED_DEC_065",
                          "process_invocation": "SETTLED_DEC_065", "network_access": "SETTLED_DEC_065",
                          "filesystem_mutation_policy": "SETTLED_DEC_065", "ci_provider": "TBD",
                          "release_matrix": "TBD", "public_transport_protocol": "TBD",
                          "external_adapter_formats": "TBD", "physical_project_container": "TBD"},
    }


def _rss_bytes(pid):
    out = subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], capture_output=True, text=True, check=False).stdout
    return int(out.strip() or 0) * 1024


def solve(runner, model, mode, reply_path, watch=False):
    """Run `runner solve` on `model` in `mode`, its reply written to `reply_path`. With `watch`, the process is
    watched by its own pid and stopped above WATCH_RSS_BYTES resident or WATCH_SECONDS (the host rule for a runner
    started outside pytest). Returns (exit code, peak resident bytes observed, seconds)."""
    body = json.dumps({"request": runner_request(model), "solve": {"preview_model": {"model": model, "materials": []}}})
    started = time.monotonic()
    with open(reply_path, "wb") as reply:
        process = subprocess.Popen([runner, "solve", "--explicit-local-private-intent", "--solver-mode", mode,
                                    "--input", "-"], stdin=subprocess.PIPE, stdout=reply, stderr=subprocess.PIPE)
        process.stdin.write(body.encode("utf-8"))
        process.stdin.close()
        peak = 0
        while process.poll() is None:
            if watch:
                peak = max(peak, _rss_bytes(process.pid))
                if peak > WATCH_RSS_BYTES or time.monotonic() - started > WATCH_SECONDS:
                    process.kill()
                    process.wait()
                    raise RuntimeError(f"{mode}: runner stopped by the watch (peak {peak} B, "
                                       f"{time.monotonic() - started:.0f} s)")
            time.sleep(0.2)
        stderr = process.stderr.read().decode("utf-8", "replace")
    if process.returncode != 0 and stderr:
        sys.stderr.write(stderr)
    return process.returncode, peak, time.monotonic() - started


def _strip_line(line):
    """One line of serde_json pretty output, compact: no indentation, and no space after a key's colon. A line holds at
    most one key, which then opens it."""
    text = line.lstrip(" ").rstrip("\n")
    if text.startswith('"'):
        _, end = DECODER.raw_decode(text)  # the key string
        if text[end:end + 2] == ": ":
            text = text[:end] + ":" + text[end + 2:]
    return text


def compact_envelope(reply_path, envelope_path):
    """Write the reply's `payload.mechanics_envelope` as compact JSON bytes to `envelope_path`; return their length.

    The envelope member opens on a line `"mechanics_envelope": {` at some indentation and closes on the first later line
    at that indentation that is `}` or `},`."""
    opener = '"mechanics_envelope": {'
    depth_indent = None
    size = 0
    with open(reply_path, encoding="utf-8") as reply, open(envelope_path, "w", encoding="utf-8", newline="") as out:
        for line in reply:
            if depth_indent is None:
                stripped = line.lstrip(" ")
                if stripped.rstrip("\n") == opener:
                    depth_indent = len(line) - len(stripped)
                    out.write("{")
                    size += 1
                continue
            stripped = line.lstrip(" ")
            if len(line) - len(stripped) == depth_indent and stripped.rstrip("\n") in ("}", "},"):
                out.write("}")
                size += 1
                break
            text = _strip_line(line)
            out.write(text)
            size += len(text.encode("utf-8"))
        else:
            raise ValueError("the reply holds no complete mechanics_envelope member")
    return size


def reply_redaction(reply_path):
    """The runner's control summary of its reply (`summary`, after `payload`): redacted and omitted counts are zero
    when the envelope is the producer's whole."""
    with open(reply_path, "rb") as reply:
        reply.seek(max(0, os.path.getsize(reply_path) - 4096))
        tail = reply.read().decode("utf-8", "replace")
    found = {}
    for key in ("blocked", "redacted_count", "omitted_count"):
        match = re.search(rf'"{key}": (\w+)', tail)
        found[key] = match.group(1) if match else None
    return found


def _members(text, start):
    """{key: (value start, value end)} of the JSON object at text[start] (compact JSON)."""
    assert text[start] == "{"
    members, i = {}, start + 1
    if text[i] == "}":
        return members, i + 1
    while True:
        key, i = DECODER.raw_decode(text, i)
        assert text[i] == ":", i
        _, end = DECODER.raw_decode(text, i + 1)
        members[key] = (i + 1, end)
        i = end
        if text[i] == "}":
            return members, i + 1
        assert text[i] == ",", i
        i += 1


def _elements(text, start):
    """[(start, end)] of the elements of the JSON array at text[start] (compact JSON)."""
    assert text[start] == "["
    spans, i = [], start + 1
    if text[i] == "]":
        return spans
    while True:
        _, end = DECODER.raw_decode(text, i)
        spans.append((i, end))
        i = end
        if text[i] == "]":
            return spans
        assert text[i] == ",", i
        i += 1


CASE_KEYS = ("load_case_id", "case_id", "basis_ref", "combination_id", "id")


def _case_of(value):
    for key in CASE_KEYS:
        found = value.get(key) if isinstance(value, dict) else None
        if isinstance(found, dict):
            found = found.get("ref_id")
        if isinstance(found, str) and (found.startswith("load:") or found.startswith("combination:")):
            return found
    return None


def breakdown(envelope_text):
    """The compact envelope's bytes, attributed once each (the module docstring)."""
    nbytes = lambda a, b: len(envelope_text[a:b].encode("utf-8"))  # noqa: E731 (offsets are characters)
    members, end = _members(envelope_text, 0)
    assert end == len(envelope_text)
    by_basis, by_kind, by_basis_kind = {}, {}, {}
    rows = _elements(envelope_text, members["results"][0])
    for index, (a, b) in enumerate(rows):
        row = json.loads(envelope_text[a:b])
        size = nbytes(a, b) + (1 if index + 1 < len(rows) else 0)  # the comma that follows it
        basis = (row.get("basis_ref") or {}).get("ref_id") or "(no basis)"
        by_basis[basis] = by_basis.get(basis, 0) + size
        by_kind[row["kind"]] = by_kind.get(row["kind"], 0) + size
        key = f"{basis} | {row['kind']}"
        by_basis_kind[key] = by_basis_kind.get(key, 0) + size
    evidence = {}
    evidence_case = {}
    if "contract_evidence" in members:
        ev_members, _ = _members(envelope_text, members["contract_evidence"][0])
        for key, (a, b) in ev_members.items():
            evidence[key] = nbytes(a, b)
            if envelope_text[a] == "[":
                spans = _elements(envelope_text, a)
                for index, (x, y) in enumerate(spans):
                    case = _case_of(json.loads(envelope_text[x:y]))
                    if case:
                        size = nbytes(x, y) + (1 if index + 1 < len(spans) else 0)
                        evidence_case[case] = evidence_case.get(case, 0) + size
    top = {key: nbytes(a, b) for key, (a, b) in members.items()}
    return {"total_bytes": len(envelope_text.encode("utf-8")), "result_rows": len(rows), "top_level_member_bytes": top,
            "results_bytes_by_basis": by_basis, "results_bytes_by_kind": by_kind,
            "results_bytes_by_basis_and_kind": by_basis_kind,
            "contract_evidence_member_bytes": evidence, "contract_evidence_case_element_bytes": evidence_case}


def main(argv):
    runner, out_dir, *modes = argv
    out = Path(out_dir)
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fixtures" / "reference_system"))
    import generate_reference_system as generator  # noqa: E402
    model = generator.full_system_document("all")
    (out / "full_system.json").write_text(generator.dumps(model), encoding="utf-8")
    for mode in modes or MODES:
        reply = out / f"{mode}.runner.json"
        code, peak, seconds = solve(runner, model, mode, reply, watch=True)
        size = compact_envelope(reply, out / f"{mode}.envelope.json")
        reply_bytes = os.path.getsize(reply)
        redaction = reply_redaction(reply)
        reply.unlink()  # the pretty reply is large (about 1.5 GB here) and fully represented by the compact envelope
        sizes = breakdown((out / f"{mode}.envelope.json").read_text(encoding="utf-8"))
        sizes.update({"mode": mode, "runner_exit": code, "peak_rss_bytes": peak, "seconds": round(seconds, 1),
                      "reply_bytes": reply_bytes, "reply_redaction": redaction})
        assert sizes["total_bytes"] == size
        (out / f"{mode}.sizes.json").write_text(json.dumps(sizes, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(mode, code, peak, round(seconds, 1), size)


if __name__ == "__main__":
    main(sys.argv[1:])
