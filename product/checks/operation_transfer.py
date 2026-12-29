"""Trace the editor transfer and check the removal of its audit and result readers."""
from contextlib import redirect_stdout
from dataclasses import replace
from importlib import import_module
from io import StringIO
from pathlib import Path
import json
import posixpath
import re
import tempfile
import unittest
from unittest.mock import patch

from product.checks import changeset, departures, hygiene, lineage, native_client, selection, structure, workspace
from product.checks.operation_examples import EARLIER_ENTRY
from product.runner.verification import record_move
from product.runner.verification.history import history, tree

EARLIER = "core/model_operations/operation_applier/"
OPERATIONS = "product/crates/operations/"
RECORDS = "product/crates/model-records/"
VALIDATOR = {"src/document_validator.rs", "src/document_validator_tests.rs"}
LEFT = {"src/model_checks.rs", "src/retained_semantics_binding.rs"} | {
    f"tests/{name}.rs" for name in (
        "model_checks", "health_one_rule_mixed", "numerical_health", "numerical_reading_corpus",
        "reader_verdict_binding", "report_readability_blocked", "retained_precision_reader",
        "retained_precision_semantics")}
LIBRARY = frozenset(OPERATIONS + folder + "/library_apply.rs" for folder in ("src", "tests"))
LIBRARY_INPUTS = frozenset(OPERATIONS + path for path in (
    "declarations/apply_library_record.json", "tests/fixtures/opened-library.json",
    "tests/support/opened_records.rs"))
LIBRARY_MODULE = (OPERATIONS + "src/lib.rs", "item:library_apply")
DEPARTURE = ("D-7", "DEL-06-03")
CATALOG = "apps/desktop/src-tauri/resources/agent-capability-catalog.json"
TOOLS = "product/crates/assistant-tools/"
PROJECTION = TOOLS + "generated/catalogue/agent-capability-catalog.json"


def blob(root, revision, path):
    return changeset.git(root, "cat-file", "blob", f"{revision}:{path}")


def original_kinds(root):
    """Read the five actual admission sites at the accepted revision."""
    def source(module):
        return blob(root, lineage.BASELINE, f"{EARLIER}src/{module}.rs").decode()

    primary = source("lib").split("fn check_kinds(", 1)[1].split("if !supported_change", 1)[0]
    names = re.findall(r'"([a-z_]+)"', primary)
    if len(names) != 30:
        raise ValueError("Unexpected original change-kind dispatch")
    omitted = []
    families = source("model_data_authoring").split("const FAMILIES:", 1)[1].split("];", 1)[0]
    for family in re.findall(r"Family \{([^}]+)\}", families):
        owner, = re.findall(r'object_type: "([^"]+)"', family)
        target = omitted if owner in {"Constraint", "EquipmentInterface", "Assumption"} else names
        target.extend(re.findall(r'(?:create|update|delete): (?:Some\()?"([a-z_]+)"', family))

    for module, function, count in [
        ("model_settings_authoring", "is_change_kind", 2),
        ("project_units_authoring", "is_change_kind", 1),
        ("condition_set_authoring", "operation_kind_for", 8),
    ]:
        text = source(module)
        body = text.split(f"fn {function}(", 1)[1].split("\n}", 1)[0]
        constants = dict(re.findall(r'const ([A-Z_]+): &str = "([a-z_]+)";', text))
        admitted = [constants[k] for k in re.findall(r"\b[A-Z][A-Z_]*\b", body) if k in constants]
        if len(admitted) != count:
            raise ValueError(f"Unexpected original admission count in {module}")
        names.extend(admitted)
    if len(names) != 46 or len(omitted) != 9 or len(set(names + omitted)) != 55:
        raise ValueError("The original editor must account for 55 distinct operations")
    return set(names), set(omitted)


def compare_kinds(files, earlier):
    """Later contributions are allowed. An absent required kind or repeated identity is not."""
    names = {}
    for path, data in files.items():
        name = json.loads(data)["name"]
        if name in names:
            raise ValueError(f"Repeated operation {name} in {path} and {names[name]}")
        names[name] = path
    required, omitted = earlier
    if missing := required - names.keys():
        raise ValueError(f"Missing earlier operations {sorted(missing)}")
    if retired := omitted & names.keys():
        raise ValueError(f"Excluded earlier operations {sorted(retired)}")
    return set(names)


def name_sites(root, head, names):
    """Search every tracked product path, including unreferenced files."""
    paths = changeset.git(root, "grep", "-I", "-l", "-z", "-F", "-f", "-", head, "--", "product",
                          data="\n".join(sorted(names)).encode() + b"\n")
    return {item.decode().split(":", 1)[1] for item in paths.split(b"\0") if item}


PLAN_SOURCE = "product/crates/self-weight-plan/src/lib.rs"


def native_plan(source):
    """Remove only the old binding and its description from the original draft writer."""
    export = (b'/// JSON transport shared by native tests and the feature-gated Wasm export.\n'
              b'#[cfg_attr(feature = "wasm", wasm_bindgen::prelude::wasm_bindgen)]\n')
    if source.count(export) != 1:
        raise ValueError("Missing or repeated self-weight export at the earlier entry")
    return source.replace(export, b'/// JSON transport for native callers.\n')


def reviewed_plan(path, entry, data, prior, source):
    return path == PLAN_SOURCE and entry[:2] == prior[:2] and data == native_plan(source)


# Why: Only the original test matrices and draft writers at their reviewed paths may name the earlier operations.
RECORD_TRIAL = OPERATIONS + "tests/record_authoring.rs"
WEIGHT_SOURCE = "product/crates/case-solving/src/self_weight.rs"
REVIEWED_CALLERS = {
    WEIGHT_SOURCE,
    "product/crates/case-solving/tests/exact_route_limitations.rs",
    "product/crates/case-solving/tests/rt_a3_reducer_2b_reference_system.rs",
    "product/crates/self-weight-plan/tests/applied_self_weight.rs",
    "product/reference/fixtures/reference_system/generate_reference_system.py",
    "product/reference/validation/benchmarks/physics_audit_regression/tests/authored_units_product.rs",
} | {OPERATIONS + "tests/" + stem + ".rs" for stem in (
    "action_edits", "annotated_cantilever", "authoring_limits", "component_edits", "condition_edits",
    "direct_edits", "field_edits", "joint_edits", "record_authoring", "record_links", "run_changes",
    "split_run", "transform_run", "load_choices", "value_origins")}


def pressure_trial_edit(data, original):
    """Identify an isolated test body edit without exempting any of its contents."""
    def split(source):
        root = hygiene.parse_source(RECORD_TRIAL, source).root_node
        tests = [node for name, node in functions(root)
                 if name == "only_a_stated_empty_pressure_list_answers_the_case_question"]
        if len(tests) != 1:
            return None
        block = tests[0].child_by_field_name("body")
        return source[:block.start_byte], source[block.end_byte:], block.text

    current, prior = split(data), split(original)
    if current and prior and current[:2] == prior[:2]:
        return current[2]
    return None


def weight_caller_inputs(data, original):
    """Keep checking the rest of the file when only the calculation changes."""
    def sites(source):
        root = hygiene.parse_source(WEIGHT_SOURCE, source).root_node
        writers = [node.text for name, node in functions(root) if name == "draft"]
        calls = [node for name, function in functions(root) if name == "generate_operations"
                 for node in hygiene._walk(function)
                 if node.type in {"expression_statement", "let_declaration"}
                 and node.text.startswith((b"loads.push(draft(", b"let mut changes = vec![draft("))]
        return writers, calls

    writers, calls = sites(data)
    prior, reviewed = sites(original)
    if len(prior) != 1 or writers != prior or len(reviewed) != 3:
        return data
    if [node.text for node in calls] != [node.text for node in reviewed]:
        return data
    # Why: Only these three intact statements passed review. An extra use anywhere still matters.
    for node in sorted(calls, key=lambda item: item.start_byte, reverse=True):
        data = data[:node.start_byte] + b" " + data[node.end_byte:]
    return data


def request_field(root, offset):
    """A call has exactly an identity, an operation and arguments. Inspect its own fields, including siblings."""
    node = root.descendant_for_byte_range(offset, offset + 1)
    if node.type not in {"string_content", "string_fragment"}:
        return False
    literal = node.parent
    field = literal.parent
    if not field:
        return False
    keys = []
    if field.type == "token_tree" and field.text.startswith(b"{"):
        # Why: In json! the grammar exposes punctuation and balanced subtrees for the request fields.
        items = [n for n in field.children if n.type not in {"block_comment", "line_comment"}]
        key = None
        for i, item in enumerate(items):
            if item.type == ":":
                keys.append(items[i - 1].text.strip(b'"'))
                if items[i + 1] == literal:
                    key = keys[-1]
    elif field.type in {"pair", "field_initializer"} and field.child_by_field_name("value") == literal:
        key = None
        for item in field.parent.named_children:
            if item.type in {"line_comment", "block_comment", "comment"}:
                continue
            if item.type in {"shorthand_field_initializer", "shorthand_property_identifier"}:
                keys.append(item.text)
            elif item.type in {"field_initializer", "pair"}:
                ident = item.child_by_field_name("key" if item.type == "pair" else "field")
                keys.append(ident.text.strip(b"'\x22"))
                if item == field:
                    key = keys[-1]
            else:
                return False
    else:
        return False
    return key == b"operation" and sorted(keys) == [b"arguments", b"id", b"operation"]


FORMS = "product/window/shell/src/features/"


def preview_inputs(path, data):
    """Recognize the carried X-10 predicate and original comments."""
    geometry = FORMS + "geometry-tools/"
    if path not in {geometry + name for name in ("directionArithmetic.ts", "geometryDraft.ts", "previewPredicate.ts")}:
        return data
    root = Path(__file__).resolve().parents[2]
    original = "apps/desktop/src/features/"
    if path.endswith("/previewPredicate.ts"):
        panel = blob(root, lineage.BASELINE, original + "toolkit/BatchReviewPanel.tsx")
        predicate = panel[panel.index(b"const PREVIEW_OPERATION_KINDS:"):panel.index(b"/** The preview-gated operation kinds")]
        return data.replace(b"\n" + predicate, b"\n", 1)
    source = blob(root, lineage.BASELINE, original + path.removeprefix(FORMS))
    for line in source.splitlines():
        if line.lstrip().startswith((b"//", b"export const RECONNECT_CHANGE_KIND =")) or (
                line.lstrip().startswith(b"/**") and line.endswith(b"*/")):
            data = data.replace(b"\n" + line + b"\n", b"\n", 1)
    return data


def commit_builder(arrow):
    expression = arrow.parent
    if expression.type != "jsx_expression" or expression.parent.type != "jsx_attribute":
        return False
    attribute = expression.parent
    return (attribute.named_children[0].text == b"build"
            and attribute.parent.child_by_field_name("name").text == b"Commit")


def form_return(site):
    while site and site.type not in {"function_declaration", "function_expression", "method_definition", "arrow_function"}:
        site = site.parent
    if not site:
        return False
    if site.type == "function_declaration":
        return True
    if site.type != "arrow_function":
        return False
    if commit_builder(site):
        return True
    args = site.parent
    return (args.type == "arguments" and args.parent.type == "call_expression"
            and args.parent.child_by_field_name("function").text.endswith(b".map")
            and args.parent.parent.type == "return_statement")


def offered_control(path, call, literal):
    """Only the two rendered controls that test availability before offering an edit."""
    parent = call.parent
    if parent.type != "binary_expression":
        return False
    if path == FORMS + "load-cases/LoadReferenceStateInputs.tsx":
        right = parent.child_by_field_name("right")
        return (parent.child_by_field_name("left") == call and parent.parent.type == "jsx_expression"
                and parent.child_by_field_name("operator").text == b"&&" and right.type == "jsx_element"
                and right.named_children[0].child_by_field_name("name").text == b"Commit"
                and any(n.type == "pair" and n.child_by_field_name("key").text == b"operation"
                        and n.child_by_field_name("value").text == literal.text for n in hygiene._walk(right)))
    if path == FORMS + "load-cases/LoadCaseManagerPanel.tsx":
        view = parent
        while view and view.type != "jsx_expression":
            view = view.parent
        return view and re.sub(rb"\s+", b"", view.text) == (
            b'{tasks.filter(name=>!name.includes("envelope")||props.offered.has(' + literal.text +
            b')).map(name=><optionkey={name}>{name}</option>)}')
    return False


def form_request(field):
    """The entry host adds the change ID when it submits the form's operation and arguments."""
    if field.type != "pair" or field.child_by_field_name("key").text != b"operation":
        return False
    site = field.parent.parent
    if site.type in {"array", "parenthesized_expression"}:
        site = site.parent
    if site.type == "arguments" and site.parent.type == "call_expression":
        if site.parent.child_by_field_name("function").text not in {
                b"edits.push", b"changes.push", b"operations.push", b"assert.deepEqual"}:
            return False
    elif site.type == "variable_declarator":
        annotation = site.child_by_field_name("type")
        if not annotation or re.sub(rb"\s+", b"", annotation.text) != b":Change[]":
            return False
    elif site.type not in {"return_statement", "arrow_function"} or not form_return(site):
        return False
    siblings = [n for n in field.parent.named_children if n != field and n.type != "comment"]
    if len(siblings) != 1 or siblings[0].type != "pair" or siblings[0].child_by_field_name("key").text != b"arguments":
        return False
    args = siblings[0].child_by_field_name("value")
    if args.type != "object":
        return False
    keys = set()
    for item in args.named_children:
        if item.type == "comment":
            continue
        if item.type == "spread_element" and re.sub(rb"\s+", b"", item.text) == b"...(remove.length?{remove}:{})":
            continue
        if item.type == "pair":
            key = item.child_by_field_name("key").text
        elif item.type == "shorthand_property_identifier":
            key = item.text
        else:
            return False
        if key in keys:
            return False
        keys.add(key)
    return b"target" in keys and keys <= set(
        b"target values record position field remove note case cases section split corner connection run basis gravity".split())


def trial_import(path, root, name, module):
    for item in root.named_children:
        if item.type != "import_statement":
            continue
        source = item.child_by_field_name("source").text[1:-1].decode()
        if posixpath.normpath(posixpath.join(posixpath.dirname(path), source)) == FORMS + module:
            return any(node.type == "import_specifier" and node.text == name for node in hygiene._walk(item))
    return False


def trial_use(path, root, literal):
    """Distinguish form test inputs and observations from registrations in the same file."""
    parent = literal.parent
    if parent.type == "binary_expression" and parent.child_by_field_name("right") == literal:
        if not re.fullmatch(rb"\w+\.operation\s*===\s*" + re.escape(literal.text), parent.text):
            return False
        while parent.parent.type == "binary_expression" and parent.parent.child_by_field_name("left") == parent:
            parent = parent.parent
        predicate = parent.parent
        if predicate.type != "arrow_function" or predicate.parent.type != "arguments":
            return False
        call = predicate.parent.parent
        return call.type == "call_expression" and call.child_by_field_name("function").text.endswith((b".filter", b".find"))
    item = parent if parent.type == "array" else literal
    args = item.parent
    if args.type != "arguments" or args.parent.type != "call_expression":
        return False
    fn = args.parent.child_by_field_name("function").text
    values = args.named_children
    if fn == b"offers":
        pair = args.parent.parent
        return (pair.type == "pair" and pair.child_by_field_name("key").text == b"offered"
                and all(v.type == "string" for v in values)
                and trial_import(path, root, fn, "condition-sets/trial.js"))
    if len(values) < 2:
        return False
    if fn == b"it":
        return values[0] == literal and values[1].type == "arrow_function" and b" " in literal.text
    if values[1] != item:
        return False
    if parent.type == "array" and all(v.type == "string" for v in item.named_children):
        if fn == b"formTrial":
            return trial_import(path, root, fn, "support-configuration/formTrial.js")
        return (fn == b"assert.deepEqual" and re.search(rb"\.map\(\s*(\w+)\s*=>\s*\1\.operation\s*\)$", values[0].text))
    return fn == b"assert.equal" and values[0].type == "member_expression" and values[0].text.endswith(b".operation")


def entry_use(path, root, offset, name):
    node = root.descendant_for_byte_range(offset, offset + 1)
    if node.type not in {"string_fragment", "string_content"}:
        return False
    literal = node.parent
    if path.endswith((".test.ts", ".test.tsx")) and trial_use(path, root, literal):
        return True
    if node.text != name.encode() or len(literal.text) != len(node.text) + 2:
        return False
    parent = literal.parent
    if path == "product/app/tests/entry_choices.rs":
        writers = [b"".join(body(node)) for fn, node in functions(root) if fn == "enter"]
        expected = (b'{letrevision=session.current().0;session.window(name,&json!({"id":"edit","request":"entry",'
                    b'"expected":{"model":revision,"pack":1},"arguments":arguments}).to_string(),).unwrap()}')
        return (writers == [expected]
                and parent.type == "arguments" and parent.parent.type == "call_expression"
                and parent.parent.child_by_field_name("function").text == b"enter"
                and len(parent.named_children) == 3 and parent.named_children[0].text == b"&s"
                and parent.named_children[1] == literal and parent.named_children[2].text.startswith(b'json!({"target":'))
    if parent.type == "arguments" and parent.parent.type == "call_expression":
        return (parent.parent.child_by_field_name("function").text in {b"offered.has", b"props.offered.has"}
                and parent.named_children == [literal] and offered_control(path, parent.parent, literal))
    return form_request(parent) and parent.child_by_field_name("value") == literal


def history_observations(request, fields):
    """Only operation values in a revision-bound history observation may repeat a command name."""
    revision = request["expected"]["model"]
    if request["arguments"] or type(fields.get("model")) is not int or fields["model"] != revision:
        return
    length = fields.get("steps.length")
    if "steps.length" in fields and (type(length) is not int or not 0 < length < revision):
        return
    for key in fields:
        if key not in ("model", "steps.length") and not re.fullmatch(
                r"steps\.(?:0|[1-9][0-9]*)\.(?:step|author|applied|changes\.length|changes\.(?:0|[1-9][0-9]*)\.(?:operation|target))", key):
            return
    for key, value in fields.items():
        match = re.fullmatch(r"steps\.(0|[1-9][0-9]*)\.changes\.(0|[1-9][0-9]*)\.operation", key)
        if not match or not isinstance(value, str):
            continue
        step = "steps." + match[1]
        number = fields.get(step + ".step")
        count = fields.get(step + ".changes.length")
        if step + ".changes.length" in fields and (type(count) is not int or not 0 <= int(match[2]) < count):
            continue
        target = fields.get(key.removesuffix("operation") + "target")
        if (type(number) is int and str(number - 1) == match[1] and number < revision
                and (length is None or number <= length)
                and fields.get(step + ".author") in ("person", "assistant")
                and type(fields.get(step + ".applied")) is bool and isinstance(target, str) and target.strip()):
            yield id(fields), key


def scripted_calls(path, document, revision="HEAD"):
    """Recognize only actual calls in the product runner's step documents."""
    if not re.fullmatch(r"product/checks/real-window/steps/DEL-[0-9]{2}-[0-9]{2}/[^/]+\.json", path):
        return
    if not isinstance(document, dict) or document.get("window") != "product":
        return
    if document.keys() - {"window", "steps", "setup"} or not isinstance(document.get("steps"), list):
        return
    for step in document["steps"]:
        if not isinstance(step, dict):
            continue
        fields = {"id", "call", "read", "expect", "requirements", "items"}
        engine = "toolCheck" in step
        if step.keys() != (fields | {"toolCheck"} if engine else fields):
            continue
        call = step["call"]
        keys = {"tool", "arguments"}
        if not isinstance(call, dict) or call.keys() != (keys | {"via"} if engine else keys):
            continue
        request = call["arguments"]
        if not isinstance(request, dict) or request.keys() != {"id", "request", "expected", "arguments"}:
            continue
        texts = (step["id"], call["tool"], request["id"], request["request"])
        expected = request["expected"]
        if (all(isinstance(text, str) and text.strip() for text in texts)
                and isinstance(step["requirements"], list) and isinstance(step["items"], list)
                and isinstance(step["read"], (str, dict)) and step["read"]
                and isinstance(request["arguments"], dict) and isinstance(expected, dict)
                and expected.keys() == {"model"} and type(expected["model"]) is int and expected["model"] > 0):
            if engine:
                proof = step["toolCheck"]
                if call["via"] != "engine" or not isinstance(proof, dict) or proof.keys() != {"effect", "fields"}:
                    continue
                observed = proof["fields"]
                if not isinstance(observed, dict):
                    continue
                if proof["effect"] == "change":
                    if (observed.get("changes.0.operation") != call["tool"]
                            or observed.get("changes.0.author") != "assistant"
                            or observed.get("changes.0.request") != request["request"]
                            or type(observed.get("model")) is not int or observed["model"] != expected["model"] + 1):
                        continue
                    yield id(observed), "changes.0.operation"
                elif proof["effect"] == "read" and call["tool"] == "read_history":
                    yield from history_observations(request, observed)
                    continue
                elif proof["effect"] == "refused" and observed == {"reason": "kept_attribute"}:
                    judge = import_module("product.checks.real-window.engine_action")
                    source = blob(Path(__file__).resolve().parents[2], revision,
                                  OPERATIONS + "declarations/" + judge.REPLACEMENT.name)
                    if not judge.kept_request(call, declaration=source):
                        continue
                elif proof["effect"] != "refused" or observed.get("reason") not in ("stale", "unknown_tool"):
                    continue
            yield id(call), "tool"


def catalogue_inputs(data, entries):
    """Recognize only the names projected from assistant declarations. Inspect the rest normally."""
    document = json.loads(data, object_pairs_hook=native_client.unique)
    if (not isinstance(document, dict) or document.keys() != {"tools"} or not isinstance(document["tools"], list)
            or json.dumps(document, sort_keys=True, indent=2, ensure_ascii=False) + "\n" != data.decode()):
        raise ValueError("Unexpected generated catalogue")
    tools = document["tools"]
    if len(tools) != len(entries):
        raise ValueError("Wrong generated tool population")
    for item, name in zip(tools, sorted(entries), strict=True):
        if (not isinstance(item, dict) or item.keys() != {"name", "description", "inputSchema"}
                or item["name"] != name or item["description"] != entries[name]
                or not isinstance(item["inputSchema"], dict) or item["inputSchema"].get("type") != "object"):
            raise ValueError(f"Expected generated description of {name}")
        del item["name"]
    return json.dumps(document).encode()


TABLE_ADAPTER = "product/window/tables/src/engineering/modelTableAdapter.ts"


def table_effects(data, actions):
    """Only the adapter's effect type and argument projections consume action tags."""
    root = hygiene.parse_source(TABLE_ADAPTER, data).root_node
    marked = bytearray(data)
    for node in hygiene._walk(root):
        if node.type != "string_fragment" or node.text.decode() not in actions:
            continue
        literal = node.parent
        if literal.type != "string" or len(literal.named_children) != 1:
            continue
        parent = literal.parent
        if parent.type == "literal_type":
            prop = parent.parent
            while prop.type == "union_type":
                prop = prop.parent
            if prop.type != "type_annotation" or prop.parent.type != "property_signature":
                continue
            if prop.parent.child_by_field_name("name").text != b"action":
                continue
        elif parent.type == "switch_case":
            switch = parent.parent.parent
            if (switch.child_by_field_name("value").text != b"(operation.action)"
                    or parent.text != b'case ' + literal.text + b': return kind === "pipe" ? ["section"] : [];'):
                continue
        elif parent.type == "binary_expression":
            if (parent.text != b"route.action === " + literal.text
                    or parent.parent.parent.type != "if_statement"
                    or parent.parent.parent.child_by_field_name("consequence").text !=
                    b"return JSON.stringify({target,section:text});"):
                continue
        else:
            continue
        marked[node.start_byte:node.end_byte] = b" " * len(node.text)
    return bytes(marked)


def other_declarations(path, data, names, *, revision="HEAD"):
    """Fail on an unrecognized reference, including bare names and uncompiled dispatch tables."""
    def refuse(name):
        raise ValueError(f"{path}: second declaration of {name}")

    def unambiguous(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise json.JSONDecodeError("Repeated object key", text, 0)
        return result

    def resource(value):
        if isinstance(value, list):
            for item in value:
                resource(item)
        elif isinstance(value, dict):
            call = (value.keys() == {"id", "operation", "arguments"} and isinstance(value["id"], str)
                    and isinstance(value["operation"], str) and isinstance(value["arguments"], dict))
            for key, item in value.items():
                if key in names:
                    refuse(key)
                if (call and key == "operation") or (id(value), key) in tools:
                    continue
                resource(item)
        elif isinstance(value, str) and value in names:
            refuse(value)

    if not names:
        return
    data = preview_inputs(path, data)
    text = data.decode()
    if text.lstrip().startswith(("{", "[")):
        try:
            decoded = json.loads(text, object_pairs_hook=unambiguous)
        except json.JSONDecodeError:
            pass
        else:
            tools = set(scripted_calls(path, decoded, revision))
            resource(decoded)
            return
    suffix = Path(path).suffix
    if suffix in {".md", ".txt"}:
        return
    tree = None
    pattern = r"(?<!\w)(?:" + "|".join(map(re.escape, sorted(names, key=len, reverse=True))) + r")(?!\w)"
    for hit in re.finditer(pattern, text):
        name = hit[0]
        before, after = text[:hit.start()], text[hit.end():]
        if before.endswith("declarations/") and after.startswith(".json"):
            continue
        if path == "product/checks/operation_transfer.py" and before.endswith("create/Support/") and after.startswith("/supports"):
            continue
        quoted = before.endswith(('"', "'", "`")) and after.startswith(before[-1])
        if quoted:
            prefix, tail = before[:-1].rstrip(), after[1:].lstrip()
            if re.search(r"\.operation\s*\($", prefix) and tail.startswith(")"):
                continue
            if path.startswith(OPERATIONS + "tests/") and suffix == ".rs":
                if b'#[path = "support/native.rs"]' in data or b'#[path = "support/requests.rs"]' in data:
                    if re.search(r'(?<![\w.])t\.example\($', prefix) and tail.startswith(")"):
                        continue
                    if (re.search(r'(?<![\w.])(?:create|call|enter)\s*\($', prefix)
                            and re.match(r',\s*(?:"|&format!\(|&name\s*,|[\w\[\]".]+\.as_str\(\)|id\s*,)', tail)):
                        continue
                if path.endswith("/agent_w9a_journey.rs") and (
                    prefix.endswith("after(route,") or prefix.endswith('["change_kind"] ==')):
                    continue
                if path.endswith("/editor_extensions.rs") and prefix.endswith('"effect":{"action":'):
                    continue
                if path.endswith("/contract_corpus.rs"):
                    if tree is None:
                        tree = hygiene.parse_source(path, data).root_node
                    node = tree.descendant_for_byte_range(len(before.encode()), len(before.encode()) + 1)
                    array = node.parent.parent
                    if array.type == "array_expression" and array.parent.type == "const_item":
                        if array.parent.child_by_field_name("name").text in {b"REQUIRED_ACCEPTED_KINDS", b"CONDITION_SET_KINDS"}:
                            continue
            if suffix in {".rs", ".ts", ".js", ".tsx", ".jsx", ".mts", ".mjs"} and re.search(
                    r"""\boperation["']?\s*:$""", prefix):
                if tree is None:
                    tree = hygiene.parse_source(path, data).root_node
                if request_field(tree, len(before.encode())):
                    continue
        if (path.startswith(FORMS) and suffix in {".ts", ".tsx"}) or path == "product/app/tests/entry_choices.rs":
            if tree is None:
                tree = hygiene.parse_source(path, data).root_node
            if entry_use(path, tree, len(before.encode()), name):
                continue
        refuse(name)


def held_entry(path, data):
    """Check public operation calls and detect an old writer left outside the build."""
    retired = {
        "apply_operation", "apply_operation_batch", "validate_operation", "validate_operation_batch",
        "apply_operation_json", "apply_operation_batch_json", "validate_operation_json",
        "validate_operation_batch_json", "OperationOutcome", "check_kinds",
        "requires_user_acceptance", "user_initiated_apply_in_local_session", "acceptance_record",
        "user_acceptance", "acceptance", "approval",
    }
    root = hygiene.parse_source(path, data).root_node
    for node in hygiene._walk(root):
        if node.type in {"identifier", "type_identifier", "field_identifier", "string_content"}:
            token = node.text.removeprefix(b"r#").decode()
            if token in retired:
                raise ValueError(f"{path}: retired operation entry or acceptance field {token}")
    for name, node in functions(root):
        if not any(c.type == "visibility_modifier" and c.text == b"pub" for c in node.named_children):
            continue
        owner = node.parent.parent
        editor = owner and owner.type == "impl_item" and re.search(rb"\bEditor\b", owner.child_by_field_name("type").text)
        if not editor and not re.search(r"(?:^|_)(?:apply|check|operation|edit|dispatch)(?:_|$)", name):
            continue
        if editor and name == "new":
            continue
        for arg in node.child_by_field_name("parameters").named_children:
            if arg.type == "parameter" and re.search(rb"(?i)\b(?:Model|Draft|Document|Pack|D|Value)\b", arg.text):
                raise ValueError(f"{path}: {name} takes a document argument {arg.text.decode()}")


def catalog_inputs(data):
    """Recover the exact argument constraints used by the historical tests."""
    old = json.loads(data)
    description, = (tool["description"] for tool in old["tools"] if tool["name"] == "swbpipe_propose_operations")
    start = description.index("create/Support/create_support/supports")
    end = description.index("), family", start) + len("), family")
    definitions = old["definitions"]
    change = definitions["operationIntent"]["properties"]["change"]["properties"]
    return {"admittedOperations": old["admittedOperations"],
            "limits": {key: old["limits"][key] for key in ("argumentBytes", "proposalOperations")},
            "change": {key: change[key]["maxLength"] for key in ("before", "after")},
            "recordText": definitions["record"]["properties"]["before"]["additionalProperties"]["maxLength"],
            "restraints": description[start:end]}


def functions(source):
    for node in hygiene._walk(source):
        if node.type == "function_item":
            name = node.child_by_field_name("name").text.removeprefix(b"r#").decode()
            yield name, node


def body(node):
    """Ignore the name and layout of a copied function, keeping its operators and literal values."""
    def tokens(child):
        if child.type in {"line_comment", "block_comment"}:
            return
        if not child.child_count:
            yield child.text.removeprefix(b"r#")
        for item in child.children:
            yield from tokens(item)
    return tuple(tokens(node.child_by_field_name("body")))


def removed(root):
    names = {"retained_semantics_binding", "open_pipe_stress_report_standing",
             "reader_verdict", "retained_precision", "semantic_contract"}
    bodies = {}
    for file in sorted(LEFT | {"src/lib.rs"}):
        data = blob(root, lineage.BASELINE, EARLIER + file)
        source = hygiene.parse_source(file, data).root_node
        if file == "src/lib.rs":
            for item in source.named_children:
                if item.type == "use_declaration" and 38 <= item.start_point.row + 1 <= 42:
                    names.update(n.text.decode() for n in hygiene._walk(item) if n.type == "identifier")
        for name, node in functions(source):
            # Why: The original editor embeds native readers and browser wrappers in its library entry.
            line = node.start_point.row + 1
            if file == "src/lib.rs" and not (990 <= line <= 1170 or 1255 <= line <= 1266 or 1445 <= line <= 1575):
                continue
            if name == "wasm_exports_run_as_outermost_entries":
                continue
            if (file == "src/lib.rs" or node.children[0].type == "visibility_modifier"
                    or (node.prev_named_sibling and node.prev_named_sibling.text == b"#[test]")):
                names.add(name)
                bodies[body(node)] = f"{file}:{line} {name}"
    return names, bodies


def detached(path, data, names, bodies):
    relative = path.removeprefix(OPERATIONS)
    if relative in LEFT:
        raise ValueError(f"{path}: excluded file")
    if not path.endswith(".rs"):
        return
    root = hygiene.parse_source(path, data).root_node
    for _, node in functions(root):
        if original := bodies.get(body(node)):
            raise ValueError(f"{path}:{node.start_point.row + 1}: copy of {original}")
    for node in hygiene._walk(root):
        if node.type in {"identifier", "type_identifier"} and node.text.removeprefix(b"r#").decode() in names:
            raise ValueError(f"{path}:{node.start_point.row + 1}: excluded name {node.text.decode()}")


def graph(data, directory):
    """Inspect the resolved closure, including renamed and feature-only dependencies."""
    packages = {package["id"]: package for package in data["packages"]}
    target, = (key for key, package in packages.items()
               if Path(package["manifest_path"]).resolve().parent == directory.resolve())
    edges = {node["id"]: node["dependencies"] for node in data["resolve"]["nodes"]}
    pending, seen = {target}, set()
    while pending:
        key = pending.pop()
        seen.add(key)
        package = packages[key]
        if (package["name"].replace("-", "_") == "open_pipe_stress_report_standing"
                or Path(package["manifest_path"]).parts[-3:] == ("reporting", "report_standing", "Cargo.toml")):
            raise ValueError(f"report standing reachable at {key}")
        pending.update(set(edges[key]) - seen)


class Transfer(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(__file__).resolve().parents[2]
        cls.head = changeset.commit(cls.root, "HEAD")
        cls.original = tree(cls.root, lineage.BASELINE)
        cls.present = tree(cls.root, cls.head)
        cls.excluded = removed(cls.root)

    def moved(self, file):
        source = EARLIER + file
        target = (RECORDS if file in VALIDATOR else OPERATIONS) + file
        return history(self.root, lineage.BASELINE, self.head, source, target, self.original[source][2])

    def test_the_declarations_cover_the_original_admission_sites(self):
        earlier = original_kinds(self.root)
        required, omitted = earlier
        files = {path: blob(self.root, self.head, path) for path in self.present
                 if path.startswith(OPERATIONS + "declarations/")}
        names = compare_kinds(files, earlier)
        self.assertEqual(len(names), len(files))
        for path, data in files.items():
            name = json.loads(data)["name"]
            with self.subTest(name=name):
                with self.assertRaisesRegex(ValueError, "Repeated operation"):
                    compare_kinds({**files, "duplicate": data}, earlier)
                if name in required:
                    reduced = files.copy()
                    del reduced[path]
                    with self.assertRaisesRegex(ValueError, f"Missing earlier operations.*{name}"):
                        compare_kinds(reduced, earlier)
        for name in omitted:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, f"Excluded earlier operations.*{name}"):
                compare_kinds({**files, "extra": json.dumps({"name": name})}, earlier)

    def test_no_second_operation_declaration_in_the_product(self):
        declarations = {path: blob(self.root, self.head, path) for path in self.present
                        if path.startswith(OPERATIONS + "declarations/")}
        names = compare_kinds(declarations, original_kinds(self.root))
        found = name_sites(self.root, self.head, names)
        self.assertTrue(declarations.keys() <= found)
        # Why: The earlier argument specimen is a verbatim extraction tested against its Git object.
        callers = found - declarations.keys() - {OPERATIONS + "tests/fixtures/earlier-arguments.json"}
        files = {path: self.present[path][2] for path in callers}
        data = changeset._blobs(self.root, set(files.values()))
        # Why: Only exact, generated type declarations may repeat a command key at the app root.
        fragments = {}
        for definition in declarations.values():
            name, expected = native_client.fragment(definition, True)
            fragments[native_client.OUTPUT + name + ".d.ts"] = expected
        self.assertLessEqual(fragments.keys(), files.keys())
        prior = tree(self.root, EARLIER_ENTRY)
        earlier_names = {json.loads(blob(self.root, EARLIER_ENTRY, path))["name"] for path in prior
                         if path.startswith(OPERATIONS + "declarations/")}
        original_plan = blob(self.root, EARLIER_ENTRY, PLAN_SOURCE)
        registry = TOOLS + "swbpipe-checks.json"
        if PROJECTION in self.present or registry in self.present:
            self.assertIn(registry, self.present)
            generators = selection.parse(registry, blob(self.root, self.head, registry).decode())
            generator, = [entry for entry in generators if entry.output == PROJECTION.rsplit("/", 1)[0]]
            self.assertEqual(generator.id, "native-tools.catalogue")
            self.assertEqual(generator.argv, ("python3", "-B", "-m", "product.checks.tool_bridge", "{output}"))
            self.assertTrue(all(generator.matches(p) for p in [*declarations, PROJECTION, "product/checks/tool_bridge.py"]))
            services = [json.loads(blob(self.root, self.head, path)) for path in self.present
                        if path.startswith(native_client.SERVICES) and path.endswith(".json")]
            entries = [json.loads(data) for data in declarations.values()]
            entries.extend(s for s in services if "assistant" in s["layers"])
            offered = {item["name"]: item["description"] for item in entries}
            self.assertEqual(len(offered), len(entries))
            self.assertIn(PROJECTION, files)
        for path, key in files.items():
            if path in fragments:
                self.assertEqual(data[key], fragments[path], path)
                continue
            if (path in (RECORD_TRIAL, WEIGHT_SOURCE) and self.present[path] != prior[path]
                    and self.present[path][:2] == prior[path][:2]):
                original = blob(self.root, EARLIER_ENTRY, path)
                if path == WEIGHT_SOURCE:
                    other_declarations(path, weight_caller_inputs(data[key], original), names)
                    continue
                edited = pressure_trial_edit(data[key], original)
                if edited is not None:
                    other_declarations(path, edited, names)
                    # Why: The rest matches the reviewed fixture, which predates later operation names.
                    other_declarations(path, data[key], names - earlier_names)
                    continue
            unchanged = path in REVIEWED_CALLERS and self.present[path] == prior.get(path)
            unchanged |= reviewed_plan(path, self.present[path], data[key], prior[PLAN_SOURCE], original_plan)
            contents = catalogue_inputs(data[key], offered) if path == PROJECTION else data[key]
            if path == TABLE_ADAPTER:
                actions = {json.loads(source)["effect"]["action"] for source in declarations.values()}
                contents = table_effects(contents, names & actions)
            other_declarations(path, contents, names - earlier_names if unchanged else names, revision=self.head)
        for path, source in declarations.items():
            name = json.loads(source)["name"]
            for suffix, duplicate in [
                ("unused.json", source),
                ("nested.json", b'{"operations":[' + source + b']}'),
                ("earlier.rs", f'fn other(op:&str) {{ match op {{ "{name}" => edit(), _ => () }} }}'.encode()),
                ("extra.rs", f'const KINDS: &[&str] = &["{name}"];'.encode()),
                ("register.ts", f'register("{name}", apply);'.encode()),
                ("list.ts", f'export const OPERATIONS = ["{name}"] as const;'.encode()),
                ("map.ts", f'new Map([["{name}", applyStep]])'.encode()),
                ("kinds.py", f'KINDS = ["{name}"]'.encode()),
                ("list.yaml", f"operations:\n  - {name}".encode()),
                ("list.json", json.dumps({"operations": [name]}).encode()),
                ("tests/dispatch.rs", f'fn routed(op:&str) {{ if op == "{name}" {{ edit() }} }}'.encode()),
            ]:
                with self.subTest(operation=name, planted=suffix), self.assertRaisesRegex(ValueError, "second declaration"):
                    other_declarations("product/unused/" + suffix, duplicate, names)
            other_declarations("product/caller.rs", f'fn client() {{ list.operation("{name}"); }}'.encode(), names)

    def test_table_projection_does_not_allow_a_second_dispatch(self):
        name = "example_action"
        source = b'''type Operation = {action: "modify" | "example_action"};
function fieldsFor(kind, operation) {
  switch (operation.action) {
    case "example_action": return kind === "pipe" ? ["section"] : [];
  }
}
function fieldEdit(route) {
  if (route.action === "example_action") return JSON.stringify({target,section:text});
}'''

        def check(data, actions):
            other_declarations(TABLE_ADAPTER, table_effects(data, actions), {name})

        check(source, {name})
        for extra in [b'const commands = ["example_action"];', b'register("example_action", handler);',
                      b'type Command = {name: "example_action"};']:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(source + extra, {name})
        for old, new in [(b"operation.action", b"operation.name"), (b"route.action", b"route.command"),
                         (b"return kind", b"dispatch(); return kind")]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(source.replace(old, new), {name})
        with self.assertRaisesRegex(ValueError, "second declaration"):
            check(source, set())

    def test_the_projection_can_only_repeat_the_exact_offered_names(self):
        names = {"trial_edit": "An edit", "trial_read": "A reading"}
        schema = {"type": "object"}
        edit, read = [dict(name=name, description=description, inputSchema=schema) for name, description in names.items()]

        def encode(tools):
            return (json.dumps({"tools": tools}, sort_keys=True, indent=2) + "\n").encode()

        exact = encode([edit, read])
        other_declarations(PROJECTION, catalogue_inputs(exact, names), names.keys())
        with self.assertRaisesRegex(ValueError, "second declaration"):
            other_declarations("product/elsewhere.json", exact, names.keys())
        for tools in [[read], [read, edit], [edit, edit], [edit, read, edit],
                      [dict(edit, handler="edit"), read], [dict(edit, description="stale"), read],
                      [dict(edit, name="other"), read], [dict(edit, inputSchema={}), read]]:
            with self.subTest(tools=tools), self.assertRaises(ValueError):
                catalogue_inputs(encode(tools), names)
        with self.assertRaises(ValueError):
            catalogue_inputs(exact.replace(b'"name":', b'"name": "trial_edit", "name":'), names)
        for hidden in [{"trial_edit": 1}, {"nested": [{"operation": "trial_edit"}]}]:
            polluted = encode([dict(edit, inputSchema={**schema, **hidden}), read])
            with self.assertRaisesRegex(ValueError, "second declaration"):
                other_declarations(PROJECTION, catalogue_inputs(polluted, names), names.keys())

    def test_form_changes_and_trial_observations_do_not_hide_registrations(self):
        form = FORMS + "support-configuration/SupportConfigurationForm.tsx"
        test = FORMS + "support-configuration/supportDirection.test.tsx"
        call = b'{operation:"trial_edit",arguments:{target:row.id,record:"support",values}}'
        observed = b'''import {formTrial} from "./formTrial.js";
const {apply} = await formTrial(supports, ["trial_edit"]);
assert.deepEqual(changes.map(edit => edit.operation), ["trial_edit"]);
assert.equal(change.operation, "trial_edit");
const selected = changes.find(c => c.operation === "trial_edit");'''
        offered = b'''import {offers} from "../condition-sets/trial.js";
trial(entry, rows, {offered:offers("trial_edit")});'''
        sources = [(form, b"function edit(){return " + call + b";}"),
                   (test, observed), (test, offered), (FORMS + "load-cases/LoadReferenceStateInputs.tsx",
                    b'<div>{offered.has("trial_edit") && <Commit build={() => (' + call + b')}></Commit>}</div>;')]
        for path, good in sources:
            other_declarations(path, good, {"trial_edit"})
            for extra in [b'const ops = {trial_edit:{action:"create"}};',
                          b'if (offered.has("trial_edit")) { localDispatch(); }',
                          b'const dispatch = {a: (target:string) => ({operation:"trial_edit",arguments:{target}})};',
                          b'const dispatch = {a: () => {return {operation:"trial_edit",arguments:{target}};}};',
                          b'<Runner build={() => ({operation:"trial_edit",arguments:{target}})}/>;',
                          b'<Commit run={() => ({operation:"trial_edit",arguments:{target}})}/>;',
                          b'const family = {create:"trial_edit",label:"support"};',
                          b'const command = {operation:"trial_edit",arguments:{target},run:handler};',
                          b'changes.push({operation:"trial_edit",arguments:{target,handler}});',
                          b'register({operation:"trial_edit",arguments:{target}});',
                          b'const commands = [{operation:"trial_edit",arguments:{target}}];',
                          b'const command = {operation:"trial_edit",arguments:{target},...descriptor};',
                          b'changes.push({operation:"trial_edit",arguments:{target,values:{action:"trial_edit"}}});',
                          b'new Map([["trial_edit", {operation:{action:"create"}}]]);']:
                with self.subTest(path=path, extra=extra), self.assertRaisesRegex(ValueError, "second declaration"):
                    other_declarations(path, good + b"\n" + extra, {"trial_edit"})
        for bad in [observed.replace(b"./formTrial.js", b"./other.js"),
                    observed.replace(b"edit.operation", b"edit.name"),
                    observed.replace(b"assert.equal", b"register"),
                    observed.replace(b".find(", b".forEach("),
                    offered.replace(b"offered:", b"dispatch:"),
                    offered.replace(b'offers("trial_edit")', b'offers("trial_edit",handler)')]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                other_declarations(test, bad, {"trial_edit"})

    def test_entry_choice_must_go_to_the_held_window(self):
        path = "product/app/tests/entry_choices.rs"
        source = b'''fn enter(session: &Session<'_, ()>, name: &str, arguments: Value) -> Value {
            let revision = session.current().0;
            session.window(name, &json!({"id":"edit","request":"entry","expected":{"model":revision,"pack":1},
                "arguments":arguments}).to_string(),).unwrap()
        }
        fn check() { enter(&s, "trial_edit", json!({"target":"n","field":"x"})); }'''
        other_declarations(path, source, {"trial_edit"})
        for bad in [source.replace(b".window(", b".register("),
                    source.replace(b"&s,", b"&registry,"),
                    source + b'const COMMANDS: &[&str] = &["trial_edit"];']:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                other_declarations(path, bad, {"trial_edit"})

    def test_preview_predicate_must_be_the_carried_one(self):
        path = FORMS + "geometry-tools/previewPredicate.ts"
        old = blob(self.root, lineage.BASELINE, "apps/desktop/src/features/toolkit/BatchReviewPanel.tsx")
        source = b"\n" + old[old.index(b"const PREVIEW_OPERATION_KINDS:"):old.index(b"/** The preview-gated operation kinds")]
        names = {name.decode() for name in re.findall(rb'"([a-z_]+)"', source.splitlines()[1])}
        self.assertEqual(len(names), 2)
        other_declarations(path, source, names)
        for altered in [source + source, source.replace(b".has(", b".add("),
                        source + f'\nregister("{min(names)}", handler);'.encode()]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                other_declarations(path, altered, names)
        with self.assertRaisesRegex(ValueError, "second declaration"):
            other_declarations(FORMS + "other.ts", source, names)

    def test_history_reads_only_recognize_operation_evidence_on_the_observed_step(self):
        path = "product/checks/real-window/steps/DEL-10-08/trial.json"
        request = dict(request="study", id="view", expected={"model": 4}, arguments={})
        call = dict(tool="read_history", via="engine", arguments=request)
        key = "steps.1.changes.0.operation"
        fields = {"model": 4, "steps.length": 2, "steps.1.step": 2, "steps.1.author": "person",
                  "steps.1.applied": False, key: "trial_edit", "steps.1.changes.0.target": "valve"}

        def check(observed, invocation=call, effect="read"):
            step = dict(id="view", call=invocation, requirements=[], items=[], read="Revision", expect="4",
                        toolCheck=dict(effect=effect, fields=observed))
            other_declarations(path, json.dumps(dict(window="product", steps=[step])).encode(), {"trial_edit"})

        check(fields)
        check({**fields, "steps.1.applied": True, "steps.1.changes.length": 2, "steps.1.changes.1.operation": "trial_edit",
               "steps.1.changes.1.target": "pipe"})
        for override in [{"model": 3}, {"model": True}, {"steps.length": 1}, {"steps.1.step": True},
                         {"steps.1.changes.length": 0}, {"steps.1.changes.length": True},
                         {"steps.1.step": 1}, {"steps.1.author": "tool"}, {"steps.1.applied": 1},
                         {"steps.1.changes.0.target": ""}, {"steps.1.changes.0.handler": "dispatch"},
                         {"steps.1.changes.1.operation": "trial_edit"}, {"steps.1.changes.01.operation": "trial_edit"},
                         {"steps.1.changes.0.target": "trial_edit"}, {"nested": {"operation": "trial_edit"}}]:
            with self.subTest(override=override), self.assertRaisesRegex(ValueError, "second declaration"):
                check({**fields, **override})
        for invalid in [dict(call, via="window"), dict(call, tool="read_model"),
                        dict(call, arguments=dict(request, arguments={"handler": "dispatch"}))]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(fields, invalid)
        with self.assertRaisesRegex(ValueError, "second declaration"):
            check(fields, effect="change")

    def test_only_a_kept_field_edit_can_name_the_operation_for_a_kept_refusal(self):
        path = "product/checks/real-window/steps/DEL-05-04/attempt.json"
        declaration = json.loads(blob(self.root, self.head, OPERATIONS + "declarations/find_and_change.json"))
        name = declaration["name"]
        run = dict(range=["tip"], field="kept.TAG", find="A", replace="B")
        reason = dict(reason="kept_attribute")

        def check(values=run, tool=name, observed=reason):
            request = dict(id="q", request="edit", expected={"model": 2}, arguments=dict(target="tip", run=values))
            step = dict(id="one", requirements=[], items=[], read="Revision", expect="2",
                        call=dict(via="engine", tool=tool, arguments=request),
                        toolCheck=dict(effect="refused", fields=observed))
            source = json.dumps(dict(window="product", steps=[step])).encode()
            other_declarations(path, source, {name, "trial_edit"}, revision=self.head)

        check()
        judge = import_module("product.checks.real-window.engine_action")
        with tempfile.TemporaryDirectory() as folder:
            dirty = Path(folder) / judge.REPLACEMENT.name
            dirty.write_text(json.dumps(dict(declaration, effect={"action": "modify"})))
            with patch.object(judge, "REPLACEMENT", dirty):
                with self.assertRaisesRegex(ValueError, "Invalid replacement declaration"):
                    judge.kept_request(dict(via="engine", tool=name))
                check()
        for invalid in [dict(tool="trial_edit"), dict(observed=dict(reason, extra=True)),
                        dict(values=dict(run, field="name")), dict(values=dict(run, field="keptish")),
                        dict(values=dict(run, range=[])), dict(values=dict(run, handler=name)),
                        dict(values=dict(run, find=name)), dict(values=dict(run, replace=None))]:
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "second declaration"):
                check(**invalid)

    def test_an_engine_operation_must_match_its_revision_and_request_evidence(self):
        path = "product/checks/real-window/steps/DEL-11-01/entry.json"
        name = "trial_edit"
        request = dict(id="q", request="edit", expected={"model": 2}, arguments={"target": "node"})
        call = dict(via="engine", tool=name, arguments=request)
        fields = {"changes.0.author": "assistant", "changes.0.operation": name,
                  "changes.0.request": "edit", "model": 3}
        proof = dict(effect="change", fields=fields)

        def check(invocation, evidence):
            step = dict(id="one", requirements=[], items=[], call=invocation, toolCheck=evidence,
                        read="Status", expect="Ready")
            other_declarations(path, json.dumps(dict(window="product", steps=[step])).encode(), {name})

        check(call, proof)
        check(call, dict(effect="refused", fields={"reason": "stale"}))
        for invalid in [dict(call, via="other"), dict(call, handler="edit"),
                        dict(call, arguments=dict(request, expected={"model": True}))]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(invalid, proof)
        for invalid in [{"model": 2}, {"model": True}, {"changes.0.operation": "other"},
                        {"changes.0.request": "other"}, {"changes.0.author": "person"}, {"extra": name}]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(call, dict(proof, fields={**fields, **invalid}))
        for invalid in [dict(proof, effect="read"), dict(proof, dispatch=name), dict(proof, fields={})]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(call, invalid)

    def test_only_a_scripted_product_call_can_name_an_operation_as_its_tool(self):
        path = "product/checks/real-window/steps/DEL-20-01/entry.json"
        name = "trial_edit"
        payload = dict(id="q", request="turn", expected={"model": 2}, arguments={"target": "n1"})
        call = dict(tool=name, arguments=payload)
        step = dict(id="one", read="Status", expect="Ready", requirements=[], items=[], call=call)
        document = dict(window="product", steps=[step])
        other_declarations(path, json.dumps(document).encode(), {name})
        duplicate = json.dumps(document).replace('"tool":', '"tool": "trial_edit", "tool":')
        with self.assertRaisesRegex(ValueError, "second declaration"):
            other_declarations(path, duplicate.encode(), {name})
        for source, data in [
            ("product/commands.json", document), (path, call),
            (path, dict(document, window="purpose-built")),
            (path, dict(document, extra=[call])),
            (path, dict(document, steps=[dict(step, run=name)])),
            (path, dict(document, steps=[dict(step, call=dict(call, handler="edit"))])),
            (path, dict(document, steps=[dict(step, call=dict(call, arguments={}))])),
            (path, dict(document, steps=[dict(step, call=dict(call, arguments=dict(payload, handler=name)))])),
            (path, dict(document, steps=[dict(step, call=dict(call, arguments=dict(payload, arguments={name: 2})))])),
            (path, dict(document, steps=[dict(step, call=dict(call, arguments=dict(payload, expected={"model": True})))])),
            (path, dict(document, steps=[step, {"call": call}])),
        ]:
            with self.subTest(source=source, data=data), self.assertRaisesRegex(ValueError, "second declaration"):
                other_declarations(source, json.dumps(data).encode(), {name})

    def test_dispatchers_cannot_look_like_requests_or_test_inputs(self):
        names = {json.loads(blob(self.root, self.head, p))["name"] for p in self.present
                 if p.startswith(OPERATIONS + "declarations/")}
        for name in sorted(names):
            for path, source in [
                ("app/index.ts", "export const operations = { KIND: applyValue };"),
                ("app/index.ts", "export const handlers = { KIND(a: unknown) { return edit(a); } };"),
                ("app/index.ts", "export interface Ops { KIND(a: unknown): void; }"),
                ("app/index.ts", 'const entries = [{change_kind: "KIND", run: applyValue}];'),
                ("app/index.ts", 'const entries = [{"operation": "KIND", handler: applyValue}];'),
                ("api.js", 'const entries = [{operation: "KIND", id: "a", arguments: {}, run: applyValue}];'),
                ("extra.py", 'REGISTRY = [{"operation": "KIND", "handler": apply_value}]'),
                ("kinds.sh", "KINDS=(KIND another)"),
                ("kinds.toml", '[operations.KIND]\nhandler = "apply"'),
                ("kinds.toml", 'operations.KIND = "apply"'),
                ("extra.json", '{"operations":[{"operation":"KIND","arguments":{"type":"object"},'
                               '"description":"Set field","dispatch":"apply_value"}]}'),
                ("extra.json", '{"id":"c","operation":"KIND","arguments":{},"action":"mutate"}'),
                ("src/map.rs", 'const T: &[Entry] = &[Entry { change_kind: "KIND", run: action }];'),
                ("src/map.rs", '#![cfg(test)]\nstatic MAP: &[(&str, fn())] = &[("KIND", handler)];'),
                ("tests/map.rs", 'const MAP: &[(&str, fn())] = &[("KIND", handler)];'),
                ("tests/map.rs", 'let table = [("KIND", handler as fn(&mut Model))];'),
                ("tests/map.rs", 'let table = HashMap::from([("KIND", handler as fn())]);'),
                ("tests/map.rs", 'registry.create("KIND", handler);'),
                ("tests/map.rs", 'let required = ["KIND"]; register_all(&required);'),
                ("tests/map.rs", 'for op in ["KIND"] { register(op); }'),
                ("tests/map.rs", 'for k in ["KIND"] { route(model, k); }'),
                ("tests/map.rs", 'if op == "KIND" { assert!(ok); handle_value(); }'),
                ("tests/map.rs", 'match op { "KIND" => assert!(apply(model).is_ok()), _ => () }'),
            ]:
                with self.subTest(operation=name, source=source), self.assertRaisesRegex(ValueError, "second declaration"):
                    other_declarations("product/" + path, source.replace("KIND", name).encode(), names)
            for path, request in [
                ("app/index.ts", 'invoke({id: "c1", operation: "KIND", arguments: {target: "n1"}});'),
                ("app/index.ts", 'list.operation("KIND")'),
                ("caller.rs", 'fn run() { let step = Call { id: "c1", operation: "KIND", arguments }; }'),
                ("caller.rs", 'fn run() { let step = json!({"id":"1","operation":"KIND","arguments":args}); }'),
                ("caller.json", '{"id":"q","operation":"KIND","arguments":{"target":"n1"}}'),
            ]:
                other_declarations("product/" + path, request.replace("KIND", name).encode(), names)
        for path in REVIEWED_CALLERS | {PLAN_SOURCE}:
            if path in self.present:
                source = blob(self.root, self.head, path)
                extra = b'\nconst DISPATCH: &[(&str, fn())] = &[("' + min(names).encode() + b'", handler)];'
                with self.subTest(changed_caller=path), self.assertRaisesRegex(ValueError, "second declaration"):
                    other_declarations(path, source + extra, names)

    def test_pressure_trial_scans_the_changed_body_and_preserves_the_other_callers(self):
        source = blob(self.root, EARLIER_ENTRY, RECORD_TRIAL)
        block = pressure_trial_edit(source, source)
        self.assertIsNotNone(block)
        changed = source.replace(block, b"{ assert!(true); }")
        self.assertEqual(pressure_trial_edit(changed, source), b"{ assert!(true); }")
        extra = b'const OPERATIONS: &[&str] = &["trial_edit"];'
        for other in (extra + changed, changed + extra, source.replace(block, b"{}") + source):
            self.assertIsNone(pressure_trial_edit(other, source))
        planted = source.replace(block, b"{" + extra + b"}")
        with self.assertRaisesRegex(ValueError, "second declaration of trial_edit"):
            other_declarations(RECORD_TRIAL, pressure_trial_edit(planted, source), {"trial_edit"})

    def test_weight_calculation_edits_do_not_hide_a_second_operation_declaration(self):
        source = blob(self.root, EARLIER_ENTRY, WEIGHT_SOURCE)
        names, _ = original_kinds(self.root)
        name = re.search(rb'loads\.push\(draft\(\s*request,\s*("[a-z_]+")', source)[1]

        def check(data):
            other_declarations(WEIGHT_SOURCE, weight_caller_inputs(data, source), names)

        check(source + b"\n// Updated mass calculation\n")
        planted = b"\nconst DISPATCH: &[&str] = &[" + name + b"];"
        for bad in [source + planted, source.replace(b"loads.push(draft(", b"loads.push(register(", 1),
                    source.replace(b"fn draft(", b"fn register(", 1)]:
            with self.assertRaisesRegex(ValueError, "second declaration"):
                check(bad)

    def test_only_the_exact_native_draft_writer_retains_its_reviewed_calls(self):
        original = blob(self.root, EARLIER_ENTRY, PLAN_SOURCE)
        previous = tree(self.root, EARLIER_ENTRY)[PLAN_SOURCE]
        native = native_plan(original)
        self.assertTrue(reviewed_plan(PLAN_SOURCE, previous, native, previous, original))
        for source in (original, native + b"\n", native.replace(b"Load", b"Node")):
            self.assertFalse(reviewed_plan(PLAN_SOURCE, previous, source, previous, original))
        self.assertFalse(reviewed_plan(PLAN_SOURCE + ".rs", previous, native, previous, original))
        self.assertFalse(reviewed_plan(PLAN_SOURCE, ["100755", "blob"], native, previous, original))
        for source in [native, original + original]:
            with self.assertRaisesRegex(ValueError, "Missing or repeated"):
                native_plan(source)

    def test_only_the_held_editor_can_check_or_apply_a_change(self):
        files = {path: obj[2] for path, obj in self.present.items()
                 if path.startswith(OPERATIONS + "src/") and path.endswith(".rs")}
        data = changeset._blobs(self.root, set(files.values()))
        for path, key in files.items():
            held_entry(path, data[key])
        path = OPERATIONS + "src/unreferenced.rs"
        for source in [b"pub fn apply_change(payload: &Model) {}",
                       b"impl Editor { pub fn send(&self, pack: &D) {} }",
                       b"pub fn check_operation(model: &str, input: &str) {}"]:
            with self.assertRaisesRegex(ValueError, "document argument"):
                held_entry(path, source)
        for source in [b"pub fn apply_operation_json(input: &str) {}",
                       b"struct Receipt { requires_user_acceptance: bool }",
                       b'fn old() { emit("user_initiated_apply_in_local_session"); }']:
            with self.assertRaisesRegex(ValueError, "retired operation"):
                held_entry(path, source)

    def test_only_model_records_defines_the_transferred_quantities(self):
        prior = departures.parse(structure.source(self.root, record_move.BEFORE))["D-1", "DEL-05-01"]
        files = {path: item for path, item in self.present.items()
                 if path.startswith((RECORDS + "src/", OPERATIONS + "src/"))}
        sources = record_move.committed_sources(self.root, files)
        record_move.ownership(self.root, sources, prior)
        for fields in ("value: f64, unit: String", "x: f64, y: f64, z: f64, unit: String"):
            with self.subTest(fields=fields), self.assertRaisesRegex(ValueError, "Duplicate repeats the record"):
                planted = {**sources, OPERATIONS + "src/trial.rs": f"struct Duplicate {{ {fields} }}".encode()}
                record_move.ownership(self.root, planted, prior)

    def test_history(self):
        paths = {p[len(EARLIER):] for p in self.original if p.startswith(EARLIER)}
        remaining = LEFT | {"Cargo.lock"}
        self.assertEqual(len(paths), 68)
        self.assertEqual({p[len(EARLIER):] for p in self.present if p.startswith(EARLIER)}, remaining)
        changed = changeset.git(self.root, "log", "--full-history", "--diff-merges=separate", "--no-renames",
                                "--diff-filter=AMT", "--format=%H", f"{lineage.BASELINE}..{self.head}", "--", EARLIER)
        self.assertFalse(changed, "the original tree was edited in place")
        move, = {self.moved(path) for path in paths - VALIDATOR - remaining}
        transferred = tree(self.root, move)
        removed = departures.parse(structure.source(self.root, self.head))[DEPARTURE].state == "closed"
        for file in sorted(paths):
            target = EARLIER + file if file in remaining else OPERATIONS + file
            if file in VALIDATOR:
                self.moved(file)
                self.assertIn(RECORDS + file, transferred)
                continue
            self.assertEqual(transferred[target], self.original[EARLIER + file], file)
            if file in remaining:
                self.assertEqual(self.present[target], self.original[target])
            else:
                self.assertNotIn(EARLIER + file, transferred)
                if target not in LIBRARY or not removed:
                    self.assertIn(target, self.present)

    def test_departure(self):
        move = self.moved("src/library_apply.rs")
        before, after, now = (departures.parse(structure.source(self.root, rev))
                              for rev in (move + "^", move, self.head))
        self.assertTrue(structure.parse(structure.source(self.root, move + "^"))[0]["MOD-09"].planned)
        for revision in (move, self.head):
            self.assertFalse(structure.parse(structure.source(self.root, revision))[0]["MOD-09"].planned)
        self.assertEqual(before[DEPARTURE].state, "planned")
        self.assertEqual(after[DEPARTURE].whole, LIBRARY)
        self.assertEqual(after[DEPARTURE].paths, LIBRARY)
        files = set(tree(self.root, move))
        old, live = {DEPARTURE: before[DEPARTURE]}, {DEPARTURE: after[DEPARTURE]}
        departures.check(old, live, files)
        closed = {DEPARTURE: replace(after[DEPARTURE], state="closed", paths=frozenset())}
        with self.assertRaisesRegex(ValueError, "surviving paths"):
            departures.check(live, closed, files)
        for missing in [{path} for path in LIBRARY] + [LIBRARY]:
            with self.assertRaisesRegex(ValueError, "missing paths"):
                departures.check(live, live, files - missing)
        expected = replace(after[DEPARTURE], paths=LIBRARY | LIBRARY_INPUTS | {LIBRARY_MODULE[0]},
                           shared=frozenset({LIBRARY_MODULE}))
        current = {DEPARTURE: now[DEPARTURE]}
        present = set(self.present)

        def read(file):
            return blob(self.root, self.head, file)

        if now[DEPARTURE].state == "live":
            self.assertEqual(now[DEPARTURE], expected)
            departures.check(live, current, present, read=read)
            for path in expected.paths:
                with self.assertRaisesRegex(ValueError, "missing paths"):
                    departures.check(current, current, present - {path}, read=read)
            with self.assertRaisesRegex(ValueError, "missing item:library_apply"):
                departures.check(current, current, present, read=lambda _: b"")
            with self.assertRaisesRegex(ValueError, "surviving paths"):
                departures.check(current, live, present, read=read)
            with self.assertRaisesRegex(ValueError, "surviving item:library_apply"):
                departures.check(current, closed, present - expected.whole, read=read)
        else:
            self.assertEqual(now[DEPARTURE].state, "closed")
        departures.check({DEPARTURE: expected}, current, present, read=read)

    def test_actual_files(self):
        files = {path: entry[2] for path, entry in self.present.items() if path.startswith(OPERATIONS)}
        sources = changeset._blobs(self.root, set(files.values()))
        for path, sha in files.items():
            detached(path, sources[sha], *self.excluded)
        catalog = OPERATIONS + "tests/fixtures/earlier-arguments.json"
        self.assertEqual(json.loads(blob(self.root, self.head, catalog)),
                         catalog_inputs(blob(self.root, lineage.BASELINE, CATALOG)))

    def test_planted_copies(self):
        path = OPERATIONS + "tests/support/deeper/unused.rs"
        for file in LEFT:
            data = blob(self.root, lineage.BASELINE, EARLIER + file)
            with self.assertRaisesRegex(ValueError, "excluded name|copy of"):
                detached(path, data, *self.excluded)
        for name in self.excluded[0]:
            with self.assertRaisesRegex(ValueError, "excluded name"):
                detached(path, f"pub use x::r#{name} as obsolete;".encode(), *self.excluded)
        data = blob(self.root, lineage.BASELINE, EARLIER + "src/model_checks.rs")
        name, node = next((n, fn) for n, fn in functions(hygiene.parse_source(path, data).root_node)
                          if n == "model_checks_owned")
        with self.assertRaisesRegex(ValueError, "copy of"):
            detached(path, node.text.replace(name.encode(), b"renamed", 1), *self.excluded)

    def test_absent_readers_and_audit_constants(self):
        path = OPERATIONS + "src/nested/omitted.rs"
        exports = blob(self.root, lineage.BASELINE, EARLIER + "src/lib.rs").splitlines()[37:42]
        names = [word for word in b" ".join(exports).replace(b",", b" ").split()
                 if word.startswith(b"MODEL_CHECKS_")]
        self.assertEqual(len(names), 5)
        for name in names:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "excluded name"):
                detached(path, b"pub const " + name + b": usize = 0;", *self.excluded)
        for module in ("retained_precision", "reader_verdict", "semantic_contract"):
            for code in (
                f"fn show() {{ open_pipe_stress_product_physics::result_export::{module}::read(); }}",
                f"pub use open_pipe_stress_product_physics::result_export::{{{module} as read}};",
            ):
                with self.subTest(code=code), self.assertRaisesRegex(ValueError, "excluded name"):
                    detached(path, code.encode(), *self.excluded)
        detached(path, b'const TAG: &str = "reader_verdict";', *self.excluded)

    def test_transfer_does_not_claim_extension_examples(self):
        path = OPERATIONS + selection.DECLARATION
        checks = selection.parse(path, blob(self.root, self.head, path).decode())
        transfer, = [c for c in checks if "product.checks.operation_transfer" in c.argv]
        for path in ["product/app/index.ts", "product/window/other/commands.js", "product/crates/new/tests/map.rs",
                     "product/extra/catalog.yaml", "product/checks/operation_examples.py"]:
            self.assertTrue(transfer.matches(path), path)
        output = StringIO()
        with redirect_stdout(output):
            selection.report(selection.Plan(set(), (transfer,), False, ()), [transfer])
        self.assertIn("No check yet for extension examples (extensions)", output.getvalue())

    def test_build_graph(self):
        directory = self.root / OPERATIONS
        data = workspace.query(self.root / "product", "cargo", "metadata", "--locked", "--all-features",
                               "--format-version=1")
        graph(data, directory)
        sample = {"packages": [{"name": name, "id": name, "manifest_path": str(directory / path / "Cargo.toml")}
                                for name, path in [("operations", "."), ("library", "lib"),
                                                   ("open_pipe_stress_report_standing", "other")]],
                  "resolve": {"nodes": [{"id": "operations", "dependencies": ["library"]},
                                        {"id": "library", "dependencies": ["open_pipe_stress_report_standing"]},
                                        {"id": "open_pipe_stress_report_standing", "dependencies": []}]}}
        with self.assertRaisesRegex(ValueError, "report standing reachable"):
            graph(sample, directory)
