"""Estimate verification costs from completed attempts, independently of the verdict."""
import json
from math import isfinite
import os
from statistics import median
import tempfile
import time
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

from . import timing


API = "https://api.github.com/repos/sgttomas/SWBPIPE/actions/"
COMPARISON = "Numerical change and independent references (comparison)"
NUMERICAL_SKIPPED = "Numerical change and independent references (${{ matrix.part }})"


class LogRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        # Why: Actions sends a signed URL for logs. Never pass the API credential to that host.
        url = urlsplit(newurl)
        if (req.full_url.endswith("/logs") and url.scheme == "https" and url.hostname
                and url.hostname.endswith((".blob.core.windows.net", ".actions.githubusercontent.com",
                                           ".githubusercontent.com"))):
            return Request(newurl)
        raise ValueError("Unexpected Actions redirect")


def fetch(path):
    token = os.environ.get("GH_TOKEN")
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "swbpipe-local-checks"}
    if token:
        headers["Authorization"] = "Bearer " + token
    with build_opener(LogRedirect()).open(Request(API + path, headers=headers), timeout=15) as response:
        if path.endswith("/logs"):
            return "".join(line.decode(errors="replace") for line in response
                           if b"Checking numerical-comparison from" in line or b"No numerical comparison" in line)
        return json.load(response)


def collect(read=fetch):
    runs = read("workflows/governance-harness.yml/runs?event=pull_request&status=completed&per_page=12")
    rows = []
    for latest in runs["workflow_runs"]:
        rid = int(latest["id"])
        for number in range(1, int(latest["run_attempt"]) + 1):
            url = f"runs/{rid}/attempts/{number}"
            row = {"run": rid, "attempt": number}
            try:
                run = latest if number == latest["run_attempt"] else read(url)
                if (run["id"], run["run_attempt"], run["event"]) != (rid, number, "pull_request"):
                    raise ValueError("Wrong attempt")
                row.update(head=run["head_sha"], started=run["run_started_at"], outcome=run["conclusion"])
                data = read(url + "/jobs?per_page=100")
                jobs = data["jobs"]
                if len(jobs) != data["total_count"]:
                    raise ValueError("Truncated job listing")
                comparison = [j for j in jobs if j["name"] == COMPARISON]
                if len(comparison) == 1:
                    log = read(f"jobs/{int(comparison[0]['id'])}/logs")
                elif [j for j in jobs if j["name"] == NUMERICAL_SKIPPED and j.get("conclusion") == "skipped"]:
                    log = ""
                else:
                    raise ValueError("Missing numerical comparison job")
                row.update(timing.measure(run, jobs, log))
                row["older_gate"] = any(j["name"].startswith("Changed-code assurance") for j in jobs)
            except (OSError, KeyError, ValueError, TypeError) as exc:
                row["unmeasured"] = type(exc).__name__
            rows.append(row)
    return rows


def saved(directory):
    folders = sorted(p.parent for p in directory.glob("*/run.json"))
    if not folders:
        raise ValueError("Expected attempt directories containing run.json under --history.")
    rows = timing.report(folders)["attempts"]
    for folder, row in zip(folders, rows, strict=True):
        if "active" in row:
            jobs = json.loads((folder / "jobs.json").read_bytes())["jobs"]
            row["older_gate"] = any(j["name"].startswith("Changed-code assurance") for j in jobs)
    return rows


def valid_row(row):
    if not isinstance(row, dict) or not all(type(row.get(k)) is int for k in ("run", "attempt")):
        return False
    if "unmeasured" in row or "excluded" in row:
        return "numerical" not in row
    return (all(type(row.get(k)) is bool for k in ("numerical", "decision", "older_gate"))
            and all(isinstance(row.get(k), str) for k in ("outcome", "started"))
            and all(type(row.get(k)) in (int, float) and isfinite(row[k]) and row[k] >= 0
                    for k in ("active", "wait")))


def history(directory, refresh):
    cache = directory / "times.json"
    if not refresh and os.environ.get("SWBPIPE_REFRESH_TIMES") == "1" and (
            not cache.exists() or time.time() - cache.stat().st_mtime >= 86400):
        try:
            return history(directory, True)
        except (OSError, ValueError, KeyError, TypeError) as exc:
            print(f"Timing refresh unavailable ({type(exc).__name__}). Using prior observations if available.")
    if refresh:
        rows = collect()
        if not any("active" in r for r in rows):
            raise ValueError("No measurable attempts. Check read access and log availability.")
        with tempfile.NamedTemporaryFile("w", dir=directory, delete=False) as output:
            json.dump(rows, output)
        os.replace(output.name, cache)
        return rows
    if cache.is_file():
        try:
            rows = json.loads(cache.read_bytes())
            if not isinstance(rows, list) or not all(valid_row(row) for row in rows):
                raise ValueError("Invalid cost summary")
            updated = time.strftime("%Y-%m-%d", time.gmtime(cache.stat().st_mtime))
        except (OSError, ValueError, OverflowError, RecursionError):
            print("Cached timing summary unavailable. Use costs --refresh to replace it.")
            return []
        print(f"Cached Actions sample updated {updated} UTC.")
        return rows
    return []


def describe(rows, numerical):
    cohort = [r for r in rows if r.get("numerical") is numerical]
    successes = [r for r in cohort if r.get("outcome") == "success" and not r.get("older_gate")]
    target, decision = (60, 75) if numerical else (20, 30)
    print(f"Hosted cost {'with' if numerical else 'without'} numerical work: "
          f"{target} min median target, owner decision above {decision} active min.")
    if successes:
        active = median(r["active"] for r in successes) / 60
        wait = median(r["wait"] for r in successes) / 60
        times = [r["started"][:10] for r in successes]
        print(f"Historical estimate: {active:.1f} active min, {wait:.1f} waiting min "
              f"({len(successes)} successes, {min(times)} to {max(times)}).")
    else:
        print("No measured estimate for this selection. Use --refresh or --history.")
    for r in cohort:
        if not r.get("older_gate") and (r["decision"] or r["outcome"] != "success"):
            note = " — owner decision due" if r["decision"] else ""
            print(f"  {r['run']}/{r['attempt']} {r['outcome']}: {r['active']/60:.1f} active, "
                  f"{r['wait']/60:.1f} waiting min{note}")
    if rows:
        print(f"History: {len(rows)} attempts, {sum('unmeasured' in r for r in rows)} unmeasured, "
              f"{sum('excluded' in r for r in rows)} excluded, {sum(bool(r.get('older_gate')) for r in rows)} "
              "from the previous gate.")
