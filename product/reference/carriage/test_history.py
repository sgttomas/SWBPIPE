from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from .history import BASE, PREFIX, git, trace, verify, ROOT, HERE, SOURCE
from . import bench


class Move(unittest.TestCase):
    def test_ancestry_and_contents(self):
        self.assertGreater(verify(), 0)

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

    def test_archived_reference_inputs(self):
        for name in (SOURCE, bench.TRANSPORT):
            self.assertEqual((HERE / name).read_bytes(), git(ROOT, "show", f"{BASE}:{name}"))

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
