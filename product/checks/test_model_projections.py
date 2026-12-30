"""Check the model projections as independent consumers and try corrupt registrations."""
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import shutil
import subprocess

import jsonschema
import pytest

from product.checks import generation, model_projections as views, selection, workspace


ROOT = Path(__file__).resolve().parents[2]
FILES = {kind: Path(folder) / name for kind, (folder, name) in views.OUTPUTS.items()}
PROJECTIONS = [*FILES.values(), Path(views.REFERENCES)]


def example():
    source = dict(origin={"kind": "entered"}, author="person", pending=False)
    entry = lambda data: {"entered": {"source": source, "value": data}}
    project = dict(kind="project", id="A", source=source, fields={"up": entry("-X")})
    records = [
        dict(kind="case", id="standalone", source=source, fields={"pressure_regions": entry([])}),
        dict(kind="case", id="pending", source=source, fields={}),
        dict(kind="bend", id="b", source=source, fields={
            "radius": entry(dict(value=2, unit="in")),
            "flexibility_in_plane": entry(dict(value=1.8, unit="1")),
            "flexibility_out_of_plane": entry(dict(value=3.1, unit="1")),
        }, kept=[dict(id="attribute", kind="free_text", file="line", source_record="r",
                      key="invented", bytes=[0, 82, 255])]),
        dict(kind="term", id="t", source=source, fields={
            "operand": entry("E"),
            "combination": entry("C"),
            "factor": dict(offered=dict(value=-1, unit="1"),
                           entered=dict(value=dict(value=1e80, unit="1"), source=dict(
                               origin=dict(kind="proposed", proposal="load"),
                               author="assistant", pending=True)))}),
        dict(kind="section", id="section", source=source,
             fields={"mill_tolerance": entry(dict(value=1.25, unit="mm"))}),
        dict(kind="reducer", id="R", source=source, fields={
            "eccentric_offset_y": entry(dict(value=-2, unit="in")),
            "centre_of_gravity_x": entry(dict(value=0.24, unit="m")),
        }),
        dict(kind="occasional_load", id="L", source=source, fields={
            "element": entry("R"),
            "distance": entry(dict(value=1.5, unit="ft")),
            "eccentricity_z": entry(dict(value=-0.125, unit="in")),
        }),
        dict(kind="envelope", id="E", source=source, fields={"operands": entry(["standalone"])}),
        dict(kind="combination", id="C", source=source, fields={"method": entry("absolute")}),
    ]
    return dict(schema_version="1.0.0", project=project, records=records)


@pytest.fixture
def copied(tmp_path):
    for item in [*PROJECTIONS, Path(views.DECLARATION), Path(views.DEFINITION), Path(views.PRODUCER)]:
        target = tmp_path / item
        target.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(ROOT / item, target)
    return tmp_path


def test_real_model_views_are_checked_for_every_shared_and_direct_input():
    readers, tracked = selection.inventory(ROOT, None, None)
    expected = set(FILES)
    for path in [views.DECLARATION, views.DEFINITION, views.PRODUCER,
                 "product/Cargo.toml", "product/Cargo.lock", "product/crates/units/src/lib.rs"]:
        assert expected <= {r.id for r in readers if r.matches(path)}
    for kind, path in [*FILES.items(), ("model-types", Path(views.REFERENCES))]:
        plan = selection.select({"app": set(), "crates/assistant-tools": {"app"},
                                 "crates/model-records": set()}, readers, tracked, {path.as_posix()})
        assert "product/checks/test_model_projections.py" in plan.register_targets
        assert kind in {reader.id for reader in plan.checks}
        assert kind in {r.id for r in readers if r.matches(path.as_posix())}
        assert path.as_posix() in tracked
        assert views.planned(ROOT, ROOT / path) == (path in FILES.values())


@pytest.mark.parametrize("kind", FILES)
def test_missing_extra_or_disguised_generator_cannot_be_selected(copied, kind):
    views.audit(copied)
    file = copied / views.DECLARATION
    entries = selection.parse(views.DECLARATION, file.read_text())
    readers = {r.id: r for r in entries}
    valid = readers.pop(kind)
    tracked = {views.DEFINITION, views.PRODUCER, views.DECLARATION, *(str(f) for f in PROJECTIONS)}
    for trial in [[], [replace(valid, inputs=(views.PRODUCER,))], [replace(valid, output="product/other")],
                  [replace(valid, declaration="product/checks/extra.json")],
                  [replace(valid, argv=("python3", "other.py", "{output}"))],
                  [replace(valid, requirements="product/addition.txt")]]:
        with pytest.raises(ValueError, match="generator declaration"):
            views.validate([*readers.values(), *trial], tracked)
    for missing in [views.PRODUCER, views.DEFINITION, views.DECLARATION, str(FILES[kind]), views.REFERENCES]:
        with pytest.raises(ValueError):
            views.validate(entries, tracked - {missing})
    with pytest.raises(ValueError, match="extra"):
        views.validate(entries, tracked | {valid.output + "/handmade.json"})
    (copied / FILES[kind]).unlink()
    with pytest.raises(ValueError, match="Incomplete"):
        views.audit(copied)


@pytest.mark.parametrize("kind", FILES)
def test_a_generator_cannot_read_either_checked_in_projection(copied, kind, tmp_path_factory):
    source = tmp_path_factory.mktemp("fresh")
    output = FILES[kind].parent
    generation._stage(copied, source, output, {p.name: copied / p for p in PROJECTIONS if p.parent == output})
    assert (source / views.PRODUCER).is_file() and (source / views.DEFINITION).is_file()
    assert all(not (source / path).exists() for path in PROJECTIONS)


def test_copied_model_views_require_the_runtime_file_and_no_extras(copied):
    file = copied / views.REFERENCES
    other = copied / "saved.ts"
    file.rename(other)
    with pytest.raises(ValueError, match="Incomplete"):
        views.audit(copied)
    file.symlink_to(other)
    with pytest.raises(ValueError, match="Incomplete"):
        views.audit(copied)
    file.unlink()
    other.rename(file)
    views.audit(copied)
    folder = file.parent
    folder.rename(copied / "elsewhere")
    folder.symlink_to(copied / "elsewhere", target_is_directory=True)
    with pytest.raises(ValueError, match="Linked"):
        views.audit(copied)
    folder.unlink()
    (copied / "elsewhere").rename(folder)
    (folder / "unexpected.ts").touch()
    with pytest.raises(ValueError, match="Unexpected"):
        views.audit(copied)


def test_data_only_allowance_does_not_admit_source(copied):
    path = copied / FILES["model-types"]
    for content in ["", "export const hidden = 1", "export function run(): number",
                    'export type Hidden = import("external").Other', "declare global { const side: number }"]:
        path.write_text(content)
        with pytest.raises(ValueError):
            views.planned(copied, path)
    assert not views.planned(copied, path.with_name("other.d.ts"))
    tool = copied / FILES["tool-schemas"]
    for data in [[], {}, {"type": "object"}, {"$defs": {"ModelRecord": {}}}]:
        tool.write_text(json.dumps(data))
        with pytest.raises(ValueError):
            views.planned(copied, tool)


def test_tool_reader_accepts_mixed_data_and_refuses_malformed_authorship_and_untyped_quantities():
    schema = json.loads((ROOT / FILES["tool-schemas"]).read_bytes())
    jsonschema.Draft202012Validator.check_schema(schema)
    checker = jsonschema.Draft202012Validator(schema)
    data = example()
    checker.validate(data)
    for path, change in [
        (("project", "id"), " p1 "),
        (("project", "id"), "p1\n"),
        (("records", 2, "kept", 0, "id"), " padded"),
        (("records", 2, "kept", 0, "file"), " "),
        (("records", 2, "kept", 0, "source_record"), ""),
        (("records", 2, "kept", 0, "key"), "\t"),
        (("project", "fields", "up", "entered", "value"), "up"),
        (("records", 2, "kept", 0, "bytes"), [0, 256]),
        (("records", 2, "fields", "radius", "entered", "value"), {"value": 2}),
        (("records", 2, "fields", "radius", "entered", "value", "unit"), "K"),
        (("records", 2, "fields", "radius", "offered"), {"value": 3, "unit": "in"}),
        (("records", 3, "fields", "factor", "offered", "value"), 2),
        (("records", 4, "fields", "mill_tolerance", "entered", "value", "unit"), "Pa"),
        (("records", 5, "fields", "centre_of_gravity_x", "entered", "value", "unit"), "N"),
        (("records", 6, "fields", "eccentricity_z", "entered", "value", "unit"), "1"),
        (("records", 3, "fields", "factor", "entered", "source", "pending"), False),
        (("records", 3, "fields", "factor", "entered", "source", "origin"), {"kind": "library", "file": "a"}),
        (("records", 0, "fields", "pressure_regions", "entered", "value"), None),
        (("records", 0, "fields", "kind"), {"entered": "operating"}),
    ]:
        broken = deepcopy(data)
        owner = broken
        for key in path[:-1]:
            owner = owner[key]
        owner[path[-1]] = change
        assert not checker.is_valid(broken), path
    for unit in ["1", "mm", "in", "m"]:
        data["records"][4]["fields"]["mill_tolerance"]["entered"]["value"]["unit"] = unit
        checker.validate(data)
    start = data["records"][3]["fields"]["factor"]["entered"]["source"]
    start.update(pending=False, confirmation=dict(by="person", change="change:1"))
    checker.validate(data)
    start["confirmation"]["change"] = " "
    assert not checker.is_valid(data)
    start["confirmation"]["change"] = "change:1"
    start["confirmation"]["by"] = "assistant"
    assert not checker.is_valid(data)


def test_tool_reader_requires_the_actual_library_revision_and_source():
    checker = jsonschema.Draft202012Validator(json.loads((ROOT / FILES["tool-schemas"]).read_bytes()))
    data = example()
    source = data["records"][3]["fields"]["factor"]["entered"]["source"]
    origin = dict(kind="library", file="catalogue", version="2", record="E5", content_sha256="b" * 64)
    for authorship in [dict(author="person", pending=False), dict(author="assistant", pending=True),
                       dict(author="assistant", pending=False, confirmation=dict(by="person", change="c1"))]:
        source.clear()
        source.update(authorship, origin=origin)
        checker.validate(data)
        for token in ["bad", "A" * 64, "b" * 63, "b" * 65, "a" * 64 + "\n", " " * 64]:
            source["origin"] = dict(origin, content_sha256=token)
            assert not checker.is_valid(data), token
        for key in ("file", "version", "record"):
            source["origin"] = dict(origin, **{key: "  "})
            assert not checker.is_valid(data), key
        source["origin"] = origin
        source["note"] = " "
        assert not checker.is_valid(data)


def test_typescript_consumer_accepts_the_document_but_rejects_bad_units_sources_and_writes(tmp_path):
    product = tmp_path / "product"
    workspace.stage_window(ROOT / "product", product)
    workspace.install_window(product)
    script = product / "consumer.ts"
    imports = 'import type { Model, Field_length, Attribution, KeptAttribute, Record_bend } from "./app/generated/model/model.js";\n'
    good = imports + f"const model: Model = {json.dumps(example())};\n"
    command = ["node", "node_modules/typescript/bin/tsc", "--noEmit", "--strict",
               "--target", "ES2022", "--module", "NodeNext", script.name]
    script.write_text(good + """
type IsKept<T> = "__kept" extends keyof T ? true : false;
const retained: IsKept<KeptAttribute> = true;
const originalBytes: IsKept<NonNullable<Record_bend["kept"]>> = true;
const ordinaryRows: IsKept<Model["records"]> = false;
const ordinaryField: IsKept<Field_length> = false;
""")
    subprocess.run(command, cwd=product, check=True)
    script.write_text(good + """declare const kept: KeptAttribute;
kept.bytes[0] = 2;
const bad: Attribution = {origin: {kind: "entered"}, author: "assistant", pending: false};
const invalid: Field_length = {entered: {source: model.project.source, value: {unit: "s", value: 1}}};
""")
    result = subprocess.run(command, cwd=product, capture_output=True, text=True)
    assert result.returncode != 0
    for line in (4, 5, 6):
        assert f"consumer.ts({line}," in result.stdout, result.stdout


def test_every_file_field_of_the_schema_takes_the_names_the_model_takes():
    schema = json.loads((ROOT / FILES["tool-schemas"]).read_text())
    names = json.loads((ROOT / views.ROOT / "tests/fixtures/file_names.json").read_text())
    found = []

    def walk(part):
        if isinstance(part, dict):
            file = part.get("properties", {}).get("file")
            found.extend([file] if file and "pattern" in file else [])
            part = list(part.values())
        for one in part if isinstance(part, list) else ():
            walk(one)

    walk(schema)
    found.append(schema["$defs"]["Field_file_name"]["properties"]["entered"]["properties"]["value"])
    assert len(found) >= 8
    for file in found:
        check = jsonschema.Draft202012Validator(file)
        assert all(check.is_valid(name) for name in names["accepted"])
        assert not any(check.is_valid(name) for name in names["refused"])
