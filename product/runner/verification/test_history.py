"""Check continuous history, relocated symbols and live inspection of moved runner sources."""
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

from .history import LOAD_MAPPING, history, trace_mapping


class HistoryTests(unittest.TestCase):
    def test_runner_inspection_reaches_every_nested_source(self):
        runner = Path(__file__).resolve().parents[1]
        text = (runner / "tests/preview_physics_admission.rs").read_text()
        name = "no_headless_path_binds_solver_rows_to_rules"
        start = text.index(f"#[test]\nfn {name}()")
        end = text.index("\n}", start) + 2
        with TemporaryDirectory() as folder:
            root = Path(folder)
            shutil.copytree(runner / "src", root / "src")
            shutil.copyfile(runner / "Cargo.toml", root / "Cargo.toml")
            probe, binary = root / "inspection.rs", root / "inspection"
            probe.write_text("use std::path::Path;\n" + text[start:end])
            subprocess.run(["rustc", "--edition=2021", "--test", probe, "-o", binary], check=True,
                           env=dict(os.environ, CARGO_MANIFEST_DIR=str(root)))

            def inspect():
                return subprocess.run([binary, "--exact", name], capture_output=True, text=True)

            clean = inspect()
            self.assertEqual(clean.returncode, 0, clean.stdout)
            self.assertIn("1 passed", clean.stdout)
            extra = root / "src/level_one/level_two/level_three/extra.rs"
            extra.parent.mkdir(parents=True)
            extra.write_text("")
            for source in (root / "src").rglob("*.rs"):
                with self.subTest(path=source.relative_to(root)):
                    original = source.read_bytes()
                    source.write_bytes(original + b'\nconst _: &str = "solver_result_ref";\n')
                    result = inspect()
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(f"{source}: solver_result_ref", result.stdout + result.stderr)
                    source.write_bytes(original)
            self.assertEqual(inspect().returncode, 0)

    def test_mapping_relocates_only_the_original_functions_and_tests(self):
        kept = b"fn retained() { assert!(true); }\n"
        moved = b"".join(
            (b"#[test]\n" if name.startswith("maps_") else b"") + f"fn {name}() {{ assert!(true); }}\n".encode()
            for name in sorted(LOAD_MAPPING))
        original = kept + moved
        self.assertEqual(len(trace_mapping(original, kept, moved)), 8)
        for kernel, loads in (
            (kept + moved, moved), (kept, moved + kept), (kept.replace(b"true", b"false"), moved),
            (kept, moved.replace(b"#[test]", b"", 1)), (kept, moved.replace(b"true", b"false")),
        ):
            with self.assertRaises(ValueError):
                trace_mapping(original, kernel, loads)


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

    def test_a_second_move_or_another_file_at_the_target_is_refused(self):
        for case in ("back and again", "another file", "written again", "changed before", "changed in the move"):
            with self.subTest(case=case), TemporaryDirectory() as folder:
                root = Path(folder)

                def git(*args):
                    return subprocess.check_output(["git", "-c", "user.name=Test", "-c",
                                                    "user.email=test@example.invalid", "-c",
                                                    "commit.gpgsign=false", *args],
                                                   cwd=root, text=True).strip()

                def move(old, new):
                    (root / old).rename(root / new)
                    git("add", "-A")
                    git("commit", "-qm", "move")
                    return git("rev-parse", "HEAD")

                git("init", "-q")
                (root / "old.rs").write_text("pub struct Model;\n")
                (root / "decoy.rs").write_text("pub struct Other;\n")
                git("add", "-A")
                git("commit", "-qm", "start")
                start, blob = git("rev-parse", "HEAD"), git("rev-parse", "HEAD:old.rs")
                if case.startswith("changed"):
                    (root / "old.rs").write_text("pub struct Changed;\n")
                    git("commit", "-qam", "change")
                    if case == "changed in the move":
                        (root / "old.rs").write_text("pub struct Model;\n")
                    move("old.rs", "new.rs")
                    with self.assertRaisesRegex(ValueError, "new.rs"):
                        history(root, start, git("rev-parse", "HEAD"), "old.rs", "new.rs", blob)
                    continue
                first = move("old.rs", "new.rs")
                self.assertEqual(history(root, start, first, "old.rs", "new.rs", blob), first)
                if case == "back and again":
                    back = move("new.rs", "old.rs")
                    side = move("decoy.rs", "new.rs")
                    git("reset", "-q", "--hard", back)
                    again = move("old.rs", "new.rs")
                    # Why: git log --follow of Git 2.56 can leave the shared first move, and see only one.
                    git("reset", "-q", "--hard", git("commit-tree", again + "^{tree}", "-p", side, "-p", again, "-m", "merge"))
                elif case == "another file":
                    (root / "new.rs").unlink()
                    git("commit", "-qam", "delete")
                    move("decoy.rs", "new.rs")
                else:
                    text = (root / "new.rs").read_text()
                    (root / "new.rs").unlink()
                    git("commit", "-qam", "delete")
                    (root / "new.rs").write_text(text)
                    git("add", "-A")
                    git("commit", "-qm", "write")
                with self.assertRaisesRegex(ValueError, "new.rs"):
                    history(root, start, git("rev-parse", "HEAD"), "old.rs", "new.rs", blob)
