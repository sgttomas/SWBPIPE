"""Join independent caller, entry and serializer observations per process and thread."""

from collections import defaultdict, deque
import json
from pathlib import Path
import re

from .sources import exact, frozen, verify_sources


def _read(path):
    queues = defaultdict(deque)
    if path.exists():
        with path.open("rb") as stream:
            for line in stream:
                event = json.loads(line)
                queues[(event["test"], event.pop("thread"))].append(event)
    return queues


def _thread(test, callers, entries, typed):
    def take(events, event):
        if not events:
            raise ValueError(f"{test} missing {event}")
        item = events.popleft()
        if item["mode"] != call["mode"] or (events is entries and item["entry"] != event):
            raise ValueError(f"{test} expected {event} in {call['mode']}")
        return item

    while callers:
        call = callers.popleft()
        entry = call["entry"]
        outcome = take(callers, "outcome")["outcome"]
        first = take(entries, entry)
        if exact(first["input"]) != exact(call["input"]):
            raise ValueError(f"{test} substituted {entry} input")
        request = None
        if "error" in outcome and outcome["error"] != "SOURCE_BLOCKS_FINALIZATION_FAILED":
            # Each such error was exercised twice at the original entry.
            if entry != "value" or not outcome["error"] or exact(take(entries, "value")) != exact(first):
                raise ValueError(f"{test} refusal replay mismatch")
        else:
            # The common captured entry receives the result of the value
            # parse or the typed input itself. Some tests call it directly.
            if entry in ("typed", "value"):
                request = take(entries, "captured")["input"]
            else:
                request = first["input"]
            if entry != "value" and exact(request) != exact(call["input"]):
                raise ValueError(f"{test} changed typed input")
            once = first if entry == "once" else take(entries, "once")
            for attempt in range(2):
                record = take(typed, "typed")
                if (exact(once["input"]) != exact(request) or exact(record["request"]) != exact(request)
                        or re.sub(r"-[a-f0-9]{16}$", "", record["binary"]) != call["binary"]
                        or record["python"] != call["python"]):
                    raise ValueError(f"{test} serializer disagrees with entry")
                # A fallback republishes the same captured call internally.
                if entry == "once" or attempt or not entries or entries[0]["entry"] != "republication":
                    break
                if exact(take(entries, "republication")["input"]) != exact(request):
                    raise ValueError(f"{test} republication input changed")
                once = take(entries, "once")
                call["republication"] = True

        yield {**call, "request": request, "outcome": outcome}
    if entries or typed:
        raise ValueError(f"{test} extra entry or serializer record without a caller")


def reconcile(checkout: Path, logs: Path):
    """Return one row per original attempt, independent of test scheduling."""
    bases = {path.with_suffix("") for path in logs.rglob("*") if path.suffix in (".caller", ".raw", ".typed")}
    attempts = []
    for base in sorted(bases):
        callers, raw, typed = (_read(base.with_suffix(s)) for s in (".caller", ".raw", ".typed"))
        for test in callers.keys() | raw.keys() | typed.keys():
            for row in _thread(test, callers[test], raw[test], typed[test]):
                path, line = row["site"].rsplit(":", 1)
                if Path(path).is_absolute():
                    row["site"] = f"{Path(path).resolve().relative_to(checkout.resolve())}:{line}"
                attempts.append(row)
    return sorted(attempts, key=exact)


def inventory(checkout: Path, logs: Path) -> list[dict]:
    attempts = reconcile(checkout, logs)
    verify_sources(attempts, frozen(checkout))
    return attempts
