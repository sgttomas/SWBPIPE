#!/usr/bin/env python3
"""Use Git's conflict-marker detection without gating cosmetic whitespace."""

import argparse
import os
import re
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--base', required=True)
    parser.add_argument('--head', default='HEAD')
    args = parser.parse_args()
    # Markers can only be added lines, so only added/modified/type-changed
    # files matter. Skipping deletions and rename detection keeps the check
    # from reading (or, in a blob-less clone, downloading) deleted content and
    # from Git's rename-limit warning on mass removals such as an archive.
    result = subprocess.run(
        ['git', 'diff', '--no-ext-diff', '--no-color', '--no-renames', '--diff-filter=AMT',
         '--check', args.base, args.head, '--'],
        env={**os.environ, 'LC_ALL': 'C'}, capture_output=True,
    )
    # Git returns 2 for check findings, including cosmetic whitespace. Other
    # failures must remain failures rather than becoming an empty clean scan.
    if result.returncode not in (0, 2) or result.stderr:
        print('Git conflict check failed: cannot inspect the complete diff.')
        return 1
    markers = 0
    source_line_follows = False
    for line in result.stdout.split(b'\n'):
        if source_line_follows and line.startswith(b'+'):
            source_line_follows = False
            continue
        # Whitespace diagnostics emit the offending source line prefixed '+'.
        # Ignore that payload, not diagnostics for valid '+filename' paths.
        source_line_follows = bool(re.search(rb':\d+: .*\.$', line)) and not line.endswith(b': new blank line at EOF.')
        if re.search(rb':\d+: leftover conflict marker$', line):
            markers += 1
    if markers:
        print(f'{markers} leftover conflict marker(s) in the candidate diff.')
        return 1
    print('PASS: no added unresolved conflict markers.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
