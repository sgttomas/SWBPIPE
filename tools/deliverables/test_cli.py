"""Behavioral tests of dependency queries and their observation boundaries."""
from collections import Counter, defaultdict
import csv
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import pytest
import yaml

sys.path.insert(0, str(Path(__file__).parent))
import cli


def git(repo, *args):
    return subprocess.check_output(['git', '-C', str(repo), *args], text=True).strip()


@pytest.fixture
def repo(tmp_path, monkeypatch):
    git(tmp_path, 'init', '-q')
    git(tmp_path, 'config', 'user.email', 'fixture@example.com')
    git(tmp_path, 'config', 'user.name', 'Fixture')
    (tmp_path / 'project').mkdir()
    (tmp_path / '.keep').write_text('fixture')
    git(tmp_path, 'add', '.')
    git(tmp_path, 'commit', '-qm', 'initial')
    monkeypatch.chdir(tmp_path)
    return tmp_path


def put(repo, identifier, needs=(), **fields):
    path = repo / 'project' / 'execution' / identifier / 'deliverable.yaml'
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(yaml.safe_dump(dict(id=identifier, needs=list(needs), **fields)))
    return path


def query(capsys, *args):
    code = cli.main(['--project', 'project', *args])
    return code, json.loads(capsys.readouterr().out)


def test_unknown_conditions_cycles_and_non_gating_are_not_completion(repo, capsys):
    put(repo, 'DEL-01-01', [{'from': 'DEL-01-02', 'condition': 'interface'},
                           {'from': 'DEL-01-02', 'condition': 'qualification', 'gating': False},
                           {'from': 'DEL-99-99', 'condition': 'future input'}])
    put(repo, 'DEL-01-02', [{'from': 'DEL-01-01', 'condition': 'mutual design'}])
    code, result = query(capsys, 'check')
    assert code == 0
    assert result['cycles'] == [['DEL-01-01', 'DEL-01-02']]
    assert len(result['needs']) == 4
    assert all(row['suitability'] == 'unknown' for row in result['needs'])
    assert len(result['unknown']) == 1
    assert result['basis']['revision'] == git(repo, 'rev-parse', 'HEAD')
    assert result['basis']['working_tree_changes']
    code, result = query(capsys, 'impact', 'DEL-01-01')
    assert result['affected'] == ['DEL-01-02']


def test_distinct_cases_unknowns_and_queries_preserve_declarations(repo, capsys):
    path = put(repo, 'DEL-01-01', [
        {'from': 'DEL-01-02', 'condition': 'rating for winter case', 'when': 'winter review'},
        {'from': 'DEL-01-02', 'condition': 'rating for summer case', 'when': 'summer review', 'gating': False},
        {'from': 'unknown', 'condition': 'identify owner review source'},
        {'from': 'external:recipient', 'direction': 'downstream', 'condition': 'provide agreed drawing'},
    ])
    put(repo, 'DEL-01-02')
    before = path.read_bytes(), path.stat().st_mtime_ns
    for command in (('check',), ('neighborhood', 'DEL-01-01'), ('impact', 'DEL-01-02')):
        code, result = query(capsys, *command)
        assert code == 0, result
        assert (path.read_bytes(), path.stat().st_mtime_ns) == before
        if command[0] == 'neighborhood':
            assert len(result['upstream']) == 3 and len(result['outputs']) == 1
            assert [row['when'] for row in result['upstream'][:2]] == ['winter review', 'summer review']
        if command[0] == 'impact':
            assert result['affected'] == ['DEL-01-01']
            assert len(result['relationships']) == 4


def test_identity_binding_and_native_outward_duplicates_are_rejected(repo, capsys):
    path = put(repo, 'DEL-01-01')
    path.write_text('id: DEL-01-02\nneeds: []\n')
    code, result = query(capsys, 'check')
    assert code == 2 and 'disagrees with deliverable identity DEL-01-01' in result['errors'][0]
    path.write_text('id: DEL-01-01\nneeds:\n- from: DEL-01-02\n  direction: downstream\n  condition: drawing\n')
    code, result = query(capsys, 'check')
    assert code == 2 and 'native consumers declare their own needs' in result['errors'][0]


def test_flat_or_phase_locality_label_does_not_change_stable_identity(repo, capsys):
    path = repo / 'project/execution/PKG-01/1_Working/DEL-01-01_Drawing-Set/deliverable.yaml'
    path.parent.mkdir(parents=True)
    path.write_text('id: DEL-01-01\nneeds: []\n')
    code, result = query(capsys, 'check')
    assert code == 0 and result['deliverables'] == 1
    assert cli.parse(path.read_text(), str(path), expected_id='DEL-01-01')['id'] == 'DEL-01-01'
    with pytest.raises(cli.Invalid, match='disagrees'):
        cli.parse(path.read_text(), str(path), expected_id='DEL-02-01')


def test_typed_targets_and_present_evidence_do_not_claim_satisfaction(repo, capsys):
    (repo / 'project' / 'interface.md').write_text('a stub')
    put(repo, 'DEL-01-01', [{'from': 'doc:interface.md', 'condition': 'correct interface',
                           'evidence': 'interface.md::contract'},
                          {'from': 'external:consumer', 'condition': 'provide schema',
                           'direction': 'downstream', 'gating': False},
                          {'from': 'package:PKG-02', 'condition': 'package input'}])
    code, result = query(capsys, 'neighborhood', 'DEL-01-01')
    assert code == 0
    assert len(result['outputs']) == 1
    assert len(result['upstream']) == 2
    assert result['upstream'][0]['supplier']['state'] == 'observed'
    assert result['upstream'][0]['suitability'] == 'unknown'
    assert 'no check executed' in result['upstream'][0]['evidence_fact']['meaning']


def test_touches_shared_relevance_and_unmapped_paths(repo, capsys):
    for identifier in ['DEL-01-01', 'DEL-01-02']:
        put(repo, identifier, code_paths=['src/**'])
    put(repo, 'DEL-01-03')
    (repo / 'project' / 'src').mkdir()
    (repo / 'project' / 'src' / 'a.py').write_text('old')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'code')
    (repo / 'project' / 'src' / 'a.py').write_text('new')
    (repo / '.keep').write_text('unmapped')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'selected change')
    (repo / 'later.txt').write_text('not part of the commit')
    code, result = query(capsys, 'touches', 'HEAD')
    assert code == 0
    assert sorted(result['relevant']) == ['DEL-01-01', 'DEL-01-02']
    assert result['unknown_deliverables'] == ['DEL-01-03']
    assert result['unmapped_paths'] == ['.keep']


def test_touches_reports_apart_a_deliverable_that_names_the_file_only_as_a_check(repo, capsys):
    root = repo / 'project'
    files = ['checks/a.py', 'checks/deep/b.py', 'checks/gone.py', 'checks/other.txt', 'src/whole.py']
    for name in files:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text('check')
    # Why: Its folder's name is as long as the project's, so a match by length alone would take it.
    (repo / 'outside' / 'checks').mkdir(parents=True)
    (repo / 'outside' / 'checks' / 'a.py').write_text('not in the project')
    first, second = (put(repo, f'DEL-01-0{n}', code_paths=['src/**'] if n == 1 else []) for n in (1, 2))
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'checks')
    (root / 'checks' / 'gone.py').unlink()
    before = query(capsys, 'touches', 'HEAD')[1]
    assert before['relevant_by_check'] == {}
    folder = second.parent.relative_to(root).as_posix()

    def by_check(*checks):
        put(repo, 'DEL-01-01', code_paths=['src/**'], checks=['src/whole.py'])
        put(repo, 'DEL-01-02', code_paths=[], checks=[folder + '/*', *checks])
        code, result = query(capsys, 'touches', 'HEAD')
        assert code == 0, result
        for field in ('relevant', 'unmapped_paths', 'unknown_deliverables'):
            assert result[field] == before[field]
        assert set(result['relevant_by_check']) <= {'DEL-01-02'}
        return [path.removeprefix('project/') for path in result['relevant_by_check'].get('DEL-01-02', [])]

    assert by_check('src/whole.py', 'checks/a.py::test_one[a]', 'checks/gone.py#part') == ['checks/a.py', 'checks/gone.py', 'src/whole.py']
    assert by_check('checks/*.py') == ['checks/a.py', 'checks/gone.py']
    assert by_check('checks/**/*.py', 'checks/a.py') == files[:3]
    assert by_check('checks/**') == files[:4]
    assert by_check('**/whole.py') == ['src/whole.py']
    assert by_check('**/' * 2_000 + 'whole.py') == ['src/whole.py']
    assert by_check('checks', 'a.py', 'checks/a.py/b', 'checks/a.py/**') == []
    put(repo, 'DEL-01-02', checks=['project/checks/*.py', 'outside/**'])
    assert cli.main(['--project', '.', 'touches', 'HEAD']) == 0
    at_root = json.loads(capsys.readouterr().out)['relevant_by_check']
    assert at_root == {'DEL-01-02': ['outside/checks/a.py', 'project/checks/a.py', 'project/checks/gone.py']}


def stub_gh(bin_dir, monkeypatch, response):
    """Put a fake `gh` first on PATH that records its arguments and prints `response`."""
    (bin_dir / 'response.json').write_text(json.dumps(response))
    gh = bin_dir / 'gh'
    gh.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{bin_dir}/args"\ncat "{bin_dir}/response.json"\n')
    gh.chmod(0o755)
    monkeypatch.setenv('PATH', f'{bin_dir}{os.pathsep}{os.environ["PATH"]}')
    return bin_dir


def test_touches_pr_diffs_base_and_head_locally_beyond_github_file_limit(repo, capsys, monkeypatch, tmp_path_factory):
    put(repo, 'DEL-01-01', code_paths=['src/mapped/**'])
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'deliverable')
    fork = git(repo, 'rev-parse', 'HEAD')
    git(repo, 'switch', '-qc', 'feature')
    changed = [f'project/src/mapped/m{index:03}.rs' for index in range(30)]
    changed += [f'project/src/other/o{index:03}.rs' for index in range(120)]
    for path in changed:
        (repo / path).parent.mkdir(parents=True, exist_ok=True)
        (repo / path).write_text(path)
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'pull request with 150 files')
    head = git(repo, 'rev-parse', 'HEAD')
    git(repo, 'switch', '-q', '-')
    (repo / 'project' / 'base-only.txt').write_text('later base change, not part of the PR')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'base moves on')
    base = git(repo, 'rev-parse', 'HEAD')
    truncated = [{'path': path} for path in sorted(changed)[:100]]
    bin_dir = stub_gh(tmp_path_factory.mktemp('gh'), monkeypatch,
                      {'baseRefOid': base, 'headRefOid': head, 'files': truncated,
                       'url': 'https://github.com/example/repo/pull/7'})
    code, result = query(capsys, 'touches', 'PR:7')
    assert code == 0, result
    args = (bin_dir / 'args').read_text().split()
    assert args[:3] == ['pr', 'view', '7'] and 'files' not in args[args.index('--json') + 1]
    assert result['selection'] == {'pr': 'https://github.com/example/repo/pull/7', 'base': base,
                                   'head': head, 'diff': f'{base}...{head}'}
    assert sorted(result['relevant']['DEL-01-01']) == sorted(changed[:30])
    assert sorted(result['unmapped_paths']) == sorted(changed[30:])
    assert fork != base and 'project/base-only.txt' not in result['unmapped_paths']


def test_touches_preserves_distinct_control_characters_in_git_paths(repo, capsys, monkeypatch, tmp_path_factory):
    put(repo, 'DEL-01-01')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'deliverable')
    base = git(repo, 'rev-parse', 'HEAD')
    changed = ['project/line\rbreak.txt', 'project/line\nbreak.txt',
               'project/tab\tname.txt', 'project/tick`name.txt']
    for path in changed:
        (repo / path).write_text('distinct path')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'unusual filenames')
    head = git(repo, 'rev-parse', 'HEAD')
    stub_gh(tmp_path_factory.mktemp('gh'), monkeypatch,
            {'baseRefOid': base, 'headRefOid': head, 'url': 'https://github.com/example/repo/pull/7'})
    for selection in ('PR:7', f'{base}...{head}'):
        code, result = query(capsys, 'touches', selection)
        assert code == 0, result
        assert sorted(result['unmapped_paths']) == sorted(changed)


def test_touches_pr_with_missing_local_commit_fails_without_partial_list(repo, capsys, monkeypatch, tmp_path_factory):
    base = git(repo, 'rev-parse', 'HEAD')
    absent = 'f' * 40
    bin_dir = tmp_path_factory.mktemp('gh')
    stub_gh(bin_dir, monkeypatch, {'baseRefOid': base, 'headRefOid': absent,
                                   'files': [{'path': '.keep'}], 'url': 'https://github.com/example/repo/pull/8'})
    code, result = query(capsys, 'touches', 'PR:8')
    assert code == 2
    assert 'unmapped_paths' not in result and 'relevant' not in result
    assert result['errors'] == [f'https://github.com/example/repo/pull/8: head commit {absent} is not in this '
                                f'repository; fetch it (for example `git fetch origin {absent}`) and retry']
    stub_gh(bin_dir, monkeypatch, {'url': 'https://github.com/example/repo/pull/9'})
    code, result = query(capsys, 'touches', 'PR:9')
    assert code == 2 and result['errors'] == ['https://github.com/example/repo/pull/9: gh returned no base commit']


def test_dag_diff_tracks_conditions_and_gating_but_not_folder_moves(repo, capsys):
    original = put(repo, 'DEL-01-01', [{'from': 'external:vendor', 'condition': 'v1', 'gating': False}])
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'baseline')
    git(repo, 'tag', 'baseline')
    moved = repo / 'project' / 'execution' / 'PKG-01' / '1_Working' / 'DEL-01-01' / 'deliverable.yaml'
    moved.parent.mkdir(parents=True)
    original.rename(moved)
    code, result = query(capsys, 'dag-diff', 'baseline')
    assert code == 0 and result['added'] == result['removed'] == []
    data = yaml.safe_load(moved.read_text())
    data['needs'][0].update(condition='v2', gating=True)
    moved.write_text(yaml.safe_dump(data))
    code, result = query(capsys, 'dag-diff', 'baseline')
    assert result['added'][0]['condition'] == 'v2'
    assert result['added'][0]['gating'] is True
    assert result['removed'][0]['condition'] == 'v1'


def test_escaped_paths_and_symlinks_are_not_read(repo, capsys):
    put(repo, 'DEL-01-01', code_paths=['../private/**'])
    code, result = query(capsys, 'check')
    assert code == 2 and 'escapes' in result['errors'][0]
    target = repo / 'outside.yaml'
    target.write_text('id: DEL-02-02\nneeds: []\n')
    path = repo / 'project' / 'evil' / 'deliverable.yaml'
    path.parent.mkdir()
    path.symlink_to(target)
    code, result = query(capsys, 'check')
    assert code == 2 and any('contained regular file' in error for error in result['errors'])


def test_reference_symlink_is_unknown_without_reading_target(repo, capsys):
    outside = repo / 'private.txt'
    outside.write_text('private')
    (repo / 'project' / 'link.txt').symlink_to(outside)
    put(repo, 'DEL-01-01', [{'from': 'doc:link.txt', 'condition': 'input'}])
    code, result = query(capsys, 'check')
    assert code == 0
    assert result['needs'][0]['supplier']['state'] == 'unknown'


def test_duplicate_yaml_and_identities_fail_with_partial_results(repo, capsys):
    put(repo, 'DEL-01-01')
    duplicate = repo / 'project' / 'duplicate' / 'deliverable.yaml'
    duplicate.parent.mkdir()
    duplicate.write_text('id: DEL-01-01\nneeds: []\n')
    code, result = query(capsys, 'check')
    assert code == 2 and 'duplicate identity' in result['errors'][0]
    duplicate.write_text('id: DEL-01-02\nneeds: []\nneeds: []\n')
    code, result = query(capsys, 'check')
    assert code == 2 and 'duplicate or non-string YAML key' in result['errors'][0]
    assert result['deliverables'] == 1


def test_missing_project_or_identity_is_explicit(repo, capsys):
    code, result = query(capsys, 'neighborhood', 'DEL-01-01')
    assert code == 0 and result['state'] == 'unknown'
    code = cli.main(['--project', '../outside', 'check'])
    result = json.loads(capsys.readouterr().out)
    assert code == 2 and result['errors']


def test_touches_single_revision_ranges_and_root_commit_ignore_worktree(repo):
    initial = git(repo, 'rev-parse', 'HEAD')
    assert cli.changed_paths(repo, initial)[0] == ['.keep']
    (repo / 'first.txt').write_text('first')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'first')
    first = git(repo, 'rev-parse', 'HEAD')
    (repo / 'second.txt').write_text('second')
    git(repo, 'add', '.')
    git(repo, 'commit', '-qm', 'second')
    assert cli.changed_paths(repo, 'HEAD')[0] == ['second.txt']
    (repo / '.keep').write_text('dirty unrelated content')
    assert cli.changed_paths(repo, first)[0] == ['first.txt']
    assert cli.changed_paths(repo, 'HEAD')[0] == ['second.txt']
    assert cli.changed_paths(repo, initial + '..HEAD')[0] == ['first.txt', 'second.txt']


EXECUTION = Path(__file__).resolve().parents[2] / 'execution'
REGISTERS = EXECUTION / '_Decomposition'


def test_decisions_and_product_definition_in_the_decomposition():
    digest, path = (EXECUTION.parent / 'docs/PRD.sha256').read_text().split()
    assert path == 'docs/PRD.md'
    decomposition = (REGISTERS / 'DECOMPOSITION.md').read_text(encoding="utf8")
    assert f'| The PRD | `docs/PRD.md`, SHA-256 `{digest}`,' in decomposition
    # Why: A decision without its authority and reason leaves the verification change unexplained.
    decisions = decomposition.split('## 21. ', 1)[1].split('\n## ', 1)[0]
    rows = [line for line in decisions.splitlines() if line.startswith('| DL-')]
    assert rows
    for row in rows:
        fields = row.strip('|').split('|')
        assert len(fields) == 4 and all(field.strip() for field in fields), row


def test_objectives_and_deliverables_agree_in_both_directions():
    expected = defaultdict(set)
    with (REGISTERS / 'Deliverables.csv').open(newline='') as source:
        for row in csv.DictReader(source):
            for objective in row['SupportsObjectives'].split(';'):
                expected[objective].add(row['DeliverableID'])
    text = (REGISTERS / 'DECOMPOSITION.md').read_text()
    table = text.split('## 4. Objectives\n', 1)[1].split('\n## ', 1)[0]
    actual = {}
    for line in table.splitlines():
        if line.startswith('| OBJ-'):
            cells = [field.strip() for field in line.strip('|').split('|')]
            assert cells[0] not in actual
            actual[cells[0]] = set(cells[-1].split(', '))
    assert actual == dict(expected)


def test_mechanics_and_total_dispositions_match_the_earlier_version_account():
    text = (REGISTERS / 'DECOMPOSITION.md').read_text()
    with (REGISTERS / 'EarlierVersionAccount.csv').open(newline='') as source:
        rows = list(csv.DictReader(source))
    for label, parts in [('Mechanics', [row for row in rows if row['Area'] == 'Mechanics']),
                         ('**Total**', rows)]:
        counts = Counter(row['Disposition'] for row in parts)
        columns = ['moved', 'adapted', 'written again', 'left', 'left (later)']
        assert set(counts) <= set(columns)
        table = text.split('## 11. ', 1)[1].split('\n## ', 1)[0]
        line, = [line for line in table.splitlines() if line.startswith(f'| {label} |')]
        assert [int(value.strip(' *')) for value in line.split('|')[2:-1]] == [
            *(counts[key] for key in columns), len(parts)]


def test_application_core_order_is_readable_and_has_direct_needs():
    chain = ('DEL-10-01', 'DEL-10-09', 'DEL-10-08', 'DEL-12-01')
    for file in (EXECUTION / 'PRODUCT_STRUCTURE.md', REGISTERS / 'DECOMPOSITION.md'):
        allocation = file.read_text().split('### Allocation', 1)[1]
        core = allocation.split('- **MOD-19 ', 1)[1].split('- **MOD-20 ', 1)[0]
        assert 'order: ' + ' > '.join(chain) in core, file
    for earlier, later in zip(chain, chain[1:]):
        declaration = EXECUTION / ('PKG-' + later[4:6]) / later / 'deliverable.yaml'
        needs = yaml.safe_load(declaration.read_text())['needs']
        assert any(n['from'] == earlier and n.get('gating', True) for n in needs), (earlier, later)


def test_solver_kernel_order_in_scopes_and_needs_matches_structure():
    structure = (EXECUTION / 'PRODUCT_STRUCTURE.md').read_text()
    order, = re.findall(r'MOD-03 order: (DEL-.*)$', structure, re.MULTILINE)
    first, second, *_ = order.split(' > ')
    kernel_prefix = re.escape(f'{first} > {second}')
    sequence = re.compile(kernel_prefix + r'(?: > DEL-\d{2}-\d{2})*')
    documents = [REGISTERS / 'DECOMPOSITION.md', *EXECUTION.glob('PKG-*/DEL-*/ScopeOfWork.md'),
                 *EXECUTION.glob('PKG-*/DEL-*/deliverable.yaml')]
    for document in documents:
        text = ' '.join(document.read_text().split())
        for match in sequence.finditer(text):
            assert order.startswith(match.group()), (document, match.group(), order)
        if document.name == 'DECOMPOSITION.md':
            assert f'MOD-03 order: {order}' in text


def test_ordinary_kernel_corrections_precede_the_number_gate_change():
    structure = (EXECUTION / 'PRODUCT_STRUCTURE.md').read_text()
    order, = re.findall(r'MOD-03 order: (DEL-.*)$', structure, re.MULTILINE)
    kernel = order.split(' > ')
    gate = 'DEL-03-02'
    assert kernel.index(gate) < kernel.index('DEL-03-12') < kernel.index('DEL-03-15')
    with (REGISTERS / 'EarlierVersionAccount.csv').open(newline='') as source:
        parts = {row['PartID']: row['DoneBy'].split('; ') for row in csv.DictReader(source)}
    for part in ('P-01a', 'P-02a', 'P-03', 'P-04c'):
        owners = parts[part]
        # Why: The nonlinear loop also takes the dense contact correction before the removals.
        first = ['DEL-03-01', 'DEL-03-13', gate] if part == 'P-04c' else ['DEL-03-01', gate]
        assert owners[:len(first)] == first, part
        assert owners == sorted(owners, key=kernel.index), part
    assert 'DEL-03-12' in parts['P-03']
    with (REGISTERS / 'ScopeLedger.csv').open(newline='') as source:
        ledger = {row['ScopeItemID'] for row in csv.DictReader(source)
                  if gate in row['DeliverableIDs'].split(';')}
    assert {'SOW-004', 'SOW-045', 'SOW-048', 'SOW-090', 'SOW-188', 'SOW-207', 'SOW-211'} <= ledger
    with (REGISTERS / 'Deliverables.csv').open(newline='') as source:
        row, = (row for row in csv.DictReader(source) if row['DeliverableID'] == gate)
    assert set(row['CoversScopeItems'].split(';')) == ledger
    locality = EXECUTION / 'PKG-03' / gate
    scope = (locality / 'ScopeOfWork.md').read_text().split('---', 2)[1]
    assert set(yaml.safe_load(scope)['project_scope_refs']) == ledger
    needs = yaml.safe_load((locality / 'deliverable.yaml').read_text())['needs']
    witness, = (need for need in needs if need['from'] == 'DEL-02-04')
    assert witness['when'].startswith('Before the first REQ-016 correction affecting cancellation')
    assert 'AC-018' in witness['condition']


def test_direct_input_handoffs_agree_with_the_solver_order():
    package = EXECUTION / 'PKG-03'
    structure = (EXECUTION / 'PRODUCT_STRUCTURE.md').read_text()
    paragraph, = (p for p in structure.split('\n\n') if 'sixteen direct inputs named in DEL-03-01' in p)
    assert paragraph in (REGISTERS / 'DECOMPOSITION.md').read_text()
    assert 'resolves the eleven RF-RANGE inputs before step (b)' in paragraph
    for consumer, supplier in [('DEL-03-12', 'DEL-03-02'), ('DEL-03-15', 'DEL-03-02'),
                               ('DEL-03-09', 'DEL-03-15')]:
        needs = yaml.safe_load((package / consumer / 'deliverable.yaml').read_text())['needs']
        handoff, = (n['condition'] for n in needs if n['from'] == supplier and 'AC-020' in n['condition'])
        assert ('VER-021' if supplier == 'DEL-03-02' else 'VER-018') in handoff
    removal = (package / 'DEL-03-02' / 'ScopeOfWork.md').read_text()
    scope_entries = {name: ' '.join(body.split()) for name, body in
               re.findall(r'^- \*\*((?:REQ|AC|VER)-\d{3})\*\* (.*?)(?=\n- |\n\n)', removal, re.M | re.S)}
    assert 'finish before the commit making step (b)' in scope_entries['REQ-016']
    assert 'before (b), all eleven direct RF-RANGE inputs' in scope_entries['AC-020']
    assert 'equals the typed publication at the revision immediately before (b)' in scope_entries['AC-002']
    assert 'to the typed entry immediately before (b) for each whole request' in scope_entries['VER-003']
    assert 'fresh typed publications at the revision immediately before (b)' in scope_entries['VER-010']
    assert all(name in scope_entries['VER-021'] for name in ('W1e5', 'W1e8', 'W1e80'))
    later = (package / 'DEL-03-15' / 'ScopeOfWork.md').read_text()
    retries = later.split('- **VER-002**', 1)[1].split('- **VER-003**', 1)[0]
    assert 'Any failed fixture check fails VER-002' in retries
    assert 'all 26 substitutions' in retries
