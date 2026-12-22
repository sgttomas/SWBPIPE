"""Report hosted verification time from saved Actions data, outside the verdict."""
from datetime import datetime
import json
from pathlib import Path
from statistics import median
import sys


def seconds(start, end):
    first, last = (datetime.fromisoformat(value) for value in (start, end))
    if first.tzinfo is None or last.tzinfo is None or last < first:
        raise ValueError("invalid job timestamps")
    return (last - first).total_seconds()


def measure(run, jobs, comparison_log):
    """Use one complete attempt, including jobs that waited for a runner."""
    if run["event"] not in {"push", "pull_request", "merge_group"}:
        return {"excluded": run["event"]}
    if not jobs or any((j["run_id"], j["run_attempt"], j["head_sha"]) !=
                       (run["id"], run["run_attempt"], run["head_sha"]) for j in jobs):
        raise ValueError("missing jobs or mixed revisions or attempts")
    by_name = {j["name"]: j for j in jobs}
    if len(by_name) != len(jobs):
        raise ValueError("repeated job")
    if by_name["Product workspace"]["conclusion"] == "skipped":
        return {"excluded": "document route or incomplete workspace"}
    # Why: The same numerical job runs even when the selector has no work for it.
    chosen = "Checking numerical-comparison from product/runner/swbpipe-checks.json" in comparison_log
    if chosen == ("No numerical comparison selected for this change" in comparison_log):
        raise ValueError("missing or conflicting numerical selection")
    route = by_name.pop("Route and document checks")
    verdict = by_name.pop("harness")
    if not by_name or any(j["status"] != "completed" for j in jobs):
        raise ValueError("incomplete job times")
    planner, cases = "Workspace selection", "Case solving and window tests"
    duration = {j["name"]: 0 if j["name"] == cases and j["conclusion"] == "skipped" else
                seconds(j["started_at"], j["completed_at"]) for j in jobs}
    longest = max(duration[name] for name in by_name)
    if planner in by_name or cases in by_name:
        # Why: Only the second Mac waits for the plan. The primary builds alongside it.
        longest = max(longest, duration[planner] + duration[cases])
    active = duration[route["name"]] + longest + duration["harness"]
    elapsed = seconds(run["run_started_at"], verdict["completed_at"])
    if elapsed < active:
        raise ValueError("active path exceeds elapsed time")
    return {"numerical": chosen, "active": active, "elapsed": elapsed, "wait": elapsed - active,
            "job_seconds": sum(duration.values()), "decision": active > (75 if chosen else 30) * 60}


def report(directories):
    rows = []
    seen = set()
    for folder in directories:
        run = json.loads((folder / "run.json").read_bytes())
        key = (run["id"], run["run_attempt"])
        if key in seen:
            raise ValueError("repeated attempt")
        seen.add(key)
        row = {"run": key[0], "attempt": key[1], "head": run["head_sha"],
               "started": run["run_started_at"], "outcome": run["conclusion"]}
        try:
            data = json.loads((folder / "jobs.json").read_bytes())
            jobs = data["jobs"]
            if len(jobs) != data["total_count"]:
                raise ValueError("incomplete jobs page")
            comparison = next((j for j in jobs if j["name"] in {
                "Numerical change and independent references (comparison)",
                "Numerical change and independent references"}), None)
            log = folder / (str(comparison["id"]) + ".log") if comparison else None
            row.update(measure(run, jobs, log.read_text() if log and log.is_file() else ""))
        except (ValueError, KeyError, TypeError, OSError) as exc:
            row["unmeasured"] = str(exc)
        rows.append(row)
    summary = []
    for chosen in (False, True):
        sample = [r for r in rows if r.get("numerical") is chosen and r["outcome"] == "success"]
        if sample:
            summary.append({"numerical": chosen, "attempts": len(sample), "target_minutes": 60 if chosen else 20,
                            "median_active_minutes": median(r["active"] for r in sample) / 60})
    dates = [r["started"] for r in rows if r["started"]]
    return {"first": min(dates, default=None), "last": max(dates, default=None), "attempts": rows, "medians": summary}


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("Supply directories containing a run, its jobs and the numerical comparison log.")
    print(json.dumps(report(map(Path, sys.argv[1:])), indent=2))
