"""Hosted build, safety routes, job results and issue permissions (DEL-01-01)."""
import json
import os
from pathlib import Path
import shlex
import subprocess

import pytest
import yaml

import documentation_ci
import nightly_report

ROOT = Path(__file__).resolve().parents[2]
GITHUB = ROOT / ".github"
HARNESS = "governance-harness"
NIGHTLY = "nightly-full-ci"
WATCH = "main-watch"
WORKSPACE = "./.github/actions/check-workspace"
PRODUCT_JOBS = {"safety", "workspace"}
RESULTS = {"RESULTS": "${{ toJSON(needs) }}"}
EVENT = {"EVENT": "${{ github.event_name }}"}


def load(path):
    # Preserve GitHub's "on" key and the spelling of boolean expressions.
    return yaml.load(path.read_text(), Loader=yaml.BaseLoader)


def workflow(name):
    return load(GITHUB / "workflows" / f"{name}.yml")


def checkout(job):
    [step] = [s for s in job["steps"] if s.get("uses", "").startswith("actions/checkout@")]
    assert step == job["steps"][0] and "if" not in step
    return step["with"]


def test_only_the_live_workflows_and_action_remain():
    workflows = {path.name for path in (GITHUB / "workflows").glob("*.y*ml")}
    assert workflows == {f"{name}.yml" for name in (HARNESS, NIGHTLY, WATCH)}
    actions = {path for path in (GITHUB / "actions").rglob("action.y*ml")}
    assert actions == {ROOT / WORKSPACE / "action.yml"}
    for path in actions | {GITHUB / "workflows" / name for name in workflows}:
        contents = path.read_text()
        for retired in ("actions/cache", "restore-keys", "crate-check-v1-", "build_cache.py",
                        "wasm_cache.py", "result_cache.py", "apps/desktop", "core/product_physics"):
            assert retired not in contents, (path, retired)


def test_triggers_and_checkouts_keep_the_candidate_and_every_verdict_on_main():
    root = workflow(HARNESS)
    assert root["on"] == {"pull_request": "", "merge_group": {"types": ["checks_requested"]},
                          "push": {"branches": ["main"]}, "workflow_dispatch": ""}
    assert root["env"] == {
        "HEAD_SHA": "${{ github.event.pull_request.head.sha || github.event.merge_group.head_sha || github.sha }}",
        "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.merge_group.base_sha || github.event.before }}",
    }
    assert root["concurrency"] == {
        "group": "governance-harness-${{ github.event.pull_request.number || github.event.merge_group.head_ref || github.run_id }}",
        "cancel-in-progress": "${{ github.event_name == 'pull_request' }}",
    }
    nightly = workflow(NIGHTLY)
    assert nightly["on"] == {"schedule": [{"cron": "0 9 * * *"}], "workflow_dispatch": ""}
    assert "concurrency" not in nightly
    for config, ref in ((root, "${{ env.HEAD_SHA }}"), (nightly, "${{ github.sha }}")):
        for name, job in config["jobs"].items():
            options = checkout(job)
            assert options["ref"] == ref
            if name in ("changes", "safety", "readers", "repository-regressions"):
                assert options["fetch-depth"] == "0" and "sparse-checkout" not in options
            if name != "harness":
                assert "harness" not in job.get("name", name).lower()


def test_permissions_leave_the_default_branch_watch_as_the_only_writer():
    for name in (HARNESS, NIGHTLY, WATCH):
        config = workflow(name)
        assert config["name"] == name
        assert config["permissions"] == {"contents": "read"}
        for job_id, job in config["jobs"].items():
            if (name, job_id) == (HARNESS, "changes"):
                assert job["permissions"] == {"contents": "read", "issues": "read", "pull-requests": "read"}
            elif (name, job_id) == (WATCH, "reconcile"):
                assert job["permissions"] == {"contents": "read", "actions": "read", "checks": "read",
                                           "pull-requests": "read", "issues": "write"}
            else:
                assert "permissions" not in job
            assert "continue-on-error" not in job
            for step in job["steps"]:
                assert "${{" not in step.get("run", "")
                assert "continue-on-error" not in step


def test_main_watch_reconciles_only_from_the_default_branch_without_triggering_itself():
    watch = workflow(WATCH)
    assert watch["on"] == {"workflow_run": {"workflows": [HARNESS, NIGHTLY], "types": ["completed"]},
                           "schedule": [{"cron": "23 * * * *"}]}
    assert watch["concurrency"] == {"group": WATCH, "cancel-in-progress": "false"}
    assert set(watch["jobs"]) == {"reconcile"}
    job = watch["jobs"]["reconcile"]
    assert "concurrency" not in job
    assert job["if"] == "github.event_name != 'workflow_run' || github.event.workflow_run.head_branch == 'main'"
    assert checkout(job)["ref"] == "${{ github.sha }}"
    _, reporter = job["steps"]
    assert reporter == {"name": reporter["name"], "env": {"GH_TOKEN": "${{ github.token }}"},
                        "run": "python3 tools/software_workflow/nightly_report.py reconcile"}
    assert nightly_report.WATCHED == {f"{name}.yml": name for name in (HARNESS, NIGHTLY, WATCH)}
    text = (GITHUB / "workflows" / f"{WATCH}.yml").read_text()
    assert "head_sha" not in text and "secrets." not in text and "write-all" not in text


def test_both_routes_keep_their_safety_scans_and_check_main_on_every_pull_request():
    jobs = workflow(HARNESS)["jobs"]
    changes = jobs["changes"]
    assert "if" not in changes and "needs" not in changes
    assert changes["outputs"]["mode"] == "${{ steps.classify.outputs.mode }}"
    [route] = [step for step in changes["steps"] if step.get("id") == "classify"]
    args = '--event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"'
    assert route["run"] == f"python3 tools/software_workflow/documentation_ci.py plan {args} --output documentation-ci-plan.json"
    assert route["env"] == EVENT and "if" not in route
    docs = "steps.classify.outputs.mode == 'documentation'"
    [verify] = [step for step in changes["steps"] if "documentation_ci.py verify" in step.get("run", "")]
    assert verify["run"] == "python3 tools/software_workflow/documentation_ci.py verify --plan documentation-ci-plan.json"
    assert verify["if"] == docs
    for job, mode, condition in ((changes, "documentation", docs), (jobs["safety"], "product", None)):
        [scan] = [step for step in job["steps"] if "repository_checks.py --route" in step.get("run", "")]
        assert scan["run"] == f"python3 tools/ci/repository_checks.py --route {mode} {args}"
        assert scan["env"] == EVENT and scan.get("if") == condition
    assert changes["steps"][-1] == {
        "name": "A failing main comes first", "if": "github.event_name == 'pull_request'",
        "env": {"GH_TOKEN": "${{ github.token }}", "PULL_REQUEST": "${{ github.event.pull_request.number }}"},
        "run": 'python3 tools/ci/main_first.py --repository "$GITHUB_REPOSITORY" --pull-request "$PULL_REQUEST"',
    }


def assert_toolchain(steps):
    assert {"uses": "actions/setup-python@v6", "with": {"python-version": "3.13"}} in steps
    assert {"uses": "actions/setup-node@v6", "with": {"node-version": "24", "package-manager-cache": "false"}} in steps
    assert {"uses": "dtolnay/rust-toolchain@1.97.1"} in steps


def assert_apple_silicon(platform):
    assert platform["shell"] == "bash"
    for system, arch in (("macOS", "ARM64"), ("Linux", "ARM64"), ("macOS", "X64")):
        env = {**os.environ, "RUNNER_OS": system, "RUNNER_ARCH": arch}
        result = subprocess.run(["bash", "-e", "-c", platform["run"]], env=env, capture_output=True)
        assert (result.returncode == 0) == ((system, arch) == ("macOS", "ARM64"))


def test_harness_and_nightly_build_and_test_the_same_workspace_on_apple_silicon():
    for name in (HARNESS, NIGHTLY):
        job = workflow(name)["jobs"]["workspace"]
        assert job["runs-on"] == "macos-26"
        options = checkout(job)
        assert options["sparse-checkout-cone-mode"] == "false"
        assert options["sparse-checkout"].split() == list(documentation_ci.BUILD_SPARSE_CHECKOUT)
        assert job["steps"][1:] == [{"uses": WORKSPACE}]

    action = load(ROOT / WORKSPACE / "action.yml")["runs"]
    assert action["using"] == "composite"
    platform, *tools, build = action["steps"]
    assert_toolchain(tools)
    for step in action["steps"]:
        assert "if" not in step and "continue-on-error" not in step
        assert "${{" not in step.get("run", "")
    assert_apple_silicon(platform)
    assert build["shell"] == "bash" and "working-directory" not in build
    assert build["env"]["NODE_OPTIONS"] == "--max-old-space-size=8192"
    assert build["run"] == ('python3 tools/ci/crate_check.py --run --event "$GITHUB_EVENT_NAME" '
                            '--base "${BASE_SHA:-}" --head "${HEAD_SHA:-$GITHUB_SHA}"')
    assert checkout(workflow(HARNESS)["jobs"]["workspace"])["fetch-depth"] == "0"
    assert checkout(workflow(NIGHTLY)["jobs"]["workspace"])["fetch-depth"] == "2"


def aggregate_command(jobs, name):
    job = jobs[name]
    assert job["if"] == "always()"
    assert set(job["needs"]) == set(jobs) - {name}
    [step] = [s for s in job["steps"] if "run" in s]
    assert step["env"] == RESULTS and "if" not in step
    return step["run"]


@pytest.mark.parametrize("mode", ["documentation", "product"])
def test_harness_requires_every_job_it_waits_on(mode):
    jobs = workflow(HARNESS)["jobs"]
    assert jobs["harness"]["name"] == "harness"
    command = aggregate_command(jobs, "harness")
    assert command == "python3 tools/software_workflow/documentation_ci.py aggregate"
    assert set(documentation_ci.PRODUCT_JOBS) == PRODUCT_JOBS
    for name in PRODUCT_JOBS:
        assert jobs[name]["needs"] == "changes"
        assert jobs[name]["if"] == "needs.changes.outputs.mode == 'product'"

    def green(results):
        env = {**os.environ, "RESULTS": json.dumps(results)}
        return subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env).returncode == 0

    expected = {name: {"result": "skipped" if name in PRODUCT_JOBS and mode == "documentation" else "success"}
                for name in jobs["harness"]["needs"]}
    expected["changes"]["outputs"] = {"mode": mode}
    assert green(expected)
    for name in ("changes", "readers", *PRODUCT_JOBS):
        assert not green({key: value for key, value in expected.items() if key != name})
        for result in ("failure", "cancelled", "skipped", "success"):
            if result != expected[name]["result"]:
                assert not green({**expected, name: {**expected[name], "result": result}})
    for result in ("failure", "cancelled", "skipped", "success"):
        assert green({**expected, "added": {"result": result}}) == (result == "success")
    for outputs in ({}, {"mode": "invalid"}, None):
        assert not green({**expected, "changes": {"result": "success", "outputs": outputs}})
    assert not green([]) and not green({})


def test_nightly_runs_workspace_and_regressions_unconditionally_and_requires_both():
    jobs = workflow(NIGHTLY)["jobs"]
    assert set(jobs) - {"verdict"} == nightly_report.FULL_RUN_JOBS
    for name in ("workspace", "repository-regressions"):
        assert "if" not in jobs[name] and "needs" not in jobs[name]
    steps = jobs["repository-regressions"]["steps"]
    assert_toolchain(steps)
    assert all("if" not in step for step in steps)
    assert steps[-1]["run"] == 'python3 -m product.checks.change --external --event "$GITHUB_EVENT_NAME" --head "$GITHUB_SHA"'
    assert aggregate_command(jobs, "verdict") == "python3 tools/software_workflow/nightly_report.py verdict"

def test_readers_run_on_both_routes_at_the_candidate_head():
    job = workflow(HARNESS)["jobs"]["readers"]
    assert "if" not in job and job["needs"] == "changes"
    assert_toolchain(job["steps"])
    assert all("if" not in step for step in job["steps"])
    assert job["steps"][-1]["run"] == (
        'python3 -m product.checks.change --external --event "$GITHUB_EVENT_NAME" --base "$BASE_SHA" --head "$HEAD_SHA"')


@pytest.mark.parametrize("workflow_name, job_name", [(HARNESS, "readers"), (NIGHTLY, "repository-regressions")])
def test_reference_generators_require_apple_silicon(workflow_name, job_name):
    job = workflow(workflow_name)["jobs"][job_name]
    assert job["runs-on"] == "macos-26"
    assert_apple_silicon(job["steps"][1])
