"""A failing main comes first (tools/ci/main_first.py): the decision from invented GitHub answers, the queries it
makes, and its failure when GitHub cannot be asked. Nothing here reaches the network."""
import importlib.util
import json
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('main_first', ROOT / 'tools/ci/main_first.py')
main_first = importlib.util.module_from_spec(spec)
spec.loader.exec_module(main_first)

ALARM = {'number': 41, 'title': 'harness on main failed at abc1234', 'state': 'open',
         'labels': [{'name': 'nightly'}]}
SECOND = {'number': 44, 'title': 'Full run of main failed', 'state': 'open', 'labels': [{'name': 'nightly'}]}
# The issues API lists pull requests too; one carrying the label is not an alarm.
PULL = {'number': 43, 'title': 'A pull request labelled nightly', 'state': 'open', 'labels': [{'name': 'nightly'}],
        'pull_request': {'url': 'https://api.github.com/repos/o/r/pulls/43'}}
REPAIR = [{'name': 'repairs-main'}]


def test_no_open_issue_passes_without_the_labels():
    for issues in ([], [PULL]):
        passes, message = main_first.decide(issues)
        assert passes and 'No open `nightly` issue' in message


def test_an_open_issue_fails_a_pull_request_without_the_label_and_names_it():
    for labels in ([], [{'name': 'documentation'}], [{'name': 'Repairs-Main'}]):
        passes, message = main_first.decide([SECOND, PULL, ALARM], labels)
        assert not passes
        assert '#41: harness on main failed at abc1234' in message and '#44: Full run of main failed' in message
        assert '#43' not in message
        assert message.index('#41') < message.index('#44')
        assert 'carries the label `repairs-main`' in message and 'Re-run this job once the issue is closed' in message


def test_the_repair_label_passes_and_says_so():
    passes, message = main_first.decide([ALARM], [{'name': 'bug'}, *REPAIR])
    assert passes and '#41' in message and 'carries `repairs-main`' in message


def test_every_listed_issue_counts_whatever_its_own_fields_say():
    """The query selected open `nightly` issues; an entry is not dropped because a field disagrees."""
    odd = {'number': 7, 'title': 'odd', 'state': 'closed', 'labels': []}
    assert main_first.decide([odd], [])[0] is False


@pytest.mark.parametrize('issues, labels', [
    (None, None), ({'message': 'Not Found'}, None), ([1], None), ([{'title': 'no number'}], None),
    ([{'number': True, 'title': 'boolean'}], None), ([{'number': 1, 'title': None}], None),
    ([ALARM], None), ([ALARM], {'message': 'Not Found'}), ([ALARM], [{'id': 1}]), ([ALARM], ['repairs-main']),
])
def test_an_unreadable_answer_is_unavailable_never_a_pass(issues, labels):
    with pytest.raises(main_first.Unavailable):
        main_first.decide(issues, labels)


class GitHub:
    """Answers each path from a table, recording what was asked."""

    def __init__(self, answers):
        self.answers, self.asked = answers, []

    def __call__(self, path):
        self.asked.append(path)
        answer = self.answers[path.split('&per_page=')[0].split('?per_page=')[0]]
        if isinstance(answer, Exception):
            raise answer
        return answer


ISSUES = '/repos/o/r/issues?state=open&labels=nightly'
LABELS = '/repos/o/r/issues/9/labels'


def test_the_labels_are_asked_for_only_when_an_issue_is_open():
    github = GitHub({ISSUES: [PULL]})
    assert main_first.check('o/r', 9, github)[0]
    assert github.asked == [f'{ISSUES}&per_page=100&page=1']
    github = GitHub({ISSUES: [ALARM], LABELS: REPAIR})
    assert main_first.check('o/r', 9, github)[0]
    assert github.asked == [f'{ISSUES}&per_page=100&page=1', f'{LABELS}?per_page=100&page=1']
    assert not main_first.check('o/r', 9, GitHub({ISSUES: [ALARM], LABELS: []}))[0]


def test_every_page_of_the_listing_is_read():
    pages = {1: [PULL] * 100, 2: [ALARM]}
    asked = []

    def github(path):
        asked.append(path)
        return pages[int(path.rsplit('page=', 1)[1])] if path.startswith(ISSUES) else []
    passes, message = main_first.check('o/r', 9, github)
    assert not passes and '#41' in message
    assert [path.rsplit('page=', 1)[1] for path in asked if path.startswith(ISSUES)] == ['1', '2']


@pytest.mark.parametrize('failure', [main_first.Unavailable('gh api exited 4'), {'message': 'Bad credentials'}])
def test_a_failed_query_is_unavailable(failure):
    with pytest.raises(main_first.Unavailable):
        main_first.check('o/r', 9, GitHub({ISSUES: failure}))
    with pytest.raises(main_first.Unavailable):
        main_first.check('o/r', 9, GitHub({ISSUES: [ALARM], LABELS: failure}))


@pytest.mark.parametrize('done, raised', [
    (SimpleNamespace(returncode=4, stdout='', stderr='gh: To use GitHub CLI in a GitHub Actions workflow, set the GH_TOKEN environment variable.'), None),
    (SimpleNamespace(returncode=0, stdout='<html>', stderr=''), None),
    (None, FileNotFoundError('gh')),
    (None, subprocess.TimeoutExpired('gh', 60)),
])
def test_gh_that_cannot_answer_is_unavailable(monkeypatch, done, raised):
    def run(command, **kwargs):
        assert command[:2] == ['gh', 'api'] and command[-1] == ISSUES
        if raised:
            raise raised
        return done
    monkeypatch.setattr(main_first.subprocess, 'run', run)
    with pytest.raises(main_first.Unavailable):
        main_first.ask(ISSUES)


def test_gh_answers_are_parsed(monkeypatch):
    monkeypatch.setattr(main_first.subprocess, 'run',
                        lambda command, **kwargs: SimpleNamespace(returncode=0, stdout=json.dumps([ALARM]), stderr=''))
    assert main_first.ask(ISSUES) == [ALARM]


def test_the_command_fails_as_unavailable_and_validates_its_arguments(monkeypatch, capsys):
    def unavailable(repository, pull_request):
        raise main_first.Unavailable('gh could not be run')
    monkeypatch.setattr(main_first, 'check', unavailable)
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 1
    assert 'The main-first check was unavailable: gh could not be run' in capsys.readouterr().err
    monkeypatch.setattr(main_first, 'check', lambda repository, pull_request: (False, 'blocked'))
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 1
    monkeypatch.setattr(main_first, 'check', lambda repository, pull_request: (True, 'clear'))
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 0
    for argv in (['--repository', 'o/r', '--pull-request', ''], ['--repository', 'o/r', '--pull-request', '0'],
                 ['--repository', 'o/r', '--pull-request', '9;x'], ['--repository', 'o', '--pull-request', '9'],
                 ['--repository', '../x/y', '--pull-request', '9'], ['--repository', 'o/..', '--pull-request', '9']):
        with pytest.raises(SystemExit):
            main_first.main(argv)
