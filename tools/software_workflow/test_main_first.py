"""Check main-first decisions from invented GitHub answers, the question the tool
asks, and its failure when GitHub cannot be asked. Nothing here reaches the network."""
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

ALARM = {'number': 41, 'title': 'harness on main failed at abc1234'}
SECOND = {'number': 44, 'title': 'Full run of main failed'}
REPAIR = [{'name': 'repairs-main'}]
ABSENT = object()


def answer(issues=(), labels=(), total=None, labelled=None, pull_request=ABSENT):
    """GitHub's answer to QUERY: the open `nightly` issues with their count, and the pull request's labels."""
    issues, labels = list(issues), list(labels)
    if pull_request is ABSENT:
        pull_request = {'labels': {'totalCount': len(labels) if labelled is None else labelled, 'nodes': labels}}
    return {'data': {'repository': {
        'issues': {'totalCount': len(issues) if total is None else total, 'nodes': issues},
        'pullRequest': pull_request}}}


def test_no_open_issue_passes_whatever_the_pull_request():
    for found in (answer(), answer(labels=REPAIR), answer(pull_request=None)):
        passes, message = main_first.decide(found)
        assert passes and 'No open `nightly` issue' in message


def test_an_open_issue_fails_a_pull_request_without_the_label_and_names_it():
    for labels in ([], [{'name': 'documentation'}], [{'name': 'Repairs-Main'}]):
        passes, message = main_first.decide(answer([SECOND, ALARM], labels))
        assert not passes
        assert '#41: harness on main failed at abc1234' in message and '#44: Full run of main failed' in message
        assert message.index('#41') < message.index('#44')
        assert 'carries the label `repairs-main`' in message and 'Re-run this job once the issue is closed' in message


def test_the_repair_label_passes_and_says_so():
    passes, message = main_first.decide(answer([ALARM], [{'name': 'bug'}, *REPAIR]))
    assert passes and '#41' in message and 'carries `repairs-main`' in message


def test_more_open_issues_than_are_listed_still_block():
    """Review, PR 730: an issue beyond what one listing holds was read as none open. The count is GitHub's, so the
    issues not listed block too."""
    many = [{'number': n, 'title': f'failure {n}'} for n in range(1, main_first.SHOWN + 1)]
    passes, message = main_first.decide(answer(many, [], total=main_first.SHOWN + 1))
    assert not passes and '#1: failure 1' in message and 'and 1 more' in message
    assert main_first.decide(answer(many, REPAIR, total=main_first.SHOWN + 1))[0]


def test_an_entry_counts_whatever_else_it_holds():
    """Review, PR 730: an entry with a null `pull_request` field was skipped. Nothing is filtered here: the
    question asks for issues, and every entry of the answer is one."""
    odd = {**ALARM, 'pull_request': None, 'state': 'closed'}
    assert main_first.decide(answer([odd], []))[0] is False


UNREADABLE = [
    None, [], {'message': 'Not Found'}, {'data': None}, {'data': {}}, {'data': {'repository': None}},
    {**answer([ALARM], REPAIR), 'errors': [{'type': 'NOT_FOUND'}]},
    {'data': {'repository': {'pullRequest': {'labels': {'totalCount': 0, 'nodes': []}}}}},
    {'data': {'repository': {'issues': [ALARM]}}},
    answer(total=None, issues=[ALARM])['data'],  # the result without its envelope
    answer([ALARM], total=0), answer([], total=1), answer([ALARM], total=2), answer([ALARM, SECOND], total=1),
    answer([], total=-1), answer([], total=True), answer([], total='0'),
    {'data': {'repository': {'issues': {'totalCount': 1, 'nodes': None}}}},
    answer([None], []), answer([{'title': 'no number'}], []), answer([{'number': True, 'title': 'boolean'}], []),
    answer([{'number': '41', 'title': 'text'}], []), answer([{'number': 41}], []),
    answer([{'number': 41, 'title': None}], []), answer([{'pull_request': None}], []),
    answer([ALARM], pull_request=None), answer([ALARM], pull_request={}),
    answer([ALARM], pull_request={'labels': REPAIR}), answer([ALARM], pull_request={'labels': None}),
    answer([ALARM], [{'id': 1}]), answer([ALARM], ['repairs-main']), answer([ALARM], [{'name': None}]),
    answer([ALARM], REPAIR, labelled=0), answer([ALARM], [], labelled=1),
    answer([ALARM], [{'name': f'l{n}'} for n in range(main_first.SHOWN)], labelled=main_first.SHOWN + 1),
]


@pytest.mark.parametrize('found', UNREADABLE)
def test_an_unreadable_answer_is_unavailable_never_a_pass(found):
    with pytest.raises(main_first.Unavailable):
        main_first.decide(found)


def test_the_question_asks_for_open_nightly_issues_only_and_their_count():
    """Review, PR 730: a listing that mixed pull requests with issues, read page by page, lost an open issue when a
    pull request closed between pages. One question is asked, of issues, with GitHub's own count."""
    query = main_first.QUERY
    assert 'issues(states:OPEN,labels:["nightly"],first:100,' in query
    assert query.count('totalCount') == 2 and 'after:' not in query and 'page' not in query
    assert 'pullRequest(number:$number){baseRefOid headRefOid labels(first:100){totalCount nodes{name}}}' in query
    assert "body lastEditedAt author{__typename login}" in query
    assert "comments(last:10){nodes{author{__typename login} authorAssociation body lastEditedAt}}" in query
    assert query.count('{') == query.count('}') and query.count('(') == query.count(')')


def test_one_question_is_asked_of_the_named_repository_and_pull_request():
    asked = []

    def github(owner, name, pull_request):
        asked.append((owner, name, pull_request))
        return answer([ALARM], [])
    assert main_first.check('o-1/r.x_y', 9, github)[0] is False
    assert asked == [('o-1', 'r.x_y', 9)]


def test_a_failed_question_is_unavailable():
    def github(owner, name, pull_request):
        raise main_first.Unavailable('gh api graphql exited 4')
    with pytest.raises(main_first.Unavailable):
        main_first.check('o/r', 9, github)
    with pytest.raises(main_first.Unavailable):
        main_first.check('o/r', 9, lambda owner, name, pull_request: {'message': 'Bad credentials'})


CLEAR = json.dumps(answer())


@pytest.mark.parametrize('done, raised', [
    (SimpleNamespace(returncode=4, stdout='', stderr='gh: To use GitHub CLI in a GitHub Actions workflow, set the GH_TOKEN environment variable.'), None),
    # A non-zero exit is unavailable even beside a body that would read as "no open issue".
    (SimpleNamespace(returncode=1, stdout=CLEAR, stderr='gh: Could not resolve to a PullRequest'), None),
    (SimpleNamespace(returncode=0, stdout='<html>', stderr=''), None),
    (SimpleNamespace(returncode=0, stdout='', stderr=''), None),
    (None, FileNotFoundError('gh')),
    (None, subprocess.TimeoutExpired('gh', 60)),
])
def test_gh_that_cannot_answer_is_unavailable(monkeypatch, done, raised):
    def run(command, **kwargs):
        if raised:
            raise raised
        return done
    monkeypatch.setattr(main_first.subprocess, 'run', run)
    with pytest.raises(main_first.Unavailable):
        main_first.ask('o', 'r', 9)


def test_gh_is_given_the_question_and_its_answer_is_parsed(monkeypatch):
    commands = []

    def run(command, **kwargs):
        commands.append(command)
        return SimpleNamespace(returncode=0, stdout=json.dumps(answer([ALARM])), stderr='')
    monkeypatch.setattr(main_first.subprocess, 'run', run)
    assert main_first.ask('o', 'r', 9) == answer([ALARM])
    # Owner and name are sent as strings (-f); the number as an integer (-F).
    assert commands == [['gh', 'api', 'graphql', '-f', f'query={main_first.QUERY}', '-f', 'owner=o', '-f', 'name=r',
                         '-F', 'number=9']]


def test_the_command_fails_as_unavailable_and_validates_its_arguments(monkeypatch, capsys):
    def unavailable(repository, pull_request):
        raise main_first.Unavailable('gh could not be run')
    monkeypatch.setattr(main_first, 'check', unavailable)
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 1
    assert 'The main-first check was unavailable: gh could not be run' in capsys.readouterr().err
    seen = []

    def blocked(repository, pull_request):
        seen.append((repository, pull_request))
        return False, 'blocked'
    monkeypatch.setattr(main_first, 'check', blocked)
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 1
    assert seen == [('o/r', 9)]
    monkeypatch.setattr(main_first, 'check', lambda repository, pull_request: (True, 'clear'))
    assert main_first.main(['--repository', 'o/r', '--pull-request', '9']) == 0
    for argv in (['--repository', 'o/r', '--pull-request', ''], ['--repository', 'o/r', '--pull-request', '0'],
                 ['--repository', 'o/r', '--pull-request', '9;x'], ['--repository', 'o/r', '--pull-request', '²'],
                 ['--repository', 'o/r', '--pull-request', '09'], ['--repository', 'o', '--pull-request', '9'],
                 ['--repository', '../x/y', '--pull-request', '9'], ['--repository', 'o/..', '--pull-request', '9']):
        with pytest.raises(SystemExit):
            main_first.main(argv)
