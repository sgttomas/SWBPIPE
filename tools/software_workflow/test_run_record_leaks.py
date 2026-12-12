"""Candidate file checks against disposable Git objects."""
import gzip
import secrets
import subprocess
import sys

import pytest

from tools.validation import validate_run_record_leaks as leaks


MARKER = b"-----BEGIN " + b"PRIVATE KEY-----"
PNG = b"\x89PNG\r\n\x1a\n"
PE = b"MZ" + bytes(58) + (64).to_bytes(4, 'little') + b"PE\0\0"


def git(root, *args):
    return subprocess.check_output([
        'git', '-C', root, '-c', 'user.name=Trial', '-c', 'user.email=trial@example.invalid',
        '-c', 'commit.gpgsign=false', *args,
    ], stderr=subprocess.PIPE, text=True).strip()


def commit(root):
    git(root, 'add', '--force', '--all')
    git(root, 'commit', '--quiet', '-m', 'Candidate')
    return git(root, 'rev-parse', 'HEAD')


def scan(root, base, head='HEAD'):
    return subprocess.run(
        [sys.executable, '-B', leaks.__file__, '--base', base, '--head', head],
        cwd=root, capture_output=True, text=True,
    )


@pytest.fixture
def repo(tmp_path):
    git(tmp_path, 'init', '--quiet')
    (tmp_path / 'entry.bin').write_bytes(b'\0original')
    commit(tmp_path)
    return tmp_path


@pytest.mark.parametrize('name,data,reason', [
    ('.env', b'', 'forbidden file (environment settings)'),
    ('folder/.env.local', b'', 'forbidden file (environment settings)'),
    ('.env.example', MARKER, 'possible private-key'),
    ('folder/key.p12', b'\x00', 'forbidden file (private key store)'),
    ('folder/key.PFX', b'\x00', 'forbidden file (private key store)'),
    ('folder/key.jks', b'\x00', 'forbidden file (private key store)'),
    ('folder/key.keystore', b'\x00', 'forbidden file (private key store)'),
    ('renamed.txt', b'\x7fELF', 'forbidden binary (ELF)'),
    ('renamed.dat', b'\xcf\xfa\xed\xfe', 'forbidden binary (Mach-O)'),
    ('renamed.bin', b'\xca\xfe\xba\xbe', 'forbidden binary (Mach-O)'),
    ('renamed.png', PE, 'forbidden binary (PE)'),
    ('renamed.md', b'\x00asm', 'forbidden binary (WebAssembly)'),
    ('renamed.gz', b'!<arch>\n' + b'\xcf\xfa\xed\xfe', 'forbidden binary (ar)'),
    ('renamed.data', b'!<thin>\n', 'forbidden binary (ar)'),
    ('entry.bin', b'\xff\x00\n' + MARKER, '2: possible private-key'),
    ('entry.bin', MARKER[:3] + b'\xff' + MARKER[3:], 'possible private-key'),
    ('payload.png', PNG + MARKER, 'possible private-key'),
    ('payload.gz', gzip.compress(b'data') + MARKER, 'possible private-key'),
    ('sample.md', MARKER, '1: possible private-key'),
])
def test_blocked_blob_and_clean_replacement(repo, name, data, reason):
    base = git(repo, 'rev-parse', 'HEAD')
    path = repo / name
    path.parent.mkdir(exist_ok=True)
    path.write_bytes(data)
    candidate = commit(repo)
    path.rename(repo / 'image.png')
    (repo / 'image.png').write_bytes(PNG + b'\x00\xff')
    (repo / '.env.example').write_text('MODE=local\n')
    (repo / 'values.gz').write_bytes(gzip.compress(b'numbers'))
    commit(repo)
    blocked = scan(repo, base, candidate)
    assert blocked.returncode == 1
    assert name in blocked.stdout and reason in blocked.stdout
    assert MARKER[:8].decode() not in blocked.stdout + blocked.stderr
    clean = scan(repo, base)
    assert clean.returncode == 0 and clean.stdout.startswith('PASS:')


@pytest.mark.parametrize('target,reason', [
    ('../unpublished', 'symlink to a machine-local path'),
    ('..\\unpublished', 'symlink to a machine-local path'),
    ('/unpublished', 'symlink to a machine-local path'),
    (MARKER.decode(), 'possible private-key'),
])
def test_symlink_payload_is_checked_but_never_printed(repo, target, reason):
    base = git(repo, 'rev-parse', 'HEAD')
    link = repo / 'entry.bin'
    link.unlink()
    link.symlink_to(target)
    commit(repo)
    blocked = scan(repo, base)
    assert blocked.returncode == 1 and reason in blocked.stdout
    assert target not in blocked.stdout + blocked.stderr
    link.unlink()
    (repo / 'document').write_text('data')
    link.symlink_to('document')
    commit(repo)
    assert scan(repo, base).returncode == 0


def test_redacts_inline_match_and_sensitive_path(repo):
    base = git(repo, 'rev-parse', 'HEAD')
    name = 'prefix-' + MARKER.decode()
    (repo / name).write_bytes(MARKER)
    (repo / 'ordinary').write_bytes(b'prelude\n' + MARKER)
    commit(repo)
    result = scan(repo, base)
    assert result.returncode == 1
    assert 'ordinary:2: possible private-key' in result.stdout
    assert '<redacted path>:1: possible private-key' in result.stdout
    assert MARKER[:8].decode() not in result.stdout + result.stderr


def check_names(root, event, base, head='HEAD'):
    return subprocess.run(
        [sys.executable, '-B', leaks.__file__, '--paths-only', '--event', event, '--base', base, '--head', head],
        cwd=root, capture_output=True, text=True,
    )


def require_name_block(result, name):
    assert result.returncode == 1 and 'possible credential in changed path' in result.stderr
    assert name not in result.stdout + result.stderr and MARKER[:8].decode() not in result.stdout + result.stderr


@pytest.mark.parametrize('event', ['pull_request', 'merge_group', 'push', 'local'])
def test_renaming_away_from_a_sensitive_name_is_checked_on_its_old_side(repo, event):
    name = f'inert-{secrets.token_hex(4)}-' + MARKER.decode()
    (repo / name).write_bytes(b'inert content\n')
    (repo / 'plain-before.txt').write_bytes(b'other inert content\n')
    base = commit(repo)
    git(repo, 'mv', '--', 'plain-before.txt', 'plain-after.txt')
    commit(repo)
    assert check_names(repo, event, base).returncode == 0
    git(repo, 'mv', '--', name, 'clean-name.txt')
    commit(repo)
    assert git(repo, 'diff', '-M', '--name-only', base, 'HEAD').splitlines() == ['clean-name.txt', 'plain-after.txt']
    require_name_block(check_names(repo, event, base), name)


@pytest.mark.parametrize('event', ['schedule', 'workflow_dispatch'])
def test_an_empty_base_checks_the_candidate_against_its_first_parent(repo, event):
    (repo / 'plain.txt').write_bytes(b'inert content\n')
    commit(repo)
    assert check_names(repo, event, '').returncode == 0
    name = f'inert-{secrets.token_hex(4)}-' + MARKER.decode()
    (repo / name).write_bytes(b'inert content\n')
    commit(repo)
    require_name_block(check_names(repo, event, ''), name)
    (repo / 'later.txt').write_bytes(b'inert content\n')
    commit(repo)
    assert check_names(repo, event, '').returncode == 0


def test_missing_revision_is_not_a_clean_scan(repo):
    unknown = 'missing-candidate'
    result = scan(repo, unknown)
    assert result.returncode == 2 and 'cannot read' in result.stderr
    assert unknown not in result.stdout + result.stderr
    assert scan(repo, 'HEAD').returncode == 0


def test_warning_does_not_exempt_oversized_blob(monkeypatch):
    monkeypatch.setattr(leaks, 'LARGE_BYTES', 5)
    results = leaks.findings('example.bin', b'\xff' * 6 + MARKER)
    assert [severity for severity, _ in results] == ['WARN', 'BLOCK']


def test_plain_data_with_dos_initials_is_not_an_executable():
    assert leaks.findings('data.txt', b'MZ' + b' ' * 100) == []
    assert leaks.findings('data.a', b'plain data with !<arch>\n inside') == []


def test_credential_boundaries_in_binary_payload():
    token = b'ghp_' + b'0' * 36
    sample = b'ghp_' + b'example' * 6
    assert leaks.findings('fixture.dat', sample) == []
    payload = sample + b'\x00' + 'é'.encode() + token + b'\xff'
    assert leaks.findings('fixture.dat', payload) == [('BLOCK', 'fixture.dat:1: possible github-token')]
