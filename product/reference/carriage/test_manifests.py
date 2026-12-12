"""Verify moved manifests and exercise VER-011 on disposable copies."""

from hashlib import sha256
from pathlib import Path
import re
import shutil
import tempfile
import unittest

if __package__:
    from . import manifests
else:
    import manifests


PROJECT = Path(__file__).resolve().parents[3]
REFERENCE = PROJECT / "product/reference"
ARCHIVE = manifests.ARCHIVE
ACTIVE = ARCHIVE.with_name("SHA256SUMS")


class ManifestTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(scratch.cleanup)
        cls.copy = Path(scratch.name)
        cls.inventory = manifests.inventory(PROJECT)
        cls.targets = {
            target for path, rows in cls.inventory.items() if path.name == "SHA256SUMS"
            for target, _ in manifests.entries(path, rows)
            if not manifests.portions.excluded(target.as_posix())
        }
        for path in cls.targets | cls.inventory.keys():
            dest = cls.copy / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REFERENCE / path, dest)

    def change(self, path, data=None):
        dest = self.copy / path
        self.addCleanup(shutil.copyfile, REFERENCE / path, dest)
        if data is None:
            dest.unlink()
        else:
            dest.write_bytes(data)

    def rejected(self, path):
        with self.assertRaisesRegex(ValueError, re.escape(str(path))):
            manifests.verify(PROJECT, self.copy)

    def test_inventory_and_current_files(self):
        manifests.verify(PROJECT, REFERENCE)
        self.assertEqual(63, len(self.inventory))  # 61 current, one archive and RF-LARGE
        self.assertEqual(361, len(self.targets))
        self.assertIn(ARCHIVE, self.targets)
        old = dict(manifests.entries(ARCHIVE, self.inventory[ARCHIVE]))
        active = dict(manifests.entries(ACTIVE, self.inventory[ACTIVE]))
        self.assertEqual({p.name for p in old if old[p] != active[p]},
                         {"references.py", "references.json", "README.md"})

    def test_missing_nested_manifest(self):
        path = manifests.REFS / "rt_a4_combinations/v5/SHA256SUMS"
        self.change(path)
        self.rejected(path)

    def test_missing_target(self):
        path = manifests.REFS / "t4_i6/round_01/u1_reference_cases_r01.json"
        self.change(path)
        self.rejected(path)

    def test_missing_archive_row(self):
        rows = (REFERENCE / ACTIVE).read_bytes().splitlines(keepends=True)
        self.change(ACTIVE, b"".join(row for row in rows if not row.endswith(b".revision1\n")))
        self.rejected(ACTIVE)

    def test_one_changed_byte(self):
        path = manifests.REFS / "rt_a4_combinations/v5/v5_cantilever.json"
        data = bytearray((REFERENCE / path).read_bytes())
        data[0] ^= 1
        self.change(path, data)
        self.rejected(path)

    def test_archive_changed_with_matching_active_digest(self):
        old = (REFERENCE / ARCHIVE).read_bytes()
        changed = old.replace(b"references.py", b"references.js")
        self.change(ARCHIVE, changed)
        sums = (REFERENCE / ACTIVE).read_text()
        self.change(ACTIVE, sums.replace(sha256(old).hexdigest(), sha256(changed).hexdigest()).encode())
        self.rejected(ARCHIVE)

    def test_frozen_source_cannot_be_refreshed(self):
        path = manifests.T3 / "references.json"
        self.change(path, (REFERENCE / path).read_bytes() + b" ")
        with self.assertRaisesRegex(ValueError, re.escape(str(path))):
            manifests.update(PROJECT, self.copy, self.targets)


if __name__ == "__main__":
    unittest.main()
