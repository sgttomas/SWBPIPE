"""Check continuous history, relocated symbols and live inspection of moved runner sources."""
import os
from itertools import count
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

    def test_only_one_unbroken_move_counts(self):
        cases = {name.removeprefix("case_"): getattr(self, name) for name in dir(self) if name.startswith("case_")}
        for name, case in cases.items():
            with self.subTest(case=name), TemporaryDirectory() as folder:
                root, clock = Path(folder), count(1700000000, 60)

                def git(*args):
                    # Why: Which commit git log --follow of Git 2.56 visits first depends on the dates.
                    return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                                    "-c", "commit.gpgsign=false", *args], cwd=root, text=True,
                                                   env=dict(os.environ, GIT_COMMITTER_DATE=f"{next(clock)} +0000")).strip()

                def save(**files):
                    for path, text in files.items():
                        path = root / (path + ".rs")
                        if text is None or path.is_symlink():
                            path.unlink()
                        if text is not None:
                            path.write_text(text)
                    git("add", "-A")
                    git("commit", "-qm", "step")
                    return git("rev-parse", "HEAD")

                def merge(first, second, **files):
                    git("reset", "-q", "--hard", second)
                    tree = save(**files) if files else second
                    git("reset", "-q", "--hard", git("commit-tree", tree + "^{tree}", "-p", first, "-p", second, "-m", "merge"))

                git("init", "-q")
                start = save(old="text", decoy="decoy", keep="")
                case(git, save, merge, start)
                start = git("rev-parse", "begin") if git("tag", "-l", "begin") else start
                original = start + (":first.rs" if git("tag", "-l", "alias") else ":old.rs")
                args = root, start, git("rev-parse", "HEAD"), "old.rs", "new.rs", git("rev-parse", original)
                seed = git("rev-parse", "seed") if git("tag", "-l", "seed") else None
                if name in ("plain", "edited_after", "moved_on", "moved_inside_a_merge", "merged_with_an_older_line", "placeholder_kept_by_a_merge", "moved_away_and_back",
                            "deleted_on_another_line", "link_elsewhere", "distinct_files_moved_beside_it",
                            "another_file_moved_the_same_way", "gone_beside_another_file",
                            "path_used_again_and_left", "replaced_and_moved_on",
                            "moved_out_of_the_second_line", "source_named_since", "named_since_fork",
                            "retained_across_conflicting_branch", "unchanged_equal_peer",
                            "equal_peer_retained_from_parent", "unrelated_successor",
                            "unrelated_move_with_original_bytes", "discarded_successor",
                            "source_named_since_with_twin", "source_retained_from_other_parent",
                            "mode_only_peer", "unchanged_side_peer"):
                    self.assertEqual(history(*args, seed=seed), git("rev-parse", "good"))
                elif name == "merge_over_unrelated_target":
                    with self.assertRaisesRegex(ValueError, "new.rs.*conflicting destination"):
                        history(*args)
                    with self.assertRaisesRegex(ValueError, "new.rs"):
                        history(*args, seed=start)
                elif name in ("second_move_over_unrelated_target", "both_moved_one_edited",
                              "side_move_deleted_before_merge_move"):
                    with self.assertRaisesRegex(ValueError, "new.rs.*no unique exact rename"):
                        history(*args)
                    with self.assertRaisesRegex(ValueError, "new.rs"):
                        history(*args, seed=start)
                else:
                    with self.assertRaisesRegex(ValueError, "new.rs"):
                        history(*args, seed=seed)

    def case_plain(self, git, save, merge, start):
        git("tag", "good", save(old=None, new="text"))

    def case_edited_after(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        moved = save(new="edited")
        git("reset", "-q", "--hard", start)
        merge(save(keep="more"), moved)

    def case_merged_with_an_older_line(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        git("reset", "-q", "--hard", start)
        merge(save(keep="more"), "good")

    def case_moved_on(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, later="text")

    def case_moved_inside_a_merge(self, git, save, merge, start):
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        merge(first, save(keep="second"), old=None, new="text")
        git("tag", "good")

    def case_moved_again_on_another_line(self, git, save, merge, start):
        self.case_moved_inside_a_merge(git, save, merge, start)
        git("reset", "-q", "--hard", start)
        merge("good", save(old=None, new="text"))

    def case_placeholder_kept_by_a_merge(self, git, save, merge, start):
        older = save(keep="older")
        git("reset", "-q", "--hard", start)
        git("tag", "seed", save(new="placeholder"))
        merge(older, "seed", keep="older")
        save(new=None)
        git("tag", "good", save(old=None, new="text"))

    def case_stand_in_from_a_merge(self, git, save, merge, start):
        git("tag", "seed", start)
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        merge(first, save(keep="second"), new="stand-in")
        save(new=None)
        save(old=None, new="text")

    def case_changed_before(self, git, save, merge, start):
        save(old="changed")
        save(old=None, new="changed")

    def case_changed_in_the_move(self, git, save, merge, start):
        save(old="changed")
        save(old=None, new="text")

    def case_link(self, git, save, merge, start):
        (Path(git("rev-parse", "--show-toplevel")) / "new.rs").symlink_to("text")
        save(old=None)

    def case_back_and_again(self, git, save, merge, start):
        save(old=None, new="text")
        back = save(old="text", new=None)
        side = save(decoy=None, new="decoy")
        git("reset", "-q", "--hard", back)
        merge(side, save(old=None, new="text"))

    def case_again_inside_a_merge(self, git, save, merge, start):
        save(old=None, new="text")
        back = save(old="text", new=None)
        merge(save(keep="more"), back, old=None, new="text")

    def case_merge_over_unrelated_target(self, git, save, merge, start):
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        merge(first, save(decoy=None, new="decoy"), old=None, new="text")
        git("tag", "good")

    def case_merge_over_directory(self, git, save, merge, start):
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        (Path(git("rev-parse", "--show-toplevel")) / "new.rs").mkdir()
        occupied = save(**{"new.rs/sub": "child"})
        merge(occupied, first, old=None, new="text")

    def case_source_retained_from_other_parent(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        git("reset", "-q", "--hard", start)
        merge("good", save(keep="other"), new="text")

    def case_second_move_over_unrelated_target(self, git, save, merge, start):
        save(old=None, new="text")
        back = save(old="text", new=None)
        git("reset", "-q", "--hard", start)
        merge(save(decoy=None, new="decoy"), back, old=None, new="text")

    def case_named_since_fork(self, git, save, merge, start):
        fork = save(old=None, earlier="text")
        git("tag", "begin", save(earlier=None, old="text"))
        git("reset", "-q", "--hard", fork)
        save(earlier=None, old="text", keep="branch")
        self.case_plain(git, save, merge, start)
        merge("begin", "good")

    def case_recreated_since_fork(self, git, save, merge, start):
        save(old=None)
        git("tag", "begin", save(old="text"))
        git("reset", "-q", "--hard", start)
        merge("begin", save(old=None, new="text"))

    def case_deleted_on_another_line(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        deleted = save(new=None)
        git("reset", "-q", "--hard", "good")
        merge(deleted, save(keep="more"))

    def case_moved_away_and_back(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text")
        away = save(aside=None, further="text")
        git("reset", "-q", "--hard", "good")
        merge(away, save(keep="more"))
        save(new=None, further="text")
        save(further=None, new="text")

    def case_replaced_by_way_of_another_name(self, git, save, merge, start):
        save(old=None, new="text")
        save(new=None)
        save(decoy=None, aside="decoy")
        save(aside=None, new="decoy")

    def case_another_file(self, git, save, merge, start):
        save(old=None, new="text")
        save(new=None)
        save(decoy=None, new="decoy")

    def case_written_again(self, git, save, merge, start):
        save(old=None, new="text")
        save(new=None)
        save(new="text")

    def case_written_again_inside_a_merge(self, git, save, merge, start):
        moved = save(old=None, new="text")
        first = save(new=None)
        git("reset", "-q", "--hard", moved)
        merge(first, save(new=None, keep="more"), new="other")

    def case_lost_and_found_by_taking_other_lines(self, git, save, merge, start):
        moved = save(old=None, new="text")
        git("reset", "-q", "--hard", start)
        merge(moved, save(keep="more"))
        lost = git("rev-parse", "HEAD")
        git("reset", "-q", "--hard", start)
        merge(lost, save(old=None, new="other"))

    def case_replaced_and_moved_on(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        deleted = save(new=None)
        git("reset", "-q", "--hard", start)
        merge(deleted, save(new="other"))
        save(new=None, later="other")

    def case_lost_and_written_again_inside_merges(self, git, save, merge, start):
        fork = save(old=None, new="text")
        for text in (None, "text"):
            first = save(keep=f"first {text}")
            git("reset", "-q", "--hard", fork)
            merge(first, save(keep=f"second {text}"), new=text)
            fork = git("rev-parse", "HEAD")

    def case_deleted_and_taken_from_another_line(self, git, save, merge, start):
        save(old=None, new="text")
        deleted = save(new=None)
        git("reset", "-q", "--hard", start)
        merge(deleted, save(new="other"))

    def case_borrowed_name(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text")
        save(aside=None)
        save(decoy=None, aside="decoy")
        save(aside=None, new="decoy")

    def link(self, git, path):
        path = Path(git("rev-parse", "--show-toplevel")) / path
        path.unlink(missing_ok=True)
        path.symlink_to("text")

    def case_link_while_it_moved(self, git, save, merge, start):
        self.link(git, "old.rs")
        save()
        (Path(git("rev-parse", "--show-toplevel")) / "old.rs").rename(Path(git("rev-parse", "--show-toplevel")) / "new.rs")
        save()
        save(new="text")

    def case_link_after_the_move(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        self.link(git, "new.rs")
        save()
        save(new="text")

    def case_link_at_intermediate_name(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        self.link(git, "aside.rs")
        save(new=None)
        save(aside=None, new="text")

    def case_base_link_replaced_by_a_file_with_equal_bytes(self, git, save, merge, start):
        self.link(git, "old.rs")
        git("tag", "begin", save(twin="text"))
        save(old=None)
        save(twin=None, old="text")
        self.case_plain(git, save, merge, start)

    def case_placeholder_became_a_link(self, git, save, merge, start):
        git("tag", "seed", save(new="placeholder"))
        self.link(git, "new.rs")
        save()
        save(new=None)
        self.case_plain(git, save, merge, start)

    def case_link_elsewhere(self, git, save, merge, start):
        self.link(git, "new.rs")
        save()
        save(new=None)
        self.case_plain(git, save, merge, start)
        self.link(git, "old.rs")
        save()

    def case_distinct_files_moved_beside_it(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text", decoy=None, other="decoy")
        save(aside=None, other=None, new="text", decoy="decoy")

    def case_copied_beside_move(self, git, save, merge, start):
        save(old=None, new="text", copy="text")

    def case_copy_over_existing_peer(self, git, save, merge, start):
        save(old=None, new="text", decoy="text")

    def case_copy_over_link(self, git, save, merge, start):
        self.link(git, "decoy.rs")
        save()
        save(old=None, new="text", decoy="text")

    def case_copy_over_peer_in_merge(self, git, save, merge, start):
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        merge(first, save(keep="second"), old=None, new="text", decoy="text")

    def case_copy_over_link_in_merge(self, git, save, merge, start):
        self.link(git, "decoy.rs")
        self.case_copy_over_peer_in_merge(git, save, merge, save())

    def case_unchanged_equal_peer(self, git, save, merge, start):
        save(decoy="text")
        self.case_plain(git, save, merge, start)

    def case_equal_peer_retained_from_parent(self, git, save, merge, start):
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        merge(first, save(decoy="text"), old=None, new="text")
        git("tag", "good")

    def case_side_move_deleted_before_merge_move(self, git, save, merge, start):
        save(old=None, new="text")
        gone = save(new=None)
        git("reset", "-q", "--hard", start)
        merge(gone, save(keep="second"), old=None, new="text")

    def case_both_moved_one_edited(self, git, save, merge, start):
        save(old=None, new="text")
        edited = save(new="edited")
        git("reset", "-q", "--hard", start)
        merge(edited, save(old=None, new="text", keep="second"))

    def case_unrelated_move_with_original_bytes(self, git, save, merge, start):
        save(old=None)
        save(old="text")
        save(old=None, new="text")
        edited = save(new="edited")
        git("reset", "-q", "--hard", start)
        git("tag", "good", save(old=None, new="text", keep="second"))
        merge(edited, "good")

    def case_split_original(self, git, save, merge, start):
        save(old=None, aside="text")
        edited = save(aside="edited")
        git("reset", "-q", "--hard", start)
        merge(edited, save(keep="second"), old=None, new="text", aside="edited")

    def case_split_moved_on(self, git, save, merge, start):
        self.case_split_original(git, save, merge, start)
        save(new=None, later="text")

    def side_overwrite(self, git, save, merge, start, *, link=False, edit=False, target=False):
        name = "new" if target else "decoy"
        if link:
            self.link(git, name + ".rs")
            save()
        elif target:
            save(new="unrelated")
        side = save(old=None, **{name: "text"})
        if edit:
            side = save(**{name: "edited"})
        elif target:
            side = save(new=None)
        git("reset", "-q", "--hard", start)
        if target:
            merge(side, save(old=None, new="text"))
        else:
            merge(side, save(keep="other"), old=None, new="text", decoy="edited" if edit else "text")

    def case_overwritten_successor(self, *args):
        self.side_overwrite(*args)

    def case_overwritten_successor_edited(self, *args):
        self.side_overwrite(*args, edit=True)

    def case_overwritten_link_successor(self, *args):
        self.side_overwrite(*args, link=True)

    def case_overwritten_link_successor_edited(self, *args):
        self.side_overwrite(*args, link=True, edit=True)

    def case_overwritten_target_deleted(self, *args):
        self.side_overwrite(*args, target=True)

    def case_overwritten_target_edited(self, *args):
        self.side_overwrite(*args, target=True, edit=True)

    def case_overwritten_link_target_deleted(self, *args):
        self.side_overwrite(*args, link=True, target=True)

    def case_overwritten_link_target_edited(self, *args):
        self.side_overwrite(*args, link=True, target=True, edit=True)

    def case_overwrite_is_not_a_primary_move(self, git, save, merge, start):
        save(new="another")
        save(old=None, new="text")

    def case_mode_only_peer(self, git, save, merge, start):
        save(decoy="text")
        (Path(git("rev-parse", "--show-toplevel")) / "decoy.rs").chmod(0o755)
        self.case_plain(git, save, merge, start)

    def case_unchanged_side_peer(self, git, save, merge, start):
        save(decoy="text")
        side = save(old=None)
        git("reset", "-q", "--hard", start)
        merge(side, save(keep="other"), old=None, new="text", decoy="text")
        git("tag", "good")

    def case_side_move_retained_under_another_name(self, git, save, merge, start):
        save(old=None, new="text")
        away = save(new=None, aside="text")
        git("reset", "-q", "--hard", start)
        merge(away, save(old=None, new="text", keep="other"), aside="text")

    def case_both_moves_retired(self, git, save, merge, start):
        self.case_side_move_retained_under_another_name(git, save, merge, start)
        save(new=None, later="text")

    def case_discarded_successor(self, git, save, merge, start):
        save(old=None, aside="text")
        edited = save(aside="edited")
        git("reset", "-q", "--hard", start)
        merge(edited, save(keep="second"), old=None, new="text")
        git("tag", "good")

    def case_unrelated_successor(self, git, save, merge, start):
        save(decoy=None, aside="decoy")
        edited = save(aside="edited")
        git("reset", "-q", "--hard", start)
        merge(edited, save(keep="second"), old=None, new="text", aside="edited")
        git("tag", "good")

    def case_retained_across_conflicting_branch(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        git("reset", "-q", "--hard", start)
        merge(save(new="other"), "good")

    def case_unrelated_parent_has_identical_target(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        git("reset", "-q", "--hard", start)
        merge(save(new="text"), "good")

    def case_same_bytes_moved_beside_it(self, git, save, merge, start):
        save(alpha="text")
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text", alpha=None, a_twin="text")
        save(aside=None, a_twin=None, new="text", alpha="text")

    def case_another_file_moved_the_same_way(self, git, save, merge, start):
        save(old="another")
        other = save(old=None, new="another")
        git("reset", "-q", "--hard", start)
        self.case_plain(git, save, merge, start)
        merge(other, save(keep="more"))

    def case_gone_beside_another_file(self, git, save, merge, start):
        save(old="another")
        save(old=None, new="another")
        other = save(new=None, aside="another")
        git("reset", "-q", "--hard", start)
        self.case_plain(git, save, merge, start)
        merge(other, save(new=None, later="text"))

    def case_edited_and_moved_again(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, old="text")
        save(old="text and more")
        save(old=None, new="text and more")

    def case_source_made_again(self, git, save, merge, start):
        save(old=None)
        save(old="text")
        self.case_plain(git, save, merge, start)

    def case_source_was_a_link(self, git, save, merge, start):
        self.link(git, "old.rs")
        save()
        save(old="text")
        self.case_plain(git, save, merge, start)

    def case_copied_back(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text")
        save(new="text")

    def case_replaced_inside_a_merge(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        first = save(new="edited")
        git("reset", "-q", "--hard", "good")
        merge(first, save(new=None), decoy=None, new="decoy")

    def case_moved_away_inside_a_merge(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        first = save(new=None, aside="text")
        git("reset", "-q", "--hard", start)
        merge(first, save(new="other"), old=None, new="text")

    def case_path_used_again_and_left(self, git, save, merge, start):
        self.case_plain(git, save, merge, start)
        save(new=None, aside="text")
        save(new="other")
        self.link(git, "new.rs")
        save()
        save(new=None)

    LONG = "".join(f"line {n}\n" for n in range(40))
    LIKE = LONG[:180] + "".join(f"other {n}\n" for n in range(14))

    def case_moved_again_with_an_edit(self, git, save, merge, start):
        save(old=self.LONG)
        self.begin(git)
        save(old=None, new=self.LONG)
        save(new=None, old=self.LONG)
        save(old=None, new=self.LONG + "edited")

    def case_replaced_by_a_like_file(self, git, save, merge, start):
        save(old=self.LONG)
        self.begin(git)
        save(old=None, new=self.LONG)
        save(new=None, aside=self.LONG, other=self.LIKE)
        save(aside=None)
        save(other=None, new=self.LIKE)

    def begin(self, git):
        git("tag", "begin")

    def case_link_that_moved_as_a_file(self, git, save, merge, start):
        self.link(git, "old.rs")
        save()
        save(old=None, new="text")

    def case_stand_in_changed_in_place(self, git, save, merge, start):
        git("tag", "seed", save(new="placeholder"))
        save(new="stand-in")
        save(new=None)
        save(old=None, new="text")

    def case_stand_in_only_on_the_second_line(self, git, save, merge, start):
        git("tag", "seed", start)
        first = save(keep="first")
        git("reset", "-q", "--hard", start)
        save(new="stand-in")
        merge(first, save(new=None), old=None, new="text")

    def case_moved_out_of_the_second_line(self, git, save, merge, start):
        first = save(old=None)
        git("reset", "-q", "--hard", start)
        merge(first, save(keep="more"), old=None, new="text")
        git("tag", "good")

    def case_source_named_since(self, git, save, merge, start):
        save(old=None, first="text")
        self.begin(git)
        git("tag", "alias")
        save(first=None, old="text")
        self.case_plain(git, save, merge, start)

    def twins(self, git, save):
        git("tag", "begin", save(old=None, first="text", twin="text"))
        git("tag", "alias")

    def case_source_named_since_with_twin(self, git, save, merge, start):
        self.twins(git, save)
        save(first=None, old="text")
        self.case_plain(git, save, merge, start)

    def case_split_before_source_named(self, git, save, merge, start):
        git("tag", "begin", save(old=None, first="text"))
        git("tag", "alias")
        save(first=None, aside="text")
        edited = save(aside="edited")
        git("reset", "-q", "--hard", "begin")
        save(first=None, old="text")
        merge(edited, save(old=None, new="text"), aside="edited")

    def case_two_origins_at_target(self, git, save, merge, start):
        self.case_source_named_since_with_twin(git, save, merge, start)
        git("reset", "-q", "--hard", "begin")
        merge("good", save(twin=None, new="text"))

    def case_two_origins_before_move(self, git, save, merge, start):
        self.twins(git, save)
        first = save(first=None, old="text")
        git("reset", "-q", "--hard", "begin")
        merge(first, save(twin=None, old="text"))
        save(old=None, new="text")

    def case_two_origins_before_fork(self, git, save, merge, start):
        fork = save(old=None, earlier="text", twin="text")
        git("tag", "begin", save(earlier=None, first="text"))
        git("tag", "alias")
        first = save(first=None, old="text")
        git("reset", "-q", "--hard", fork)
        merge(first, save(twin=None, old="text"))
        save(old=None, new="text")
