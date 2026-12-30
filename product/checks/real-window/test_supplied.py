"""Exercise supplied-result observations before any product step file depends on them."""
from copy import deepcopy
from hashlib import sha256
from importlib import import_module
import json
from pathlib import Path
from shutil import copyfile
from tempfile import TemporaryDirectory
import unittest

reader = import_module("product.checks.real-window.product_window")
supplied = reader.supplied
PRODUCT = Path(__file__).resolve().parents[2]


class SuppliedResults(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.product = Path(work.name) / "product"
        self.steps = self.product / "checks/real-window/steps"
        self.fixtures = self.product / "app/tests/fixtures"
        self.fixtures.mkdir(parents=True)
        for name in ("supplied-model.json", "supplied-cantilever.json"):
            copyfile(PRODUCT / "app/tests/fixtures" / name, self.fixtures / name)
        kinds = Path("crates/results/kinds")
        (self.product / kinds).mkdir(parents=True)
        for name in ["support_reaction_component_v2", *["global_nodal_displacement_" + axis for axis in "xyz"]]:
            copyfile(PRODUCT / kinds / (name + ".json"), self.product / kinds / (name + ".json"))
        fixture, self.plan, tables = supplied.reference(self.product)
        identity = dict(solve="trial", state=fixture["state"], revision=1)
        page = dict(identity=identity, current=True, offset=0, total=9)
        report = dict(revision=1, job_id="trial", state="completed", result_available=True,
                      resource=dict(worker_pid=None, received=False))
        self.sample = dict(identity=identity, visible="trial",
                           status=dict(solve="trial", revision=1, current=True, report=report),
                           page=dict(page, rows=[dict(ordinal=i, row=row) for i, row in enumerate(fixture["rows"])]))
        for mode in tables:
            self.sample[mode] = dict(page, columns=supplied.columns(mode), rows=tables[mode])
        self.sample["drawn"] = [
            dict(id=step["id"], job="trial", rounding="6 significant digits",
                 cells=list(tables[mode][index // 2]["cells"]), columns=supplied.columns(mode))
            for index, step in enumerate(step for step in self.plan if step["read"] == "Shown value")
            for mode in ["stored" if index % 2 == 0 else "si"]
        ]

    def test_signed_readings_with_no_solver(self):
        supplied.verify(self.sample, self.plan, self.product)
        supplied.challenge(self.sample, self.plan, self.product)
        supplied.verify(self.sample, self.plan, self.product)
        self.assertEqual([row["cells"][6] for row in self.sample["stored"]["rows"]],
                         ["0.00000", "0.493647", "-0.197459", "0.00000", "-1000.00", "400.000",
                          "0.00000", "-800.000", "-2000.00"])
        self.assertEqual(self.sample["si"]["rows"][1]["cells"][6:9],
                         ["0.000493647", "m", "0.49364720160324205 mm"])
        self.assertEqual([x["requirements"] for x in self.plan if x["requirements"]], [["REQ-040"]] * 18)

    def test_rebinding_the_model_hash_cannot_change_the_load_under_the_same_readings(self):
        model = self.fixtures / "supplied-model.json"
        source = self.fixtures / "supplied-cantilever.json"
        raw = model.read_bytes()
        self.assertEqual(raw.count(b'"value":1000'), 1)
        model.write_bytes(raw.replace(b'"value":1000', b'"value":-1000'))
        state = sha256(model.read_bytes()).hexdigest()
        fixture = json.loads(source.read_bytes())
        source.write_text(json.dumps(dict(fixture, state=state)))
        self.sample["identity"]["state"] = state
        with self.assertRaisesRegex(ValueError, "signed tip forces"):
            supplied.verify(self.sample, self.plan, self.product)

    def test_all_twelve_columns_and_the_visible_grid_belong_to_the_same_job(self):
        for path, value in [
            (["page", "rows", 0, "row", "value"], -0.0),
            (["stored", "rows", 1, "cells", 8], "999999 kg"),
            (["si", "rows", 2, "cells", 8], "0.19745888064129685 mm"),
            (["si", "rows", 1, "cells", 8], "0.49364720160324205 mm kg"),
            (["stored", "columns"], [["wrong", "Wrong"]]),
            (["si", "columns", 7, 0], "unit"),
            (["drawn", 2, "columns", 8, 1], "Raw"),
            (["drawn", 2, "cells", 8], "garbage"),
            (["drawn", 2, "cells", 11], "Unsigned magnitude."),
            (["drawn", 3, "job"], "other"),
            (["drawn", 3, "id"], "earlier"),
            (["drawn", 3, "rounding"], "5 significant digits"),
            (["drawn"], []),
        ]:
            changed = deepcopy(self.sample)
            parent = changed
            for key in path[:-1]:
                parent = parent[key]
            parent[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                supplied.verify(changed, self.plan, self.product)

    def test_matching_the_report_to_an_incomplete_or_reordered_plan_cannot_pass(self):
        built = dict(sha256="checked", head="commit", invocation="fresh")

        def check(plan, marker="cantilever", sample=True):
            data = dict(window="product", head="commit", invocation="fresh", launches=[], steps=[])
            opening = [dict(id="open", requirements=[], items=["SOW-001"], read="Title", expect="Ready")]
            for number, (piece, name, steps) in enumerate([("DEL-10-06", "opening", opening),
                                                          ("DEL-10-09", "sample", plan)], 1):
                path = self.steps / piece / (name + ".json")
                path.parent.mkdir(parents=True, exist_ok=True)
                file = path.relative_to(self.steps.parent).as_posix()
                document = dict(window="product", steps=steps)
                launch = dict(file=file, launch=number, pid=100 + number, status=0, ending="quit",
                              signal=None, failures=[], executable="checked", actions=[],
                              identity=dict(title="SWBPIPE", capabilities=["read_capabilities"]))
                if number == 2:
                    if marker is not None:
                        document["supplied"] = marker
                    if sample:
                        launch["supplied"] = self.sample
                path.write_text(json.dumps(document))
                data["launches"].append(launch)
                for step in steps:
                    launch["actions"].append(dict(id=step["id"]))
                    observed = dict(label=step["read"], value=step["expect"], expected=step["expect"], falsified="failed")
                    data["steps"].append(dict(file=file, piece=piece, id=step["id"], requirements=step["requirements"],
                                              items=step["items"], observed=[observed], status="passed", falsified="failed"))
            return reader.verify(data, built, self.steps)

        self.assertEqual(check(self.plan), 113)
        for options in [dict(marker="other"), dict(sample=False), dict(marker=None)]:
            with self.subTest(options=options), self.assertRaises(ValueError):
                check(self.plan, **options)
        incomplete = deepcopy(self.plan[1:-1])
        incomplete[1].update(read="Revision", expect="1")
        for steps in [incomplete, self.plan[::-1]]:
            with self.assertRaises(ValueError):
                check(steps)
        for name, change in [
            ("table", dict(read="Revision", expect="1")),
            ("nodal_displacement_y-find", dict(read="Other")),
            ("Mz-si-choice", dict(select={"label": "Display units", "text": "SI"})),
            ("Mz-si", dict(items=[dict(item="SOW-104", part="reading"), dict(item="SOW-100", part="extra")])),
            ("Fy-sign", dict(requirements=["REQ-040"])),
        ]:
            altered = deepcopy(self.plan)
            next(step for step in altered if step["id"] == name).update(change)
            with self.subTest(name=name), self.assertRaises(ValueError):
                check(altered)
