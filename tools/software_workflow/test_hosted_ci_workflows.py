"""Hosted routing must receive PR changes and retain an honest result gate."""
from pathlib import Path
import json

import yaml
from select_affected_checks import select_checks

ROOT = Path(__file__).resolve().parents[2]


def workflow(name):
    return yaml.load((ROOT / ".github/workflows" / name).read_text(), Loader=yaml.BaseLoader)


def test_changes_to_hosted_workflows_select_their_structural_tests():
    profile = json.loads((ROOT / "tools/tools-test-routing.json").read_text())
    for name in ["shared-build-cache.yml", "piping-desktop-e2e.yml"]:
        selection = select_checks(profile, [f".github/workflows/{name}"])
        assert "software_workflow" in selection["checks"]



HEAD_REF = '${{ github.event.pull_request.head.sha || github.event.merge_group.head_sha || github.sha }}'
BASE_REF = '${{ github.event.pull_request.base.sha || github.event.merge_group.base_sha || github.event.before }}'
PRODUCT_JOBS = ('safety', 'desktop-build', 'desktop-rust', 'crate-check')
WINDOWS = ('piping-windows-core.yml', 'piping-windows-arena-probe.yml', 'piping-windows-runner-startup-probe.yml',
           'piping-windows-read-script.yml', 'piping-windows-worker-fixture.yml')
# What runs a product test suite (DEL-10-04 REQ-002): none may appear in a step of `harness`.
PRODUCT_TEST_COMMANDS = ('cargo test', 'npm test', 'vitest', 'playwright', 'test:e2e', '-m pytest', 'numerical_ci.py',
                         'python_ci.py', 'node --test')


def runs(config):
    return [step.get('run', '') for job in config['jobs'].values() for step in job.get('steps', [])]


def test_harness_starts_on_pull_requests_queues_pushes_to_main_and_dispatch():
    """DEL-10-04 REQ-012, REQ-019 (VER-002, VER-013): what `harness` starts on."""
    root = workflow('governance-harness.yml')
    assert set(root['on']) == {'pull_request', 'merge_group', 'push', 'workflow_dispatch'}
    # Every pull-request activity GitHub starts by default; a draft runs the same lean check.
    assert root['on']['pull_request'] == ''
    assert root['on']['merge_group'] == {'types': ['checks_requested']}
    assert root['on']['push'] == {'branches': ['main']}
    assert 'schedule' not in root['on']
    assert root['env'] == {'HEAD_SHA': HEAD_REF, 'BASE_SHA': BASE_REF}


def test_harness_runs_no_product_test_suite_and_calls_no_workflow():
    """REQ-012: the safety scans, the desktop build and type-check and the compile checks; no product suite."""
    root = workflow('governance-harness.yml')
    jobs = root['jobs']
    assert set(jobs) == {'changes', *PRODUCT_JOBS, 'harness'}
    assert not [name for name, job in jobs.items() if 'uses' in job]
    for run in runs(root):
        for command in PRODUCT_TEST_COMMANDS:
            assert command not in run, (command, run)
    by_name = {job: {s.get('name'): s for s in jobs[job]['steps']} for job in jobs}
    assert by_name['safety']['Safety scans']['run'] == (
        'python3 tools/ci/repository_checks.py --route product --event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"')
    assert by_name['changes']['Safety scans']['run'] == (
        'python3 tools/ci/repository_checks.py --route documentation --event "$EVENT" --base "$BASE_SHA" --head "$HEAD_SHA"')
    assert by_name['changes']['Safety scans']['if'] == "steps.classify.outputs.mode == 'documentation'"
    assert by_name['changes']['Parsers, boundary guard and the checks the changed documents feed']['run'] == (
        'python3 tools/software_workflow/documentation_ci.py verify --plan documentation-ci-plan.json')
    build = jobs['desktop-build']
    assert build['runs-on'] == 'ubuntu-24.04'
    assert {'uses': './.github/actions/setup-piping-e2e', 'with': {'build-only': 'true'}} in build['steps']
    assert by_name['desktop-build']['Type-check and build the desktop (tsc -b, vite build)']['run'] == 'npm run build:desktop'
    assert json.loads((ROOT / 'apps/desktop/package.json').read_text())['scripts']['build'] == 'tsc -b && vite build'
    assert jobs['desktop-rust']['runs-on'] == 'macos-26'
    assert by_name['desktop-rust']['Compile-check the desktop host and its tests']['run'] == (
        'cargo check --locked --tests --manifest-path apps/desktop/src-tauri/Cargo.toml')
    assert by_name['crate-check']['Compile-check every crate']['run'] == 'python3 tools/ci/crate_check.py --run'


def test_a_failing_main_comes_first_on_pull_requests_of_both_routes():
    """The `changes` job asks GitHub live for open `nightly` issues and this pull request's labels
    (tools/ci/main_first.py), on pull requests only, whatever the route; its token reaches it only by environment,
    with read access to issues and pull requests and nothing more. No `labeled` trigger is added: a re-run reads the
    labels anew."""
    root = workflow('governance-harness.yml')
    changes = root['jobs']['changes']
    assert root['permissions'] == {'contents': 'read'}
    assert changes['permissions'] == {'contents': 'read', 'issues': 'read', 'pull-requests': 'read'}
    assert all('permissions' not in job for name, job in root['jobs'].items() if name != 'changes')
    [step] = [s for s in changes['steps'] if 'main_first.py' in s.get('run', '')]
    assert step == {'name': 'A failing main comes first', 'if': "github.event_name == 'pull_request'",
                    'env': {'GH_TOKEN': '${{ github.token }}', 'PULL_REQUEST': '${{ github.event.pull_request.number }}'},
                    'run': 'python3 tools/ci/main_first.py --repository "$GITHUB_REPOSITORY" --pull-request "$PULL_REQUEST"'}
    assert changes['steps'][-1] == step
    for event in ('pull_request', 'merge_group', 'push', 'workflow_dispatch'):
        for mode in ('documentation', 'product'):
            context = {'github.event_name': event, 'steps.classify.outputs.mode': mode}
            assert bool(expression(step['if'], context)) == (event == 'pull_request'), (event, mode)
    assert root['on']['pull_request'] == ''
    assert 'labeled' not in (ROOT / '.github/workflows/governance-harness.yml').read_text()


def test_every_checkout_is_the_candidate_and_build_jobs_leave_out_execution():
    """REQ-013: the build jobs check out the tree without `execution/` and without document-route Markdown; the scans
    that read them have the whole tree."""
    import sys
    sys.path.insert(0, str(ROOT / 'tools/software_workflow'))
    from documentation_ci import BUILD_SPARSE_CHECKOUT
    jobs = workflow('governance-harness.yml')['jobs']
    for name, job in jobs.items():
        [checkout] = [s for s in job['steps'] if str(s.get('uses', '')).startswith('actions/checkout@')]
        expected = '${{ github.sha }}' if name == 'report' else '${{ env.HEAD_SHA }}'
        assert checkout['with']['ref'] == expected, name
        sparse = checkout['with'].get('sparse-checkout', '').split()
        if name in ('desktop-build', 'desktop-rust', 'crate-check'):
            # Exactly the patterns the route rule is tested against (test_documentation_ci.py), so a build that reads
            # execution/ or document-route Markdown fails in the pull request that adds the reader.
            assert sparse == list(BUILD_SPARSE_CHECKOUT), name
            assert checkout['with']['sparse-checkout-cone-mode'] == 'false', name
        elif name in ('changes', 'safety'):
            assert sparse == [], name


def expression(text, context):
    """A job or step `if` as GitHub evaluates it, for context names, quoted strings, `==`, `!`, `&&`, `||` and
    parentheses. A missing property is null; `&&` and `||` return an operand; null, '' and false are false."""
    import re
    assert re.fullmatch(r"[A-Za-z_.'=&|()!/ -]*", text), text
    names = re.sub(r"(?<!')\b((?:github|needs|steps)(?:\.[\w-]+)+)", lambda name: f"lookup({name.group(1)!r})", text)
    names = re.sub(r"!(?!=)", " not ", names).replace('&&', ' and ').replace('||', ' or ')
    names = names.replace('always()', 'True')
    return eval(names, {'__builtins__': {}}, {'lookup': context.get})


def test_the_route_s_jobs_and_harness_result_for_invented_outcomes():
    """VER-002: through the workflow's own conditions and its aggregate step, every event x route x job outcome.
    `harness` is green only when every job of the route ran and passed; a failed, cancelled, skipped or missing job,
    or a route job that ran on the document route, fails it. The expected verdicts are REQ-012's, written here."""
    import os
    import subprocess
    import sys
    sys.path.insert(0, str(ROOT / 'tools/software_workflow'))
    import documentation_ci
    assert documentation_ci.PRODUCT_JOBS == PRODUCT_JOBS
    jobs = workflow('governance-harness.yml')['jobs']
    harness = jobs['harness']
    assert harness['if'] == 'always()' and set(harness['needs']) == {'changes', *PRODUCT_JOBS}
    [aggregate] = [s for s in harness['steps'] if 'run' in s]
    assert aggregate['run'] == 'python3 tools/software_workflow/documentation_ci.py aggregate'
    assert aggregate['env'] == {'RESULTS': '${{ toJSON(needs) }}'} and 'if' not in aggregate

    def green(results):
        return subprocess.run(['bash', '-c', aggregate['run']], cwd=ROOT, capture_output=True,
                              env={**os.environ, 'RESULTS': json.dumps(results)}).returncode == 0
    for event in ('pull_request', 'merge_group', 'push', 'workflow_dispatch'):
        for mode in ('documentation', 'product'):
            context = {'github.event_name': event, 'needs.changes.outputs.mode': mode}
            ran = {name: bool(expression(jobs[name]['if'], context)) for name in PRODUCT_JOBS}
            assert all(ran.values()) == (mode == 'product') and any(ran.values()) == (mode == 'product')
            base = {'changes': {'result': 'success', 'outputs': {'mode': mode}},
                    **{name: {'result': 'success' if ran[name] else 'skipped'} for name in PRODUCT_JOBS}}
            assert green(base), (event, mode)
            for name in PRODUCT_JOBS:
                for outcome in ('failure', 'cancelled', 'skipped', 'success'):
                    if outcome == base[name]['result']:
                        continue
                    assert not green({**base, name: {'result': outcome}}), (event, mode, name, outcome)
                missing = dict(base)
                del missing[name]
                assert not green(missing)
            for outcome in ('failure', 'cancelled', 'skipped'):
                assert not green({**base, 'changes': {**base['changes'], 'result': outcome}})
            for outputs in ({}, {'mode': 'invalid'}, None):
                assert not green({**base, 'changes': {'result': 'success', 'outputs': outputs}})
    assert not green([]) and not green({})


def concurrency_group(expression, github):
    """A group as GitHub evaluates it, for expressions of context names, quoted
    strings, `==`, `&&`, `||` and parentheses. As in Python, `&&` and `||`
    return an operand, and null, '' and false are false."""
    import re
    assert all("'" not in str(value) and '}' not in str(value) for value in github.values())

    def value(match):
        assert re.fullmatch(r"[A-Za-z_.'=&|() -]*", match.group(1)), match.group(1)
        names = re.sub(r"github((?:\.\w+)+)", lambda name: f"lookup({name.group(1)[1:]!r})", match.group(1))
        return str(eval(names.replace('&&', ' and ').replace('||', ' or '), {'__builtins__': {}},
                        {'lookup': lambda dotted: github.get(dotted)}))
    return re.sub(r"\$\{\{(.*?)\}\}", value, expression)


def test_pull_requests_cancel_stale_runs_and_no_waiting_run_of_main_is_replaced():
    """GitHub keeps one waiting run per concurrency group and cancels it when another arrives (round-1 finding T4).
    A pull request's newer head may replace its older run; every other run of `harness` and of the product suites
    has a group of its own, and the full run has none, so no verdict on main is lost that way."""
    a, b = 'a' * 40, 'b' * 40
    harness = workflow('governance-harness.yml')['concurrency']
    pull = {'event_name': 'pull_request', 'ref': 'refs/pull/7/merge', 'sha': a, 'event.pull_request.number': 7, 'run_id': 1}
    queue = {'event_name': 'merge_group', 'ref': 'refs/heads/gh-readonly-queue/main/pr-7-x', 'sha': a, 'run_id': 2,
             'event.merge_group.head_ref': 'refs/heads/gh-readonly-queue/main/pr-7-x'}
    assert concurrency_group(harness['group'], pull) == 'governance-harness-7'
    assert concurrency_group(harness['group'], queue) == 'governance-harness-refs/heads/gh-readonly-queue/main/pr-7-x'
    product = workflow('piping-desktop-e2e.yml')['concurrency']['group']
    for group, prefix in ((harness['group'], 'governance-harness'), (product, 'piping-desktop-e2e')):
        # Two pushes of one commit, two dispatches and a schedule of main: a group each.
        runs = [{'event_name': event, 'ref': 'refs/heads/main', 'sha': sha, 'run_id': run_id}
                for run_id, (event, sha) in enumerate((('push', a), ('push', a), ('push', b), ('workflow_dispatch', a),
                                                       ('workflow_dispatch', a), ('schedule', a)), start=10)]
        groups = [concurrency_group(group, run) for run in runs]
        assert groups == [f'{prefix}-{run_id}' for run_id in range(10, 16)]
    assert [concurrency_group(harness['cancel-in-progress'], {'event_name': event})
            for event in ('pull_request', 'merge_group', 'push', 'workflow_dispatch')] == ['True', 'False', 'False', 'False']
    assert 'concurrency' not in workflow('nightly-full-ci.yml')
    for name in WINDOWS:
        assert 'concurrency' not in workflow(name), name


def bound_annular_paths():
    registry = json.loads((ROOT / 'software-workflow.json').read_text())
    [rule] = [rule for rule in registry['path_rules'] if rule['checks'] == ['annular-bend-reference']]
    return [path for path in rule['paths'] if path != 'software-workflow.json'] + ['software-workflow.json']


def test_no_other_workflow_running_product_tests_starts_on_a_pull_request():
    """REQ-012, AC-002, VER-002: `harness` and the annular-bend reference check are the only workflows a pull request
    starts, and the reference check starts on its bound paths alone."""
    starters = {}
    for path in sorted((ROOT / '.github/workflows').glob('*.yml')):
        triggers = workflow(path.name)['on']
        triggers = {triggers: ''} if isinstance(triggers, str) else triggers
        assert 'pull_request_target' not in triggers, path.name
        if 'pull_request' in triggers or 'merge_group' in triggers:
            starters[path.name] = triggers
    assert set(starters) == {'governance-harness.yml', 'annular-bend-reference.yml'}
    annular = starters['annular-bend-reference.yml']
    assert set(annular) == {'pull_request', 'workflow_dispatch'}
    assert annular['pull_request'] == {'paths': bound_annular_paths()}


def test_the_windows_workflows_leave_pull_requests_and_run_with_the_nightly():
    """REQ-017, AC-014, VER-013: each Windows workflow is callable and dispatchable only; the scheduled full run
    starts each, and its report reads each result."""
    nightly = workflow('nightly-full-ci.yml')['jobs']
    called = {job['uses'].rsplit('/', 1)[1]: name for name, job in nightly.items() if 'uses' in job}
    for name in WINDOWS:
        config = workflow(name)
        assert set(config['on']) == {'workflow_call', 'workflow_dispatch'}, name
        assert config['on']['workflow_call'] == '' and config['on']['workflow_dispatch'] == ''
        assert 'harness' not in name and 'pull_request' not in (ROOT / '.github/workflows' / name).read_text()
        job = called[name]
        # Every night, whatever ran before: no job is conditional.
        assert 'needs' not in nightly[job] and 'if' not in nightly[job]
        assert job in nightly['verdict']['needs']
    assert 'harness' not in ''.join(called.values())


def test_full_runs_of_main_reuse_the_product_workflow_and_carry_the_regressions():
    nightly = workflow('nightly-full-ci.yml')
    # Nightly and by hand; never on a candidate and never on a push to main.
    assert nightly['on'] == {'schedule': [{'cron': '0 9 * * *'}], 'workflow_dispatch': ''}
    assert nightly['permissions'] == {'contents': 'read'}
    jobs = nightly['jobs']
    windows = {f"windows-{name[len('piping-windows-'):-4]}" for name in WINDOWS}
    assert set(jobs) == {'full-suite', 'repository-regressions', 'verdict', *windows}
    # Neither the job ids nor the check names can be taken for the required `harness` context.
    for job_id, job in jobs.items():
        assert 'harness' not in job_id.lower() and 'harness' not in job.get('name', '').lower()
        assert '${{' not in job.get('name', '')
    # Every night, whatever ran before (round-2 decision): no change check, no skip, no condition but the verdict's.
    assert not (ROOT / 'tools/software_workflow/nightly_ci.py').exists()
    for job_id, job in jobs.items():
        assert 'if' not in job or job_id == 'verdict', job_id
        assert 'needs' not in job or job_id == 'verdict', job_id
    full = jobs['full-suite']
    # Reuse, not copies: the product workflow with full selection; the regressions job runs the routing suite.
    assert full['uses'] == './.github/workflows/piping-desktop-e2e.yml'
    assert full['with'] == {'repository-checks-run': 'true'}
    assert 'steps' not in full and 'permissions' not in full and 'secrets' not in full
    regressions = jobs['repository-regressions']
    assert [s['run'] for s in regressions['steps'] if 'run' in s][-1] == 'python3 tools/ci/repository_checks.py --regressions'
    # The nightly's checkouts are whole: its tests read documents.
    for job in jobs.values():
        for step in job.get('steps', []):
            if str(step.get('uses', '')).startswith('actions/checkout@'):
                assert 'sparse-checkout-cone-mode' not in step['with']
    # The broad matrix runs on the full run's events, and the product workflow's aggregate requires its success
    # there (round-3 finding T5): a skipped matrix cannot leave the full suite green.
    import os
    import subprocess
    product_jobs = workflow('piping-desktop-e2e.yml')['jobs']
    matrix = product_jobs['browser-matrix']['if']
    aggregate = product_jobs['desktop-e2e']
    assert 'browser-matrix' in aggregate['needs'] and aggregate['if'] == 'always()'
    [gate] = [s for s in aggregate['steps'] if s.get('name') == 'Require the broad browser matrix on a full run']
    assert gate['env'] == {'EVENT': '${{ github.event_name }}', 'RESULT': '${{ needs.browser-matrix.result }}'}
    for event in ('schedule', 'workflow_dispatch'):
        assert expression(matrix, {'github.event_name': event, 'needs.selection.outputs.mode': 'full'})
        for result in ('success', 'failure', 'cancelled', 'skipped', ''):
            passed = subprocess.run(['bash', '-e', '-c', gate['run']], capture_output=True,
                                    env={**os.environ, 'EVENT': event, 'RESULT': result}).returncode == 0
            assert passed == (result == 'success'), (event, result)
    # The product workflow selects from the caller's event; it starts on nothing else.
    product = workflow('piping-desktop-e2e.yml')
    assert set(product['on']) == {'workflow_call', 'workflow_dispatch'}
    [select] = [s for s in product['jobs']['selection']['steps'] if s.get('id') == 'plan']
    assert select['env']['EVENT'] == '${{ github.event_name }}' and '--event "$EVENT"' in select['run']


def test_the_full_run_s_verdict_is_a_read_only_job_that_fails_the_run():
    nightly = workflow('nightly-full-ci.yml')['jobs']
    verdict = nightly['verdict']
    # It runs whatever became of the run, and decides in Python from the job results: a job stopped by its time
    # limit is reported as cancelled while the run is not, which failure() and cancelled() both miss.
    assert verdict['if'] == 'always()'
    assert set(verdict['needs']) == set(nightly) - {'verdict'}
    assert 'permissions' not in verdict
    [step] = [s for s in verdict['steps'] if 'run' in s]
    assert step == {'name': step['name'], 'env': {'RESULTS': '${{ toJSON(needs) }}'},
                    'run': 'python3 tools/software_workflow/nightly_report.py verdict'}


def test_main_watch_reconciles_from_the_default_branch_and_is_the_only_writer():
    """Round-1 findings T4 and T6, round-2 decision: the report is made by an observer that GitHub runs from the
    default branch's file and code. It reconciles every run of main from the history, so whichever of its runs
    survives the single concurrency group reports everything, and the hourly schedule reports a run whose own
    event never came (test_nightly_report.py). No other workflow can write an issue."""
    watch = workflow('main-watch.yml')
    names = {workflow(name)['name'] for name in ('governance-harness.yml', 'nightly-full-ci.yml')}
    assert watch['on']['workflow_run'] == {'workflows': sorted(names), 'types': ['completed']}
    # Round-3 finding T6: no trigger that can run a ref other than the default branch (`workflow_dispatch`,
    # `push`, `pull_request` and their kin run the selected or pushed ref); `workflow_run` and `schedule` run the
    # default branch only.
    assert set(watch['on']) == {'workflow_run', 'schedule'}
    assert watch['on']['schedule'] == [{'cron': '23 * * * *'}]
    assert set(watch['on']['workflow_run']['workflows']) == set(REPORT_KINDS)
    assert watch['permissions'] == {'contents': 'read'}
    assert watch['concurrency'] == {'group': 'main-watch', 'cancel-in-progress': 'false'}
    [(job_id, report)] = watch['jobs'].items()
    assert 'concurrency' not in report
    assert report['permissions'] == {'contents': 'read', 'actions': 'read', 'checks': 'read', 'pull-requests': 'read',
                                     'issues': 'write'}
    [checkout] = [s for s in report['steps'] if str(s.get('uses', '')).startswith('actions/checkout@')]
    assert checkout['with']['ref'] == '${{ github.sha }}'  # the default branch's last commit
    [step] = [s for s in report['steps'] if 'run' in s]
    assert step == {'name': step['name'], 'env': {'GH_TOKEN': '${{ github.token }}'},
                    'run': 'python3 tools/software_workflow/nightly_report.py reconcile'}
    text = (ROOT / '.github/workflows/main-watch.yml').read_text()
    assert 'head_sha' not in text and 'secrets.' not in text and 'write-all' not in text
    for event, branch, starts in (('workflow_run', 'main', True), ('workflow_run', 'feature', False),
                                  ('schedule', None, True), ('workflow_dispatch', None, True)):
        assert bool(expression(report['if'], {'github.event_name': event,
                                              'github.event.workflow_run.head_branch': branch})) == starts
    import sys
    sys.path.insert(0, str(ROOT / 'tools/software_workflow'))
    import nightly_report
    assert set(nightly_report.WATCHED.values()) == names
    assert {f'{name}.yml' for name in names} == set(nightly_report.WATCHED)
    # Nothing else holds a write permission.
    for path in sorted((ROOT / '.github/workflows').glob('*.yml')):
        if path.name == 'main-watch.yml':
            continue
        config = workflow(path.name)
        holders = [config.get('permissions', {})] + [job.get('permissions', {}) for job in config['jobs'].values()]
        assert all(set(held.values()) <= {'read'} for held in holders if isinstance(held, dict)), path.name
        assert 'issues: write' not in path.read_text(), path.name
    # No expression reaches a shell in the full run, harness or the observer.
    for name in ('nightly-full-ci.yml', 'governance-harness.yml', 'main-watch.yml'):
        for job in workflow(name)['jobs'].values():
            for entry in job.get('steps', []):
                assert '${{' not in entry.get('run', ''), name


REPORT_KINDS = ('governance-harness', 'nightly-full-ci')


def test_detached_and_retired_products_have_no_workflows():
    for name in ('app-v4.yml', 'harness-premerge.yml', 'pec-tests.yml', 'desktop-release-template.yml'):
        assert not (ROOT / '.github/workflows' / name).exists()


def test_runner_context_is_not_evaluated_in_job_level_environment():
    # Runner context is available in step env, but not in jobs.<id>.env.
    # The old whole-file substring ban rejected valid step-level usage too.
    for name in ["shared-build-cache.yml", "piping-desktop-e2e.yml"]:
        for job in workflow(name)["jobs"].values():
            assert all("${{ runner." not in str(value) for value in job.get("env", {}).values())


def test_python_gate_and_result_are_independent_of_cargo():
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    assert jobs['numerical']['if'] == "needs.selection.outputs.numerical_mode == 'full'"
    assert jobs['python-product']['if'] == "needs.selection.outputs.python_mode == 'full'"
    assert jobs['selection']['outputs']['python_mode'] == '${{ steps.numeric.outputs.python_mode }}'
    aggregate = next(s for s in jobs['desktop-e2e']['steps'] if s.get('name') == 'Report selected checks without treating skipped work as passed')
    assert aggregate['env']['PYTHON_MODE'] == '${{ needs.selection.outputs.python_mode }}'
    assert 'aggregate --suite piping-python --mode "$PYTHON_MODE"' in aggregate['run']
    # The sharded desktop job joins the aggregate (desktop suite sharding, 2026-10-22).
    # The registered build's Rust tests join it for a registration-path candidate (docs/CI_STRATEGY.md), and the
    # broad browser matrix on a full run.
    assert set(jobs['desktop-e2e']['needs']) == {'selection', 'product', 'desktop', 'desktop-rust', 'numerical', 'python-product',
                                                 'retained-registration', 'browser-matrix', 'dist-specs'}


def test_selected_desktop_rust_tests_run_on_macos_and_gate_the_aggregate(tmp_path):
    import os
    import subprocess
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    assert jobs['selection']['outputs']['desktop_rust_mode'] == '${{ steps.numeric.outputs.desktop_rust_mode }}'
    read = next(s for s in jobs['selection']['steps'] if s.get('id') == 'numeric')
    assert "('piping-desktop-rust', 'desktop_rust_mode')" in read['run']
    job = jobs['desktop-rust']
    assert job['needs'] == 'selection'
    assert job['if'] == "needs.selection.outputs.desktop_rust_mode == 'full'"
    # The product platform (DEC-057); the job never reuses a result.
    assert job['runs-on'] == 'macos-26'
    run = next(s for s in job['steps'] if s.get('name') == 'Locked desktop shell Cargo tests')
    assert run['run'] == 'cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml'
    assert run['working-directory'] == '.'
    assert 'if' not in run
    assert not any(s.get('uses', '').startswith('actions/cache') for s in job['steps'])
    aggregate = next(s for s in jobs['desktop-e2e']['steps'] if s.get('name') == 'Report selected checks without treating skipped work as passed')
    assert aggregate['env']['DESKTOP_RUST_MODE'] == '${{ needs.selection.outputs.desktop_rust_mode }}'
    assert aggregate['env']['DESKTOP_RUST'] == '${{ needs.desktop-rust.result }}'
    assert 'aggregate --suite piping-desktop-rust --mode "$DESKTOP_RUST_MODE" --selection "$SELECTION" --product "$DESKTOP_RUST"' in aggregate['run']
    # Executed as the workflow runs it: selected and failed, cancelled or skipped
    # fails; unselected passes only when the job was skipped.
    script = '\n'.join(line for line in aggregate['run'].splitlines() if 'piping-desktop-rust' in line)
    for mode, result, passed in [('full', 'success', True), ('full', 'failure', False), ('full', 'cancelled', False),
                                 ('full', 'skipped', False), ('not-applicable', 'skipped', True),
                                 ('not-applicable', 'success', False)]:
        env = {**os.environ, 'DESKTOP_RUST_MODE': mode, 'SELECTION': 'success', 'DESKTOP_RUST': result}
        process = subprocess.run(['bash', '-e', '-c', script], cwd=ROOT, env=env, capture_output=True)
        assert (process.returncode == 0) == passed, (mode, result)


def test_selected_desktop_suite_runs_in_the_required_product_job_and_keys_its_reuse(tmp_path):
    import os
    import subprocess
    import sys
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    assert jobs['selection']['outputs']['desktop_mode'] == '${{ steps.numeric.outputs.desktop_mode }}'
    assert not any(s.get('name') == 'Desktop behaviour (including persistence and undo)' for s in jobs['product']['steps'])
    desktop_job = jobs['desktop']
    assert desktop_job['if'] == "needs.selection.outputs.desktop_mode == 'full'"
    assert desktop_job['strategy']['matrix']['shard'] == ['1', '2']
    assert desktop_job['strategy']['fail-fast'] == 'false'
    desktop = next(s for s in desktop_job['steps'] if s.get('name') == 'Desktop behaviour (including persistence and undo)')
    assert desktop['run'] == 'npm test --workspace apps/desktop -- --shard=${{ matrix.shard }}/2'
    assert desktop['if'] == "steps.verified.outputs.cache-hit != 'true'"
    # Every verifying job computes the same mode-aware key and publishes the one it ran with.
    for job, artifact in (('product', 'browser-key-product'), ('desktop', 'browser-key-desktop-${{ matrix.shard }}')):
        key = next(s for s in jobs[job]['steps'] if s.get('id') == 'result-key')
        assert key['env']['DESKTOP_MODE'] == '${{ needs.selection.outputs.desktop_mode }}'
        assert '--desktop-mode "$DESKTOP_MODE"' in key['run']
        upload = next(s for s in jobs[job]['steps'] if s.get('uses') == 'actions/upload-artifact@v4' and s['with']['name'] == artifact)
        assert upload['if'] == 'success()'
    # The recorder saves only under the key every expected verifier published.
    agree = next(s for s in jobs['browser-record']['steps'] if s.get('id') == 'result-key')
    assert 'result_cache.py agree --suite browser' in agree['run']
    assert '--expect product' in agree['run'] and '--expect desktop-1 --expect desktop-2' in agree['run']
    assert not any('result_cache.py key' in s.get('run', '') for s in jobs['browser-record']['steps'])
    for step in jobs['browser-record']['steps']:
        if step.get('uses') in ('actions/cache/restore@v4', 'actions/cache/save@v4') or 'result_cache.py save' in step.get('run', ''):
            assert "steps.result-key.outputs.key != ''" in step['if']
    # The record follows every job it vouches for.
    record = jobs['browser-record']
    assert set(record['needs']) == {'selection', 'product', 'desktop'}
    assert "needs.product.result == 'success'" in record['if']
    assert "needs.desktop.result == 'success' || (needs.desktop.result == 'skipped' && needs.selection.outputs.desktop_mode != 'full')" in record['if']
    assert not any(s.get('uses') == 'actions/cache/save@v4' for s in jobs['product']['steps'] + desktop_job['steps'])
    aggregate = next(s for s in jobs['desktop-e2e']['steps'] if s.get('name') == 'Report selected checks without treating skipped work as passed')
    assert aggregate['env']['DESKTOP_MODE'] == '${{ needs.selection.outputs.desktop_mode }}'
    assert aggregate['env']['DESKTOP'] == '${{ needs.desktop.result }}'
    assert 'aggregate --suite piping-desktop --mode "$DESKTOP_MODE" --selection "$SELECTION" --product "$DESKTOP"' in aggregate['run']
    # A browser pass recorded without the desktop suite cannot be reused for a run that needs it.
    env = {**os.environ, 'GITHUB_OUTPUT': str(tmp_path / 'out'), 'ImageOS': 'ubuntu24', 'ImageVersion': '1',
           'RUNNER_OS': 'Linux', 'RUNNER_ARCH': 'X64'}
    command = [sys.executable, str(ROOT / 'tools/software_workflow/result_cache.py'), 'key', '--suite', 'browser',
               '--record', str(tmp_path / 'record.json'), '--browser-project', 'chromium-desktop', '--browser-specs', 'r2-smoke.spec.ts']
    keys = {}
    for mode in ('full', 'not-applicable'):
        keys[mode] = subprocess.run(command + ['--desktop-mode', mode], env=env, capture_output=True, text=True, check=True).stdout
    assert keys['full'] != keys['not-applicable']
    assert subprocess.run(command, env=env, capture_output=True).returncode != 0


def test_selected_browser_specs_drive_the_product_job_and_key_its_reuse(tmp_path):
    """W-12: the routing file's browser specs reach Playwright through the plan,
    and a pass without a selected spec is never reused for a run needing it."""
    import os
    import re
    import subprocess
    import sys
    from hosted_ci import browser_plan, route_paths

    def select_paths(paths, profile):
        # The plan fields the step reads, from the real path rules and browser
        # planner without the full plan's source scans (test_hosted_ci.py checks
        # the plan carries exactly this selection).
        selection = route_paths(paths, profile)
        return {'modes': selection['modes'], 'piping_browser_selection': browser_plan(paths, selection, profile)}
    profile = json.loads((ROOT / 'tools/hosted-ci-routing.json').read_text())
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    selection = jobs['selection']
    assert selection['outputs']['browser_project'] == '${{ steps.numeric.outputs.browser_project }}'
    assert selection['outputs']['browser_specs'] == '${{ steps.numeric.outputs.browser_specs }}'
    # The product job runs the selected specs, never a list of its own.
    step = next(s for s in jobs['product']['steps'] if s.get('name') == 'Core browser journey and save/reopen')
    assert step['env'] == {'BROWSER_PROJECT': '${{ needs.selection.outputs.browser_project }}',
                           'BROWSER_SPECS': '${{ needs.selection.outputs.browser_specs }}'}
    assert 'npm run test:e2e:desktop -- --project="$BROWSER_PROJECT" $BROWSER_SPECS' in step['run']
    assert not re.search(r'\w+\.spec\.ts', step['run'])
    # Every verifier keys the same selected specs.
    for job in ('product', 'desktop'):
        key = next(s for s in jobs[job]['steps'] if s.get('id') == 'result-key')
        assert key['env']['BROWSER_SPECS'] == '${{ needs.selection.outputs.browser_specs }}'
        assert '--browser-project "$BROWSER_PROJECT" --browser-specs "$BROWSER_SPECS"' in key['run']
    # The selection job's own step turns plans into those outputs, as the workflow runs it.
    read = next(s for s in selection['steps'] if s.get('id') == 'numeric')['run']
    script = read.split("<<'PYTHON'\n", 1)[1].rsplit('PYTHON', 1)[0]
    project = 'apps/desktop/'
    outputs = {}
    for name, paths in [('replace', [project + 'src/features/project-storage/unsavedChangesGuard.ts']),
                        ('unrelated', [project + 'src/App.tsx'])]:
        (tmp_path / 'piping-ci-plan.json').write_text(json.dumps(select_paths(paths, profile)))
        out = tmp_path / ('out-' + name)
        subprocess.run([sys.executable, '-c', script], cwd=tmp_path, env={**os.environ, 'GITHUB_OUTPUT': str(out)}, check=True,
                       capture_output=True)
        outputs[name] = dict(line.split('=', 1) for line in out.read_text().splitlines())
        assert outputs[name]['browser_project'] == 'chromium-desktop'
    assert outputs['unrelated']['browser_specs'] == 'r2-smoke.spec.ts b3b-project-persistence.spec.ts rotation-glyph.spec.ts result-overlays.spec.ts'
    assert outputs['replace']['browser_specs'] == (outputs['unrelated']['browser_specs'] + ' ui-foundation.spec.ts c3-viewport-visibility.spec.ts'
                                                   ' gui-workflow-validation.spec.ts linear-authoring.spec.ts')
    # A plan whose spec could inject into the command line is refused.
    plan = select_paths([project + 'src/App.tsx'], profile)
    plan['piping_browser_selection']['specs'].append('x.spec.ts;true')
    (tmp_path / 'piping-ci-plan.json').write_text(json.dumps(plan))
    assert subprocess.run([sys.executable, '-c', script], cwd=tmp_path, env={**os.environ, 'GITHUB_OUTPUT': str(tmp_path / 'bad')},
                          capture_output=True).returncode != 0
    # The reuse key differs between the two selections, and cannot be computed without one.
    env = {**os.environ, 'GITHUB_OUTPUT': str(tmp_path / 'out'), 'ImageOS': 'ubuntu24', 'ImageVersion': '1',
           'RUNNER_OS': 'Linux', 'RUNNER_ARCH': 'X64'}
    command = [sys.executable, str(ROOT / 'tools/software_workflow/result_cache.py'), 'key', '--suite', 'browser',
               '--record', str(tmp_path / 'record.json'), '--desktop-mode', 'full']
    keys = {name: subprocess.run(command + ['--browser-project', value['browser_project'], '--browser-specs', value['browser_specs']],
                                 env=env, capture_output=True, text=True, check=True).stdout for name, value in outputs.items()}
    assert keys['replace'] != keys['unrelated']
    for missing in ([], ['--browser-project', 'chromium-desktop'], ['--browser-project', 'chromium-desktop', '--browser-specs', ''],
                    ['--browser-project', 'chromium-desktop', '--browser-specs', 'x.spec.ts;true']):
        assert subprocess.run(command + missing, env=env, capture_output=True).returncode != 0


def test_only_the_nightly_lets_the_product_job_skip_the_repository_routing_suite():
    jobs = workflow('nightly-full-ci.yml')['jobs']
    assert jobs['full-suite']['with']['repository-checks-run'] == 'true'
    assert 'tools/ci/repository_checks.py --regressions' in jobs['repository-regressions']['steps'][-1]['run']
    assert 'tests/test_ci_numerical.py' in REPOSITORY_CHECKS.REGRESSION_TARGETS
    product = workflow('piping-desktop-e2e.yml')
    assert product['on']['workflow_call']['inputs']['repository-checks-run']['default'] == 'false'
    assert 'inputs' not in (product['on'].get('workflow_dispatch') or {})
    [step] = [s for s in product['jobs']['python-product']['steps']
              if s.get('name') == 'Selected Python product contracts and qualification oracles']
    assert step['env']['REPOSITORY_CHECKS_RUN'] == '${{ inputs.repository-checks-run }}'
    assert '--repository-checks-run' in step['run']


def test_exact_wasm_cache_wiring_and_main_build_only_warmer():
    action = yaml.load((ROOT / '.github/actions/setup-piping-e2e/action.yml').read_text(), Loader=yaml.BaseLoader)
    steps = action['runs']['steps']
    by_id = {s['id']: s for s in steps if 'id' in s}
    assert by_id['engine-key']['run'] == 'python3 tools/software_workflow/wasm_cache.py key'
    assert all(by_id[name]['continue-on-error'] == 'true' for name in ('engine-key', 'engine-verified', 'engine-record'))
    restore = by_id['engine-cache']
    assert restore['uses'] == 'actions/cache/restore@v4'
    assert restore['with']['key'] == '${{ steps.engine-key.outputs.key }}'
    assert 'restore-keys' not in restore['with']
    assert restore['continue-on-error'] == 'true'
    build = next(s for s in steps if s.get('name') == 'Build desktop WASM engine')
    assert build['if'] == "steps.engine-verified.outputs.valid != 'true'"
    assert 'rm -rf apps/desktop/public/wasm-engine apps/desktop/public/self-weight-engine apps/desktop/public/mbf-engine' in build['run']
    assert 'npm run build:wasm:desktop' in build['run']
    assert 'wasm_cache.py verify --key "$ENGINE_KEY"' in by_id['engine-verified']['run']
    save = next(s for s in steps if s.get('uses') == 'actions/cache/save@v4')
    assert "steps.engine-record.outputs.valid == 'true'" in save['if']
    assert save['with'] == restore['with']
    assert steps.index(restore) < steps.index(by_id['engine-verified']) < steps.index(build) < steps.index(by_id['engine-record']) < steps.index(save)
    browser = steps[steps.index(save) + 1:]
    assert all("inputs.build-only != 'true'" in s['if'] for s in browser)
    warmer = workflow('shared-build-cache.yml')['jobs']['piping-desktop-wasm']
    assert "github.ref == 'refs/heads/main'" in warmer['if']
    # The key includes the runner image: the warmer must share every consumer's.
    consumers = {job['runs-on'] for name in ('piping-desktop-e2e.yml', 'governance-harness.yml')
                 for job in workflow(name)['jobs'].values()
                 if any(step.get('uses') == './.github/actions/setup-piping-e2e' for step in job.get('steps', []))}
    assert consumers and consumers == {warmer['runs-on']}
    assert warmer['steps'][-1] == {'uses': './.github/actions/setup-piping-e2e', 'with': {'build-only': 'true'}}


def _repository_checks():
    import importlib.util
    spec = importlib.util.spec_from_file_location('workflow_repository_checks', ROOT / 'tools/ci/repository_checks.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REPOSITORY_CHECKS = _repository_checks()


def test_repository_regressions_keep_every_target():
    # The nightly's regressions job (test_full_runs_of_main_reuse_the_product_workflow_and_carry_the_regressions);
    # test_repository_checks.py runs the list.
    assert REPOSITORY_CHECKS.REGRESSION_TARGETS == (
        'tools/software_workflow', 'tools/deliverables', 'tools/validation', 'tests/test_ci_numerical.py',
        'tests/test_ci_apt_sources.py', 'tests/test_release_members.py', 'tests/test_release_candidate_scan.py',
        'tests/test_repository_history.py')
    assert REPOSITORY_CHECKS.SELECTOR_TESTS == ('tests/test_ci_python.py',)


def test_numerical_matrix_keeps_all_shards_and_gates_selected_coverage():
    import os
    import subprocess
    import importlib.util
    spec = importlib.util.spec_from_file_location('workflow_numerical', ROOT / 'tools/ci/numerical_ci.py')
    numerical = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(numerical)
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    job = jobs['numerical']
    assert job['strategy']['matrix']['shard'] == list(numerical.SHARDS)
    assert job['strategy']['fail-fast'] == 'false'
    assert job['if'] == "needs.selection.outputs.numerical_mode == 'full'"
    for step in job['steps']:
        run = step.get('run', '')
        if 'result_cache.py' in run or 'numerical_ci.py' in run:
            assert '--shard "${{ matrix.shard }}"' in run
        if 'verified-numerical' in str(step):
            assert 'verified-numerical-${{ matrix.shard }}' in str(step)
    evidence = next(s for s in job['steps'] if s.get('uses') == 'actions/upload-artifact@v4')
    assert evidence['with']['name'] == 'piping-numerical-evidence-${{ matrix.shard }}'
    assert 'always()' in evidence['if']
    restore = next(s for s in job['steps'] if s.get('uses') == './.github/actions/restore-build-cache')
    assert restore['with']['suite'] == 'piping-numerical'
    # The unsharded main warmer still compiles the entire plan's profiles.
    warm = workflow('shared-build-cache.yml')['jobs']['piping-numerical']
    build = next(s['run'] for s in warm['steps'] if 'numerical_ci.py' in s.get('run', ''))
    assert '--build-only' in build and '--shard' not in build
    aggregate = jobs['desktop-e2e']
    assert aggregate['if'] == 'always()' and 'numerical' in aggregate['needs']
    step = next(s for s in aggregate['steps'] if s.get('name') == 'Report selected checks without treating skipped work as passed')
    assert step['env']['NUMERICAL'] == '${{ needs.numerical.result }}'
    script = '\n'.join(line for line in step['run'].splitlines() if '--suite piping-numerical ' in line)
    assert script
    # GitHub reduces the matrix children into needs.numerical.result; only
    # success passes when selected. No shard-level condition can skip a member.
    assert not any('matrix.shard' in step.get('if', '') for step in job['steps'])
    for mode, state, passed in [('full', 'success', True), ('full', 'failure', False),
                                ('full', 'cancelled', False), ('full', 'skipped', False),
                                ('not-applicable', 'skipped', True), ('not-applicable', 'success', False)]:
        env = {**os.environ, 'NUMERICAL_MODE': mode, 'SELECTION': 'success', 'NUMERICAL': state}
        process = subprocess.run(['bash', '-e', '-c', script], cwd=ROOT, env=env, capture_output=True)
        assert (process.returncode == 0) == passed, (mode, state)


def test_python_matrix_requires_all_successful_shards(tmp_path):
    import os
    import subprocess
    jobs = workflow('piping-desktop-e2e.yml')['jobs']
    job = jobs['python-product']
    assert job['strategy']['matrix']['shard'] == ['1', '2', '3', '4']
    assert job['strategy']['fail-fast'] == 'false'
    assert all('continue-on-error' not in step and 'matrix.shard' not in step.get('if', '') for step in job['steps'])
    runner = next(s for s in job['steps'] if 'python_ci.py' in s.get('run', ''))
    assert '--shard-index "${{ matrix.shard }}" --shard-count 4' in runner['run']
    upload = next(s for s in job['steps'] if s.get('uses') == 'actions/upload-artifact@v4')
    assert upload['with']['name'] == 'python-shard-${{ matrix.shard }}'
    assert 'if' not in upload
    aggregate = jobs['desktop-e2e']
    report = next(s for s in aggregate['steps'] if 'aggregate --suite piping-python' in s.get('run', ''))
    script = next(line for line in report['run'].splitlines() if '--suite piping-python ' in line)
    for mode, state, passed in [('full', 'success', True), ('full', 'failure', False),
                                ('full', 'cancelled', False), ('full', 'skipped', False),
                                ('not-applicable', 'skipped', True), ('not-applicable', 'success', False)]:
        env = {**os.environ, 'PYTHON_MODE': mode, 'SELECTION': 'success', 'PYTHON_PRODUCT_RESULT': state}
        result = subprocess.run(['bash', '-e', '-c', script], cwd=ROOT, env=env, capture_output=True)
        assert (result.returncode == 0) == passed
    download = next(s for s in aggregate['steps'] if s.get('name') == 'Download successful Python shard markers')
    verify = next(s for s in aggregate['steps'] if s.get('name') == 'Require all four Python shards')
    assert download['if'] == verify['if'] == "needs.selection.outputs.python_mode == 'full'"
    assert download['with']['pattern'] == 'python-shard-*'
    check = verify['run'].replace('${{ runner.temp }}', str(tmp_path))
    for shard in range(1, 5):
        path = tmp_path / 'python-shards' / f'python-shard-{shard}' / 'success'
        path.parent.mkdir(parents=True)
        path.write_text(f'{shard}\n')
    def succeeds():
        return subprocess.run(['bash', '-c', check], capture_output=True).returncode == 0
    assert succeeds()
    for shard in range(1, 5):
        path = tmp_path / 'python-shards' / f'python-shard-{shard}' / 'success'
        path.unlink()
        assert not succeeds()
        path.write_text('wrong\n')
        assert not succeeds()
        path.write_text(f'{shard}\n')


def test_the_retained_drift_check_runs_by_dispatch_as_a_plain_red_or_green_run():
    """docs/CI_STRATEGY.md, "Retained registration drift check": its own workflow, by dispatch on any ref, with no
    schedule until the solver freeze's registration and no candidate event; it reads only and reports nothing."""
    text = (ROOT / '.github/workflows/retained-drift-check.yml').read_text()
    check = workflow('retained-drift-check.yml')
    assert set(check['on']) == {'workflow_dispatch'}
    assert check['permissions'] == {'contents': 'read'}
    jobs = check['jobs']
    assert set(jobs) == {'python', 'rust'}
    [run] = [s for s in jobs['python']['steps'] if 'run' in s and 'python_ci.py' in s['run']]
    assert '--drift-check' in run['run'] and '--shard-count 4' in run['run']
    assert jobs['python']['strategy']['matrix']['shard'] == ['1', '2', '3', '4']
    assert 'permissions' not in jobs['python']
    # The Rust part is the called registered-build job.
    assert jobs['rust'] == {'uses': './.github/workflows/retained-registration-rust.yml'}
    assert 'write' not in text and 'secrets.' not in text and 'issues' not in text
    for job in jobs.values():
        for entry in job.get('steps', []):
            assert '${{' not in entry.get('run', '')
            if str(entry.get('uses', '')).startswith('actions/checkout@'):
                assert entry['with']['ref'] == '${{ github.sha }}'


def test_a_registration_path_candidate_runs_the_registered_build_rust_tests():
    """The registered build's Rust tests with the drift check's switch, the called job the dispatched drift check uses.
    The product workflow keeps its call for a candidate diff, which no pull request now gives it: the aggregate
    requires its success when selected and its skip otherwise."""
    rust = workflow('retained-registration-rust.yml')
    assert set(rust['on']) == {'workflow_call'} and rust['permissions'] == {'contents': 'read'}
    [job] = rust['jobs'].values()
    assert job['runs-on'] == 'macos-26' and 'permissions' not in job
    assert any(s.get('uses') == 'dtolnay/rust-toolchain@1.97.1' for s in job['steps'])
    [checkout] = [s for s in job['steps'] if str(s.get('uses', '')).startswith('actions/checkout@')]
    assert checkout['with']['ref'] == HEAD_REF
    # Uncoloured output, and every test binary run whatever an earlier one does, so the red or green covers both.
    assert job['env']['CARGO_TERM_COLOR'] == 'never'
    [cargo] = [s for s in job['steps'] if 'cargo test' in s.get('run', '')]
    assert cargo['env'] == {'OPS_RETAINED_DRIFT_CHECK': '1'}
    assert cargo['run'] == ('cargo test --locked --no-fail-fast --manifest-path core/product_physics/Cargo.toml --lib '
                            '--test retained_precision_admission')
    product = workflow('piping-desktop-e2e.yml')['jobs']
    assert product['selection']['outputs']['retained_registration'] == '${{ steps.registration.outputs.retained_registration }}'
    [read] = [s for s in product['selection']['steps'] if s.get('id') == 'registration']
    assert read['run'] == 'python3 tools/ci/python_ci.py --registration --plan piping-ci-plan.json >> "$GITHUB_OUTPUT"'
    called = product['retained-registration']
    assert called == {'needs': 'selection', 'if': "needs.selection.outputs.retained_registration == 'true'",
                      'uses': './.github/workflows/retained-registration-rust.yml'}
    [gate] = [s for s in product['desktop-e2e']['steps'] if 'retained-registration' in s.get('run', '')]
    assert gate['env'] == {'REGISTRATION': '${{ needs.selection.outputs.retained_registration }}',
                           'RESULT': '${{ needs.retained-registration.result }}'}
    assert 'test "$RESULT" = success' in gate['run'] and 'test "$RESULT" = skipped' in gate['run']
