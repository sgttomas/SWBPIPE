"""Faults in the one-route change's file, line and helper history."""
import unittest
from unittest.mock import patch

from . import route_history as audit


class HistoryTests(unittest.TestCase):
    def test_replacement_stops_history_even_when_the_old_move_survives_in_the_log(self):
        trace = (b":100644 100644 b c M\trecords\n"
                 b":100644 100644 b b R100\tsolver\trecords\n"
                 b":100644 100644 a b M\tsolver\n"
                 b":100644 100644 a a R100\tearlier\tsolver\n")
        with patch.object(audit, "git") as log:
            def follow():
                audit.follow(None, "head", "earlier", "solver", "records", "a")

            log.return_value = trace
            follow()
            for fault in (b":000000 100644 0 c A\trecords\n" + trace,
                          trace.replace(b"R100", b"R099"), trace.replace(b"a a R100", b"b b R100"),
                          trace.replace(b"solver\trecords", b"earlier\trecords")):
                log.return_value = fault
                with self.assertRaises(ValueError):
                    follow()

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
