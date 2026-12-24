"""The safety scans of `harness` (tools/ci/repository_checks.py): their order per route, their base and their
failure, the pin of the accepted product definition, and the repository regressions the nightly runs (DEL-01-01)."""
import hashlib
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


PRD_TEXT = b'# Product definition\n\nAccepted text.\n'


def pin(text=PRD_TEXT):
    return f'{hashlib.sha256(text).hexdigest()}  docs/PRD.md\n'.encode()


@pytest.fixture
def repo(tmp_path):
    """Two commits, no remote; nothing here reaches the network. The PRD and its pin are in the first."""
    git(tmp_path, 'init', '-q')
    (tmp_path / 'docs').mkdir()
    (tmp_path / 'docs/PRD.md').write_bytes(PRD_TEXT)
    (tmp_path / 'docs/PRD.sha256').write_bytes(pin())
    git(tmp_path, 'add', 'docs')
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
    assert shown == (names if route == 'product' else [name for name in names if name != 'Python syntax'])
    assert shown[0] == 'Accepted product definition pin'
    assert (repo / 'deliverable-check.json').exists()


def test_every_safety_scan_of_the_scope_is_in_the_product_list():
    """REQ-008's safety scans: credentials, private terms and host names, conflict markers, leaked run records, the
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
    [(argv, output)] = commands(recorder)
    prefix = [PY, '-B', '-m', 'pytest', '-q', '-p', 'no:cacheprovider', '-p', 'product.checks.gate_trials']
    assert output is None and argv[:len(prefix)] == prefix
    targets = set(argv[len(prefix):])
    assert targets == {
        'product/checks', 'tools/deliverables/test_cli.py', 'tools/validation/test_execution_boundary.py',
        *(f'tools/software_workflow/test_{name}.py' for name in (
            'crate_check', 'documentation_ci', 'hosted_ci', 'hosted_ci_workflows',
            'main_evidence', 'main_first', 'nightly_report', 'repository_checks', 'run_record_leaks', 'software_workflow')),
    }
    assert all((ROOT / item).is_file() for item in targets - {"product/checks"})
    assert (ROOT / "product/checks").is_dir()
    # A failing retained regression must fail the job.
    assert checks.regressions(repo, PY, Recorder(repo, fail='tools/validation/test_execution_boundary.py')) == 1
    assert checks.regressions(repo, PY, Recorder(repo, fail='tools/software_workflow/test_hosted_ci_workflows.py')) == 1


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
    assert profile['checks']['workspace'] == {
        'cwd': '.', 'command': ['python3', 'tools/ci/crate_check.py', '--run']}
    assert profile['checks']['focus'] == {
        'cwd': '.', 'command': ['python3', '-B', '-m', 'product.checks.local', 'focus']}
    assert set(profile['checks']) == {'repository-checks', 'repository-regressions', 'workspace', 'focus'}
    assert profile['default_checks'] == ['repository-checks', 'focus']
    assert select_checks(profile, [])['checks'] == ['focus', 'repository-checks']
    for path in ('docs/note.md', 'README.md', 'AGENTS.md', '.gitignore'):
        assert 'repository-checks' in select_checks(profile, [path])['checks']
    for path in ('tools/ci/repository_checks.py', '.github/workflows/governance-harness.yml',
                 'tools/software_workflow/hosted_ci.py',
                 'tools/deliverables/test_cli.py',
                 'tools/validation/test_execution_boundary.py', 'software-workflow.json'):
        assert {'repository-checks', 'repository-regressions'} <= set(select_checks(profile, [path])['checks'])
    for path in ('product/crates/units/Cargo.toml', 'product/window/new/index.ts', 'product/app/src/lib.rs',
                 'docs/THIRD_PARTY_NOTICES.md', 'tools/ci/crate_check.py', 'product/checks/workspace.py'):
        selected = select_checks(profile, [path])['checks']
        assert {'repository-checks', 'focus'} <= set(selected)
        assert 'workspace' not in selected


def test_a_local_run_leaves_its_output_file_ignored():
    ignored = subprocess.run(['git', '-C', str(ROOT), 'check-ignore', '--no-index', checks.DELIVERABLE_CHECK],
                             capture_output=True, text=True)
    assert ignored.returncode == 0 and ignored.stdout.split() == [checks.DELIVERABLE_CHECK]


def test_the_repository_s_prd_matches_its_pin_as_shasum_checks_it():
    assert checks.prd_pin(ROOT) == 0
    line = (ROOT / 'docs/PRD.sha256').read_bytes()
    assert line == f"{hashlib.sha256((ROOT / 'docs/PRD.md').read_bytes()).hexdigest()}  docs/PRD.md\n".encode()


@pytest.mark.parametrize('route', checks.ROUTES)
@pytest.mark.parametrize('event, base', [('pull_request', 'HEAD^1'), ('merge_group', 'HEAD^1'), ('push', 'HEAD^1'),
                                         ('workflow_dispatch', '')])
def test_a_changed_prd_fails_first_on_every_route_and_event(repo, capsys, monkeypatch, route, event, base):
    """The pin checks the checked-out state, not the diff: one changed byte fails before any other scan runs."""
    monkeypatch.delenv('GITHUB_ACTIONS', raising=False)
    text = bytearray(PRD_TEXT)
    text[2] ^= 1
    (repo / 'docs/PRD.md').write_bytes(bytes(text))
    recorder = Recorder(repo)
    assert checks.run(repo, route, event, base, PY, recorder) == 1
    assert recorder.commands == []
    err = capsys.readouterr().err
    assert f'docs/PRD.md has SHA-256 {hashlib.sha256(bytes(text)).hexdigest()}' in err
    assert f'docs/PRD.sha256 pins {hashlib.sha256(PRD_TEXT).hexdigest()}' in err
    assert 'accepted on its exact text, update docs/PRD.sha256 in the same pull request' in err
    assert 'Safety scans failed at: Accepted product definition pin' in err


def test_a_prd_change_with_its_pin_updated_passes(repo):
    changed = PRD_TEXT + b'An accepted amendment.\n'
    (repo / 'docs/PRD.md').write_bytes(changed)
    (repo / 'docs/PRD.sha256').write_bytes(pin(changed))
    assert checks.prd_pin(repo) == 0


@pytest.mark.parametrize('pinned', [
    pin().upper().replace(b'DOCS/PRD.MD', b'docs/PRD.md'),  # shasum writes lower-case hex
    pin().rstrip(b'\n'),
    pin().replace(b'\n', b'\r\n'),
    pin() + b'\n',
    pin() + pin(),
    pin().replace(b'  ', b' '),
    pin().replace(b'  ', b' *'),
    pin().replace(b'docs/PRD.md', b'./docs/PRD.md'),
    pin().replace(b'docs/PRD.md', b'PRD.md'),
    pin()[1:],
    b'',
])
def test_a_malformed_pin_fails(repo, capsys, pinned):
    (repo / 'docs/PRD.sha256').write_bytes(pinned)
    assert checks.prd_pin(repo) == 1
    assert 'docs/PRD.sha256 is not the single line' in capsys.readouterr().err


@pytest.mark.parametrize('missing', ['docs/PRD.md', 'docs/PRD.sha256'])
@pytest.mark.parametrize('how', ['absent', 'directory', 'symlink'])
def test_a_missing_prd_or_pin_fails(repo, capsys, missing, how):
    target = repo / missing
    target.unlink()
    if how == 'directory':
        target.mkdir()
    elif how == 'symlink':
        (repo / 'elsewhere').write_bytes((PRD_TEXT if missing == 'docs/PRD.md' else pin()))
        target.symlink_to(repo / 'elsewhere')
    assert checks.prd_pin(repo) == 1
    assert f'{missing} is missing or is not a regular file' in capsys.readouterr().err
