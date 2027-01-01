"""Report hosted verification time from saved Actions data, outside the verdict."""
from datetime import datetime
import json
from pathlib import Path
from statistics import median
import sys


READER_PLAN = "Reader and numerical selection"
DECL_SKIPPED = "Declared readers (${{ matrix.part }})"
NUM_SKIPPED = "Numerical change and independent references (${{ matrix.part }})"
NO_NUMERICAL = "Confirm no numerical comparison selected"
EMPTY_DECLARATIONS = tuple(f"Confirm empty declaration part {p}" for p in ("native", "reference", "window", "panels"))


def _step_ok(job, name):
    return any(isinstance(s, dict) and s.get("name") == name and s.get("conclusion") == "success"
               for s in job.get("steps") or ())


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
    route = by_name.get("Route and document checks", {})
    if _step_ok(route, "Confirm no product inputs changed"):
        executed = {"Route and document checks", "Safety scans and Python syntax", "harness"}
        skipped = {"Product workspace", "Workspace selection", "Case solving and window tests", READER_PLAN,
                   "External readers, generators and check regressions", "Native build and window assets",
                   DECL_SKIPPED, NUM_SKIPPED}
        if (set(by_name) != executed | skipped or comparison_log
                or any(j["status"] != "completed" or j["conclusion"] != (
                    "skipped" if j["name"] in skipped else "success") for j in jobs)):
            raise ValueError("incomplete document verification")
        active = sum(seconds(by_name[key]["started_at"], by_name[key]["completed_at"]) for key in executed)
        elapsed = seconds(run["run_started_at"], by_name["harness"]["completed_at"])
        if active > elapsed:
            raise ValueError("active path exceeds elapsed time")
        return {"excluded": "documents without product consumers", "active": active, "elapsed": elapsed,
                "wait": elapsed - active, "job_seconds": active}
    if by_name["Product workspace"]["conclusion"] == "skipped":
        return {"excluded": "document route or incomplete workspace"}
    reader_plan = by_name.get(READER_PLAN)
    planned_no_num = bool(reader_plan and reader_plan["conclusion"] == "success"
                          and _step_ok(reader_plan, NO_NUMERICAL))
    planned_no_decl = bool(reader_plan and reader_plan["conclusion"] == "success"
                           and all(_step_ok(reader_plan, step) for step in EMPTY_DECLARATIONS))
    if DECL_SKIPPED in by_name and (by_name[DECL_SKIPPED]["conclusion"] != "skipped" or not planned_no_decl):
        raise ValueError("missing or conflicting declaration selection")
    if NUM_SKIPPED in by_name:
        if by_name[NUM_SKIPPED]["conclusion"] != "skipped" or not planned_no_num or comparison_log:
            raise ValueError("missing or conflicting numerical selection")
        chosen = False
    else:
        # Why: Historical runs always executed the numerical job even when nothing was selected.
        chosen = "Checking numerical-comparison from product/runner/swbpipe-checks.json" in comparison_log
        if chosen == ("No numerical comparison selected for this change" in comparison_log):
            raise ValueError("missing or conflicting numerical selection")
        if reader_plan and reader_plan["conclusion"] == "success" and chosen == planned_no_num:
            raise ValueError("missing or conflicting numerical selection")
    route = by_name.pop("Route and document checks")
    verdict = by_name.pop("harness")
    if not by_name or any(j["status"] != "completed" for j in jobs):
        raise ValueError("incomplete job times")
    planner, cases = "Workspace selection", "Case solving and window tests"
    allowed_skips = {cases}
    if not chosen and NUM_SKIPPED in by_name:
        allowed_skips.add(NUM_SKIPPED)
    if planned_no_decl and DECL_SKIPPED in by_name:
        allowed_skips.add(DECL_SKIPPED)
    duration = {j["name"]: 0 if j["name"] in allowed_skips and j["conclusion"] == "skipped" else
                seconds(j["started_at"], j["completed_at"]) for j in jobs}
    longest = max(duration[name] for name in by_name)
    if planner in by_name or cases in by_name:
        # Why: Only the second Mac waits for the plan. The primary builds alongside it.
        longest = max(longest, duration[planner] + duration[cases])
    if READER_PLAN in by_name:
        downstream = [duration[name] for name in by_name
                      if name.startswith(("Declared readers (", "Numerical change and independent references ("))]
        longest = max(longest, duration[READER_PLAN] + max(downstream, default=0))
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
