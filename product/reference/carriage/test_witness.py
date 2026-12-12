from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from .bench import TRANSPORT
from .catalogue import P66_CATALOGUE
from .history import HERE, ROOT, git


class Witness(unittest.TestCase):
    def test_specimen(self):
        with TemporaryDirectory() as name:
            root = Path(name)
            for folder in ("validation/witness", "validation/hand_calcs/stress/generated"):
                shutil.copytree(HERE / folder, root / folder)
            path = root / TRANSPORT
            path.parent.mkdir(parents=True)
            shutil.copyfile(HERE / TRANSPORT, path)
            self.assertEqual(sha256(path.read_bytes()).hexdigest(),
                             "11f5b11964dfa4980efb00e80e041fd31dddfac02a0037902da93834f3952edc")
            def run():
                return subprocess.run([sys.executable, "-I", "-B", "validation/witness/tools/witness_validator.py",
                                       "--check-generated"], cwd=root, text=True, capture_output=True)
            ok = run()
            self.assertEqual(ok.returncode, 0, ok.stderr + ok.stdout)
            specimen = json.loads(path.read_bytes())
            bending, = [row for group in specimen["result_envelope"]["result_sets"] for row in group["values"]
                        if row["result_id"].endswith(":bending-normal-z")]
            bending["magnitude"] += 1
            path.write_text(json.dumps(specimen))
            invalid = run()
            self.assertNotEqual(invalid.returncode, 0)
            self.assertIn(bending["result_id"], invalid.stderr + invalid.stdout)
            path.unlink()
            self.assertNotEqual(run().returncode, 0)

    def test_invented_catalogue_keeps_private_import_disposition(self):
        name = P66_CATALOGUE["source_location"]
        data = (HERE / name).read_bytes()
        self.assertEqual(data, git(ROOT, "show", P66_CATALOGUE["commit"] + ":" + name))
        self.assertEqual(sha256(data).hexdigest(), P66_CATALOGUE["sha256"])
        self.assertEqual(data.count(b'"redistribution_status": "private_only"'), 127)
