from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from .product import executable, verify


class Product(unittest.TestCase):
    def test_compiler_output(self):
        root = Path("/build")
        record = {"reason": "compiler-artifact", "target": {"name": "swbpipe-app", "kind": ["bin"]},
                  "features": ["native-smoke"], "executable": "/build/debug/swbpipe-app"}
        valid = json.dumps(record)
        self.assertEqual(executable(valid, root), Path(record["executable"]))
        for broken in ["", valid + "\n" + valid, json.dumps(dict(record, features=[])),
                       json.dumps(dict(record, executable="/another/build")), json.dumps(dict(record, reason="message"))]:
            with self.assertRaises(ValueError):
                executable(broken, root)

    def test_window_evidence(self):
        with tempfile.TemporaryDirectory() as folder:
            steps = Path(folder) / "steps"
            source = steps / "DEL-10-06/opening.json"
            source.parent.mkdir(parents=True)
            key = "steps/DEL-10-06/opening.json"
            step = dict(id="opening", requirements=[], items=["SOW-001"], read="Workspace", expect="Ready")
            source.write_text(json.dumps(dict(window="product", steps=[step])), encoding="utf8")
            built = dict(sha256="binary", head="commit", invocation="invocation")
            seen = dict(label="Workspace", value="Ready", expected="Ready", falsified="failed")
            launch = dict(file=key, executable="binary", failures=[], launch=1, pid=51, status=0, signal=None,
                          ending="quit", actions=[{"id": "opening"}],
                          identity=dict(title="SWBPIPE", capabilities=["read_capabilities"]))
            row = dict(id="opening", file=key, piece="DEL-10-06", status="passed", requirements=[], items=["SOW-001"],
                       observed=[seen], falsified="failed")
            result = dict(window="product", head="commit", invocation="invocation", launches=[launch], steps=[row])
            self.assertEqual(verify(result, built, steps), 1)
            for path, replacement in [
                (["head"], "previous"), (["invocation"], "earlier"), (["window"], "purpose-built"),
                (["launches"], []), (["launches", 0, "executable"], "old"), (["launches", 0, "failures"], ["failed"]),
                (["launches", 0, "pid"], 0), (["launches", 0, "launch"], 2), (["launches", 0, "actions"], []),
                (["launches", 0, "status"], 9), (["launches", 0, "signal"], "SIGKILL"),
                (["launches", 0, "actions", 0, "solve"], {"native": {"worker": 51}}),
                (["steps"], []), (["steps", 0, "piece"], "DEL-01-04"), (["steps", 0, "items"], []),
                (["steps", 0, "status"], "skipped"), (["steps", 0, "falsified"], "passed"),
                (["steps", 0, "observed"], []), (["steps", 0, "observed", 0, "label"], "Other"),
                (["steps", 0, "observed", 0, "value"], "Missing"),
            ]:
                trial = deepcopy(result)
                target = trial
                for part in path[:-1]:
                    target = target[part]
                target[path[-1]] = replacement
                with self.subTest(path=path), self.assertRaises(ValueError):
                    verify(trial, built, steps)
