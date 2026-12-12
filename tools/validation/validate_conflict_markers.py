#!/usr/bin/env python3
"""Use Git's conflict-marker detection without gating cosmetic whitespace.

Git's --check diagnostics are '<path>:<line>: <message>' lines. A whitespace message names one or more of
WHITESPACE and is followed by the offending source line prefixed '+'; the other messages stand alone. Git
prints <path> unquoted, so a name may itself contain ':', newlines or a diagnostic.
"""

import argparse
import heapq
import os
import re
import subprocess

WHITESPACE = {b'trailing whitespace', b'space before tab in indent', b'indent with spaces', b'tab in indent'}
SOURCELESS = {b'new blank line at EOF.', b'no newline at the end of file.'}
MARKER = b'leftover conflict marker'
HEADER = re.compile(rb':[0-9]+: ([^\n]*)\n')
LIMIT = 100_000


def git(*args):
    # Markers can only be added lines, so only added/modified/type-changed
    # files matter. Skipping deletions and rename detection keeps the check
    # from reading (or, in a blob-less clone, downloading) deleted content and
    # from Git's rename-limit warning on mass removals such as an archive.
    return subprocess.run(
        ['git', 'diff', '--no-ext-diff', '--no-color', '--no-relative', '--no-renames', '--diff-filter=AMT', *args],
        env={**os.environ, 'LC_ALL': 'C'}, capture_output=True,
    )


def readings(stream, paths):
    """Return the marker count of every complete reading of the diagnostics.

    Each record must begin with a changed path, in the order Git reports the
    paths, so a name that imitates a diagnostic can only add readings. Any
    other result means the stream is unreadable or ambiguous.
    """
    order = {path: index for index, path in enumerate(paths)}
    longest = max(map(len, paths), default=0)
    states, pending, counts = {0: {(0, 0)}}, [0], set()
    while pending:
        position = heapq.heappop(pending)
        current = states.pop(position, None)
        if current is None:
            continue
        if position == len(stream):
            counts.update(markers for _, markers in current)
            continue
        colon = stream.find(b':', position + 1, position + longest + 1)
        while colon != -1:
            index = order.get(stream[position:colon])
            header = HEADER.match(stream, colon) if index is not None else None
            if header:
                message, after = header[1], header.end()
                marker = message == MARKER
                if not marker and message not in SOURCELESS:
                    if not message.endswith(b'.') or not set(message[:-1].split(b', ')) <= WHITESPACE:
                        after = None
                    elif stream.startswith(b'+', after) and stream.find(b'\n', after) != -1:
                        after = stream.find(b'\n', after) + 1
                    else:
                        after = None
                for earliest, markers in current if after is not None else ():
                    if index >= earliest:
                        states.setdefault(after, set()).add((index, markers + marker))
                        if len(states[after]) > LIMIT:
                            return set()
                if after in states and after not in pending:
                    heapq.heappush(pending, after)
            colon = stream.find(b':', colon + 1, position + longest + 1)
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--base', required=True)
    parser.add_argument('--head', default='HEAD')
    args = parser.parse_args()
    names = git('-z', '--name-only', args.base, args.head, '--')
    result = git('--check', args.base, args.head, '--')
    # Git returns 2 for check findings, including cosmetic whitespace. Other
    # failures must remain failures rather than becoming an empty clean scan.
    # Why: names and source lines Git prints may hold sensitive text, so none of it is repeated.
    if names.returncode or names.stderr or result.returncode not in (0, 2) or result.stderr:
        print('Git conflict check failed: cannot inspect the complete diff.')
        return 1
    counts = readings(result.stdout, [path for path in names.stdout.split(b'\0') if path])
    if len(counts) != 1:
        print('Git conflict check failed: cannot read its diagnostics unambiguously.')
        return 1
    [markers] = counts
    if markers:
        print(f'{markers} leftover conflict marker(s) in the candidate diff.')
        return 1
    print('PASS: no added unresolved conflict markers.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
