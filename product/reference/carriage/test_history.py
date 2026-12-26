from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from .history import BASE, PREFIX, check_excluded, git, trace, verify, ROOT, HERE, SOURCE
from . import bench


class Move(unittest.TestCase):
    def test_ancestry_and_contents(self):
        self.assertGreater(verify(), 0)

    def test_carried_and_excluded_renames_made_in_a_merge(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git(root, "init", "-q")
            source = "original"
            target = PREFIX + source
            omitted = {source: "excluded"}

            def save(*parents):
                git(root, "add", "-A")
                tree = git(root, "write-tree").decode().strip()
                args = [part for parent in parents for part in ("-p", parent)]
                return git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                           "-c", "commit.gpgSign=false", "commit-tree", tree, *args, "-m", "fixture").decode().strip()

            body = "".join(f"line {n}\n" for n in range(100))
            (root / source).write_text(body)
            base = save()
            (root / "note").write_text("unrelated\n")
            side = save(base)
            check_excluded(root, base, side, omitted)
            (root / PREFIX).mkdir(parents=True)
            (root / source).rename(root / target)
            move = save(base, side)
            trace(root, source, base, head=move)
            with self.assertRaisesRegex(ValueError, target):
                check_excluded(root, base, move, omitted)
            (root / target).unlink()
            gap = save(move, side)
            (root / target).write_text(body)
            with self.assertRaisesRegex(ValueError, source):
                trace(root, source, base, head=save(gap, side))
            other = PREFIX + "unrelated\tname"
            (root / target).unlink()
            (root / other).write_text(body + "edit\n")
            edited = save(side, base)
            (root / other).unlink()
            (root / source).write_text(body)
            restored = save(edited)
            with self.assertRaisesRegex(ValueError, other):
                check_excluded(root, base, restored, omitted)
            (root / target).write_text("existing\n")
            occupied = save(side)
            (root / source).replace(root / target)
            with self.assertRaisesRegex(ValueError, target):
                check_excluded(root, base, save(occupied), omitted)
            (root / other).write_text(body)
            with self.assertRaisesRegex(ValueError, source):
                trace(root, source, base, head=save(side))
            (root / other).unlink()
            (root / target).unlink()
            (root / source).write_text(body + "changed before the move\n")
            changed = save(side)
            (root / source).rename(root / target)
            with self.assertRaisesRegex(ValueError, source):
                trace(root, source, base, head=save(changed))

    def test_delete_then_recreate_is_not_a_move(self):
        with TemporaryDirectory() as name:
            root = Path(name)
            source = "a/b.json"
            path = root / source
            path.parent.mkdir()
            path.write_text("[]")
            git(root, "init", "-q")
            def commit(message):
                git(root, "add", "-A")
                git(root, "-c", "user.name=History test", "-c", "user.email=test@example.invalid",
                    "-c", "commit.gpgsign=false", "commit", "-qm", message)
            commit("source")
            base = git(root, "rev-parse", "HEAD").decode().strip()
            path.unlink()
            commit("remove source")
            target = root / (PREFIX + source)
            target.parent.mkdir(parents=True)
            target.write_text("[]")
            commit("new copy")
            with self.assertRaisesRegex(ValueError, source):
                trace(root, source, base)

            # Move a second source properly, then delete and recreate the
            # destination. The previous rename still appears in --follow.
            other = "a/c.json"
            old = root / other
            old.parent.mkdir(exist_ok=True)
            old.write_text("[1]")
            commit("second source")
            base = git(root, "rev-parse", "HEAD").decode().strip()
            moved = root / (PREFIX + other)
            old.rename(moved)
            commit("rename")
            trace(root, other, base)
            moved.write_text("[2]")
            commit("ordinary edit")
            trace(root, other, base)
            moved.unlink()
            commit("delete moved file")
            moved.write_text("[2]")
            commit("recreate at the same path")
            with self.assertRaisesRegex(ValueError, other):
                trace(root, other, base)

            # Break the lineage on the source side of a genuine rename.
            original = "a/d.json"
            before = root / original
            before.write_text("[3]")
            commit("third source")
            base = git(root, "rev-parse", "HEAD").decode().strip()
            before.unlink()
            commit("delete original")
            before.write_text("[3]")
            commit("recreate original")
            before.rename(root / (PREFIX + original))
            commit("rename fresh copy")
            with self.assertRaisesRegex(ValueError, original):
                trace(root, original, base)

    def test_archived_reference_inputs(self):
        for name in (SOURCE, bench.TRANSPORT):
            self.assertEqual((HERE / name).read_bytes(), git(ROOT, "show", f"{BASE}:{name}"))

    def test_reference_reader_selection(self):
        from product.checks import selection

        path = "product/reference/swbpipe-checks.json"
        checks = selection.parse(path, (ROOT / path).read_text())

        def selected(relative):
            changed = "product/reference/" + relative
            plan = selection.select({}, checks, set(), {changed}, locations=set())
            self.assertFalse(plan.fallback, changed)
            return {check.id for check in plan.checks}

        self.assertEqual(selected("__init__.py"), {check.id for check in checks})
        self.assertEqual(selected("capture/__init__.py"), {"reference-baseline", "reference-census"})
        self.assertEqual(selected("carriage/__init__.py"), {
            check.id for check in checks if any(arg.startswith("product.reference.carriage.") for arg in check.argv)
        })
        for script in ("check.py", "_run.py", "__init__.py"):
            self.assertEqual(selected("generators/" + script), {
                "reference-values", "reference-values.controls", "reference-values.carriage",
            })

    def test_annular_requires_every_model_document(self):
        import json
        import shutil
        from ..generators.check import check_package
        package = Path("validation/references/annular_bend_elasticity")
        models = json.loads((HERE / package / "figures.json").read_bytes())["inputs"]
        selected = list(HERE.glob(models["models_glob"]))
        self.assertEqual(sorted(m.name for m in selected), models["models"])
        self.assertEqual(34, len(selected))
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            shutil.copytree(HERE / package, root / package)
            for path in selected[1:]:
                target = root / path.relative_to(HERE)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, target)
            with self.assertRaisesRegex(ValueError, "model documents"):
                check_package(package.name, root)
