"""Hosted build, safety routes, job results and issue permissions (DEL-01-01)."""
from copy import deepcopy
import json
import os
from pathlib import Path
import shlex
import subprocess
from tempfile import TemporaryDirectory

import pytest
import yaml

import assurance_outputs
import documentation_ci
import nightly_report
import numerical_outputs
import reader_outputs
from test_assurance_outputs import MEMBER, PARTS, copy_publisher, outputs as assurance_reports

ROOT = Path(__file__).resolve().parents[2]
GITHUB = ROOT / ".github"
HARNESS = "governance-harness"
NIGHTLY = "nightly-full-ci"
WATCH = "main-watch"
WORKSPACE = "./.github/actions/check-workspace"
SAFETY = "./.github/actions/check-safety"
PRODUCT_JOBS = {"workspace"}
ROUTING_FILES = "/tools/"
RESULTS = {"RESULTS": "${{ toJSON(needs) }}"}
EVENT = {"EVENT": "${{ github.event_name }}"}
ANALYSIS = {**EVENT, "GIT_NO_LAZY_FETCH": "1"}
PYTHON = {"uses": "actions/setup-python@v6", "with": {"python-version": "3.13"}}
PATH_CHECK = 'python3 tools/validation/validate_run_record_leaks.py --paths-only --event "$GITHUB_EVENT_NAME" --base "$BASE_SHA" --head "$HEAD_SHA"'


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
    assert actions == {ROOT / action / "action.yml" for action in (WORKSPACE, SAFETY)}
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
            if name == "changes":
                assert options == {
                    "ref": ref, "fetch-depth": "0", "filter": "blob:none",
                    "sparse-checkout": ("${{ (github.event_name == 'push' || github.event_name == 'workflow_dispatch')"
                                        " && '" + ROUTING_FILES + "' || '' }}"),
                    "sparse-checkout-cone-mode": "false",
                }
            elif name in ("safety", "readers", "repository-regressions", "declarations", "assurance", "numerical"):
                assert options["fetch-depth"] == "0" and "sparse-checkout" not in options
            if name != "harness":
                assert "harness" not in job.get("name", name).lower()


def test_a_stalled_route_fetch_leaves_time_for_checkouts_own_retries():
    job = workflow(HARNESS)["jobs"]["changes"]
    checkout(job)
    step = job["steps"][0]
    assert step["uses"] == "actions/checkout@v4"
    assert job["timeout-minutes"] == "5"
    assert step.get("env") == {"GIT_HTTP_LOW_SPEED_LIMIT": "1", "GIT_HTTP_LOW_SPEED_TIME": "45"}
    # Why: checkout v4 retries a failed fetch twice, waiting up to 20 seconds before each retry.
    assert 3 * int(step["env"]["GIT_HTTP_LOW_SPEED_TIME"]) + 2 * 20 < int(job["timeout-minutes"]) * 60


def test_main_route_checks_names_outside_the_sparse_tree_on_both_sides(tmp_path, monkeypatch):
    from test_run_record_leaks import MARKER, commit, git, require_name_block

    job = workflow(HARNESS)["jobs"]["changes"]
    options = checkout(job)
    [route] = [step["run"] for step in job["steps"] if step.get("id") == "classify"]
    origin, work = tmp_path / "origin", tmp_path / "runner"
    origin.mkdir()
    git(origin, "init", "-q")
    git(origin, "config", "uploadpack.allowFilter", "true")
    for name in ("tools/software_workflow/documentation_ci.py", "tools/software_workflow/hosted_ci.py",
                 "tools/validation/validate_run_record_leaks.py"):
        (origin / name).parent.mkdir(parents=True, exist_ok=True)
        (origin / name).write_bytes((ROOT / name).read_bytes())
    base = commit(origin)
    product = origin / "product"
    product.mkdir()
    ordinary = product / "ordinary"
    ordinary.write_bytes(b"omitted payload")
    clean = commit(origin)
    sensitive = "inert-" + MARKER.decode()
    ordinary.rename(product / sensitive)
    added = commit(origin)
    (product / sensitive).rename(ordinary)
    removed = commit(origin)
    monkeypatch.delenv("GIT_NO_LAZY_FETCH", raising=False)
    git(tmp_path, "clone", "-q", "--no-checkout", "--filter=" + options["filter"], origin.as_uri(), work)
    git(work, "sparse-checkout", "set", "--no-cone", ROUTING_FILES)
    # Why: Fetch the scripts once from the local fixture. The route cannot fetch any missing data.
    git(work, "checkout", "--quiet", "--detach", removed)
    monkeypatch.setenv("GIT_NO_LAZY_FETCH", "1")
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "")
    monkeypatch.delenv("PYTHONPATH", raising=False)
    blob = git(origin, "rev-parse", clean + ":product/ordinary")
    for event in ("push", "workflow_dispatch"):
        for old, head in ((base, clean), (clean, added), (added, removed), (base, removed)):
            if event == "workflow_dispatch" and old == base and head == removed:
                continue
            git(work, "checkout", "--quiet", "--detach", head)
            assert not (work / "product").exists()
            assert "?" + blob in git(work, "rev-list", "--objects", "--missing=print", head).splitlines()
            out = tmp_path / (event + old + head)
            env = dict(os.environ, EVENT=event, HEAD_SHA=head, BASE_SHA=old if event == "push" else "",
                       GITHUB_OUTPUT=str(out))
            plan = work / "documentation-ci-plan.json"
            plan.unlink(missing_ok=True)
            result = subprocess.run(["bash", "-e", "-c", route], cwd=work, env=env, capture_output=True, text=True)
            if old == base:
                assert result.returncode == 0, result.stderr
                assert json.loads(plan.read_bytes())["head"] == head
                assert out.read_text() == "mode=product\nbase=\n"
            else:
                require_name_block(result, sensitive)
                assert not plan.exists() and not out.exists()


CHECK_NAMES = {
    HARNESS: {
        "changes": "Route and document checks",
        "safety": "Safety scans and Python syntax",
        "workspace": "Product workspace",
        "numerical": "Numerical change and independent references (${{ matrix.part }})",
        "readers": "External readers, generators and check regressions",
        "declarations": "Declared readers (${{ matrix.part }})",
        "assurance": "Changed-code assurance",
        "harness": "harness",
    },
    NIGHTLY: {
        "safety": "Safety scans and Python syntax",
        "workspace": "Product workspace",
        "numerical": "Numerical change and independent references (${{ matrix.part }})",
        "repository-regressions": "Repository regressions",
        "declarations": "Declared readers (${{ matrix.part }})",
        "assurance": "Changed-code assurance",
        "verdict": "Full run verdict",
    },
    WATCH: {"reconcile": "Report every run of main that did not pass"},
}


def require_inherited_revisions(job):
    assert "env" not in job
    for step in job["steps"]:
        assert not {"BASE_SHA", "HEAD_SHA"}.intersection(step.get("env", {}))
        assert "GITHUB_ENV" not in step.get("run", "")


def require_authority(name, config):
    assert config["name"] == name
    assert config["permissions"] == {"contents": "read"}
    assert {key: job["name"] for key, job in config["jobs"].items()} == CHECK_NAMES[name]
    for job_id, job in config["jobs"].items():
        require_inherited_revisions(job)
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


@pytest.mark.parametrize("name", CHECK_NAMES)
def test_permissions_leave_the_default_branch_watch_as_the_only_writer(name):
    config = workflow(name)
    require_authority(name, config)
    for key, job in [(None, config), *config["jobs"].items()]:
        for change in ({"name": job["name"] + " changed"},
                       {"permissions": {**job.get("permissions", {}), "contents": "write"}}):
            changed = deepcopy(config)
            target = changed if key is None else changed["jobs"][key]
            target.update(change)
            with pytest.raises(AssertionError):
                require_authority(name, changed)


def test_main_watch_reconciles_only_from_the_default_branch_without_triggering_itself():
    watch = workflow(WATCH)
    assert watch["on"] == {"workflow_run": {"workflows": [HARNESS, NIGHTLY], "types": ["completed"]},
                           "schedule": [{"cron": "23 * * * *"}]}
    assert watch["concurrency"] == {"group": WATCH, "cancel-in-progress": "false"}
    assert set(watch["jobs"]) == {"reconcile"}
    job = watch["jobs"]["reconcile"]
    assert "concurrency" not in job
    assert job["if"] == "github.event_name != 'workflow_run' || github.event.workflow_run.head_branch == 'main'"
    assert checkout(job) == {
        "ref": "${{ github.sha }}", "fetch-depth": "1", "filter": "blob:limit=32768",
        "sparse-checkout": "/tools/software_workflow/nightly_report.py", "sparse-checkout-cone-mode": "false",
    }
    assert job["steps"][0]["env"] == {"GIT_NO_LAZY_FETCH": "1"}
    _, reporter = job["steps"]
    assert reporter == {"name": reporter["name"], "env": {"GH_TOKEN": "${{ github.token }}"},
                        "run": "python3 tools/software_workflow/nightly_report.py reconcile"}
    assert nightly_report.WATCHED == {f"{name}.yml": name for name in (HARNESS, NIGHTLY, WATCH)}
    text = (GITHUB / "workflows" / f"{WATCH}.yml").read_text()
    assert "head_sha" not in text and "secrets." not in text and "write-all" not in text


def test_main_watch_can_check_out_its_reporter_after_the_initial_fetch(tmp_path, monkeypatch):
    from test_run_record_leaks import commit, git

    job = workflow(WATCH)["jobs"]["reconcile"]
    options = checkout(job)
    reporter = "tools/software_workflow/nightly_report.py"
    origin, work = tmp_path / "origin", tmp_path / "runner"
    origin.mkdir()
    git(origin, "init", "-q")
    git(origin, "config", "uploadpack.allowFilter", "true")
    (origin / reporter).parent.mkdir(parents=True)
    for name in (".gitattributes", reporter):
        (origin / name).write_bytes((ROOT / name).read_bytes())
    (origin / "tools/software_workflow/unrelated").write_bytes(b"x" * 65536)
    head = commit(origin)
    work.mkdir()
    git(work, "init", "-q")
    git(work, "remote", "add", "origin", origin.as_uri())
    git(work, "fetch", "--no-tags", "--depth=" + options["fetch-depth"],
        "--filter=" + options.get("filter", "blob:none"), "origin", head)
    # Why: The previous checkout needed a second connection for a missing root attributes file.
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "")
    monkeypatch.setenv("GIT_NO_LAZY_FETCH", "1")
    if options.get("sparse-checkout-cone-mode", "true") == "true":
        git(work, "sparse-checkout", "set", options["sparse-checkout"])
    else:
        git(work, "config", "core.sparseCheckout", "true")
        (work / ".git/info").mkdir(exist_ok=True)
        (work / ".git/info/sparse-checkout").write_text(options["sparse-checkout"] + "\n")
    git(work, "checkout", "--force", "--detach", head)
    assert git(work, "rev-parse", "HEAD") == head
    git(work, "cat-file", "-e", head + ":.gitattributes")
    assert (work / reporter).read_bytes() == (origin / reporter).read_bytes()
    assert not (work / ".gitattributes").exists()
    assert not (work / "tools/software_workflow/unrelated").exists()
    large = git(origin, "rev-parse", head + ":tools/software_workflow/unrelated")
    assert "?" + large in git(work, "rev-list", "--objects", "--missing=print", head).splitlines()
    subprocess.run(["python3", "-I", "-B", reporter, "--help"], cwd=work, check=True, capture_output=True)


def test_both_routes_keep_their_safety_scans_and_check_main_on_every_pull_request():
    jobs = workflow(HARNESS)["jobs"]
    changes = jobs["changes"]
    assert "if" not in changes and "needs" not in changes
    assert changes["outputs"]["mode"] == "${{ steps.classify.outputs.mode }}"
    [route] = [step for step in changes["steps"] if step.get("id") == "classify"]
    args = '--event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"'
    assert route["run"] == f"python3 tools/software_workflow/documentation_ci.py plan {args} --output documentation-ci-plan.json"
    assert route["env"] == EVENT and "if" not in route
    assert changes["steps"][1:3] == [PYTHON, route]
    docs = "steps.classify.outputs.mode == 'documentation'"
    [verify] = [step for step in changes["steps"] if "documentation_ci.py verify" in step.get("run", "")]
    assert verify["run"] == "python3 tools/software_workflow/documentation_ci.py verify --plan documentation-ci-plan.json"
    assert verify["if"] == docs
    assert changes["steps"][3:5] == [
        {"name": "Install document check dependencies", "if": docs, "run": "python3 -m pip install pyyaml==6.0.3"},
        verify,
    ]
    assert jobs["safety"]["needs"] == "changes" and "if" not in jobs["safety"]
    assert changes["steps"][-1] == {
        "name": "A failing main comes first", "if": "github.event_name == 'pull_request'",
        "env": {"GH_TOKEN": "${{ github.token }}", "PULL_REQUEST": "${{ github.event.pull_request.number }}"},
        "run": 'python3 tools/ci/main_first.py --repository "$GITHUB_REPOSITORY" --pull-request "$PULL_REQUEST"',
    }


def assert_toolchain(steps):
    assert PYTHON in steps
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
        assert options["fetch-depth"] == "0"
        assert options["filter"] == "blob:none"
        assert options["sparse-checkout-cone-mode"] == "false"
        assert options["sparse-checkout"].split() == list(documentation_ci.BUILD_SPARSE_CHECKOUT)
        assert job["steps"][1:] == [{"uses": WORKSPACE}]

    action = load(ROOT / WORKSPACE / "action.yml")["runs"]
    require_inherited_revisions(action)
    assert action["using"] == "composite"
    platform, *tools, build = action["steps"]
    assert_toolchain(tools)
    assert tools[:2] == [PYTHON, {"name": "Check changed paths", "shell": "bash", "run": PATH_CHECK}]
    assert tools[2] == {"name": "Install source parsers", "shell": "bash", "run": PARSERS}
    for step in action["steps"]:
        assert "if" not in step and "continue-on-error" not in step
        assert "${{" not in step.get("run", "")
    assert_apple_silicon(platform)
    assert build["shell"] == "bash" and "working-directory" not in build
    assert build["env"] == {"NODE_OPTIONS": "--max-old-space-size=8192"}
    assert build["run"] == ('python3 tools/ci/crate_check.py --run --event "$GITHUB_EVENT_NAME" '
                            '--base "${BASE_SHA:-}" --head "${HEAD_SHA:-$GITHUB_SHA}"')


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
        env = {**os.environ, "RESULTS": json.dumps(results), "HEAD_SHA": "b" * 40, "BASE_SHA": "a" * 40,
               "GITHUB_EVENT_NAME": "pull_request"}
        return subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env).returncode == 0

    expected = {name: {"result": "skipped" if name in PRODUCT_JOBS and mode == "documentation" else "success"}
                for name in jobs["harness"]["needs"]}
    expected["changes"]["outputs"] = {"mode": mode}
    expected["assurance"]["outputs"] = assurance_reports("pull_request", count=0 if mode == "documentation" else 9)
    expected["numerical"]["outputs"] = fingerprints()
    add_reader_records(expected, "readers", reader_records())
    assert green(expected)
    dropped = deepcopy(jobs)
    dropped["harness"]["needs"].remove("safety")
    with pytest.raises(AssertionError):
        aggregate_command(dropped, "harness")
    del dropped["safety"]
    assert not green({key: value for key, value in expected.items() if key in dropped["harness"]["needs"]})
    for name in ("changes", "readers", "declarations", "assurance", "safety", "numerical", *PRODUCT_JOBS):
        assert not green({key: value for key, value in expected.items() if key != name})
        for result in ("failure", "cancelled", "skipped", "success"):
            if result != expected[name]["result"]:
                assert not green({**expected, name: {**expected[name], "result": result}})
    for result in ("failure", "cancelled", "skipped", "success"):
        assert green({**expected, "added": {"result": result}}) == (result == "success")
    for outputs in ({}, {"mode": "invalid"}, None):
        assert not green({**expected, "changes": {"result": "success", "outputs": outputs}})
    assert not green([]) and not green({})


def test_nightly_requires_all_jobs_unconditionally():
    jobs = workflow(NIGHTLY)["jobs"]
    assert set(jobs) - {"verdict"} == nightly_report.FULL_RUN_JOBS
    for name in ("safety", "workspace", "repository-regressions", "declarations", "assurance", "numerical"):
        assert "if" not in jobs[name] and "needs" not in jobs[name]
    steps = jobs["repository-regressions"]["steps"]
    assert_toolchain(steps)
    assert all("if" not in step for step in steps)
    verify_reader_jobs(jobs, NIGHTLY)
    assert aggregate_command(jobs, "verdict") == "python3 tools/software_workflow/nightly_report.py verdict"

def test_readers_run_on_both_routes_at_the_candidate_head():
    jobs = workflow(HARNESS)["jobs"]
    for job in (jobs["readers"], jobs["declarations"]):
        assert "if" not in job and job["needs"] == "changes"
        assert_toolchain(job["steps"])
        assert all("if" not in step for step in job["steps"])
    verify_reader_jobs(jobs, HARNESS)


@pytest.mark.parametrize("workflow_name, job_name", [(HARNESS, "readers"), (NIGHTLY, "repository-regressions")])
def test_reference_generators_require_apple_silicon(workflow_name, job_name):
    job = workflow(workflow_name)["jobs"][job_name]
    assert job["runs-on"] == "macos-26"
    assert_apple_silicon(job["steps"][1])


PARSERS = "python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt"
CANDIDATE = '--event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"'
ASSURANCE = {"name": "Check changed code and tests", "id": "verify",
             "env": {**ANALYSIS, "ASSURANCE_PART": "${{ matrix.part }}"},
             "run": f'python3 -B -m product.checks.assurance {CANDIDATE} --part "$ASSURANCE_PART"'}


def require_assignments(job, name):
    matrix = list(PARTS)
    slots = list(PARTS)
    if name == HARNESS:
        matrix = ("""${{ fromJSON((github.event_name == 'pull_request' || github.event_name == 'merge_group') """
                  """&& '["whole"]' || '["first","second","third","fourth"]') }}""")
        slots.append("whole")
    assert job.get("strategy") == {"fail-fast": "false", "matrix": {"part": matrix}}
    assert job.get("outputs") == {key: "${{ steps.verify.outputs." + key + " }}" for key in slots}
    assert job["steps"][-1] == ASSURANCE
    assert job["timeout-minutes"] == "330" and "continue-on-error" not in job


@pytest.mark.parametrize("name", [HARNESS, NIGHTLY])
def test_removing_an_assignment_or_its_output_or_overriding_the_command_fails(name):
    job = workflow(name)["jobs"]["assurance"]
    require_assignments(job, name)
    for slot in job["outputs"]:
        changed = deepcopy(job)
        del changed["outputs"][slot]
        with pytest.raises(AssertionError):
            require_assignments(changed, name)
    for field in ("strategy", "outputs"):
        with pytest.raises(AssertionError):
            require_assignments({k: v for k, v in job.items() if k != field}, name)
    for altered in ({"strategy": {"fail-fast": "false", "matrix": {"part": list(PARTS[:-1])}}},
                    {"steps": [*job["steps"][:-1], {**ASSURANCE, "run": ASSURANCE["run"].split(" --part")[0]}]},
                    {"steps": [*job["steps"][:-1], {**ASSURANCE, "env": {**ANALYSIS, "ASSURANCE_PART": "first"}}]}):
        with pytest.raises(AssertionError):
            require_assignments({**job, **altered}, name)


def test_review_instructions_locate_the_hosted_assurance_step():
    jobs = workflow(HARNESS)["jobs"]
    job, step = next((name, step) for name, job in jobs.items() for step in job["steps"]
                     if "product.checks.assurance " in step.get("run", ""))
    instructions = (ROOT / "product/checks/POLICY.md").read_text()
    assert f"[`{job}` job](../../.github/workflows/{HARNESS}.yml)" in instructions
    assert f"**{step['name']}**" in instructions


@pytest.mark.parametrize("name,reader,route", [
    (HARNESS, "readers", "${{ needs.changes.outputs.mode }}"),
    (NIGHTLY, "repository-regressions", "product"),
])
@pytest.mark.parametrize("key,value", [("BASE_SHA", "${{ github.sha }}~1"), ("HEAD_SHA", "${{ github.sha }}")])
def test_job_and_step_overrides_cannot_narrow_the_diff(name, reader, route, key, value):
    config = workflow(name)
    action = load(ROOT / SAFETY / "action.yml")["runs"]
    require_protections(config, action, name, reader, route)
    for job_id, job in config["jobs"].items():
        for index in [None, *range(len(job["steps"]))]:
            changed = deepcopy(config)
            owner = changed["jobs"][job_id]
            target = owner if index is None else owner["steps"][index]
            target.setdefault("env", {})[key] = value
            with pytest.raises(AssertionError):
                require_protections(changed, action, name, reader, route)
    for location in (WORKSPACE, SAFETY):
        composite = load(ROOT / location / "action.yml")["runs"]
        require_inherited_revisions(composite)
        for index in range(len(composite["steps"])):
            changed = deepcopy(composite)
            changed["steps"][index].setdefault("env", {})[key] = value
            with pytest.raises(AssertionError):
                require_inherited_revisions(changed)


@pytest.mark.parametrize("name,reader,route", [
    (HARNESS, "readers", "${{ needs.changes.outputs.mode }}"),
    (NIGHTLY, "repository-regressions", "product"),
])
def test_safety_and_assurance_environment(name, reader, route):
    config = workflow(name)
    action = load(ROOT / SAFETY / "action.yml")["runs"]
    require_protections(config, action, name, reader, route)
    for job_name in ("safety", reader, "declarations", "assurance", "numerical"):
        changed = deepcopy(config)
        checkout(changed["jobs"][job_name])["filter"] = "blob:none"
        with pytest.raises(AssertionError):
            require_protections(changed, action, name, reader, route)
    changed = deepcopy(config)
    changed["jobs"]["safety"]["runs-on"] = "macos-26"
    with pytest.raises(AssertionError):
        require_protections(changed, action, name, reader, route)

    def require_removal_detected(step, candidate, composite):
        try:
            require_protections(candidate, composite, name, reader, route)
        except AssertionError:
            return
        label = step.get("name") or step.get("uses") or "unnamed run step"
        pytest.fail(f"{name}: removing {label!r} passed. Check its required behavior in require_protections.")

    for step in action["steps"]:
        weakened = deepcopy(action)
        weakened["steps"].remove(step)
        require_removal_detected(step, config, weakened)
    for job in ("safety", reader, "declarations", "assurance", "numerical"):
        for step in config["jobs"][job]["steps"]:
            weakened = deepcopy(config)
            weakened["jobs"][job]["steps"].remove(step)
            require_removal_detected(step, weakened, action)


def fingerprints():
    base, head = "a" * 40, "b" * 40
    return {kind + "_" + side: f"{side}:{base}:{head}:" + value
            for kind in ("clean", "worker") for side, value in (("base", "c" * 64), ("head", "d" * 64))}


READER_PARTS = ["checks", "native", "reference", "window", "panels"]


def reader_records():
    return {part: f"{part}:{'a' * 40}:{'b' * 40}:{'f' * 64}" for part in READER_PARTS}


def add_reader_records(results, reader, records):
    if not isinstance(records, dict):
        results[reader]["outputs"] = results["declarations"]["outputs"] = records
        return
    results[reader]["outputs"] = {k: v for k, v in records.items() if k == "checks"}
    results["declarations"]["outputs"] = {k: v for k, v in records.items() if k != "checks"}


def test_each_reader_job_publishes_only_its_own_result(tmp_path, monkeypatch):
    output = tmp_path / "results"
    base, head, digest = "a" * 40, "b" * 40, "f" * 64
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    with pytest.raises(ValueError, match="GITHUB_OUTPUT"):
        reader_outputs.publish("checks", base, head, digest)
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    for part in READER_PARTS:
        reader_outputs.publish(part, base, head, digest)
    expected = [f"{key}={value}" for key, value in reader_records().items()]
    for part, old, new, value in [("other", base, head, digest), ("window", base, head, None),
                                  ("native", base, head, digest + "\nchecks=passed"),
                                  ("reference", head, head, digest), ("checks", base, None, digest),
                                  ("panels", "unknown", head, digest)]:
        with pytest.raises(ValueError):
            reader_outputs.publish(part, old, new, value)
    assert output.read_text().splitlines() == expected


@pytest.mark.parametrize("name,verdict,reader", [
    (HARNESS, "harness", "readers"), (NIGHTLY, "verdict", "repository-regressions"),
])
def test_reader_parts_must_cover_one_selection_on_the_same_pair(name, verdict, reader):
    jobs = workflow(name)["jobs"]
    command = aggregate_command(jobs, verdict)
    results = {key: {"result": "success"} for key in jobs[verdict]["needs"]}
    event = "pull_request" if name == HARNESS else "schedule"
    if name == HARNESS:
        results["changes"]["outputs"] = {"mode": "product"}
    results["assurance"]["outputs"] = assurance_reports(event)
    results["numerical"]["outputs"] = fingerprints()

    def accepts(records, swap=False):
        add_reader_records(results, reader, records)
        if swap:
            results[reader], results["declarations"] = results["declarations"], results[reader]
        env = {**os.environ, "GITHUB_EVENT_NAME": event, "BASE_SHA": "a" * 40 if name == HARNESS else "",
               "HEAD_SHA": "b" * 40, "RESULTS": json.dumps(results)}
        run = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env)
        assert b"Traceback" not in run.stderr
        return run.returncode == 0

    valid = reader_records()
    assert accepts(valid)
    assert not accepts(valid, swap=True)
    for missing in (None, {}, [], {**valid, "other": "unplanned"}):
        assert not accepts(missing)
    for part, entry in valid.items():
        assert not accepts({key: value for key, value in valid.items() if key != part})
        for wrong in (None, "", entry + " ", entry[:-1] + "e", entry.replace(part + ":", "other:")):
            assert not accepts({**valid, part: wrong})
    for old, new in [("a" * 40, "e" * 40), ("b" * 40, "d" * 40), ("f" * 64, "invalid")]:
        assert not accepts({k: v.replace(old, new) for k, v in valid.items()})


@pytest.mark.parametrize("workflow_name, verdict", [(HARNESS, "harness"), (NIGHTLY, "verdict")])
def test_only_matching_application_results_can_pass_the_hosted_verdict(workflow_name, verdict):
    jobs = workflow(workflow_name)["jobs"]
    command = aggregate_command(jobs, verdict)
    results = {key: {"result": "success"} for key in jobs[verdict]["needs"]}
    add_reader_records(results, "readers" if workflow_name == HARNESS else "repository-regressions", reader_records())
    if workflow_name == HARNESS:
        results["changes"]["outputs"] = {"mode": "product"}

    def check(outputs, expected, event=None):
        event = event or ("pull_request" if workflow_name == HARNESS else "schedule")
        results["numerical"]["outputs"] = outputs
        results["assurance"]["outputs"] = assurance_reports(event)
        env = {**os.environ, "HEAD_SHA": "b" * 40, "BASE_SHA": "a" * 40,
               "RESULTS": json.dumps(results), "GITHUB_EVENT_NAME": event}
        full = workflow_name == NIGHTLY or event not in ("pull_request", "merge_group")
        assert numerical_outputs.matched(results["numerical"], env["HEAD_SHA"], full=full) == (expected == 0)
        completed = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env)
        permitted = workflow_name != NIGHTLY or event in ("schedule", "workflow_dispatch")
        assert completed.returncode == (expected if permitted else 1), (outputs, completed.stderr)

    valid = fingerprints()
    check(valid, 0)
    unselected = {key: value.rsplit(":", 1)[0] + ":not-selected" for key, value in valid.items()}
    for event in ("pull_request", "merge_group", "push", "workflow_dispatch", "schedule"):
        check(valid, 0, event)
        allowed = workflow_name == HARNESS and event in ("pull_request", "merge_group")
        check(unselected, 0 if allowed else 1, event)
    check({key: value.replace("d" * 64, "c" * 64) for key, value in valid.items()}, 1)
    for key in valid:
        check({k: v for k, v in valid.items() if k != key}, 1)
        check({**valid, key: valid[key][:-1] + "f"}, 1)
    for old, new in [("b" * 40, "e" * 40), ("a" * 40, "b" * 40), ("d" * 64, "invalid"),
                     ("base:", "head:"), ("d" * 64, "not-selected"), ("d" * 64, "no-worker")]:
        check({key: value.replace(old, new) for key, value in valid.items()}, 1)
    check({key: value.replace("a" * 40, "e" * 40) if key.endswith("head") else value
           for key, value in valid.items()}, 1)
    check(None, 1)


@pytest.mark.parametrize("workflow_name,verdict,event", [
    (HARNESS, "harness", "pull_request"), (HARNESS, "harness", "merge_group"),
    (HARNESS, "harness", "push"), (HARNESS, "harness", "workflow_dispatch"),
    (NIGHTLY, "verdict", "schedule"), (NIGHTLY, "verdict", "workflow_dispatch"),
])
def test_only_a_complete_matching_assurance_plan_can_pass_the_hosted_verdict(workflow_name, verdict, event):
    jobs = workflow(workflow_name)["jobs"]
    command = aggregate_command(jobs, verdict)
    results = {key: {"result": "success"} for key in jobs[verdict]["needs"]}
    reader = "readers" if workflow_name == HARNESS else "repository-regressions"
    add_reader_records(results, reader, reader_records())
    if workflow_name == HARNESS:
        results["changes"]["outputs"] = {"mode": "product"}
    results["numerical"]["outputs"] = fingerprints()
    reports = assurance_reports(event)

    def check(entries, *, repeated=False, succeeds=False):
        results["assurance"]["outputs"] = entries
        data = json.dumps(results)
        if repeated:
            data = '{"assurance": {},' + data[1:]
        base = "" if event in ("workflow_dispatch", "schedule") else "a" * 40
        env = {**os.environ, "HEAD_SHA": "b" * 40, "BASE_SHA": base, "RESULTS": data, "GITHUB_EVENT_NAME": event}
        run = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env)
        assert run.returncode == (0 if succeeds else 1) and b"Traceback" not in run.stderr

    check(reports, succeeds=True)
    check(reports, repeated=True)
    check(assurance_reports(event, "e" * 40))
    check(None)
    for name in reports:
        check({k: v for k, v in reports.items() if k != name})
        check({**reports, name: reports[name][:-1]})
    if "whole" not in reports:
        check({**reports, "second": reports["first"]})
    else:
        check(assurance_reports(event, target="c" * 40))
    # Why: All five readers may agree with each other and still describe a different change.
    stale = {key: value.replace("a" * 40, "e" * 40) for key, value in reader_records().items()}
    add_reader_records(results, reader, stale)
    check(reports)
    check(assurance_reports(event, "e" * 40))


def test_three_jobs_publish_distinct_keys_even_without_a_worker(tmp_path, monkeypatch):
    base, head = "a" * 40, "b" * 40
    for states in [("not-selected", "not-selected"), ("no-worker", "no-worker"),
                   ("no-worker", "d" * 64), ("c" * 64, "d" * 64)]:
        reports = dict(zip(("base", "head"), states, strict=True))
        outputs = {}
        for part in ("head", "comparison", "base"):
            file = tmp_path / part
            file.write_text("")
            monkeypatch.setenv("GITHUB_OUTPUT", str(file))
            numerical_outputs.publish(part, base, head, reports if part == "comparison" else {part: reports[part]})
            produced = dict(line.split("=", 1) for line in file.read_text().splitlines())
            assert not outputs.keys() & produced.keys()
            outputs.update(produced)
        assert outputs.keys() == fingerprints().keys()
        assert numerical_outputs.matched({"outputs": outputs}, head, full=False)
        assert numerical_outputs.matched({"outputs": outputs}, head, full=True) == ("not-selected" not in states)
        if states == ("c" * 64, "d" * 64):
            assert outputs == fingerprints()
    for part, reports in [("comparison", {"base": "c" * 64}), ("base", {"head": "d" * 64}),
                          ("unknown", {}), ("head", {"head": None}), ("head", {"head": 1}),
                          ("head", {"head": "d" * 64 + "\nunexpected=pass"})]:
        with pytest.raises(ValueError):
            numerical_outputs.publish(part, base, head, reports)
    for pair in [(None, head), (base, False), (base, base)]:
        with pytest.raises(ValueError):
            numerical_outputs.publish("head", *pair, {"head": "c" * 64})


def verify_reader_jobs(jobs, workflow):
    original = jobs["repository-regressions" if workflow == NIGHTLY else "readers"]
    declarations = jobs["declarations"]
    assert "strategy" not in original
    assert declarations["strategy"] == {"fail-fast": "false", "matrix": {"part": READER_PARTS[1:]}}
    assert original["steps"][:-1] == declarations["steps"][:-1]
    revisions = '--head "$GITHUB_SHA"' if workflow == NIGHTLY else '--base "$BASE_SHA" --head "$HEAD_SHA"'
    for job, parts, label in ((original, ["checks"], "checks"), (declarations, READER_PARTS[1:], "${{ matrix.part }}")):
        assert job["runs-on"] == "macos-26" and job["timeout-minutes"] == "75" and "if" not in job
        assert job.get("needs") == ("changes" if workflow == HARNESS else None)
        assert job["outputs"] == {part: "${{ steps.verify.outputs." + part + " }}" for part in parts}
        final = job["steps"][-1]
        assert final == {"name": final["name"], "id": "verify", "env": {"READER_PART": label},
                         "run": 'python3 -m product.checks.change --external --group readers '
                                f'--event "$GITHUB_EVENT_NAME" {revisions} --reader-part "$READER_PART"'}


def verify_numerical_job(job, workflow):
    assert job["runs-on"] == "macos-26" and "if" not in job
    assert job["timeout-minutes"] == "45"
    assert job["strategy"] == {"fail-fast": "false", "matrix": {"part": ["comparison", "base", "head"]}}
    assert job["outputs"] == {name: "${{ steps.verify.outputs." + name + " }}" for name in fingerprints()}
    assert job.get("needs") == ("changes" if workflow == HARNESS else None)
    steps = job["steps"]
    assert len(steps) == 9
    assert_toolchain(steps)
    assert steps[1]["name"] == "Check comparison platform"
    assert steps[1]["shell"] == "bash"
    assert steps[1]["run"].splitlines() == ['test "$RUNNER_OS" = macOS', 'test "$RUNNER_ARCH" = ARM64']
    assert steps[2:4] == [PYTHON, {"name": "Check changed paths", "run": PATH_CHECK}]
    assert steps[-3]["run"] == PARSERS
    assert steps[-2] == {
        "name": "Install frame reference dependencies",
        "run": "python3 -m pip install --only-binary=:all: -r "
               "product/reference/validation/references/annular_bend_elasticity/requirements.txt",
    }
    assert steps[-1] == {"name": "Verify the numerical change", "id": "verify",
                         "env": {"NUMERICAL_PART": "${{ matrix.part }}"}, "run": (
        'python3 -m product.checks.change --external --group numerical --event "$GITHUB_EVENT_NAME" '
        '--base "$BASE_SHA" --head "$HEAD_SHA" --numerical-part "$NUMERICAL_PART"')}


def require_protections(config, action, name, reader, route):
    require_authority(name, config)
    require_inherited_revisions(action)
    if name == NIGHTLY:
        assert config["env"] == {"HEAD_SHA": "${{ github.sha }}", "BASE_SHA": ""}
    jobs = config["jobs"]
    safety = jobs["safety"]
    assert safety["runs-on"] == "ubuntu-latest"
    assert "if" not in safety
    assert safety["steps"][1:] == [{"uses": SAFETY, "env": {**ANALYSIS, "ROUTE": route}}]
    assert action["using"] == "composite" and action["steps"]
    for job in (safety, jobs[reader], jobs["declarations"], jobs["assurance"], jobs["numerical"]):
        assert job["steps"][0].get("uses", "").startswith("actions/checkout@")
        options = checkout(job)
        assert options["fetch-depth"] == "0" and "filter" not in options and "sparse-checkout" not in options
        assert all("if" not in step and "continue-on-error" not in step for step in job["steps"])
    setup, paths, compiler, *scans = action["steps"]
    assert setup == PYTHON and compiler == {"uses": "dtolnay/rust-toolchain@1.97.1"}
    commands = [paths, *scans]
    assert all(step["shell"] == "bash" and set(step) == {"name", "shell", "run"} for step in commands)
    assert [step["run"] for step in commands] == [
        f"python3 tools/validation/validate_run_record_leaks.py --paths-only {CANDIDATE}",
        f"python3 -B -m product.checks.safeguards {CANDIDATE}",
        "python3 -m pip install pyyaml==6.0.3", PARSERS,
        "python3 -B -m product.checks.warrants",
        f"python3 -B -m product.checks.policy {CANDIDATE}",
        f"python3 -B -m product.checks.hygiene {CANDIDATE}",
        'python3 -B -m product.checks.inherited --head "$HEAD_SHA"',
        f'python3 tools/ci/repository_checks.py --route "$ROUTE" {CANDIDATE}',
    ]
    verify_numerical_job(jobs["numerical"], name)
    steps = jobs[reader]["steps"]
    assert_toolchain(steps)
    if name == NIGHTLY:
        assert steps[2:4] == [PYTHON, {"name": "Check changed paths", "run": PATH_CHECK}]
    assert "Check reference generation platform" == steps[1].get("name")
    assert steps[-3].get("run") == "python3 -m pip install pytest pyyaml==6.0.3 jsonschema==4.26.0"
    assert steps[-2].get("run") == PARSERS
    assurance = jobs["assurance"]
    assert assurance["runs-on"] == "macos-26" and "if" not in assurance
    assert assurance.get("needs") == ("changes" if name == HARNESS else None)
    checks = assurance["steps"]
    assert_toolchain(checks)
    assert checks[1].get("name") == "Check test platform"
    assert_apple_silicon(checks[1])
    if name == NIGHTLY:
        assert checks[2:4] == [PYTHON, {"name": "Check changed paths", "run": PATH_CHECK}]
    assert checks[-4].get("run") == "python3 -m pip install pyyaml==6.0.3"
    assert checks[-3].get("run") == PARSERS
    assert checks[-2] == {"name": checks[-2]["name"], "env": {"GIT_NO_LAZY_FETCH": "1"},
                          "run": 'python3 -B -m product.checks.native_build --head "$HEAD_SHA"'}
    require_assignments(assurance, name)
    verify_reader_jobs(jobs, name)


@pytest.fixture(scope="module")
def assurance_history(tmp_path_factory):
    import shutil
    from product.checks import test_assurance_trials as trial

    root = tmp_path_factory.mktemp("assurance-events")
    trial.seed(ROOT, root)
    copy_publisher(ROOT, root)
    shutil.copytree(ROOT / "product/checks", root / "product/checks", dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("__pycache__", "node_modules", "target", "dist"))
    scanner = Path("tools/validation/validate_run_record_leaks.py")
    (root / scanner.parent).mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / scanner, root / scanner)
    base = trial.commit(root)
    unit = root / "product/crates/units"
    source = unit / "src/lib.rs"
    source.write_text("pub fn charge(x: i32) -> i32 { x + 1 }\n")
    tests = unit / "tests"
    tests.mkdir(exist_ok=True)
    (tests / "charge.rs").write_text("#[test] fn charge() { assert_eq!(swbpipe_units::charge(2), 3); }\n")
    parent = trial.commit(root)
    with source.open("a") as stream:
        stream.write(trial.RUST)
    (tests / "fee.rs").write_text("""
#[test] fn fee() {
    assert_eq!(swbpipe_units::fee(-1), 0);
    assert_eq!(swbpipe_units::fee(0), 0);
    assert_eq!(swbpipe_units::fee(1), 2);
}
""")
    return root, base, parent, trial.commit(root)


def test_assurance_history_carries_current_checks(assurance_history):
    root, _, _, _ = assurance_history
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "product/checks", MEMBER], cwd=ROOT)
    assert bytes(MEMBER) in tracked.split(b"\0")
    for entry in tracked.split(b"\0")[:-1]:
        path = os.fsdecode(entry)
        assert (root / path).read_bytes() == (ROOT / path).read_bytes(), path


def require_event_report(report, event, base, head, mode):
    assert (report["event"], report["base"], report["head"]) == (event, base, head)
    assert report.get("mode") == mode
    assert report["files"] == 1 and report["branches"] == 2 and report["failures"] == 0
    lines = report["coverage"]["product/crates/units/src/lib.rs"]["lines"]
    assert (1 in lines) == (event not in {"schedule", "workflow_dispatch"})
    if mode == "coverage":
        assert report["mutants"] == report["killed"] == 0
    else:
        assert report["mutants"] == report["killed"] > 0


def run_assurance_step(name, event, root, base, parent, head, *, part="whole", outputs=None):
    config = workflow(name)
    assert event in config["on"]
    job = config["jobs"]["assurance"]
    require_inherited_revisions(job)
    assert "if" not in job and job.get("needs") == ("changes" if name == HARNESS else None)
    [step] = [s for s in job["steps"] if "product.checks.assurance " in s.get("run", "")]
    require_assignments(job, name)

    fields = {"github.sha": head}
    if event == "pull_request":
        fields.update({"github.event.pull_request.head.sha": head, "github.event.pull_request.base.sha": base,
                       "github.sha": parent})
    elif event == "merge_group":
        fields.update({"github.event.merge_group.head_sha": head, "github.event.merge_group.base_sha": base,
                       "github.sha": parent})
    elif event == "push":
        assert config["on"][event] == {"branches": ["main"]}
        fields["github.event.before"] = base

    def resolve(expression):
        choices = expression.removeprefix("${{ ").removesuffix(" }}").split(" || ")
        return next((fields[key] for key in choices if fields.get(key)), "")

    env = {key: os.environ[key] for key in ("PATH", "HOME", "TMPDIR", "CARGO_HOME", "RUSTUP_HOME") if key in os.environ}
    env.update(EVENT=event, GIT_NO_LAZY_FETCH=step["env"]["GIT_NO_LAZY_FETCH"],
               HEAD_SHA=resolve(config["env"]["HEAD_SHA"]), BASE_SHA=resolve(config["env"]["BASE_SHA"]))
    first_parent = event in {"schedule", "workflow_dispatch"}
    assert env["HEAD_SHA"] == head and env["BASE_SHA"] == ("" if first_parent else base)
    with TemporaryDirectory() as folder:
        output = Path(folder) / "part"
        env.update(ASSURANCE_PART=part, GITHUB_OUTPUT=str(output))
        result = subprocess.run(["bash", "-e", "-c", step["run"]], cwd=root, env=env, text=True, capture_output=True)
        if result.returncode:
            assert not output.exists()
        else:
            [line] = output.read_text().splitlines()
            key, value = line.split("=", 1)
            assert key == part
            if outputs is not None:
                assert key not in outputs
                outputs[key] = value
            elif part == "whole":
                report = json.loads(result.stdout)
                assert assurance_outputs.matched({"outputs": {key: value}}, event, report["base"], head, base)
        return result


@pytest.mark.parametrize("name,event,mode", [
    (HARNESS, "pull_request", "coverage"),
    (HARNESS, "merge_group", "coverage"),
    (HARNESS, "push", "coverage+mutation"),
    (HARNESS, "workflow_dispatch", "coverage+mutation"),
    (NIGHTLY, "schedule", "coverage+mutation"),
    (NIGHTLY, "workflow_dispatch", "coverage+mutation"),
])
def test_hosted_assurance_modes(assurance_history, name, event, mode):
    from product.checks import assurance

    root, base, parent, head = assurance_history
    first_parent = event in {"schedule", "workflow_dispatch"}
    expected = (event, parent if first_parent else base, head, mode)
    report = assurance.run(root, event, "" if first_parent else base, head)
    report["failures"] = 0
    require_event_report(report, *expected)
    outputs = {}
    names = ("whole",) if event in ("pull_request", "merge_group") else PARTS
    for offset, part in enumerate(names):
        result = run_assurance_step(name, event, root, base, parent, head, part=part, outputs=outputs)
        assert result.returncode == 0, result.stderr
        portion = json.loads(result.stdout)
        assigned = report["results"][offset::len(names)]
        ordinary = sum(row["outcome"] == "killed" for row in assigned)
        interrupted = len(assigned) - ordinary
        assert portion == dict(report, part=part, total_sites=len(report["results"]), results=assigned,
                               mutants=ordinary, killed=ordinary, interruptions=interrupted, interrupted=interrupted)
    assert assurance_outputs.matched({"outputs": outputs}, event, expected[1], head, report["target"])
    for other in ("not-applicable", "coverage", "coverage+mutation"):
        if other != mode:
            with pytest.raises(AssertionError):
                require_event_report({**report, "mode": other}, *expected)
    del report["mode"]
    with pytest.raises(AssertionError):
        require_event_report(report, *expected)


def test_mixed_language_push_reassembles_the_ten_known_sites_once(tmp_path):
    import shutil
    from product.checks import test_assurance_trials as trial

    trial.seed(ROOT, tmp_path)
    copy_publisher(ROOT, tmp_path)
    shutil.copytree(ROOT / "product/checks", tmp_path / "product/checks", dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("__pycache__", "node_modules", "target", "dist"))
    base = trial.commit(tmp_path)
    head = trial.fixture(tmp_path, "complete")
    outputs = {}
    ordered = [None] * 10
    for offset, part in enumerate(PARTS):
        result = run_assurance_step(HARNESS, "push", tmp_path, base, base, head, part=part, outputs=outputs)
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report["files"] == 2 and report["branches"] == 4 and report["total_sites"] == 10
        assert report["mutants"] == report["killed"] == len(ordered[offset::4])
        assert report["interruptions"] == report["interrupted"] == report["failures"] == 0
        ordered[offset::4] = report["results"]
    assert assurance_outputs.matched({"outputs": outputs}, "push", base, head, None)
    trial.check_sites(dict(report, results=ordered, mutants=len(ordered)))


def test_ordinary_review_requires_effective_tests_on_the_whole_pr(tmp_path, monkeypatch):
    import shutil
    import sys
    from product.checks import assurance, changeset, policy, structure
    from product.checks.test_assurance_trials import WINDOW, commit, seed

    seed(ROOT, tmp_path)
    copy_publisher(ROOT, tmp_path)
    shutil.copytree(ROOT / "product/checks", tmp_path / "product/checks", dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("__pycache__", "node_modules", "target", "dist"))
    config = tmp_path / "product/tsconfig.json"
    options = json.loads(config.read_bytes())
    options["compilerOptions"]["jsx"] = "react-jsx"
    config.write_text(json.dumps(options))
    record = tmp_path / structure.RECORD
    record.write_text(record.read_text().replace("`product/window/tables/` | planned",
                                                 "`product/window/tables/` | built"))
    base = commit(tmp_path)
    row = next(line for line in record.read_text().splitlines() if line.startswith("| IF-28 |"))
    record.write_text(record.read_text().replace(row, row + "\n" + row.replace("IF-28 | MOD-25", "IF-99 | MOD-24")))
    advanced = commit(tmp_path)
    assert "MOD-24" in policy.inventory(tmp_path, advanced).publishers
    changeset.git(tmp_path, "switch", "--quiet", "--detach", base)
    source = "product/window/tables/src/fee.tsx"
    test = "product/window/tables/src/fee.boundary.test.tsx"
    (tmp_path / source).parent.mkdir()
    (tmp_path / source).write_text(WINDOW)
    checks = ('import { test } from "node:test";\nimport { strictEqual } from "node:assert";\n'
              'import { fee } from "./fee.js";\n'
              'test("fee", () => { strictEqual(fee(1), 2); strictEqual(fee(0), 0); });\n')
    (tmp_path / test).write_text(checks)
    strong = commit(tmp_path)
    route = policy.evaluate(tmp_path, base, strong, changeset.between(tmp_path, base, strong), target=base)
    expected = dict(module="MOD-24", implementation=[source], new_tests=[test])
    assert route["review_required"] and (route["base"], route["head"]) == (base, strong)
    assert route["triggers"] == [] and route["ordinary_candidate"] == expected
    result = run_assurance_step(HARNESS, "pull_request", tmp_path, base, base, strong)
    assert result.returncode == 0, result.stderr
    report = json.loads(result.stdout)
    assert (report["base"], report["head"]) == (base, strong)
    assert report["mode"] == "coverage+mutation" and report["mutants"] == report["killed"] == 5
    assert report["ordinary_review_gate"] == expected
    assert route["target"] == report["target"] == base

    stale = run_assurance_step(HARNESS, "pull_request", tmp_path, advanced, base, strong)
    assert stale.returncode == 0, stale.stderr
    stale_report = json.loads(stale.stdout)
    assert (stale_report["target"], stale_report["base"], stale_report["head"]) == (advanced, base, strong)
    assert stale_report["ordinary_review_gate"] is None and stale_report["mode"] == "coverage"
    static = subprocess.check_output([sys.executable, "-B", "-m", "product.checks.policy",
                                      "--event", "pull_request", "--head", strong, "--base", advanced], cwd=tmp_path)
    assert json.loads(static)["ordinary_candidate"] is None

    # Why: Both arms still run, but the change from a strict to an inclusive comparison now survives.
    (tmp_path / test).write_text(checks.replace("fee(0)", "fee(-1)"))
    weak = commit(tmp_path)
    def reject_survivor():
        failed = run_assurance_step(HARNESS, "pull_request", tmp_path, base, strong, weak)
        observed = json.loads(failed.stdout)
        assert failed.returncode != 0 and "survivor" in failed.stderr
        assert observed["ordinary_review_gate"] is None
        assert {m["outcome"] for m in observed["results"]} == {"killed", "survivor"}

    reject_survivor()
    script = tmp_path / "product/checks/assurance.py"
    original = script.read_text()
    try:
        script.write_text(original.replace("        require_success(issues)", "        require_success([])"))
        with pytest.raises(AssertionError):
            reject_survivor()
    finally:
        script.write_text(original)
    report = assurance.run(tmp_path, "pull_request", strong, weak)
    assert report["ordinary_review_gate"] is None and report["mode"] == "not-applicable"
    (tmp_path / test).write_text(checks.replace("strictEqual(fee(0), 0);", ""))
    missed = commit(tmp_path)

    def reject_missed_branch():
        report, issues = assurance.assess(tmp_path, "merge_group", base, missed)
        assert report["ordinary_review_gate"] is None and any(i.kind == "branch" for i in issues)

    reject_missed_branch()
    with monkeypatch.context() as altered:
        altered.setattr(assurance, "coverage", lambda source: [])
        with pytest.raises(AssertionError):
            reject_missed_branch()
    (tmp_path / test).write_text(checks)
    (tmp_path / source).with_name("label.ts").write_text("export type Label = string;\n")
    partial = commit(tmp_path)

    def require_review():
        report = assurance.run(tmp_path, "pull_request", base, partial)
        assert report["ordinary_review_gate"] is None and report["mode"] == "coverage"

    require_review()
    monkeypatch.setattr(policy, "evaluate", lambda *args, **kwargs: route)
    with pytest.raises(AssertionError):
        require_review()


def test_analysis_needs_base_blobs_without_fetching(assurance_history, tmp_path):
    origin, _, base, head = assurance_history
    jobs = workflow(HARNESS)["jobs"]
    safety = jobs["safety"]["steps"][-1]
    action = load(ROOT / safety["uses"] / "action.yml")["runs"]["steps"]
    commands = [step["run"] for step in action if "product.checks." in step.get("run", "")
                and "--event" in step["run"]]
    assert len(commands) == 3 and safety["env"]["GIT_NO_LAZY_FETCH"] == "1"
    [assurance] = [step for step in jobs["assurance"]["steps"] if "product.checks.assurance " in step.get("run", "")]
    assert assurance["env"]["GIT_NO_LAZY_FETCH"] == "1"
    commands.append(assurance["run"])
    subprocess.run(["git", "config", "uploadpack.allowFilter", "true"], cwd=origin, check=True)
    old = subprocess.check_output(["git", "rev-parse", f"{base}:product/crates/units/src/lib.rs"],
                                  cwd=origin, text=True).strip()
    for partial in (False, True):
        repo = tmp_path / ("partial" if partial else "complete")
        options = ["--filter=blob:none"] if partial else []
        subprocess.run(["git", "clone", "-q", *options, origin.as_uri(), str(repo)], check=True)
        missing = subprocess.check_output(["git", "rev-list", "--objects", "--missing=print", base],
                                          cwd=repo, text=True).splitlines()
        assert (f"?{old}" in missing) == partial
        for command in commands:
            env = dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="", EVENT="pull_request",
                       ASSURANCE_PART="whole", GITHUB_OUTPUT=str(tmp_path / "part"),
                       BASE_SHA=base, HEAD_SHA=head)
            env.pop("PYTHONPATH", None)
            result = subprocess.run(["bash", "-e", "-c", command], cwd=repo, env=env, text=True, capture_output=True)
            if partial:
                assert result.returncode != 0, command
            else:
                assert result.returncode == 0, result.stderr
                report = json.loads(result.stdout)
                assert (report["base"], report["head"]) == (base, head)
