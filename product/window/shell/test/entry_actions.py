"""Require an undo and redo cycle for every model entry action and every kind of edit the earlier window made."""
from collections import defaultdict
from pathlib import Path
import json
import re
import unittest

from product.checks import changeset, structure
from product.checks.lineage import BASELINE
from product.checks.operation_transfer import original_kinds
from product.runner.verification.history import tree

ROOT = Path(__file__).resolve().parents[4]
FEATURES = "apps/desktop/src/features/"


def history_cycles(steps):
    """Bind a particular click to one new step and its unchanged undo and redo entries."""
    form = None
    inputs = {}
    for i, row in enumerate(steps):
        click = row.get("click")
        if click in {"Model browser", "Model entry", "Close panel"}:
            form = "Model settings" if click == "Model entry" else click
            inputs = {}
        field = row.get("select") or row.get("enter")
        if field:
            if field["label"] == "Entry form":
                form = field["text"]
                inputs = {}
            inputs[field["label"]] = field["text"]
        if not click or not i or steps[i - 1]["id"] != "before-" + row["id"]:
            continue

        def demand(ok):
            if not ok:
                raise ValueError("Unbound operation or split history at " + row["id"])

        def proof(read):
            request = read.get("call", {})
            demand(request.get("via") == "engine" and request.get("tool") == "read_history")
            args = request["arguments"]
            check = read["toolCheck"]
            fields = check["fields"]
            demand(check["effect"] == "read" and args["arguments"] == {})
            demand(fields["model"] == args["expected"]["model"])
            demand(type(fields.get("steps.length")) is int and fields["steps.length"] >= 0)
            return fields

        before = proof(steps[i - 1])
        revision, count = before["model"], before["steps.length"]
        prefix = f"steps.{count}."
        sequence = iter(steps[i:])
        entries = None
        for offset, button in enumerate((click, "Undo", "Redo"), 1):
            action = next((r for r in sequence if "click" in r and
                           (offset == 1 or r["click"] in {"Undo", "Redo"} or
                            r.get("read") != "Revision" or r.get("expect") != str(revision + offset - 1))), {})
            demand(action.get("click") == button and (offset > 1 or button not in {"Undo", "Redo"}))
            demand(action.get("read") == "Revision" and action.get("expect") == str(revision + offset))
            read = next((r for r in sequence if "click" in r or r.get("call", {}).get("tool") == "read_history"), {})
            fields = proof(read)
            demand(fields["model"] == revision + offset and fields["steps.length"] == count + 1)
            demand(fields.get(prefix + "step") == count + 1 and fields.get(prefix + "author") == "person")
            demand(fields.get(prefix + "applied") is (button != "Undo"))
            changes = prefix + "changes."
            size = fields.get(changes + "length")
            demand(type(size) is int and size > 0)
            demand(size <= len(fields) // 2)
            pairs = tuple((fields.get(f"{changes}{n}.operation"), fields.get(f"{changes}{n}.target"))
                          for n in range(size))
            demand(all(kind and target for kind, target in pairs))
            demand(entries is None or entries == pairs)
            entries = pairs
        yield row["id"], (form, click, inputs, entries)
        inputs = {}


def entry_actions(plans, declarations):
    """Each check names the control and scenario separately from the command it must send."""
    trials = {name: dict(history_cycles(steps)) for name, steps in plans.items()}
    members = defaultdict(set)

    def require(action, button, source, *operations, choice=None, previous=None, inputs_needed=None):
        identity = plan + "/" + action
        actual = trials.get(plan, {}).get(action)
        if not actual:
            raise ValueError("Missing direct commit, undo or redo for " + identity)
        shown, clicked, inputs, changes = actual
        wanted = tuple((declarations[path], target) for path, target in operations)
        if (shown != form or clicked != button or changes != wanted or
                choice and inputs.get(choice[0]) != choice[1]):
            raise ValueError(f"Wrong form, mode or native edit for {identity}: {actual}")
        if inputs_needed and not inputs_needed.items() <= inputs.items():
            raise ValueError("Missing inputs for " + identity)
        for file in source.split():
            for name in ([declarations[previous]] if previous else {op for op, _ in wanted}):
                members[FEATURES + file, name].add(identity)

    plan, form = "conditions-load-notes", "Lines and annotations"
    require("case-notes-apply", "Apply notes", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "run"),
            choice=("Annotation target", "run"),
            previous="declarations/update_load.json")
    require("case-tags-apply", "Apply tags", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "run"),
            choice=("Annotation target", "run"),
            previous="declarations/update_load.json")
    require("point-note-apply", "Save source note", "model-data/modelDataIntents.ts",
            ("declarations/set_source_note.json", "thrust"),
            choice=("Annotation target", "thrust"))

    plan, form = "conditions-records", "Lines and annotations"
    require("group-apply", "Create line", "model-data/modelDataIntents.ts",
            ("declarations/create_line.json", "line"))
    require("rename-apply", "Rename line line", "model-data/modelDataIntents.ts",
            ("declarations/update_line.json", "line"))
    require("remove-apply", "Remove line line", "model-data/modelDataIntents.ts",
            ("declarations/delete_line.json", "line"))
    require("note-apply", "Save source note", "model-data/modelDataIntents.ts",
            ("declarations/set_source_note.json", "b"))
    require("clear-note-apply", "Remove source note", "model-data/modelDataIntents.ts",
            ("declarations/remove_source_note.json", "b"))
    require("annotate-apply", "Apply tags", "model-data/modelDataIntents.ts",
            ("declarations/set_field.json", "b"))
    require("support-apply", "Apply notes", "model-data/modelDataIntents.ts",
            ("declarations/update_support.json", "fixed"))
    require("pack-apply", "Use with this model", "model-data/modelDataIntents.ts",
            ("declarations/add_rule_pack_ref.json", "example"))
    require("detach-apply", "Remove reference example", "model-data/modelDataIntents.ts",
            ("declarations/remove_rule_pack_ref.json", "example"))

    plan, form = "conditions-weight", "Self-weight"
    require("weight-apply", "Create self-weight case", "self-weight-authoring/SelfWeightPlanPanel.tsx",
            ("declarations/create_load_case.json", "weight"),
            ("declarations/create_primitive_load.json", "dead"))
    require("refresh-apply", "Update self-weight", "self-weight-authoring/SelfWeightPlanPanel.tsx",
            ("declarations/update_load.json", "dead"))

    plan, form = "conditions-wind", "Wind exposure"
    require("wind-apply", "Apply wind exposure", "wind-exposure/WindExposureForm.tsx",
            ("declarations/update_load.json", "gust"),
            choice=("Whole exposed members", "span"))
    require("add-interval-apply", "Apply wind exposure", "wind-exposure/WindExposureForm.tsx",
            ("declarations/create_wind_span.json", "middle"),
            ("declarations/update_load.json", "gust"),
            choice=("Span 1 id", "middle"))

    plan, form = "conditions", "Operating conditions"
    require("create-apply", "Create condition set", "condition-sets/conditionSetIntents.ts",
            ("declarations/create_condition_set.json", "hot"))
    require("rename-apply", "Rename condition hot", "condition-sets/conditionSetIntents.ts",
            ("declarations/update_condition_set.json", "hot"))
    require("assign-apply", "Assign condition set", "condition-sets/conditionSetIntents.ts",
            ("declarations/assign_condition_set.json", "hot-span"))
    require("use-apply", "Apply condition use", "condition-sets/conditionSetIntents.ts",
            ("declarations/set_load_case_condition_use.json", "run"))
    require("clear-apply", "Clear condition use", "condition-sets/conditionSetIntents.ts",
            ("declarations/clear_load_case_condition_use.json", "run"))
    require("release-apply", "Clear assignment hot-span", "condition-sets/conditionSetIntents.ts",
            ("declarations/assign_condition_set.json", "hot-span"))
    require("delete-apply", "Remove condition hot", "condition-sets/conditionSetIntents.ts",
            ("declarations/delete_condition_set.json", "hot"))

    plan, form = "geometry-bends", "Bends"
    require("corner-apply", "Commit Insert bend at corner", "bend-authoring/BendAuthoringForms.tsx",
            ("declarations/insert_bend_at_corner.json", "sweep"))
    require("realization-apply", "Update bend realization", "bend-authoring/BendAuthoringForms.tsx",
            ("declarations/set_field.json", "sweep"),
            ("declarations/create_intensification.json", "factors"),
            ("declarations/set_source_note.json", "factors"),
            ("declarations/set_source_note.json", "factors"))

    plan, form = "geometry-bulk-radius", "Bulk change"
    require("apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "first"),
            ("declarations/set_field.json", "second"),
            ("declarations/set_field.json", "third"),
            choice=("Change", "Set the bend radius"))

    plan, form = "geometry-bulk", "Bulk change"
    require("section-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/assign_section.json", "span"),
            choice=("Change", "Assign a shared section"))
    require("material-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "span"),
            choice=("Change", "Reassign the material"))
    require("tag-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/set_field.json", "span"),
            choice=("Change", "Add a tag"))
    require("conditions-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/assign_condition_set.json", "hot-span"),
            choice=("Change", "Assign condition set"))
    require("replace-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/update_support.json", "restraint"),
            choice=("Change", "Replace a support kind"))
    require("delete-apply", "Apply bulk change", "bulk-change/bulkChange.ts",
            ("declarations/delete_support.json", "restraint"),
            choice=("Change", "Remove a support kind"))

    plan, form = "geometry-reconnect", "Geometry tools"
    require("reconnect-apply", "Commit Reconnect pipe", "geometry-tools/geometryDraft.ts",
            ("declarations/create_node.json", "joint"),
            ("declarations/reconnect_pipe_run.json", "span"),
            ("declarations/delete_node.json", "end"))

    plan, form = "geometry-split-transform", "Geometry tools"
    require("translate-apply", "Transform run", "geometry-tools/geometryDraft.ts",
            ("declarations/transform_pipe_run.json", "run"))
    require("split-apply", "Split pipe", "geometry-tools/geometryDraft.ts",
            ("declarations/split_pipe_run.json", "run"))
    require("equal-apply", "Split into equal parts", "geometry-tools/splitIntoParts.ts",
            ("declarations/split_pipe_run.json", "tail"),
            ("declarations/set_field.json", "N10"),
            ("declarations/set_source_note.json", "N10"),
            ("declarations/set_field.json", "P10"),
            ("declarations/set_source_note.json", "P10"),
            ("declarations/split_pipe_run.json", "P10"),
            ("declarations/set_field.json", "N20"),
            ("declarations/set_source_note.json", "N20"),
            ("declarations/set_field.json", "P20"),
            ("declarations/set_source_note.json", "P20"))

    plan, form = "geometry-turn-bend", "Geometry tools"
    require("turn-apply", "Transform run", "geometry-tools/geometryDraft.ts",
            ("declarations/transform_pipe_run.json", "in"))

    plan, form = "loads-combinations", "Loads and combinations"
    require("new-combination-commit", "Create combination", "load-cases/combinationAuthoring.ts",
            ("declarations/create_combination.json", "sum"),
            ("declarations/create_combination_term.json", "sum:term:1"))
    require("new-term-commit", "Create term", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_combination_term.json", "second"))
    require("delete-term-commit", "Delete term second", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_combination_term.json", "second"))
    require("delete-combination-commit", "Delete combination", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_combination.json", "sum"))

    plan, form = "loads-direct", "Loads and combinations"
    require("new-case-commit", "Create case", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_load_case.json", "run"))
    require("new-force-commit", "Add load", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_primitive_load.json", "pull"))
    require("edit-force-commit", "Change magnitude", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/update_load.json", "pull"))
    require("delete-force-commit", "Delete load", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_primitive_load.json", "pull"))
    require("delete-case-commit", "Delete case", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_load_case.json", "run"))

    plan, form = "loads-envelope", "Loads and combinations"
    require("envelope-commit", "Create envelope", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/create_envelope.json", "limits"))
    require("envelope-remove-commit", "Delete envelope", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/delete_envelope.json", "limits"))

    plan, form = "loads-hydrostatic", "Loads and combinations"
    require("mark-test-commit", "Set test condition", "load-cases/hydrostaticTest.ts",
            ("declarations/set_load_case_test_condition.json", "test"))
    require("test-pressure-commit", "Apply test inputs", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/assign_test_values.json", "proof"),
            previous="declarations/set_field.json")
    require("clear-test-commit", "Clear test condition", "load-cases/hydrostaticTest.ts",
            ("declarations/clear_load_case_test_condition.json", "test"))

    plan, form = "loads-method", "Loads and combinations"
    require("method-commit", "Change Method", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "sum"))
    require("factor-commit", "Change Factor", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "first"))

    plan, form = "loads-seismic", "Loads and combinations"
    require("template-commit", "Create seismic combinations", "load-cases/SeismicTemplateSection.tsx",
            ("declarations/create_combination.json", "dX"),
            ("declarations/create_combination_term.json", "dX:term:1"),
            ("declarations/create_combination_term.json", "dX:term:2"),
            ("declarations/create_combination.json", "dY"),
            ("declarations/create_combination_term.json", "dY:term:1"),
            ("declarations/create_combination_term.json", "dY:term:2"),
            ("declarations/create_combination.json", "dZ"),
            ("declarations/create_combination_term.json", "dZ:term:1"),
            ("declarations/create_combination_term.json", "dZ:term:2"),
            ("declarations/create_combination.json", "total"),
            ("declarations/create_combination_term.json", "total:term:1"),
            ("declarations/create_combination_term.json", "total:term:2"),
            ("declarations/create_combination_term.json", "total:term:3"))

    plan, form = "loads-support-choice", "Loads and combinations"
    require("category-commit", "Change Category", "load-cases/LoadCaseManagerPanel.tsx",
            ("declarations/set_field.json", "hot"))
    require("support-commit", "Add support choice", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/create_support_choice.json", "hot-spring"),
            previous="declarations/update_load.json")
    require("support-change-commit", "Change support choice hot-spring", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/set_field.json", "hot-spring"),
            previous="declarations/update_load.json")
    require("support-remove-commit", "Remove support choice hot-spring", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/delete_support_choice.json", "hot-spring"),
            previous="declarations/update_load.json")

    plan, form = "loads-test-inputs", "Loads and combinations"
    require("edit-commit", "Change test value", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/set_field.json", "proof"))
    require("remove-commit", "Remove test input", "load-cases/LoadReferenceStateInputs.tsx load-cases/loadStateAuthoring.tsx",
            ("declarations/assign_test_values.json", "proof"))

    plan, form = "parts-components", "Components"
    require("insert-component-commit", "Insert component", "component-creation/componentIntent.ts",
            ("declarations/insert_component_symbol.json", "v1"),
            inputs_needed={"Component weight": "45", "Component weight unit": "kg", "Centre of gravity X": "1",
                           "Centre of gravity Y": "0", "Centre of gravity Z": "-0.05", "Centre of gravity unit": "m"})

    plan, form = "parts-joint", "Pressure and elasticity"
    require("joint-pressure-commit", "Apply joint pressure model", "pressure-authoring/JointPressureModelEditor.tsx",
            ("declarations/set_field.json", "joint"))

    plan, form = "parts-material", "Pressure and elasticity"
    require("pressure-profile-commit", "Apply pressure profile", "pressure-authoring/PressureAuthoringPanel.tsx",
            *([("declarations/set_model_setting.json", "project")] * 2),
            previous="declarations/set_field.json")
    require("exact-material-commit", "Create exact material", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/create_material.json", "M"))

    plan, form = "parts-material", "Material temperature"
    require("temperature-point-commit", "Add temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/create_material_point.json", "T"),
            previous="declarations/set_field.json")
    require("constitutive-commit", "Apply constitutive properties", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "M"))
    require("expansion-law-commit", "Apply expansion law", "material-temperature/ExpansionLawsEditor.tsx",
            ("declarations/set_field.json", "M"))

    plan, form = "parts-pressure", "Pressure and elasticity"
    require("pressure-region-commit", "Add pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/create_end.json", "end-a"),
            ("declarations/create_end.json", "end-b"),
            ("declarations/create_pressure_region.json", "zone"),
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("edit-region-commit", "Apply pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "zone"))
    require("zero-regions-commit", "Set no pressure regions", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("reuse-region-commit", "Use existing pressure regions", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("clear-choice-commit", "Remove pressure region choice", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/set_field.json", "run"),
            previous="declarations/update_load.json")
    require("remove-region-commit", "Delete unused pressure region", "pressure-authoring/PressureAuthoringPanel.tsx",
            ("declarations/delete_pressure_region.json", "zone"))

    plan, form = "parts-supports", "Supports"
    require("create-support-commit", "Create support", "support-configuration/SupportConfigurationForm.tsx",
            ("declarations/create_support.json", "support-a"))
    require("update-support-commit", "Apply support configuration", "support-configuration/SupportConfigurationForm.tsx",
            ("declarations/update_support.json", "support-a"))

    plan, form = "parts-supports", "Equipment boundaries"
    require("boundary-commit", "Create boundary", "boundary-authoring/boundaryDraft.ts",
            ("declarations/create_support.json", "pump:rigid"),
            ("declarations/create_support.json", "pump:spring:RZ"))

    plan, form = "records-actions", "Model browser"
    require("force", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/update_load.json", "load"))
    require("note", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/update_support.json", "anchor"))
    require("diameter", "Apply", "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
            ("declarations/set_field.json", "S"))
    require("guide", "Create support", "model-tree/PropertyInspector.tsx",
            ("declarations/create_support.json", "guide"))

    plan, form = "records-and-notes", "Model browser"
    require("remove-gate", "Delete valve gate", "model-tree/removalIntents.ts",
            ("declarations/delete_component.json", "gate"))

    plan, form = "records-basis", "Material temperature"
    require("basis-create", "Create material basis", "model-tree/PropertyInspector.tsx",
            ("declarations/create_material_basis.json", "Hot"), previous="declarations/update_load.json")
    require("point-create", "Add temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/create_material_point.json", "P"), choice=("Point basis", "Hot"),
            previous="declarations/set_field.json")
    require("point-remove", "Remove temperature point", "material-temperature/MaterialTemperatureForm.tsx",
            ("declarations/delete_material_point.json", "P"), previous="declarations/set_field.json")
    require("basis-remove", "Delete material basis Hot", "model-tree/PropertyInspector.tsx",
            ("declarations/delete_material_basis.json", "Hot"), previous="declarations/update_load.json")
    plan, form = "records-basis", "Model browser"
    for action, button in [("reference", "Apply"), ("clear-reference", "Clear"), ("temp", "Apply")]:
        require(action, button, "model-tree/ModelTree.tsx model-tree/PropertyInspector.tsx",
                ("declarations/set_field.json", "run"), previous="declarations/update_load.json")

    plan, form = "records-conditions", "Model browser"
    require("edit-0", "Assign condition set", "workspace/table/modelTableAdapter.ts model-tree/ModelTree.tsx",
            ("declarations/assign_condition_set.json", "hot-span"))

    plan, form = "records-edits", "Model browser"
    require("wall", "Apply cell", "model-tree/ModelTree.tsx",
            ("declarations/set_field.json", "S"))
    require("free", "Delete support anchor", "model-tree/removalIntents.ts",
            ("declarations/delete_support.json", "anchor"))
    require("disconnect", "Delete pipe span", "model-tree/removalIntents.ts",
            ("declarations/delete_pipe_run.json", "span"))
    require("tip", "Delete node tip", "model-tree/removalIntents.ts",
            ("declarations/delete_node.json", "tip"))
    require("section", "Create section", "model-tree/PropertyInspector.tsx",
            ("declarations/create_section.json", "metric"))
    require("material", "Create material", "model-tree/PropertyInspector.tsx",
            ("declarations/create_material.json", "sample"))
    require("remove-sample", "Delete material sample", "model-tree/removalIntents.ts",
            ("declarations/delete_material.json", "sample"))
    require("remove-metric", "Delete section metric", "model-tree/removalIntents.ts",
            ("declarations/delete_section.json", "metric"))

    plan, form = "settings-history", "Model settings"
    require("set-length-commit", "Set tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "project"))
    require("clear-length-commit", "Clear tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "project"))
    require("set-shear-commit", "Set shear model", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "project"))
    require("clear-shear-commit", "Clear shear model", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "project"))

    plan, form = "settings", "Model settings"
    require("click-9", "Use offered tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/use_offered_value.json", "study"))
    require("click-15", "Clear tolerance", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "study"))
    require("click-18", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+X"))
    require("click-22", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-X"))
    require("click-26", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+Y"))
    require("click-30", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-Y"))
    require("click-34", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "+Z"))
    require("click-38", "Set up direction", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "study"),
            choice=("Signed up axis", "-Z"))
    require("click-49", "Choose bare weight", "model-settings/modelSettingsIntents.ts",
            ("declarations/choose_bare_weight.json", "leg"),
            choice=("Weight source", "Imported"))
    require("click-64", "Choose bare weight", "model-settings/modelSettingsIntents.ts",
            ("declarations/choose_bare_weight.json", "leg"),
            choice=("Weight source", "From section and material density"))
    require("click-75", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "hot"),
            choice=("Pressure elongation", "Include"))
    require("exclude-commit", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/set_model_setting.json", "hot"),
            choice=("Pressure elongation", "Exclude"))
    require("clear-commit", "Apply pressure elongation", "model-settings/modelSettingsIntents.ts",
            ("declarations/clear_model_setting.json", "hot"),
            choice=("Pressure elongation", "Clear"))

    plan, form = "units", "Project units"
    require("apply-length", "Set length unit", "project-units/projectUnitIntents.ts",
            ("declarations/set_project_unit.json", "project"))
    require("apply-preset", "Apply unit preset", "project-units/projectUnitIntents.ts",
            *([("declarations/set_project_unit.json", "project")] * 7))
    return members


def window_plans(piece):
    folder = ROOT / "product/checks/real-window/steps" / piece
    return {path.stem: json.loads(path.read_bytes())["steps"] for path in sorted(folder.glob("*.json"))}


def declaration_names():
    folder = ROOT / "product/crates/operations"
    return {path.relative_to(folder).as_posix(): json.loads(path.read_bytes())["name"]
            for path in folder.glob("declarations/*.json")}


def earlier_edits():
    """Read each kind of edit named by the table, tree and form files in the fixed baseline tree."""
    rows = structure.earlier_locations(ROOT, "HEAD")
    folders = rows["P-54"].removeprefix(FEATURES + " (").removesuffix(")").split(", ")
    if len(set(folders)) != 16 or any(not folder.endswith("/") for folder in folders):
        raise ValueError("Expected the sixteen model entry folders")
    files = {path: entry[2] for path, entry in tree(ROOT, BASELINE).items()
             if path.endswith((".ts", ".tsx")) and ".test." not in path}
    sources = {}
    for prefix in (rows["P-49"], rows["P-51"], *(FEATURES + folder for folder in folders)):
        found = {path: oid for path, oid in files.items()
                 if path.startswith(prefix) and not path.startswith(rows["P-50"])}
        if not found:
            raise ValueError("No baseline entries at " + prefix)
        sources.update(found)
    data = changeset._blobs(ROOT, set(sources.values()))
    names, _ = original_kinds(ROOT)
    return {(path, kind) for path, oid in sources.items()
            for kind in set(re.findall(r"""["']([a-z_]+)["']""", data[oid].decode())) & names}


class EntryActions(unittest.TestCase):
    def test_every_earlier_edit_has_a_registered_action(self):
        edits = earlier_edits()
        members = entry_actions(window_plans("DEL-10-08"), declaration_names())
        self.assertTrue(edits)
        self.assertEqual(edits - members.keys(), set())

    def test_every_piece_that_moved_an_edit_undoes_in_the_window(self):
        for piece in ("DEL-10-02", "DEL-10-03", "DEL-10-04", "DEL-10-08"):
            with self.subTest(piece):
                self.assertIn("Undo", {step.get("click") for steps in window_plans(piece).values() for step in steps})

    def test_every_registered_action_needs_its_own_cycle(self):
        plans = window_plans("DEL-10-08")
        declarations = declaration_names()
        entry_actions(plans, declarations)
        for name, steps in plans.items():
            for action, _ in history_cycles(steps):
                # Why: A different form using the same operation must not mask the missing action.
                shortened = [s for s in steps if s["id"] != action]
                with self.subTest(name=name, action=action), self.assertRaises(ValueError):
                    entry_actions({**plans, name: shortened}, declarations)

        for name, field, value in [
            ("settings", "Pressure elongation", "Include"),
            ("settings", "Weight source", "Imported"),
            ("parts-components", "Centre of gravity X", "1"),
            ("parts-components", "Component weight", "45"),
            ("geometry-bulk", "Change", "Add a tag"),
            ("conditions-wind", "Whole exposed members", "span"),
            ("conditions-load-notes", "Annotation target", "run"),
        ]:
            changed = [s for s in plans[name] if (s.get("enter") or s.get("select")) != {"label": field, "text": value}]
            with self.subTest(name=name, field=field), self.assertRaises(ValueError):
                entry_actions({**plans, name: changed}, declarations)

    def test_a_split_edit_missing_undo_or_wrong_target_loses_its_witness(self):
        def observe(revision, count, **expected):
            return {"id": str(revision), "call": {"tool": "read_history", "via": "engine",
                    "arguments": {"expected": {"model": revision}, "arguments": {}}},
                    "toolCheck": {"effect": "read", "fields": {"model": revision, "steps.length": count, **expected}}}

        def trial(split):
            steps = [observe(1, 0)]
            for offset, button in enumerate(["Edit", "Undo", "Redo"]):
                revision = 2 + offset + int(split)
                steps.append({"id": button, "click": button, "read": "Revision", "expect": str(revision)})
                fields = {}
                for index, target in enumerate(["point", "leg"]):
                    prefix = "steps." + str(index if split else 0) + "."
                    changes = prefix + "changes."
                    key = changes + str(0 if split else index) + "."
                    fields.update({prefix + "step": index + 1 if split else 1, prefix + "author": "person",
                                   prefix + "applied": button != "Undo" or (split and index == 0),
                                   changes + "length": 1 if split else 2, key + "operation": "sample",
                                   key + "target": target})
                steps.append(observe(revision, 2 if split else 1, **fields))
            steps[0]["id"] = "before-Edit"
            return steps

        valid = trial(False)
        self.assertEqual(list(history_cycles(valid))[0][1][-1], (("sample", "point"), ("sample", "leg")))
        split = trial(True)
        self.assertTrue(split[4]["toolCheck"]["fields"]["steps.0.applied"])
        self.assertFalse(split[4]["toolCheck"]["fields"]["steps.1.applied"])
        with self.assertRaises(ValueError):
            list(history_cycles(split))
        with self.assertRaises(ValueError):
            list(history_cycles(valid[:3] + valid[5:]))
        for key, issue in [("steps.length", 2), ("steps.0.step", 2), ("steps.0.changes.length", 1),
                           ("steps.0.changes.0.target", "another point"), ("steps.0.author", "assistant")]:
            invalid = trial(False)
            invalid[4]["toolCheck"]["fields"][key] = issue
            with self.subTest(key=key), self.assertRaises(ValueError):
                list(history_cycles(invalid))
