#!/usr/bin/env python3
"""Scan each changed candidate blob for credentials, forbidden files and escaping links.

Read raw Git objects, including binary data and symlink targets, without
expanding archives. Exit 1 for a blocking finding and 2 for unavailable input.
"""
from __future__ import annotations

import argparse
import json
import os
import posixpath
import re
import subprocess
import sys

KEY_STORES = ('.p12', '.pfx', '.pkcs12', '.jks', '.jceks', '.keystore', '.keychain', '.keychain-db')
MACH_O = (b'\xfe\xed\xfa\xce', b'\xfe\xed\xfa\xcf', b'\xca\xfe\xba\xbe', b'\xca\xfe\xba\xbf')
LARGE_BYTES = 5_000_000
SYMLINK_MODE = '120000'
FAKE_RE = re.compile(r'(?i)example|dummy|fake|placeholder|test')
PATTERNS = {
    'aws-access-key': r'\b(?:AKIA|ASIA)[0-9A-Z]{16}\b',
    'github-token': r'\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b',
    'anthropic-key': r'\bsk-ant-[A-Za-z0-9_-]{32,}',
    'openai-key': r'\bsk-(?!ant-)(?:proj-|svcacct-)?[A-Za-z0-9_-]{40,}',
    'slack-token': r'\bxox[abposr]-[A-Za-z0-9-]{10,}',
    'google-api-key': r'\bAIza[0-9A-Za-z_-]{35}\b',
    'stripe-live-key': r'\b[rs]k_live_[0-9A-Za-z]{20,}',
    'private-key': r'-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY(?: BLOCK)?-----',
    'bearer-token': r'(?i)\bauthorization["\']?\s*[:=]\s*["\']?bearer\s+[A-Za-z0-9._~+/-]{32,}',
    'jwt': r'\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{20,}',
    'aws-secret-key': r'(?i)aws_?secret_?access_?key["\']?\s*[:=]\s*["\']?[A-Za-z0-9/+]{40}\b',
    'gitlab-token': r'\bglpat-[A-Za-z0-9_-]{20,}',
    'huggingface-token': r'\bhf_[A-Za-z]{34,}\b',
    'npm-token': r'\bnpm_[A-Za-z0-9]{36}\b',
    'slack-webhook': r'https://hooks\.slack\.com/services/T[A-Z0-9]+/B[A-Z0-9]+/[A-Za-z0-9]{20,}',
}
COMPILED = {name: re.compile(pattern) for name, pattern in PATTERNS.items()}


def git(*args: str | bytes) -> bytes:
    env = dict(os.environ, GIT_GRAFT_FILE=os.devnull, GIT_NO_LAZY_FETCH="1")
    return subprocess.check_output(['git', '--no-replace-objects', '-c', 'advice.graftFileDeprecated=false',
                                    *args], stderr=subprocess.DEVNULL, env=env)


def credential_hits(data: bytes, *, strict: bool = True):
    """Report line and pattern, never a matched value. History includes synthetic forms."""
    views = [data.decode('utf-8', errors='ignore')]
    if not data.isascii():
        views.append(data.decode('ascii', errors='replace'))
    if strict and (b'\0' in data or data.startswith((b'\xff\xfe', b'\xfe\xff'))):
        views.extend(data.decode(codec, errors='replace') for codec in ('utf-16-le', 'utf-16-be'))
    for name, pattern in COMPILED.items():
        for text in views:
            match = next((m for m in pattern.finditer(text) if strict or not FAKE_RE.search(m.group())), None)
            if match:
                yield text.count('\n', 0, match.start()) + 1, name
                break


def sensitive_path(path: str) -> bool:
    return any(pattern.search(path) for pattern in COMPILED.values())


def credential_container(path: str) -> str | None:
    name = posixpath.basename(path).lower()
    if name == '.env' or (name.startswith('.env.') and posixpath.basename(path) != '.env.example'):
        return 'environment'
    return 'store' if name.endswith(KEY_STORES) else None


def check_paths(event: str, base: str, head: str) -> int:
    """Check names before any path-bearing output, including deletions and both sides of renames."""
    if not base and event in ('schedule', 'workflow_dispatch'):
        base = head + '^1'
    previous, candidate = [git('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').strip()
                           for ref in (base, head)]
    if event in ('pull_request', 'merge_group'):
        previous, = git('merge-base', '--all', previous, candidate).splitlines()
    names = git('diff', '--name-only', '--no-renames', '--no-ext-diff', '-z', previous, candidate, '--')
    if any(sensitive_path(name.decode()) for name in names.split(b'\0')):
        print('BLOCK: possible credential in changed path (redacted)', file=sys.stderr)
        return 1
    return 0


def changed_files(base: str, head: str) -> list[tuple[str, str, bytes]]:
    """Path, candidate mode and object ID for each added, modified or retyped file."""
    refs = [git('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').strip() for ref in (base, head)]
    fields = git('diff', '--raw', '--no-abbrev', '--no-renames', '--no-ext-diff',
                 '--diff-filter=AMT', '-z', *refs, '--').split(b'\0')
    paths = []
    for meta, path in zip(fields[:-1:2], fields[1::2], strict=True):
        _, mode, _, oid, _ = meta.split()
        paths.append((path.decode(), mode.decode(), oid))
    return paths


def scan(paths: list[tuple[str, str, bytes]]) -> list[tuple[str, str]]:
    results = []
    with subprocess.Popen(['git', 'cat-file', '--batch'], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as process:
        for path, mode, oid in paths:
            process.stdin.write(oid + b'\n')
            process.stdin.flush()
            actual, kind, length = process.stdout.readline().split()
            if actual != oid or kind != b'blob':
                raise ValueError('Expected a blob')
            size = int(length)
            data = process.stdout.read(size)
            if len(data) != size or process.stdout.read(1) != b'\n':
                raise ValueError('Incomplete blob')
            results.extend(findings(path, data, mode))
    if process.returncode:
        raise ValueError('Could not read Git objects')
    return results


def escapes_repository(path: str, target: str) -> bool:
    if target.startswith(('/', '\\', '~')) or re.match(r'^[A-Za-z]:[\\/]', target):
        return True
    resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), target.replace('\\', '/')))
    return resolved == '..' or resolved.startswith('../')


def binary_kind(data: bytes) -> str | None:
    if data.startswith((b'!<arch>\n', b'!<thin>\n')):
        return 'ar'
    if data.startswith(b'\x7fELF'):
        return 'ELF'
    if data.startswith(b'\x00asm'):
        return 'WebAssembly'
    if data[:4] in MACH_O or data[:4][::-1] in MACH_O:
        return 'Mach-O'
    if data.startswith(b'MZ') and len(data) >= 64:
        offset = int.from_bytes(data[60:64], 'little')
        if data[offset:offset + 4] == b'PE\x00\x00':
            return 'PE'
    return None


def findings(path: str, data: bytes, mode: str = '100644') -> list[tuple[str, str]]:
    results = []
    if sensitive_path(path):
        location = '<redacted path>'
        results.append(('BLOCK', f'{location}: possible credential in changed path'))
    else:
        location = json.dumps(path)[1:-1]
    container = credential_container(path)
    if container == 'environment':
        results.append(('BLOCK', f'{location}: forbidden file (environment settings)'))
    if container == 'store':
        results.append(('BLOCK', f'{location}: forbidden file (private key store)'))
    if kind := binary_kind(data):
        results.append(('BLOCK', f'{location}: forbidden binary ({kind})'))
    if mode == SYMLINK_MODE:
        target = data.decode('utf-8', errors='replace')
        if escapes_repository(path, target):
            results.append(('BLOCK', f'{location}: symlink to a machine-local path'))
    if len(data) > LARGE_BYTES:
        results.append(('WARN', f'{location}: {len(data) / 1e6:.1f} MB committed file; keep large evidence as CI artifacts'))
    for line, name in credential_hits(data, strict=False):
        results.append(('BLOCK', f'{location}:{line}: possible {name}'))
    return results


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', required=True)
    parser.add_argument('--head', default='HEAD')
    parser.add_argument('--paths-only', action='store_true', help='Check changed names before reporting any paths')
    parser.add_argument('--event', choices=('pull_request', 'merge_group', 'push', 'schedule', 'workflow_dispatch', 'local'))
    args = parser.parse_args()
    if args.paths_only != bool(args.event):
        parser.error('--paths-only and --event must be used together')
    try:
        if args.paths_only:
            return check_paths(args.event, args.base, args.head)
        paths = changed_files(args.base, args.head)
        results = scan(paths)
    except (OSError, ValueError, subprocess.CalledProcessError):
        print('ERROR: cannot read candidate revisions or blobs', file=sys.stderr)
        return 2
    for severity, message in results:
        print(f'{severity}: {message}')
    blocks = sum(severity == 'BLOCK' for severity, _ in results)
    print(f'{"BLOCK" if blocks else "PASS"}: {len(paths)} changed file(s) scanned, {blocks} blocking finding(s).')
    return 1 if blocks else 0


if __name__ == '__main__':
    raise SystemExit(main())
