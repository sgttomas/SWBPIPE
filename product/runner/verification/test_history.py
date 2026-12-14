"""Contrast a true move with identical end files that lack a continuous history."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from .history import history


class HistoryTests(unittest.TestCase):
    def test_detection_needs_more_than_equal_final_bytes(self):
        for change in ("move", "write", "placeholder", "remove-placeholder"):
            with self.subTest(change=change), TemporaryDirectory() as folder:
                root = Path(folder)
                source, destination = "old.rs", "new.rs"

                def git(*args):
                    return subprocess.check_output(["git", "-c", "user.name=Test", "-c",
                                                    "user.email=test@example.invalid", "-c",
                                                    "commit.gpgsign=false", *args],
                                                   cwd=root, text=True).strip()

                def commit():
                    git("add", "-A")
                    git("commit", "-qm", "trial")
                    return git("rev-parse", "HEAD")

                git("init", "-q")
                original = b"pub struct Model;\n"
                (root / source).write_bytes(original)
                start = commit()
                blob = git("rev-parse", start + ":" + source)
                if "placeholder" in change:
                    (root / destination).write_text("pub struct Other;\n")
                    commit()
                    if change == "remove-placeholder":
                        (root / destination).unlink()
                        commit()
                if change == "write":
                    (root / source).unlink()
                    commit()
                    (root / destination).write_bytes(original)
                else:
                    (root / source).replace(root / destination)
                move = commit()
                self.assertEqual((root / destination).read_bytes(), original)
                with (root / destination).open("a") as out:
                    out.write("pub fn later() {}\n")
                head = commit()
                args = root, start, head, source, destination, blob
                if change == "move":
                    self.assertEqual(history(*args, seed=start), move)
                else:
                    with self.assertRaises(ValueError):
                        history(*args, seed=start)
