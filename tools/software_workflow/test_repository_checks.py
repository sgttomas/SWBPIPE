"""The safety scans of `harness` (tools/ci/repository_checks.py): their order per route, their base and their
failure, and the repository regressions the nightly runs (DEL-10-04 REQ-012, REQ-013)."""
import importlib.util
import json
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('repository_checks', ROOT / 'tools/ci/repository_checks.py')
checks = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checks)

PY = 'python3'
SHA = 'a' * 40


def git(root, *args):
    return subprocess.run(['git', '-C', str(root), '-c', 'user.name=T', '-c', 'user.email=t@example.invalid',
                           '-c', 'commit.gpgsign=false', *args], check=True, capture_output=True, text=True).stdout.strip()


@pytest.fixture
def repo(tmp_path):
    """Two commits, no remote; nothing here reaches the network."""
    git(tmp_path, 'init', '-q')
    for text in ('one\n', 'two\n'):
        (tmp_path / 'f.txt').write_text(text)
        git(tmp_path, 'add', 'f.txt')
        git(tmp_path, 'commit', '-qm', text.strip())
    (tmp_path / 'ok.py').write_text('x = 1\n')
    git(tmp_path, 'add', 'ok.py')
    git(tmp_path, 'commit', '-qm', 'python')
    return tmp_path


class Recorder:
    """A runner that records each command and fails the one whose step is named."""

    def __init__(self, root, fail=None):
        self.root, self.fail, self.commands = root, fail, []

    def __call__(self, command, cwd, stdout=None):
        assert Path(cwd) == self.root
        self.commands.append((command, stdout.name if stdout else None))
        return SimpleNamespace(returncode=1 if self.fail and self.fail in command else 0)


def expected(route, base):
    every = [
        ([PY, '-m', 'tools.deliverables', '--project', '.', 'check'], 'deliverable-check.json'),
        ([PY, 'tools/software_workflow/documentation_ci.py', 'documents', '--base', base], None),
        ([PY, 'tools/validation/validate_conflict_markers.py', '--base', base, '--head', 'HEAD'], None),
        ([PY, 'tools/validation/validate_run_record_leaks.py', '--base', base, '--head', 'HEAD'], None),
        ([PY, 'tools/validation/validate_private_terms.py', '--base', base, '--head', 'HEAD'], None),
    ]
    return every


def commands(recorder):
    return [(command, None if output is None else Path(output).name) for command, output in recorder.commands]


@pytest.mark.parametrize('route', checks.ROUTES)
def test_the_steps_run_in_the_route_s_order_with_their_names_and_output_files(repo, capsys, monkeypatch, route):
    monkeypatch.delenv('GITHUB_ACTIONS', raising=False)
    base = git(repo, 'rev-parse', 'HEAD^1')
    recorder = Recorder(repo)
    assert checks.run(repo, route, 'pull_request', base, PY, recorder) == 0
    assert commands(recorder) == expected(route, base)
    shown = [line[3:] for line in capsys.readouterr().out.splitlines() if line.startswith('== ')]
    names = list(checks.STEP_NAMES)
    # The document route runs every scan, the boundary guard included (round-1 finding T1a); it changes no Python.
    assert shown == (names if route == 'product' else names[:4])
    assert (repo / 'deliverable-check.json').exists()


def test_every_safety_scan_of_the_scope_is_in_the_product_list():
    """REQ-012's safety scans: credentials, private terms and host names, conflict markers, leaked run records, the
    execution/ boundary guard and the deliverables check, with Python syntax on the product route."""
    text = ' '.join(' '.join(map(str, command)) for _, build in checks.steps(ROOT, 'product', 'pull_request', 'HEAD^1')
                    for command, _ in build() if not callable(command))
    for scan in ('tools.deliverables --project . check', 'documentation_ci.py documents', 'validate_conflict_markers.py',
                 'validate_run_record_leaks.py', 'validate_private_terms.py'):
        assert scan in text, scan
    assert [name for name, _ in checks.steps(ROOT, 'product', 'pull_request', 'HEAD^1')][-1] == 'Python syntax'
    with pytest.raises(ValueError):
        checks.steps(ROOT, 'other', 'pull_request', 'HEAD^1')


def test_the_first_failing_step_ends_the_run_with_its_status(repo, capsys, monkeypatch):
    monkeypatch.delenv('GITHUB_ACTIONS', raising=False)  # the local form; the hosted form is the next test's
    base = git(repo, 'rev-parse', 'HEAD^1')
    recorder = Recorder(repo, fail='tools/validation/validate_conflict_markers.py')
    assert checks.run(repo, 'product', 'pull_request', base, PY, recorder) == 1
    assert commands(recorder) == expected('product', base)[:3]
    assert 'Safety scans failed at: Conflict markers, credentials and escaping links' in capsys.readouterr().err


def test_hosted_logs_group_each_step_and_annotate_the_failure(repo, capsys, monkeypatch):
    monkeypatch.setenv('GITHUB_ACTIONS', 'true')
    base = git(repo, 'rev-parse', 'HEAD^1')
    assert checks.run(repo, 'product', 'pull_request', base, PY, Recorder(repo, fail='tools.deliverables')) == 1
    out = capsys.readouterr().out
    assert '::group::Deliverable dependency structure' in out
    assert '::error::Deliverable dependency structure:' in out
    assert '::group::Python syntax' not in out


def test_a_python_syntax_error_fails_the_product_route(repo, capsys):
    (repo / 'broken.py').write_text('def f(:\n')
    git(repo, 'add', 'broken.py')
    git(repo, 'commit', '-qm', 'broken')
    assert checks.python_syntax(repo) == 1
    assert 'broken.py: SyntaxError' in capsys.readouterr().err
    assert checks.run(repo, 'product', 'pull_request', 'HEAD^1', PY, Recorder(repo)) == 1
    # Nothing compiled is written into the tree.
    assert not list(repo.rglob('__pycache__'))


def test_python_syntax_leaves_out_the_declarative_specifications(repo):
    (repo / 'execution').mkdir()
    (repo / 'execution/not_code.py').write_text('def f(:\n')
    git(repo, 'add', 'execution')
    git(repo, 'commit', '-qm', 'spec')
    assert checks.python_syntax(repo) == 0


@pytest.mark.parametrize('event, base', [('pull_request', 'missing'), ('pull_request', SHA), ('pull_request', ''),
                                         ('merge_group', SHA), ('merge_group', ''), ('push', '0' * 40), ('push', '')])
def test_a_base_that_names_no_commit_fails_the_scans_rather_than_narrowing_them(repo, capsys, monkeypatch, event, base):
    """Round-1 finding T1b: a pull request's, queue group's or push's base that names no commit fails the run at
    the first range scan; it never becomes HEAD^1."""
    monkeypatch.delenv('GITHUB_ACTIONS', raising=False)
    recorder = Recorder(repo)
    assert checks.run(repo, 'product', event, base, PY, recorder) == 1
    assert commands(recorder) == expected('product', 'unused')[:1]
    assert 'cannot be scanned' in capsys.readouterr().err
    assert not any('HEAD^1' in command for command, _ in recorder.commands)


def test_a_pull_request_scans_its_complete_diff_from_the_merge_base(repo):
    """A base that moved on after the branch forked: the scans start at the merge base, not at the base's tip or
    the head's parent."""
    fork = git(repo, 'rev-parse', 'HEAD~2')
    git(repo, 'checkout', '-qb', 'base', fork)
    (repo / 'g.txt').write_text('base moved\n')
    git(repo, 'add', 'g.txt')
    git(repo, 'commit', '-qm', 'base moved')
    tip = git(repo, 'rev-parse', 'HEAD')
    git(repo, 'checkout', '-q', '-')
    for event in ('pull_request', 'merge_group'):
        recorder = Recorder(repo)
        assert checks.run(repo, 'product', event, tip, PY, recorder) == 0
        assert commands(recorder) == expected('product', fork)
    # A base with no common history fails.
    git(repo, 'checkout', '-q', '--orphan', 'unrelated')
    git(repo, 'commit', '-qm', 'unrelated', '--allow-empty')
    unrelated = git(repo, 'rev-parse', 'HEAD')
    git(repo, 'checkout', '-q', '-')
    assert checks.run(repo, 'product', 'pull_request', unrelated, PY, Recorder(repo)) == 1


def test_a_push_scans_from_the_commit_before_it(repo):
    before = git(repo, 'rev-parse', 'HEAD~2')
    recorder = Recorder(repo)
    assert checks.run(repo, 'product', 'push', before, PY, recorder) == 0
    assert commands(recorder) == expected('product', before)


def test_a_dispatch_has_no_base_and_says_it_scans_the_last_commit(repo, capsys, monkeypatch):
    monkeypatch.delenv('GITHUB_ACTIONS', raising=False)
    recorder = Recorder(repo)
    assert checks.run(repo, 'product', 'workflow_dispatch', '', PY, recorder) == 0
    assert commands(recorder) == expected('product', 'HEAD^1')
    assert 'no base; scanning HEAD^1..HEAD only' in capsys.readouterr().out


def test_the_list_validates_and_never_refreshes(repo):
    recorder = Recorder(repo)
    checks.run(repo, 'product', 'pull_request', 'HEAD^1', PY, recorder)
    text = (ROOT / 'tools/ci/repository_checks.py').read_text()
    for command, _ in recorder.commands:
        assert not any(word in ' '.join(command) for word in ('refresh', 'regenerate', '--write', '--update'))
    assert 'refresh-audit' not in text and 'write_text' not in text


def test_the_regressions_are_one_pytest_run_of_every_target(repo):
    recorder = Recorder(repo)
    assert checks.regressions(repo, PY, recorder) == 0
    assert commands(recorder) == [([PY, '-m', 'pytest', '-q', '-n', 'auto', *checks.REGRESSION_TARGETS,
                                    *checks.SELECTOR_TESTS], None)]


def test_the_head_must_be_the_checked_out_commit(monkeypatch):
    with pytest.raises(SystemExit):
        checks.main(['--event', 'pull_request', '--base', 'HEAD^1', '--head', 'HEAD^1'])


def test_the_registry_names_the_documented_commands():
    """The local selection names the safety scans for every change, whatever its route, and the regressions for a
    change to the tools they test."""
    import sys
    sys.path.insert(0, str(ROOT / 'tools/software_workflow'))
    from select_affected_checks import select_checks
    profile = json.loads((ROOT / 'software-workflow.json').read_text())
    assert profile['checks']['repository-checks'] == {
        'cwd': '.', 'command': ['python3', 'tools/ci/repository_checks.py', '--route', 'product', '--event',
                                'pull_request', '--base', 'origin/main', '--head', 'HEAD']}
    assert profile['checks']['repository-regressions'] == {
        'cwd': '.', 'command': ['python3', 'tools/ci/repository_checks.py', '--regressions']}
    assert 'repository-checks' in profile['always_checks']
    assert select_checks(profile, [])['checks'] == ['repository-checks']
    for paths in (['docs/CI_STRATEGY.md'], ['README.md'], ['AGENTS.md'], ['core/units/adapter.py'], ['.gitignore']):
        assert 'repository-checks' in select_checks(profile, paths)['checks'], paths
    for paths in (['tools/ci/repository_checks.py'], ['.github/workflows/governance-harness.yml'],
                  ['tools/software_workflow/hosted_ci.py'], ['tests/test_ci_python.py']):
        assert {'repository-checks', 'repository-regressions'} <= set(select_checks(profile, paths)['checks']), paths


def test_a_local_run_leaves_its_output_file_ignored():
    ignored = subprocess.run(['git', '-C', str(ROOT), 'check-ignore', '--no-index', checks.DELIVERABLE_CHECK],
                             capture_output=True, text=True)
    assert ignored.returncode == 0 and ignored.stdout.split() == [checks.DELIVERABLE_CHECK]
