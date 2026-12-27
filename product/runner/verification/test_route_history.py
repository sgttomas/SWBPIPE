"""Faults in the one-route change's file, line and helper history."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from . import route_history as audit


class HistoryTests(unittest.TestCase):
    def test_replacement_stops_history_even_when_the_old_move_survives_in_the_log(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args, data=None):
                return audit.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                 "-c", "commit.gpgSign=false", *args, data=data).decode().strip()

            def save(*parents, **entries):
                git("read-tree", "--empty")
                for path, blob in entries.items():
                    mode = "120000" if path == "link" else "100644"
                    git("update-index", "--add", "--cacheinfo", mode, blob, "records" if path == "link" else path)
                args = [part for parent in parents for part in ("-p", parent)]
                return git("commit-tree", git("write-tree"), *args, "-m", "fixture")

            git("init", "-q")
            text = b"".join(f"line {i:03}\n".encode() for i in range(100))
            a, b, c = [git("hash-object", "-w", "--stdin", data=body)
                       for body in (text, text.replace(b"000", b"one"), b"later edit\n")]
            base = save(earlier=a)
            carry = save(base, solver=a)
            edit = save(carry, solver=b)
            move = save(edit, records=b)
            head = save(move, records=c)
            side = save(edit, solver=b, note=c)
            merged = save(edit, side, records=b)
            with patch.object(audit, "BASELINE", base):
                def follow(revision, original=a):
                    return audit.follow(root, revision, "earlier", "solver", "records", original)

                self.assertEqual(follow(head), (carry, move))
                self.assertEqual(follow(merged), (carry, merged))
                self.assertEqual(follow(save(side, head, records=c)), (carry, move))
                with self.assertRaisesRegex(ValueError, "history"):
                    follow(head, b)
                removed = save(head, side)
                other_move = save(side, records=b)
                overwritten = save(side, records=c)
                occupied = save(side, **{"records/x": c}, solver=b)
                peer = save(move, records=b, other=c)
                # Why: Moving a peer over an existing target appears as a modification and a deletion.
                for fault in (save(peer, records=c), save(peer, move, records=c),
                              save(edit, occupied, records=b), save(occupied, edit, records=b)):
                    with self.subTest(overwrite=fault), self.assertRaisesRegex(ValueError, "history"):
                        follow(fault)
                for fault in (save(save(head), records=c), save(removed, side, records=c),
                              save(carry, records=b), save(base, records=a), save(edit, solver=b, records=b),
                              save(save(edit, extra=b), records=b), save(save(move, extra=b), records=b),
                              save(move, other_move, records=b), save(edit, overwritten, records=b),
                              save(save(move, link=b), records=b), save(edit, records=b, twin=b)):
                    with self.subTest(fault=fault), self.assertRaisesRegex(ValueError, "history"):
                        follow(fault)

    def test_unchanged_lines_across_insertions_deletions_and_replacements(self):
        patch = b"@@ -0,0 +1 @@\n@@ -2,2 +2,0 @@\n@@ -5 +4,2 @@\n"
        self.assertEqual(audit.unchanged("abcdef", "xadyzf", patch, "path"), 3)
        for altered in ("xAdyzf", "xamyzf", "xadyzF"):
            with self.assertRaisesRegex(ValueError, "changed blame"):
                audit.unchanged("abcdef", altered, patch, "path")
        with self.assertRaisesRegex(ValueError, "no surviving"):
            audit.unchanged("a", "b", b"@@ -1 +1 @@\n", "path")

    def test_helper_changes_need_the_original_line_at_both_steps(self):
        move = "a" * 40
        origins = {"case_role": ("held_status", [(1, 3)])}
        earlier = "core/product_physics/src/held_status.rs"
        path = audit.SOLVER + "src/case_role.rs"

        def blame(sha, file, start, end):
            return f"{sha} {start} {end}\nfilename {file}\n".encode()

        def compare(first, last):
            preload = b" ".join(b"combination_messages::CONSTANT_EFFORT_" + name
                                for name in (b"UNSIGNED_OPERAND", b"OPERAND_MIXED", b"REQUIRES_SOLVE"))
            with patch.object(audit, "HELPERS", origins), patch.object(
                    audit, "git", side_effect=[move.encode(), b"/// Why\n    Rigid,\n\n", first, last, preload]):
                return audit.helpers(None, "base", "head")

        first = b"".join(blame(audit.BASELINE, earlier, i, i + 4) for i in range(1, 4))
        last = blame(move, path, 6, 1)
        self.assertEqual(compare(first, last)["origins"]["case_role"], dict(extracted=3, code=1))
        for start, end in ((first.replace(b" 1 5", b" 8 5"), last),
                           (first.replace(earlier.encode(), b"other"), last),
                           (first, last.replace(move.encode(), b"b" * 40)),
                           (first, blame(move, path, 5, 1))):
            with self.assertRaisesRegex(ValueError, "lost held_status.rs"):
                compare(start, end)
