"""Check service targets separately from the outcome of the tests."""
import json
from datetime import datetime, timedelta, timezone

import pytest

from product.checks import timing


START = datetime(2026, 1, 1, tzinfo=timezone.utc)
RUN = {"id": 91, "run_attempt": 2, "head_sha": "a" * 40, "run_started_at": START.isoformat(),
       "event": "pull_request", "conclusion": "success"}
YES = "Checking numerical-comparison from product/runner/swbpipe-checks.json"
NO = "No numerical comparison selected for this change"


def jobs(active):
    def job(name, start, duration):
        return {"run_id": 91, "run_attempt": 2, "id": start, "head_sha": RUN["head_sha"],
                "name": name, "status": "completed", "conclusion": "success",
                "started_at": (START + timedelta(seconds=start)).isoformat(),
                "completed_at": (START + timedelta(seconds=start + duration)).isoformat()}
    return [job("Route and document checks", 5, 10), job("Product workspace", 125, active - 15),
            job("Numerical change and independent references (comparison)", 20, 45),
            job("harness", 120 + active, 5)]


@pytest.mark.parametrize("limit,log", [(1800, NO), (4500, YES)])
def test_decision_is_per_attempt_and_waiting_is_not_work(limit, log):
    at = timing.measure(RUN, jobs(limit), log)
    assert at["active"] == limit and at["wait"] == 125 and at["elapsed"] == limit + 125
    assert at["job_seconds"] == limit + 45
    assert not at["decision"]
    assert timing.measure(RUN, jobs(limit + 1), log)["decision"]


def test_document_impact_has_its_own_clock_and_no_mac_execution():
    route, _, safety, verdict = jobs(100)
    route["steps"] = [{"name": "Confirm no product inputs changed", "conclusion": "success"}]
    safety["name"] = "Safety scans and Python syntax"
    sample = [route, safety, verdict]
    for name in ("Product workspace", "Workspace selection", "Case solving and window tests",
                 "Reader and numerical selection", "External readers, generators and check regressions",
                 "Native build and window assets", timing.DECL_SKIPPED, timing.NUM_SKIPPED):
        sample.append(dict(safety, name=name, conclusion="skipped", started_at=None, completed_at=None))
    result = timing.measure(RUN, sample, "")
    assert result["active"] == 60 and result["elapsed"] == 225 and result["wait"] == 165
    assert "numerical" not in result and "excluded" in result
    sample[-1]["conclusion"] = "success"
    with pytest.raises(ValueError, match="incomplete document"):
        timing.measure(RUN, sample, "")


def test_classification_requires_the_recorded_selection_and_the_right_attempt(tmp_path):
    for event in ("schedule", "workflow_dispatch"):
        assert "excluded" in timing.measure(dict(RUN, event=event), jobs(300), YES)
    sample = jobs(300)
    sample[1]["conclusion"] = "skipped"
    assert "excluded" in timing.measure(RUN, sample, YES)
    for log in ("", YES + NO):
        with pytest.raises(ValueError, match="selection"):
            timing.measure(RUN, jobs(300), log)
    (tmp_path / "run.json").write_text(json.dumps(RUN))
    (tmp_path / "20.log").write_text(YES)
    for field in ("run_id", "run_attempt", "head_sha", "started_at", "completed_at"):
        sample = jobs(300)
        del sample[0][field]
        (tmp_path / "jobs.json").write_text(json.dumps({"total_count": 4, "jobs": sample}))
        assert "unmeasured" in timing.report([tmp_path])["attempts"][0]
    with pytest.raises(ValueError, match="attempts"):
        timing.measure(dict(RUN, run_attempt=1), jobs(300), YES)
    with pytest.raises(ValueError, match="repeated attempt"):
        timing.report([tmp_path, tmp_path])
    (tmp_path / "jobs.json").write_text(json.dumps({"total_count": 4, "jobs": jobs(300)}))
    assert timing.report([tmp_path])["medians"] == [
        {"numerical": True, "attempts": 1, "target_minutes": 60, "median_active_minutes": 5}]
    (tmp_path / "run.json").write_text(json.dumps(dict(RUN, conclusion="failure")))
    assert timing.report([tmp_path])["medians"] == []


def test_only_the_second_mac_waits_for_selection():
    sample = jobs(300)
    planner = dict(sample[2], name="Workspace selection")
    cases = dict(sample[1], name="Case solving and window tests")
    result = timing.measure(RUN, [*sample, planner, cases], YES)
    assert result["active"] == 345 and result["wait"] == 80
    assert result["job_seconds"] == 345 + 45 + 285
    skipped = dict(cases, started_at=None, completed_at=None, conclusion="skipped")
    result = timing.measure(RUN, [*sample, planner, skipped], NO)
    assert result["active"] == 300 and result["job_seconds"] == 390
    for lone in (planner, cases):
        with pytest.raises(KeyError):
            timing.measure(RUN, [*sample, lone], YES)
    with pytest.raises((TypeError, ValueError)):
        timing.measure(RUN, [*sample, planner, dict(cases, completed_at=None)], YES)


def test_planned_skips_of_numerical_and_declarations_measure_without_logs():
    base = [j for j in jobs(300) if not j["name"].startswith("Numerical")]
    reader_plan = {
        "run_id": 91, "run_attempt": 2, "id": 15, "head_sha": RUN["head_sha"],
        "name": timing.READER_PLAN, "status": "completed", "conclusion": "success",
        "started_at": (START + timedelta(seconds=15)).isoformat(),
        "completed_at": (START + timedelta(seconds=60)).isoformat(),
        "steps": [{"name": step, "conclusion": "success"}
                  for step in (*timing.EMPTY_DECLARATIONS, timing.NO_NUMERICAL)],
    }
    decl_skipped = {
        "run_id": 91, "run_attempt": 2, "id": 16, "head_sha": RUN["head_sha"],
        "name": timing.DECL_SKIPPED, "status": "completed", "conclusion": "skipped",
        "started_at": None, "completed_at": None,
    }
    num_skipped = {
        "run_id": 91, "run_attempt": 2, "id": 17, "head_sha": RUN["head_sha"],
        "name": timing.NUM_SKIPPED, "status": "completed", "conclusion": "skipped",
        "started_at": None, "completed_at": None,
    }
    measured = timing.measure(RUN, [*base, reader_plan, decl_skipped, num_skipped], "")
    assert measured["numerical"] is False and measured["active"] == 300 and measured["job_seconds"] == 345
    decl_equal = {**decl_skipped, "started_at": START.isoformat(), "completed_at": START.isoformat()}
    assert timing.measure(RUN, [*base, reader_plan, decl_equal, num_skipped], "")["active"] == 300
    with pytest.raises(ValueError, match="selection"):
        timing.measure(RUN, [*base, {**reader_plan, "steps": []}, decl_equal, num_skipped], "")
    with pytest.raises(ValueError, match="selection"):
        timing.measure(RUN, [*base, {**reader_plan, "steps": []}, decl_skipped, num_skipped], "")
    with pytest.raises(ValueError, match="selection"):
        timing.measure(RUN, [*base, reader_plan, decl_skipped, num_skipped], YES)
    with pytest.raises(ValueError, match="selection"):
        timing.measure(RUN, [*jobs(300), {**reader_plan, "steps": []}], NO)
    window_job = {
        "run_id": 91, "run_attempt": 2, "id": 18, "head_sha": RUN["head_sha"],
        "name": "Declared readers (window)", "status": "completed", "conclusion": "success",
        "started_at": (START + timedelta(seconds=70)).isoformat(),
        "completed_at": (START + timedelta(seconds=330)).isoformat(),
    }
    reader_plan_window = {**reader_plan, "steps": [{"name": timing.NO_NUMERICAL, "conclusion": "success"}]}
    chained = timing.measure(RUN, [*base, reader_plan_window, window_job, num_skipped], "")
    assert chained["numerical"] is False and chained["active"] == 10 + (45 + 260) + 5
