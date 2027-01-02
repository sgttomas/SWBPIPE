"""Hosted build, safety routes, job results and issue permissions (DEL-01-01)."""
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys

import pytest
import yaml

import documentation_ci
import nightly_report
import numerical_outputs
import reader_outputs
import workspace_outputs

ROOT = Path(__file__).resolve().parents[2]
GITHUB = ROOT / ".github"
HARNESS = "governance-harness"
NIGHTLY = "nightly-full-ci"
WATCH = "main-watch"
WORKSPACE = "./.github/actions/check-workspace"
SAFETY = "./.github/actions/check-safety"
PRODUCT_JOBS = {"workspace", "workspace-plan", "workspace-cases"}
ROUTING_FILES = ("/tools/", "/product/checks/*.py", "/product/checks/outside.json", "/product/**/swbpipe-checks.json",
                 "/product/checks/hygiene-requirements.txt", "/product/**/*.rs")
RESULTS = {"RESULTS": "${{ toJSON(needs) }}"}
EVENT = {"EVENT": "${{ github.event_name }}"}
ANALYSIS = {**EVENT, "GIT_NO_LAZY_FETCH": "1"}
PYTHON = {"uses": "actions/setup-python@v6", "with": {"python-version": "3.13"}}
# Why: No other condition may skip a Mac job, and the nightly has none.
UNPROVED = "needs.changes.outputs.evidence == ''"
DECL_CONDITION = "needs.reader-plan.outputs.declarations != '' && needs.reader-plan.outputs.declarations != '[]' && " + UNPROVED
NUM_CONDITION = "needs.reader-plan.outputs.numerical == 'selected' && " + UNPROVED
DECL_MATRIX = "${{ fromJSON((needs.reader-plan.outputs.declarations != '' && needs.reader-plan.outputs.declarations != '[]') && needs.reader-plan.outputs.declarations || '[\"native\"]') }}"
MAC_CONDITION = {
    HARNESS: "needs.changes.outputs.documents == '' && " + UNPROVED,
    NIGHTLY: None,
}
DECL_CONDITIONS = {HARNESS: DECL_CONDITION, NIGHTLY: None}
NUM_CONDITIONS = {HARNESS: NUM_CONDITION, NIGHTLY: None}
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
        permitted = (["- uses: actions/cache/restore@v5", "- uses: actions/cache/save@v5"]
                     if path == ROOT / WORKSPACE / "action.yml" else [])
        assert [line.strip() for line in contents.splitlines() if "actions/cache" in line.lower()] == permitted
        for retired in ("restore-keys", "crate-check-v1-", "build_cache.py",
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
                    "sparse-checkout": "\n".join(ROUTING_FILES) + "\n",
                    "sparse-checkout-cone-mode": "false",
                }
            elif name in ("safety", "reader-plan", "readers", "repository-regressions", "declarations", "native-build", "numerical"):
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
    git(work, "sparse-checkout", "set", "--no-cone", *ROUTING_FILES)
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
                assert out.read_text() == f"mode=product\nbase={old if event == 'push' else ''}\n"
            else:
                require_name_block(result, sensitive)
                assert not plan.exists() and not out.exists()


CHECK_NAMES = {
    HARNESS: {
        "changes": "Route and document checks",
        "safety": "Safety scans and Python syntax",
        "workspace": "Product workspace",
        "workspace-plan": "Workspace selection",
        "workspace-cases": "Case solving and window tests",
        "reader-plan": "Reader and numerical selection",
        "numerical": "Numerical change and independent references (${{ matrix.part }})",
        "readers": "External readers, generators and check regressions",
        "declarations": "Declared readers (${{ matrix.part }})",
        "native-build": "Native build and window assets",
        "harness": "harness",
    },
    NIGHTLY: {
        "safety": "Safety scans and Python syntax",
        "workspace": "Product workspace",
        "workspace-plan": "Workspace selection",
        "workspace-cases": "Case solving and window tests",
        "numerical": "Numerical change and independent references (${{ matrix.part }})",
        "repository-regressions": "Repository regressions",
        "declarations": "Declared readers (${{ matrix.part }})",
        "native-build": "Native build and window assets",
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
    install = {"name": "Install source parsers",
               "run": "python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt"}
    assert changes["steps"][1:4] == [PYTHON, install, route]
    guard = "needs.changes.outputs.documents != '' || contains(needs.changes.outputs.evidence, ':delta:')"
    assert jobs["harness"]["steps"][1:3] == [{**PYTHON, "if": guard}, {**install, "if": guard}]
    assert checkout(jobs["harness"])["sparse-checkout"].splitlines()[1:] == list(ROUTING_FILES[1:])
    docs = "steps.classify.outputs.mode == 'documentation'"
    [verify] = [step for step in changes["steps"] if "documentation_ci.py verify" in step.get("run", "")]
    assert verify["id"] == "documents"
    assert verify["run"] == "python3 tools/software_workflow/documentation_ci.py verify --plan documentation-ci-plan.json --impact"
    assert verify["if"] == docs
    assert changes["steps"][4:6] == [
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
    roots = documentation_ci.document_roots(ROOT, "HEAD") - {"docs/", *documentation_ci.BUILD_INPUT_DOCUMENTS}
    excluded = {f"!/{path}" for path in roots if not documentation_ci.document_markdown(path)}
    for name in (HARNESS, NIGHTLY):
        for key, role in (("workspace", "primary"), ("workspace-cases", "cases"), ("workspace-plan", "plan")):
            job = workflow(name)["jobs"][key]
            assert job["runs-on"] == ("ubuntu-latest" if role == "plan" else "macos-26")
            assert job["timeout-minutes"] == ("10" if role == "plan" else "150")
            options = checkout(job)
            assert options["fetch-depth"] == "0"
            assert options["filter"] == "blob:none"
            assert options["sparse-checkout-cone-mode"] == "false"
            patterns = options["sparse-checkout"].splitlines()
            assert patterns == list(documentation_ci.BUILD_SPARSE_CHECKOUT)
            standalone = {p for p in patterns if p.startswith("!/")} - {"!/execution/", "!/docs/**/*.md", "!/*.md"}
            assert standalone == excluded
            assert job["steps"][1] == {"uses": WORKSPACE, "id": "check", "with": {"role": role}}
            fields = ("primary", "cases") if role == "plan" else (role,)
            assert job["outputs"] == {k: "${{ steps.check.outputs." + k + " }}" for k in fields}
            if name == HARNESS and role == "plan":
                assert job["steps"][2:] == [{
                    "name": "Confirm single Mac selection", "if": "steps.check.outputs.cases == 'none'",
                    "env": {"PRIMARY": "${{ steps.check.outputs.primary }}"},
                    "run": '[[ "$PRIMARY" == primary:single:* ]]',
                }]
            else:
                assert len(job["steps"]) == 2

    manifest = load(ROOT / WORKSPACE / "action.yml")
    assert manifest["inputs"]["role"]["required"] == "true"
    assert {key: value["value"] for key, value in manifest["outputs"].items()} == {
        key: "${{ steps.workspace.outputs." + key + " }}" for key in ("primary", "cases")}
    action = manifest["runs"]
    require_inherited_revisions(action)
    assert action["using"] == "composite"
    platform, *tools, restore, build, save = action["steps"]
    assert_toolchain(tools)
    assert tools[:2] == [PYTHON, {"name": "Check changed paths", "shell": "bash", "run": PATH_CHECK}]
    assert tools[2] == {"name": "Install source parsers", "shell": "bash", "run": PARSERS}
    paths = "~/.cargo/registry/cache/index.crates.io-*/*.crate\n~/.npm/_cacache\n"
    key = ("swbpipe-downloads-v1-${{ runner.os }}-${{ runner.arch }}-rust1.97.1-node24-"
           "${{ hashFiles('product/Cargo.lock') }}-${{ hashFiles('product/package-lock.json') }}")
    assert restore == {"uses": "actions/cache/restore@v5", "id": "downloads", "with": {"key": key, "path": paths}}
    assert save == {
        "uses": "actions/cache/save@v5",
        "if": ("success() && github.repository == 'sgttomas/SWBPIPE' && github.ref == 'refs/heads/main' && "
               "(github.event_name == 'push' || github.event_name == 'schedule') && "
               "(inputs.role == 'plan' || inputs.role == 'primary') && "
               "steps.downloads.outputs.cache-hit != 'true' && steps.downloads.outputs.cache-primary-key != ''"),
        "with": {"key": "${{ steps.downloads.outputs.cache-primary-key }}", "path": paths},
    }
    for step in action["steps"][:-1]:
        assert "if" not in step and "continue-on-error" not in step
        assert "${{" not in step.get("run", "")
    assert platform["env"] == {"ROLE": "${{ inputs.role }}"}
    for role in ("primary", "cases", "plan"):
        for system, arch in (("macOS", "ARM64"), ("Linux", "X64"), ("Linux", "ARM64"), ("macOS", "X64")):
            env = dict(os.environ, RUNNER_OS=system, RUNNER_ARCH=arch, ROLE=role)
            r = subprocess.run(["bash", "-e", "-c", platform["run"]], env=env, capture_output=True)
            valid = system == "Linux" if role == "plan" else (system, arch) == ("macOS", "ARM64")
            assert (r.returncode == 0) == valid
    assert platform["shell"] == build["shell"] == "bash" and "working-directory" not in build
    assert build["id"] == "workspace"
    assert build["env"] == {"ROLE": "${{ inputs.role }}", "NODE_OPTIONS": "--max-old-space-size=8192"}
    assert build["run"] == ('python3 tools/ci/crate_check.py --hosted "$ROLE" --event "$GITHUB_EVENT_NAME" '
                            '--base "${BASE_SHA:-}" --head "${HEAD_SHA:-$GITHUB_SHA}"')


def aggregate_command(jobs, name):
    job = jobs[name]
    assert job["if"] == "always()"
    assert set(job["needs"]) == set(jobs) - {name}
    step = job["steps"][-1]
    assert [s for s in job["steps"] if "run" in s and "if" not in s] == [step]
    assert step["env"] == RESULTS
    return step["run"]


ATTEMPT = {"GITHUB_RUN_ID": "310", "GITHUB_RUN_ATTEMPT": "2"}


def add_workspace(results, event, *, base="a" * 40, head="b" * 40, target=None, single=False):
    """Build the expected wire format independently of the workspace publisher."""
    target = target or base
    mode = "single" if single else "split"
    pair = f"{event}:{base}:{head}:{target}:310:2"
    groups = {"primary": "2:" + "6" * 64, "cases": "1:" + "7" * 64}
    if single:
        groups["cases"] = "0:" + sha256(b"[]").hexdigest()
    plan = sha256(json.dumps(groups, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    records = {key: f"{key}:{mode}:{pair}:{plan}:{value}" for key, value in groups.items()}
    results["workspace"] = {"result": "success", "outputs": {"primary": records["primary"]}}
    if single:
        records["cases"] = "none"
        results["workspace-cases"] = {"result": "skipped", "outputs": {}}
    else:
        results["workspace-cases"] = {"result": "success", "outputs": {"cases": records["cases"]}}
    results["workspace-plan"] = {"result": "success", "outputs": records}


def add_reader_plan(results, event, *, base="a" * 40, head="b" * 40, target=None,
                    numerical=True, active=None, digest="f" * 64):
    """Build the Ubuntu reader-plan outputs and matching declaration/numerical job states."""
    target = base if target is None else target
    active = reader_outputs.DECLARATION_PARTS if active is None else tuple(active)
    parts_csv = ",".join(active) if active else "none"
    env = {**ATTEMPT, "GITHUB_EVENT_NAME": event, "HEAD_SHA": head,
           "BASE_SHA": "" if event == "workflow_dispatch" else target}
    outputs = reader_outputs.plan_outputs(env, base, head, digest, numerical=numerical, active=active, target=target)
    results["reader-plan"] = {"result": "success", "outputs": outputs}
    selection = "selected" if numerical else "not-selected"
    if not active:
        results["declarations"] = {"result": "skipped", "outputs": {}}
    else:
        results["declarations"] = {
            "result": "success",
            "outputs": {part: (f"{part}:{base}:{head}:{target}:{selection}:{parts_csv}:{digest}" if part in active else "")
                        for part in reader_outputs.DECLARATION_PARTS},
        }
    if not numerical:
        results["numerical"] = {"result": "skipped", "outputs": {}}
    else:
        results["numerical"] = {"result": "success", "outputs": fingerprints()}


@pytest.mark.parametrize("mode", ["documentation", "product"])
def test_harness_requires_every_job_it_waits_on(mode):
    jobs = workflow(HARNESS)["jobs"]
    assert jobs["harness"]["name"] == "harness"
    command = aggregate_command(jobs, "harness")
    assert command == "python3 tools/software_workflow/documentation_ci.py aggregate"
    assert set(documentation_ci.PRODUCT_JOBS) == PRODUCT_JOBS
    for name in PRODUCT_JOBS:
        cases = name == "workspace-cases"
        assert jobs[name]["needs"] == (["changes", "workspace-plan"] if cases else "changes")
        condition = "needs.changes.outputs.mode == 'product'"
        if cases:
            condition += " && needs.workspace-plan.outputs.cases != 'none'"
        assert jobs[name]["if"] == condition + ("" if name == "workspace-plan" else " && " + UNPROVED)

    def green(results):
        env = {**os.environ, **ATTEMPT, "RESULTS": json.dumps(results), "HEAD_SHA": "b" * 40, "BASE_SHA": "a" * 40,
               "GITHUB_EVENT_NAME": "pull_request"}
        return subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env).returncode == 0

    expected = {name: {"result": "skipped" if name in PRODUCT_JOBS and mode == "documentation" else "success"}
                for name in jobs["harness"]["needs"]}
    expected["changes"]["outputs"] = {"mode": mode}
    add_reader_plan(expected, "pull_request")
    add_reader_records(expected, "readers", reader_records())
    if mode == "product":
        add_workspace(expected, "pull_request")
    assert green(expected)
    dropped = deepcopy(jobs)
    dropped["harness"]["needs"].remove("safety")
    with pytest.raises(AssertionError):
        aggregate_command(dropped, "harness")
    del dropped["safety"]
    assert not green({key: value for key, value in expected.items() if key in dropped["harness"]["needs"]})
    for name in ("changes", "reader-plan", "readers", "declarations", "native-build", "safety", "numerical", *PRODUCT_JOBS):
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
    for name in ("safety", *PRODUCT_JOBS, "repository-regressions", "declarations", "native-build", "numerical"):
        assert "if" not in jobs[name] and "needs" not in jobs[name]
    steps = jobs["repository-regressions"]["steps"]
    assert_toolchain(steps)
    assert all("if" not in step for step in steps)
    verify_reader_jobs(jobs, NIGHTLY)
    assert aggregate_command(jobs, "verdict") == "python3 tools/software_workflow/nightly_report.py verdict"

@pytest.mark.parametrize("workflow_name, job_name", [(HARNESS, "readers"), (NIGHTLY, "repository-regressions")])
def test_reference_generators_require_apple_silicon(workflow_name, job_name):
    job = workflow(workflow_name)["jobs"][job_name]
    assert job["runs-on"] == "macos-26"
    assert_apple_silicon(job["steps"][1])


PARSERS = "python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt"
CANDIDATE = '--event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"'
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
def test_safety_and_native_build_environment(name, reader, route):
    config = workflow(name)
    action = load(ROOT / SAFETY / "action.yml")["runs"]
    require_protections(config, action, name, reader, route)
    for job_name in ("safety", reader, "declarations", "native-build", "numerical",
                     *(("reader-plan",) if name == HARNESS else ())):
        changed = deepcopy(config)
        checkout(changed["jobs"][job_name])["filter"] = "blob:none"
        with pytest.raises(AssertionError):
            require_protections(changed, action, name, reader, route)
    changed = deepcopy(config)
    changed["jobs"]["safety"]["runs-on"] = "macos-26"
    with pytest.raises(AssertionError):
        require_protections(changed, action, name, reader, route)

    for command in ("python3 -m pip install pyyaml==6.0.3", PARSERS):
        changed = deepcopy(config)
        changed["jobs"]["native-build"]["steps"].insert(-1, {"run": command})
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
    for job in ("safety", reader, "declarations", "native-build", "numerical",
                *(("reader-plan",) if name == HARNESS else ())):
        for step in config["jobs"][job]["steps"]:
            weakened = deepcopy(config)
            weakened["jobs"][job]["steps"].remove(step)
            require_removal_detected(step, weakened, action)


def fingerprints():
    base, head = "a" * 40, "b" * 40
    return {kind + "_" + side: f"{side}:{base}:{head}:" + value
            for kind in ("clean", "worker") for side, value in (("base", "c" * 64), ("head", "d" * 64))}


READER_PARTS = ["checks", "native", "reference", "window", "panels"]


def reader_records(selected="selected", active=None):
    parts = reader_outputs.DECLARATION_PARTS if active is None else tuple(active)
    parts_csv = ",".join(parts) if parts else "none"
    return {part: f"{part}:{'a' * 40}:{'b' * 40}:{'a' * 40}:{selected}:{parts_csv}:{'f' * 64}" for part in READER_PARTS}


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
        reader_outputs.publish("checks", base, head, digest, numerical=True)
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    for part in READER_PARTS:
        reader_outputs.publish(part, base, head, digest, numerical=True)
    expected = [f"{key}={value}" for key, value in reader_records().items()]
    for part, old, new, value in [("other", base, head, digest), ("window", base, head, None),
                                  ("native", base, head, digest + "\nchecks=passed"),
                                  ("reference", head, head, digest), ("checks", base, None, digest),
                                  ("panels", "unknown", head, digest)]:
        with pytest.raises(ValueError):
            reader_outputs.publish(part, old, new, value, numerical=True)
    for bad_active in (("panels", "native"), ("other",)):
        with pytest.raises(ValueError):
            reader_outputs.publish("checks", base, head, digest, numerical=True, active=bad_active)
    assert output.read_text().splitlines() == expected
    subset = tmp_path / "subset"
    monkeypatch.setenv("GITHUB_OUTPUT", str(subset))
    reader_outputs.publish("checks", base, head, digest, numerical=False, active=("window",))
    reader_outputs.publish("checks", base, head, digest, numerical=False, active=())
    assert subset.read_text().splitlines() == [
        f"checks=checks:{base}:{head}:{base}:not-selected:window:{digest}",
        f"checks=checks:{base}:{head}:{base}:not-selected:none:{digest}",
    ]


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
    results["numerical"]["outputs"] = fingerprints()

    def accepts(records, swap=False, target="a" * 40):
        if name == HARNESS:
            add_reader_plan(results, event, target=target)
        add_reader_records(results, reader, records)
        if swap:
            results[reader], results["declarations"] = results["declarations"], results[reader]
        add_workspace(results, event, target=target)
        env = {**os.environ, **ATTEMPT, "GITHUB_EVENT_NAME": event, "BASE_SHA": target if name == HARNESS else "",
               "HEAD_SHA": "b" * 40, "RESULTS": json.dumps(results)}
        run = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env)
        assert b"Traceback" not in run.stderr
        return run.returncode == 0

    valid = reader_records()
    assert accepts(valid)
    assert not accepts(valid, swap=True)
    assert not accepts(reader_records("not-selected"))
    if name == HARNESS:
        tip = "e" * 40
        assert not accepts(valid, target=tip)
        advanced = {key: value.replace(":" + "a" * 40 + ":selected", f":{tip}:selected")
                    for key, value in valid.items()}
        assert accepts(advanced, target=tip)
        assert not accepts(advanced)
    for missing in (None, {}, [], {**valid, "other": "unplanned"}):
        assert not accepts(missing)
    for part, entry in valid.items():
        assert not accepts({key: value for key, value in valid.items() if key != part})
        for wrong in (None, "", entry + " ", entry[:-1] + "e", entry.replace(part + ":", "other:")):
            assert not accepts({**valid, part: wrong})
    for old, new in [("a" * 40, "e" * 40), ("b" * 40, "d" * 40), ("f" * 64, "invalid"),
                     ("native,reference,window,panels", "panels,native"),
                     ("native,reference,window,panels", "invalid")]:
        assert not accepts({k: v.replace(old, new) for k, v in valid.items()})
    assert not accepts({**valid, "checks": valid["checks"].replace("native,reference,window,panels", "window")})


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
        unselected = bool(outputs and all(v.endswith(":not-selected") for v in outputs.values()))
        if workflow_name == HARNESS:
            plan_event = event if event != "schedule" else "pull_request"
            add_reader_plan(results, plan_event, numerical=not (unselected and plan_event != "workflow_dispatch"))
            results["numerical"] = {"result": "success", "outputs": outputs}
        else:
            results["numerical"]["outputs"] = outputs
        records = reader_records("not-selected" if unselected else "selected")
        add_reader_records(results, "readers" if workflow_name == HARNESS else "repository-regressions", records)
        if workflow_name == HARNESS and unselected:
            results["declarations"]["result"] = "success"
        add_workspace(results, event)
        env = {**os.environ, **ATTEMPT, "HEAD_SHA": "b" * 40, "BASE_SHA": "a" * 40,
               "RESULTS": json.dumps(results), "GITHUB_EVENT_NAME": event}
        full = workflow_name == NIGHTLY or event not in ("pull_request", "merge_group", "push")
        assert numerical_outputs.matched(results["numerical"], env["HEAD_SHA"], full=full) == (expected == 0)
        completed = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env)
        if workflow_name == HARNESS and unselected:
            assert completed.returncode == 1
            return
        permitted = event in ("schedule", "workflow_dispatch") if workflow_name == NIGHTLY else event != "schedule"
        assert completed.returncode == (expected if permitted else 1), (outputs, completed.stderr)

    valid = fingerprints()
    unselected = {key: value.rsplit(":", 1)[0] + ":not-selected" for key, value in valid.items()}
    for event in ("pull_request", "merge_group", "push", "workflow_dispatch", "schedule"):
        check(valid, 0, event)
        allowed = workflow_name == HARNESS and event in ("pull_request", "merge_group", "push")
        check(unselected, 0 if allowed else 1, event)
        if workflow_name == HARNESS and event in ("pull_request", "merge_group", "push"):
            skipped = deepcopy(results)
            add_reader_plan(skipped, event, numerical=False)
            skipped["readers"]["outputs"] = {"checks": reader_records("not-selected")["checks"]}
            add_workspace(skipped, event)
            env = {**os.environ, **ATTEMPT, "HEAD_SHA": "b" * 40, "BASE_SHA": "a" * 40,
                   "RESULTS": json.dumps(skipped), "GITHUB_EVENT_NAME": event}
            assert subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, env=env).returncode == 0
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
    expected_matrix = DECL_MATRIX if workflow == HARNESS else READER_PARTS[1:]
    assert declarations["strategy"] == {"fail-fast": "false", "matrix": {"part": expected_matrix}}
    assert original["steps"][:-1] == declarations["steps"][:-1]
    revisions = '--head "$GITHUB_SHA"' if workflow == NIGHTLY else '--base "$BASE_SHA" --head "$HEAD_SHA"'
    for job, parts, label, condition, needs in (
            (original, ["checks"], "checks", MAC_CONDITION[workflow], "changes" if workflow == HARNESS else None),
            (declarations, READER_PARTS[1:], "${{ matrix.part }}", DECL_CONDITIONS[workflow],
             ["changes", "reader-plan"] if workflow == HARNESS else None)):
        assert job["runs-on"] == "macos-26" and job["timeout-minutes"] == "75"
        assert job.get("if") == condition
        assert job.get("needs") == needs
        assert job["outputs"] == {part: "${{ steps.verify.outputs." + part + " }}" for part in parts}
        final = job["steps"][-1]
        assert final == {"name": final["name"], "id": "verify", "env": {"READER_PART": label},
                         "run": 'python3 -m product.checks.change --external --group readers '
                                f'--event "$GITHUB_EVENT_NAME" {revisions} --reader-part "$READER_PART"'}


def verify_numerical_job(job, workflow):
    assert job["runs-on"] == "macos-26" and job.get("if") == NUM_CONDITIONS[workflow]
    assert job["timeout-minutes"] == "75"
    assert job["strategy"] == {"fail-fast": "false", "matrix": {"part": ["comparison", "base", "head"]}}
    assert job["outputs"] == {name: "${{ steps.verify.outputs." + name + " }}" for name in fingerprints()}
    assert job.get("needs") == (["changes", "reader-plan"] if workflow == HARNESS else None)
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
    for job in (safety, jobs[reader], jobs["declarations"], jobs["native-build"], jobs["numerical"]):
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
    assets = jobs["native-build"]
    assert assets["runs-on"] == "macos-26" and assets.get("if") == MAC_CONDITION[name]
    assert assets.get("needs") == ("changes" if name == HARNESS else None)
    checks = assets["steps"]
    assert_toolchain(checks)
    assert checks[1].get("name") == "Check test platform"
    assert_apple_silicon(checks[1])
    if name == NIGHTLY:
        assert checks[2:4] == [PYTHON, {"name": "Check changed paths", "run": PATH_CHECK}]
    assert len(checks) == (7 if name == NIGHTLY else 6)
    assert checks[-1] == {"name": checks[-1]["name"], "env": {"GIT_NO_LAZY_FETCH": "1"},
                          "run": 'python3 -B -S -m product.checks.native_build --head "$HEAD_SHA"'}
    assert "strategy" not in assets and "continue-on-error" not in assets
    assert "assurance" not in jobs
    verify_reader_jobs(jobs, name)
    if name == HARNESS:
        rp = jobs["reader-plan"]
        assert rp["runs-on"] == "ubuntu-latest" and rp["needs"] == "changes"
        assert rp["if"] == "needs.changes.outputs.documents == ''"
        assert rp["timeout-minutes"] == "10"
        assert len(rp["steps"]) == 12
        assert rp["steps"][0].get("uses", "").startswith("actions/checkout@")
        options = checkout(rp)
        assert options["fetch-depth"] == "0" and "filter" not in options and "sparse-checkout" not in options
        assert all("if" not in step and "continue-on-error" not in step for step in rp["steps"][:7])
        assert rp["outputs"] == {k: "${{ steps.plan.outputs." + k + " }}"
                                 for k in ("plan", "declarations", "numerical", *reader_outputs.DECLARATION_PARTS)}
        assert_toolchain(rp["steps"])
        assert rp["steps"][1:3] == [PYTHON, {"name": "Check changed paths", "run": PATH_CHECK}]
        assert rp["steps"][5]["run"] == PARSERS
        assert rp["steps"][6] == {
            "name": "Resolve reader and numerical selection", "id": "plan",
            "run": 'python3 -m product.checks.change --plan --event "$GITHUB_EVENT_NAME" --base "$BASE_SHA" --head "$HEAD_SHA"',
        }
        confirm_steps = rp["steps"][7:]
        assert [s["name"] for s in confirm_steps] == [
            *(f"Confirm empty declaration part {p}" for p in reader_outputs.DECLARATION_PARTS),
            "Confirm no numerical comparison selected",
        ]
        for step, part in zip(confirm_steps[:4], reader_outputs.DECLARATION_PARTS, strict=True):
            assert step["if"] == f"steps.plan.outputs.{part} == 'none'"
            assert step["env"] == {"PLAN": "${{ steps.plan.outputs.plan }}"}
            assert step["run"] == (
                f'IFS=: read -r _ _ _ _ _ _ _ _ parts _ <<< "$PLAN"; '
                f'[[ -n "$parts" && ",$parts," != *",{part},"* ]]'
            )
        assert confirm_steps[4]["if"] == "steps.plan.outputs.numerical == 'not-selected'"
        assert confirm_steps[4]["env"] == {"PLAN": "${{ steps.plan.outputs.plan }}"}
        assert confirm_steps[4]["run"] == 'IFS=: read -r _ _ _ _ _ _ _ sel _ _ <<< "$PLAN"; [[ "$sel" == "not-selected" ]]'


def test_analysis_needs_base_blobs_without_fetching(tmp_path):
    import shutil
    from product.checks.test_export import seed, save

    origin = tmp_path / "origin"
    origin.mkdir()
    seed(ROOT, origin)
    shutil.copytree(ROOT / "product/checks", origin / "product/checks", dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("__pycache__", "node_modules", "target", "dist"))
    scanner = Path("tools/validation/validate_run_record_leaks.py")
    (origin / scanner.parent).mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / scanner, origin / scanner)
    source = origin / "product/crates/units/src/lib.rs"
    source.write_text("pub fn amount() -> u8 { 41 }")
    base = save(origin)
    source.write_text("pub fn amount() -> u8 { 42 }")
    head = save(origin)
    jobs = workflow(HARNESS)["jobs"]
    safety = jobs["safety"]["steps"][-1]
    action = load(ROOT / safety["uses"] / "action.yml")["runs"]["steps"]
    commands = [step["run"] for step in action if "product.checks." in step.get("run", "")
                and "--event" in step["run"]]
    assert len(commands) == 3 and safety["env"]["GIT_NO_LAZY_FETCH"] == "1"
    subprocess.run(["git", "config", "uploadpack.allowFilter", "true"], cwd=origin, check=True)
    old = subprocess.check_output(["git", "rev-parse", f"{base}:product/crates/units/src/lib.rs"],
                                  cwd=origin, text=True).strip()
    for partial in (False, True):
        repo = tmp_path / ("partial" if partial else "complete")
        options = ["--filter=blob:none"] if partial else []
        # Why: Only setup reads missing checkout blobs, from the private file remote.
        setup = dict(os.environ, GIT_ALLOW_PROTOCOL="file", GIT_NO_LAZY_FETCH="0")
        subprocess.run(["git", "clone", "-q", *options, origin.as_uri(), str(repo)], env=setup, check=True)
        missing = subprocess.check_output(["git", "rev-list", "--objects", "--missing=print", base],
                                          cwd=repo, text=True).splitlines()
        assert (f"?{old}" in missing) == partial
        for command in commands:
            env = dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="", EVENT="pull_request",
                       BASE_SHA=base, HEAD_SHA=head)
            env.pop("PYTHONPATH", None)
            result = subprocess.run(["bash", "-e", "-c", command], cwd=repo, env=env, text=True, capture_output=True)
            if partial:
                assert result.returncode != 0, command
            else:
                assert result.returncode == 0, result.stderr
                report = json.loads(result.stdout)
                assert (report["base"], report["head"]) == (base, head)


def test_assignment_covers_only_selected_commands_with_both_app_surfaces(tmp_path):
    from tools.ci import crate_check

    product = tmp_path / "product"
    native = {"app", "crates/case-solving", "crates/other", *(f"crates/part{i}" for i in range(9))}
    window = {"app", "window/tables"}
    for name in native:
        path = product / name
        path.mkdir(parents=True)
        features = "" if name in ("app", "crates/other") else "[features]\nprobe = []\n"
        (path / "Cargo.toml").write_text(f'[package]\nname = "{path.name}"\n{features}')

    def commands(units):
        return [crate_check.Command(unit, kind, tuple(argv), False)
                for unit, kind, argv in crate_check.tests(product, native, window, units)]

    all_units = native | window
    full = commands(all_units)
    plan = crate_check.assignments(full, all_units)
    assert (len(plan["primary"]), len(plan["cases"])) == (20, 4)
    assert plan["primary"] == [c for c in full if c.kind == "cargo" and c.path != "crates/case-solving"]
    assert plan["cases"] == [c for c in full if c.kind == "node" or c.path == "crates/case-solving"]
    assert sorted(c.identity() for group in plan.values() for c in group) == sorted(c.identity() for c in full)
    for subset in (set(), {"app"}, {"crates/case-solving"}, {"window/tables"},
                   all_units - {"crates/case-solving"}, all_units - {"crates/other"}, native - {"app"}):
        work = commands(subset)
        assert crate_check.assignments(work, subset) == {"primary": work, "cases": []}
    for bad in (full + full[:1], [c for c in full if c.path != "crates/other"]):
        with pytest.raises(ValueError, match="Missing or duplicate"):
            crate_check.assignments(bad, all_units)


def test_hosted_workspace_joins_real_cargo_and_node_only_after_they_pass(tmp_path, monkeypatch):
    from product.checks import selection, workspace
    from product.checks.test_export import seed
    from product.checks.test_lineage import save
    from tools.ci import crate_check

    root = tmp_path / "trial"
    root.mkdir()
    base = seed(ROOT, root)
    product = root / "product"
    (product / "crates/case-solving/src/lib.rs").write_text("#[test] fn case() {}")
    (product / "crates/results/src/lib.rs").write_text("#[test] fn result() {}")
    (product / "app/src/lib.rs").write_text("#[test] fn app() {}")
    head = save(root)
    units = set(workspace.native_graph(product))
    monkeypatch.setattr(crate_check, "ROOT", root)
    monkeypatch.setattr(crate_check.change, "plan", lambda *args: selection.Plan(units, (), False, ()))
    monkeypatch.setattr(crate_check.order, "check", lambda *args: None)
    monkeypatch.setattr(workspace, "check", lambda *args, **kwargs: None)
    monkeypatch.setattr(crate_check, "builds", lambda window: [])
    monkeypatch.setattr(workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(workspace, "install_window", lambda *args: None)
    monkeypatch.setattr(workspace, "window_graph", lambda stage: {"app": set()})
    corpus_units = []
    monkeypatch.setattr(crate_check.hash_corpus, "prepare", lambda root, head, paths, scratch: corpus_units.append(paths))
    env = {**ATTEMPT, "GITHUB_EVENT_NAME": "push", "BASE_SHA": base, "HEAD_SHA": head}
    for key, value in env.items():
        monkeypatch.setenv(key, value)
    real_run = crate_check.verdict.run
    seen = []

    def observe(argv, cwd, kind, **kwargs):
        if kind == "node":
            folder = cwd / "app"
            folder.mkdir(parents=True)
            (cwd / "package.json").write_text('{"name":"probe","workspaces":["app"]}')
            (folder / "package.json").write_text('{"name":"example","scripts":{"test":"node --test"}}')
            (folder / "app.test.js").write_text('require("node:test")("window", () => {});')
        assert "GITHUB_OUTPUT" not in os.environ
        result = real_run(argv, cwd, kind, **kwargs)
        seen.append((kind, argv[4] if kind == "cargo" else argv[-1], result.passed))
        return result

    monkeypatch.setattr(crate_check.verdict, "run", observe)
    destination = tmp_path / "output"

    def invoke(role):
        destination.unlink(missing_ok=True)
        monkeypatch.setenv("GITHUB_OUTPUT", str(destination))
        monkeypatch.setattr(sys, "argv", ["crate_check.py", "--hosted", role, "--event", "push",
                                         "--base", base, "--head", head])
        assert crate_check.main() == 0
        return dict(line.split("=", 1) for line in destination.read_text().splitlines())

    with monkeypatch.context() as trial:
        trial.delenv("GITHUB_OUTPUT", raising=False)
        trial.setattr(sys, "argv", ["crate_check.py", "--hosted", "primary", "--event", "push",
                                    "--base", base, "--head", head])
        with pytest.raises(ValueError, match="GITHUB_OUTPUT"):
            crate_check.main()
    expected = invoke("plan")
    assert not seen
    first, second = invoke("primary"), invoke("cases")
    assert len(seen) == 22
    assert [item for item in seen if item[-1]] == [
        ("cargo", "swbpipe-app", 1), ("cargo", "swbpipe-results", 1),
        ("node", "app", 1), ("cargo", "swbpipe-case-solving", 1)]
    assert corpus_units == [units - {"crates/case-solving"}, {"app", "crates/case-solving"}]
    assert expected == {**first, **second}
    jobs = {"workspace-plan": {"result": "success", "outputs": expected},
            "workspace": {"result": "success", "outputs": first},
            "workspace-cases": {"result": "success", "outputs": second},
            "numerical": {"outputs": {"clean_base": f"base:{base}:{head}:not-selected"}}}
    assert workspace_outputs.matched(jobs, env)
    with monkeypatch.context() as trial:
        trial.setattr(crate_check, "execute", lambda *args: [])
        with pytest.raises(ValueError, match="Completed workspace commands"):
            invoke("cases")
        assert not destination.exists()
    with monkeypatch.context() as trial:
        trial.setattr(crate_check.verdict, "run", lambda *args, **kwargs: None)
        with pytest.raises(ValueError, match="Missing terminal"):
            invoke("primary")
        assert not destination.exists()
    (product / "crates/case-solving/src/lib.rs").write_text("#[test] fn case() { panic!() }")
    with pytest.raises(ValueError, match="exit status"):
        invoke("cases")
    assert not destination.exists()
    units.clear()
    expected = invoke("plan")
    assert expected["cases"] == "none" and invoke("primary") == {"primary": expected["primary"]}
    with pytest.raises(ValueError, match="No second"):
        invoke("cases")
    assert not destination.exists()


@pytest.mark.parametrize("suite,verdict,event", [(HARNESS, "harness", "pull_request"),
                                                  (HARNESS, "harness", "merge_group"),
                                                  (HARNESS, "harness", "push"),
                                                  (HARNESS, "harness", "workflow_dispatch"),
                                                  (NIGHTLY, "verdict", "schedule"),
                                                  (NIGHTLY, "verdict", "workflow_dispatch")])
def test_workspace_aggregate_requires_the_whole_same_attempt(suite, verdict, event):
    jobs = workflow(suite)["jobs"]
    command = shlex.split(aggregate_command(jobs, verdict))
    results = {key: {"result": "success"} for key in jobs[verdict]["needs"]}
    if suite == HARNESS:
        results["changes"]["outputs"] = {"mode": "product"}
        add_reader_plan(results, event)
    results["numerical"]["outputs"] = fingerprints()
    add_reader_records(results, "readers" if suite == HARNESS else "repository-regressions", reader_records())
    env = {**os.environ, **ATTEMPT, "HEAD_SHA": "b" * 40, "GITHUB_EVENT_NAME": event,
           "BASE_SHA": "" if event in ("schedule", "workflow_dispatch") else "a" * 40}

    def accepts(data, **changes):
        result = subprocess.run(command, cwd=ROOT, capture_output=True,
                                env={**env, "RESULTS": json.dumps(data), **changes})
        assert b"Traceback" not in result.stderr
        return result.returncode == 0

    add_workspace(results, event)
    assert accepts(results)
    if event in ("schedule", "workflow_dispatch"):
        with pytest.raises(ValueError, match="full workspace"):
            workspace_outputs.expected(env, "a" * 40, "b" * 40, {"primary": [1], "cases": []})
        if suite == HARNESS:
            documents = deepcopy(results)
            documents["changes"]["outputs"] = {"mode": "documentation"}
            for name in PRODUCT_JOBS:
                documents[name] = {"result": "skipped"}
            assert not accepts(documents)
    assert not accepts(results, GITHUB_RUN_ID="311")
    assert not accepts(results, GITHUB_RUN_ATTEMPT="3")
    for job, role in (("workspace", "primary"), ("workspace-cases", "cases")):
        for key in ("workspace-plan", job):
            for bad in (None, {}, {"unexpected": "success"}):
                assert not workspace_outputs.matched({**results, key: {"result": "success", "outputs": bad}}, env)
            without = deepcopy(results)
            del without[key]["outputs"][role]
            assert not accepts(without)
        missing = deepcopy(results)
        missing[job] = {"result": "skipped"}
        assert not accepts(missing)
        valid = results[job]["outputs"][role]
        for index in range(len(valid.split(":"))):
            fields = valid.split(":")
            fields[index] = "e" * 64 if len(fields[index]) == 64 else "1"
            bad = deepcopy(results)
            value = ":".join(fields)
            if value == valid:
                value += "0"
            bad[job]["outputs"][role] = value
            assert not workspace_outputs.matched(bad, env)
            bad["workspace-plan"]["outputs"][role] = value
            assert not workspace_outputs.matched(bad, env)
    assert not accepts({**results, "workspace-cases": results["workspace"]})
    add_workspace(results, event, single=True)
    assert accepts(results) == (event not in ("schedule", "workflow_dispatch"))
    assert not accepts({**results, "workspace-cases": {"result": "success"}})
    assert not accepts({**results, "workspace-cases": {"result": "skipped", "outputs": {"cases": "stale"}}})
    del results["workspace-cases"]
    assert not accepts(results)


@pytest.mark.parametrize("mode", ["documentation", "product"])
@pytest.mark.parametrize("active,numerical", [
    ((), False),
    (("window",), False),
    (("native", "panels"), True),
])
def test_reader_plan_gates_empty_declaration_and_numerical_shards(mode, active, numerical):
    jobs = workflow(HARNESS)["jobs"]
    command = shlex.split(aggregate_command(jobs, "harness"))
    base, head = "a" * 40, "b" * 40
    selection = "selected" if numerical else "not-selected"
    parts_csv = ",".join(active) if active else "none"

    def build(event="pull_request", target=base):
        results = {key: {"result": "skipped" if mode == "documentation" and key in PRODUCT_JOBS else "success",
                         "outputs": {}} for key in jobs["harness"]["needs"]}
        results["changes"]["outputs"] = {"mode": mode}
        add_reader_plan(results, event, base=base, head=head, target=target, numerical=numerical, active=active)
        results["readers"]["outputs"] = {"checks": f"checks:{base}:{head}:{target}:{selection}:{parts_csv}:{'f' * 64}"}
        if mode == "product":
            add_workspace(results, event, base=base, head=head, target=target)
        return results

    def accepts(data, *, event="pull_request", target=base, **overrides):
        env = {**os.environ, **ATTEMPT, "GITHUB_EVENT_NAME": event, "HEAD_SHA": head, "BASE_SHA": target,
               "RESULTS": json.dumps(data), **overrides}
        res = subprocess.run(command, cwd=ROOT, capture_output=True, env=env)
        assert b"Traceback" not in res.stderr
        return res.returncode == 0

    for event in ("pull_request", "merge_group", "push"):
        assert accepts(build(event), event=event)
    valid = build()
    assert not accepts(valid, BASE_SHA="0" * 40)
    assert not accepts(valid, HEAD_SHA="0" * 40)
    assert not accepts(valid, GITHUB_RUN_ID="311")
    wrong_checks = deepcopy(valid)
    wrong_checks["readers"]["outputs"]["checks"] = f"checks:{base}:{head}:{base}:{selection}:{parts_csv}:{'e' * 64}"
    assert not accepts(wrong_checks)
    wrong_parts = deepcopy(valid)
    other_parts = "window" if not active else "none"
    wrong_parts["readers"]["outputs"]["checks"] = f"checks:{base}:{head}:{base}:{selection}:{other_parts}:{'f' * 64}"
    assert not accepts(wrong_parts)
    flipped_sel = deepcopy(valid)
    other = "not-selected" if numerical else "selected"
    flipped_sel["readers"]["outputs"]["checks"] = f"checks:{base}:{head}:{base}:{other}:{parts_csv}:{'f' * 64}"
    assert not accepts(flipped_sel)
    if active:
        omitted = deepcopy(valid)
        omitted["declarations"]["outputs"][active[0]] = ""
        assert not accepts(omitted)
        extra_part = next(p for p in reader_outputs.DECLARATION_PARTS if p not in active)
        unexpected = deepcopy(valid)
        unexpected["declarations"]["outputs"][extra_part] = f"{extra_part}:{base}:{head}:{base}:{selection}:{parts_csv}:{'f' * 64}"
        assert not accepts(unexpected)
    else:
        ran = deepcopy(valid)
        ran["declarations"] = {"result": "success", "outputs": {}}
        assert not accepts(ran)
    if not numerical:
        ran_num = deepcopy(valid)
        ran_num["numerical"] = {"result": "success", "outputs": fingerprints()}
        assert not accepts(ran_num)
    confirm_steps = jobs["reader-plan"]["steps"][7:]
    plan_str = valid["reader-plan"]["outputs"]["plan"]
    for step, part in zip(confirm_steps[:4], reader_outputs.DECLARATION_PARTS, strict=True):
        code = subprocess.run(["bash", "-e", "-c", step["run"]], env={**os.environ, "PLAN": plan_str}).returncode
        assert (code == 0) == (part not in active)
        assert subprocess.run(["bash", "-e", "-c", step["run"]], env={**os.environ, "PLAN": ""}).returncode != 0
    code = subprocess.run(["bash", "-e", "-c", confirm_steps[4]["run"]], env={**os.environ, "PLAN": plan_str}).returncode
    assert (code == 0) == (not numerical)
    assert subprocess.run(["bash", "-e", "-c", confirm_steps[4]["run"]], env={**os.environ, "PLAN": ""}).returncode != 0


def test_readers_witness_rejects_understated_plan_and_dispatch_requires_full_plan():
    from product.checks import change, selection

    jobs = workflow(HARNESS)["jobs"]
    command = shlex.split(aggregate_command(jobs, "harness"))
    base, head = "a" * 40, "b" * 40
    win = selection.Check("real-window", "product/window/shell/swbpipe-checks.json", ("verify",), ("product/window/**",))
    split_jobs, real_digest = change.split_readers(selection.Plan(set(), (win,), False, ()), False)
    assert tuple(part for part in reader_outputs.DECLARATION_PARTS if split_jobs[part][0].checks) == ("window",)
    env = {**ATTEMPT, "GITHUB_EVENT_NAME": "pull_request", "BASE_SHA": base, "HEAD_SHA": head}
    plan_job = {"result": "success", "outputs": reader_outputs.plan_outputs(
        env, base, head, real_digest, numerical=False, active=())}
    readers_job = {"result": "success", "outputs": {
        "checks": f"checks:{base}:{head}:{base}:not-selected:window:{real_digest}"}}
    decl_skipped = {"result": "skipped", "outputs": {}}
    num_skipped = {"result": "skipped", "outputs": {}}
    assert reader_outputs.matched_planned(plan_job, readers_job, decl_skipped, num_skipped, env) is None
    results = {key: {"result": "skipped" if key in PRODUCT_JOBS else "success", "outputs": {}}
               for key in jobs["harness"]["needs"]}
    results["changes"]["outputs"] = {"mode": "documentation"}
    results["reader-plan"] = plan_job
    results["readers"] = readers_job
    results["declarations"] = decl_skipped
    results["numerical"] = num_skipped
    res = subprocess.run(command, cwd=ROOT, capture_output=True,
                         env={**os.environ, **env, "RESULTS": json.dumps(results)})
    assert res.returncode == 1 and b"Traceback" not in res.stderr

    dispatch_env = {**ATTEMPT, "GITHUB_EVENT_NAME": "workflow_dispatch", "BASE_SHA": "", "HEAD_SHA": head}
    for bad_num, bad_active in ((False, reader_outputs.DECLARATION_PARTS), (True, ("window",)), (False, ())):
        with pytest.raises(ValueError, match="full reader selection"):
            reader_outputs.plan_outputs(dispatch_env, base, head, real_digest, numerical=bad_num, active=bad_active)
        sel = "selected" if bad_num else "not-selected"
        parts_csv = ",".join(bad_active) if bad_active else "none"
        forged_plan = {
            "result": "success",
            "outputs": {
                "plan": f"plan:workflow_dispatch:{base}:{head}:{base}:310:2:{sel}:{parts_csv}:{real_digest}",
                "declarations": json.dumps(list(bad_active), separators=(",", ":")),
                "numerical": sel,
                **{p: ("selected" if p in bad_active else "none") for p in reader_outputs.DECLARATION_PARTS},
            },
        }
        assert reader_outputs.parse_plan(forged_plan, dispatch_env) is None
        forged = {key: {"result": "success", "outputs": {}} for key in jobs["harness"]["needs"]}
        forged["changes"]["outputs"] = {"mode": "product"}
        forged["reader-plan"] = forged_plan
        forged["readers"]["outputs"] = {"checks": f"checks:{base}:{head}:{base}:{sel}:{parts_csv}:{real_digest}"}
        if bad_active:
            forged["declarations"]["outputs"] = {
                p: (f"{p}:{base}:{head}:{base}:{sel}:{parts_csv}:{real_digest}" if p in bad_active else "")
                for p in reader_outputs.DECLARATION_PARTS
            }
        else:
            forged["declarations"] = {"result": "skipped", "outputs": {}}
        forged["numerical"] = {"result": "success", "outputs": fingerprints()} if bad_num else {"result": "skipped", "outputs": {}}
        add_workspace(forged, "workflow_dispatch", base=base, head=head)
        res = subprocess.run(command, cwd=ROOT, capture_output=True,
                             env={**os.environ, **dispatch_env, "RESULTS": json.dumps(forged)})
        assert res.returncode == 1 and b"Traceback" not in res.stderr
