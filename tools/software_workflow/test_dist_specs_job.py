"""The full run's production-dist job: its condition, steps and command, and its report check run on invented reports.

Playwright ORs its file arguments and stops with "No tests found" only when the whole run has no test, so a named
file that matches nothing is otherwise silent; and without --forbid-only a test focused with .only drops the others
from the report. The job runs Playwright with --forbid-only. Its check, extracted here from the workflow file and run
as it stands there, requires each named file to have tests in the JSON report, every reported test passed and none
skipped, and no other file in it (docs/CI_STRATEGY.md, "Nightly full run").
"""
import json
import os
from pathlib import Path
import re
import subprocess

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOB = 'dist-specs'
STEP = 'Production-dist browser specs and their check'
SPECS = ['report-package-dist.spec.ts', 'toolkit-batch-dist.spec.ts', 'wasm-engine-dist.spec.ts',
         'result-compatibility-dist.spec.ts']


def workflow():
    return yaml.load((ROOT / '.github/workflows/piping-desktop-e2e.yml').read_text(), Loader=yaml.BaseLoader)


def the_step():
    steps = workflow()['jobs'][JOB]['steps']
    [index] = [i for i, step in enumerate(steps) if step.get('name') == STEP]
    return steps, index, steps[index]


def test_the_job_runs_on_a_full_run_only_and_names_the_four_specs():
    config = workflow()
    jobs = config['jobs']
    job = jobs[JOB]
    assert job['name'] == 'Production-dist browser specs (built application)'
    assert job['needs'] == 'selection'
    # The broad browser matrix's condition: never on a pull request or a queue group; on the full run's events.
    assert job['if'] == jobs['browser-matrix']['if']
    assert job['runs-on'] == jobs['browser-matrix']['runs-on']
    assert job['env']['DIST_SPECS'].split() == SPECS
    # The four exist and are production-dist specs; ui-foundation-dist is not run while its tests are repaired.
    for spec in SPECS:
        assert (ROOT / 'apps/desktop/e2e' / spec).is_file(), spec
    assert 'ui-foundation-dist.spec.ts' not in job['env']['DIST_SPECS']
    # CI set for the workflow: a busy port 5175 fails the run instead of reusing another server.
    assert config['env']['CI'] == 'true'
    assert 'CI' not in job['env']


def test_the_job_builds_then_runs_and_checks_with_no_conditional_step():
    steps, index, step = the_step()
    uses = [s.get('uses', '') for s in steps]
    names = [s.get('name') for s in steps]
    assert uses.index('./.github/actions/setup-piping-e2e') < names.index('Production build') < index
    assert steps[names.index('Production build')]['run'] == 'npm run build:desktop'
    # Only the failure upload carries a condition; no step that builds, runs or checks has one or continues on error.
    for s in steps:
        assert 'if' not in s or s.get('uses') == 'actions/upload-artifact@v4' and s['if'] == 'failure()', s
        assert 'continue-on-error' not in s, s
    assert step['working-directory'] == 'apps/desktop' and step['shell'] == 'bash'
    run = step['run']
    assert run.startswith('set -euo pipefail\n')
    playwright = run.index('npx playwright test --config playwright.dist.config.ts --forbid-only --reporter=list,json $DIST_SPECS')
    # A test focused with .only fails the run instead of dropping the file's other tests before the report is written.
    # The flag is on the job's command, not in the configuration, so a local run is unchanged.
    assert re.findall(r'npx playwright test [^\n]*', run) == [run[playwright:].split('\n', 1)[0]]
    assert 'forbidOnly' not in (ROOT / 'apps/desktop/playwright.dist.config.ts').read_text()
    assert run.index('rm -rf "$(dirname "$REPORT")"') < playwright
    assert 'PLAYWRIGHT_JSON_OUTPUT_FILE="$REPORT" npx playwright test' in run
    assert playwright < run.index('python3 - "$REPORT" $DIST_SPECS <<\'PYTHON\'')
    assert 'pass-with-no-tests' not in run
    config = (ROOT / 'apps/desktop/playwright.dist.config.ts').read_text()
    assert 'testMatch: ["**/*-dist.spec.ts"]' in config


def test_the_aggregate_requires_the_job_on_a_full_run():
    jobs = workflow()['jobs']
    aggregate = jobs['desktop-e2e']
    assert JOB in aggregate['needs'] and aggregate['if'] == 'always()'
    [gate] = [s for s in aggregate['steps'] if s.get('name') == 'Require the production-dist browser specs on a full run']
    assert gate['env'] == {'EVENT': '${{ github.event_name }}', 'RESULT': '${{ needs.dist-specs.result }}'}
    for event in ('schedule', 'workflow_dispatch', 'pull_request', 'merge_group'):
        for result in ('success', 'failure', 'cancelled', 'skipped', ''):
            passed = subprocess.run(['bash', '-e', '-c', gate['run']], capture_output=True,
                                    env={**os.environ, 'EVENT': event, 'RESULT': result}).returncode == 0
            full = event in ('schedule', 'workflow_dispatch')
            assert passed == (result == ('success' if full else 'skipped')), (event, result)


def entry(title, status='expected', expected='passed', results=('passed',)):
    return {'title': title, 'test': {'status': status, 'expectedStatus': expected,
                                     'results': [{'status': result} for result in results]}}


def report(files, errors=()):
    """A Playwright JSON report: one suite per file, the second half of each file's tests inside a describe."""
    suites = []
    for name, tests in files.items():
        specs = [{'title': t['title'], 'file': name, 'tests': [t['test']]} for t in tests]
        half = len(specs) // 2
        suite = {'title': name, 'file': name, 'specs': specs[:half]}
        if specs[half:]:
            suite['suites'] = [{'title': 'group', 'file': name, 'specs': specs[half:]}]
        suites.append(suite)
    return {'suites': suites, 'errors': list(errors), 'stats': {}}


def file_suite(name, specs=(), suites=()):
    """A file suite with its own specs side by side and its child suites side by side, each child holding one spec."""
    def spec(t):
        return {'title': t['title'], 'file': name, 'tests': [t['test']]}
    suite = {'title': name, 'file': name, 'specs': [spec(t) for t in specs]}
    if suites:
        suite['suites'] = [{'title': f'group {i}', 'file': name, 'specs': [spec(t)]} for i, t in enumerate(suites)]
    return suite


def sibling_report(spec, specs=(), suites=()):
    """The passing report, with one named file's tests given as sibling specs or as sibling child suites."""
    files = [file_suite(name, tests) for name, tests in passing().items() if name != spec]
    return {'suites': files + [file_suite(spec, specs, suites)], 'errors': [], 'stats': {}}


def check(tmp_path, content, specs=SPECS):
    _, _, step = the_step()
    match = re.search(r"<<'PYTHON'\n(.*?)\nPYTHON", step['run'], re.S)
    assert match
    script = tmp_path / 'check.py'
    script.write_text(match.group(1))
    path = tmp_path / 'report.json'
    if content is None:
        path.unlink(missing_ok=True)
    else:
        path.write_text(json.dumps(content))
    return subprocess.run(['python3', str(script), str(path), *specs], capture_output=True, text=True)


def passing():
    return {spec: [entry(f'{spec} test')] for spec in SPECS}


def test_the_check_passes_only_when_each_named_file_ran_and_passed(tmp_path):
    result = check(tmp_path, report(passing()))
    assert result.returncode == 0, result.stdout + result.stderr
    for spec in SPECS:
        assert f'{spec}: passed: {spec} test' in result.stdout
    assert '4 production-dist specs ran and passed' in result.stdout
    # Tests inside a describe count too.
    two = {**passing(), SPECS[0]: [entry('a'), entry('b')]}
    assert check(tmp_path, report(two)).returncode == 0
    # Sibling specs and sibling child suites that all pass are a pass.
    assert check(tmp_path, sibling_report(SPECS[1], specs=[entry('a'), entry('b')])).returncode == 0
    assert check(tmp_path, sibling_report(SPECS[2], suites=[entry('a'), entry('b')])).returncode == 0

    renamed = {spec: tests for spec, tests in passing().items() if spec != SPECS[2]}
    cases = {
        # Playwright ran and passed, but one named file contributed no test (renamed, deleted, or unmatched).
        'a named file absent': report(renamed),
        'a named file present with no test': report({**renamed, SPECS[2]: []}),
        'every test of a file skipped': report({**passing(), SPECS[1]: [entry('s', 'skipped', 'skipped', ('skipped',))]}),
        'a skipped test with no result': report({**passing(), SPECS[1]: [entry('s', 'skipped', 'skipped', ())]}),
        'one of two tests skipped': report({**passing(), SPECS[0]: [entry('a'), entry('s', 'skipped', 'skipped', ('skipped',))]}),
        'a test.fail() that failed as expected': report({**passing(), SPECS[3]: [entry('f', 'expected', 'failed', ('failed',))]}),
        'a test.fail() whose run passed': report({**passing(), SPECS[3]: [entry('f', 'unexpected', 'failed', ('passed',))]}),
        'a failed test': report({**passing(), SPECS[3]: [entry('f', 'unexpected', 'passed', ('failed',))]}),
        'a timed-out test': report({**passing(), SPECS[3]: [entry('f', 'unexpected', 'passed', ('timedOut',))]}),
        'a flaky test': report({**passing(), SPECS[3]: [entry('f', 'flaky', 'passed', ('failed', 'passed'))]}),
        # Playwright's outcome is "expected" when the other results passed and one was interrupted or did not run.
        'an expected test with an interrupted result': report({**passing(), SPECS[3]: [entry('f', 'expected', 'passed', ('passed', 'interrupted'))]}),
        'an expected test with a result that did not run': report({**passing(), SPECS[3]: [entry('f', 'expected', 'passed', ('passed', 'skipped'))]}),
        'a passed test with no result': report({**passing(), SPECS[3]: [entry('f', 'expected', 'passed', ())]}),
        'an unnamed file ran': report({**passing(), 'ui-foundation-dist.spec.ts': [entry('u')]}),
        'a report error': report(passing(), errors=[{'message': 'Error: Timed out waiting 30000ms from config.webServer.'}]),
        'an empty run': report({}),
        # The non-passing test is the SECOND of two sibling specs, or in the SECOND of two sibling child suites, so a
        # reader that visits only the first at either level passes it.
        'the second sibling spec skipped': sibling_report(SPECS[1], specs=[entry('a'), entry('s', 'skipped', 'skipped', ('skipped',))]),
        'the second sibling spec failed': sibling_report(SPECS[1], specs=[entry('a'), entry('f', 'unexpected', 'passed', ('failed',))]),
        'the second sibling suite skipped': sibling_report(SPECS[2], suites=[entry('a'), entry('s', 'skipped', 'skipped', ('skipped',))]),
        'the second sibling suite failed': sibling_report(SPECS[2], suites=[entry('a'), entry('f', 'unexpected', 'passed', ('failed',))]),
        'no report': None,
    }
    for case, content in cases.items():
        result = check(tmp_path, content)
        assert result.returncode != 0, case
        if content is not None:
            assert 'each production-dist spec must run and pass, none skipped or missing' in result.stderr, case
    assert f'{SPECS[2]}: no test ran' in check(tmp_path, report(renamed)).stdout
    # No spec named is not a pass.
    assert check(tmp_path, report({}), specs=[]).returncode != 0
