"""Check changed source and report review-sensitive directives without printing source text."""
from __future__ import annotations

import argparse
import ast
from collections import Counter
from collections.abc import Iterable, Iterator
from dataclasses import asdict, dataclass
from functools import cache
from io import StringIO
import json
from pathlib import Path
import re
import subprocess
import sys
import tokenize
import warnings

from . import changeset, lineage


@dataclass(frozen=True, order=True)
class Finding:
    path: str
    line: int
    rule: str


@dataclass(frozen=True)
class Report:
    checked: int
    findings: tuple[Finding, ...]
    review: tuple[Finding, ...]


_LANGUAGES = {
    ".py": "python", ".pyi": "python", ".rs": "rust",
    ".ts": "typescript", ".tsx": "tsx", ".mts": "typescript", ".cts": "typescript",
    ".js": "javascript", ".jsx": "javascript", ".mjs": "javascript", ".cjs": "javascript",
}
_MARKER = re.compile(r"\b(?:TODO|FIXME|HACK|XXX|WORKAROUND|DEPRECATED)\b", re.I)
_GRAFFITI = re.compile(
    r"\b(?:DEL-\d+-\d+|SOW-\d+|PR\s*#?\s*\d+|pull[ -]request\s*#?\s*\d+|"
    r"(?:review[ -]round|round[ -]of[ -]review|review[ -]pass)[ -]*#?\d+|"
    r"(?:first|second|third|round[ -]?\d+)\s+(?:round\s+)?review|"
    r"(?:in|during|from) (?:this|the|our|last|previous) (?:session|turn|review)|"
    r"(?:review|round|session)[- ](?:r?\d+|one|two|three)\b|"
    r"(?:agent|reviewer)\s*\d+|(?:claude|codex|gemini|the agent|I|we) "
    r"(?:changed|added|removed|fixed|updated|wrote|implemented|reviewed)\b)|"
    r"(?<!\w)#\d+\b|/pull/\d+\b", re.I)
_WARRANT = re.compile(
    r"Warrant:\s+(?:(?:DEL-\d+-\d+\s+)?(?:AC|REQ|SOW|CON|IF)-\d+|#\d+)[: ]\s*(\w.+)"
)
_REASON = re.compile(r"[^\W\d_]{2,}", re.UNICODE)
_DIRECTIVE = re.compile(
    r"(?<![\w-])(?:noqa|(?:type|pyright|mypy)\s*:\s*ignore|"
    r"mypy\s*:\s*(?:disable-error-code|ignore-errors)|pyright\s*:\s*report\w+\s*=\s*(?:false|none)|"
    r"(?:ruff|flake8)\s*:\s*noqa|pylint\s*:\s*(?:disable|skip-file)|"
    r"pragma\s*:\s*no\s*(?:cover|branch)|(?:fmt|yapf)\s*:\s*(?:off|skip|disable)|"
    r"no[- ]?cover|nosec|nosonar|noinspection|istanbul\s+ignore|[vc]8\s+ignore|"
    r"eslint\s+[^\n]*?:\s*['\"]?(?:off|0)\b|"
    r"eslint-disable(?:-next-line|-line)?|@ts-(?:ignore|expect-error|nocheck)|"
    r"prettier-ignore|biome-ignore|deno-lint-ignore|tslint:disable|\$FlowFixMe)\b", re.I)
_PY_SKIP = {"skip", "skipTest", "skipif", "skipIf", "skipUnless", "SkipTest",
            "importorskip", "xfail", "__unittest_skip__"}
_PY_RULE = r"[a-zA-Z][\w-]*(?:\.[\w-]+)*"
_JS_RULE = r"@?[\w-]+(?:/[\w-]+)*"
_REASONED = re.compile(
    rf"(?:noqa:\s*[a-z]+\d+(?:\s*,\s*[a-z]+\d+)*|"
    rf"(?:type|pyright):\s*ignore\[{_PY_RULE}(?:\s*,\s*{_PY_RULE})*\]|"
    rf"pylint:\s*disable(?:-next)?={_PY_RULE}(?:\s*,\s*{_PY_RULE})*)\s+(?:#|--?)\s+(.+)|"
    rf"eslint-disable-(?:next-line|line)\s+{_JS_RULE}(?:\s*,\s*{_JS_RULE})*\s+--\s+(.+)|"
    r"@ts-expect-error\s+TS[0-9]{4,}:\s+(.+)", re.I)


def _reason(text: str) -> bool:
    return len(_REASON.findall(text)) >= 2


def _justified(text: str, language: str) -> bool:
    match = _REASONED.fullmatch(text)
    if not match or len(_DIRECTIVE.findall(text)) != 1:
        return False
    if (language == "python") != bool(match[1]) or language == "rust":
        return False
    reason = match[match.lastindex]
    return (_reason(reason) and not _is_code(language, reason)
            and "all" not in re.findall(r"\w+", text[:-len(reason)].lower()))


@cache
def _parser(language: str):
    from tree_sitter import Language, Parser
    import tree_sitter_javascript
    import tree_sitter_rust
    import tree_sitter_typescript

    grammar = {
        "rust": tree_sitter_rust.language,
        "typescript": tree_sitter_typescript.language_typescript,
        "tsx": tree_sitter_typescript.language_tsx,
        "javascript": tree_sitter_javascript.language,
    }[language]
    return Parser(Language(grammar()))


def _is_code(language: str, text: str) -> bool:
    if language == "python":
        try:
            body = ast.parse(text).body
        except (SyntaxError, ValueError):
            return bool(re.match(r"(?:async\s+)?(?:def|class|if|for|while|with|try|else|except)\b.*:$", text))
        return any(not isinstance(n, ast.Expr) or isinstance(n.value, (ast.Call, ast.NamedExpr, ast.Await))
                   for n in body)
    root = _parser(language).parse(text.encode()).root_node
    if root.has_error:
        return bool(re.match(r"(?:fn|function|if|for|while|class)\b.*\{$", text))
    for n in root.named_children:
        if n.type == "expression_statement":
            n = n.named_children[0] if n.named_children else n
        if n.type.endswith(("_declaration", "_item", "_statement")) or n.type in {
            "call_expression", "macro_invocation", "assignment_expression",
            "update_expression", "return_expression", "augmented_assignment_expression",
        }:
            return True
    return False


class _File:
    def __init__(self, path: str, language: str, added: frozenset[int]):
        self.path = path
        self.language = language
        self.check_file = (path.startswith(("product/checks/", "tools/ci/", "tools/software_workflow/", ".github/"))
                           or Path(path).name == "build.rs")
        self.added = added
        self.findings: set[Finding] = set()
        self.review: set[Finding] = set()

    def flag(self, line: int, rule: str) -> None:
        self.findings.add(Finding(self.path, line, rule))

    def refer(self, line: int, rule: str) -> None:
        self.review.add(Finding(self.path, line, rule))

    def comment(self, first: int, raw: str, *, doc: bool = False, block: bool = False,
                header: bool = False) -> None:
        shebang = header and first == 1 and raw.startswith("#!")
        if block:
            raw = raw[2:-2]
        elif self.language == "python":
            raw = raw if doc else raw.removeprefix("#")
        else:
            raw = raw if doc else raw.removeprefix("//")
        lines = raw.rstrip("\n").split("\n")
        for number, source in enumerate(lines, first):
            if number not in self.added:
                continue
            text = source.strip()
            if block:
                text = text.removeprefix("*").strip()
            if _MARKER.search(text):
                self.flag(number, "marker")
            warrant = _WARRANT.fullmatch(text) if self.check_file else None
            if _GRAFFITI.search(warrant[1] if warrant else text):
                self.flag(number, "graffiti")
            if re.search(r"doctest:\s*.*\+SKIP\b", text):
                self.refer(number, "skip")
            if _DIRECTIVE.search(text):
                self.refer(number, "suppression")
                if len(lines) != 1 or not _justified(text, self.language):
                    self.flag(number, "suppression")
                continue
            if self.language == "javascript" and text == "@ts-check":
                continue
            if self.language in {"typescript", "tsx"} and re.fullmatch(
                r'/\s*<reference (?:types|path|lib)="[^"]+"\s*/>', text
            ):
                continue
            if header and self.language == "python" and (
                (shebang and re.fullmatch(r"!\s*/\S*(?:/env\s+)?python[\d.]*", text))
                or (number <= 2 and re.fullmatch(r"(?:-\*-\s*)?coding[:=]\s*utf-8(?:\s*-\*-)?", text))
            ):
                continue
            explanation = re.fullmatch(r"(Why|SAFETY):\s+(.+)", text)
            body = warrant[1] if warrant else text
            if explanation:
                body = explanation[2]
            if any(_is_code(self.language, part) for part in re.split(r"(?::|;|//|#)\s+", body) if part):
                self.flag(number, "dead-code")
            if (doc and (text or len(lines) > 1)) or (warrant and _reason(body)):
                continue
            if not (explanation and (explanation[1] == "Why" or self.language == "rust")
                    and len(lines) == 1 and len(text) <= 120 and _reason(body)):
                self.flag(number, "comment")

    def python(self, source: str) -> None:
        for token in tokenize.generate_tokens(StringIO(source).readline):
            if token.start[0] not in self.added:
                continue
            if token.type == tokenize.COMMENT:
                self.comment(token.start[0], token.string, header=token.start[1] == 0)
            elif token.type == tokenize.NAME and _MARKER.fullmatch(token.string):
                self.flag(token.start[0], "marker")

        tree = ast.parse(source)
        aliases = set(_PY_SKIP)
        controls = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.ImportFrom) and node.module in {"pytest", "unittest"}:
                aliases.update(a.asname for a in node.names if a.name in _PY_SKIP and a.asname)
            if isinstance(node, ast.Call):
                controls.add(node.func)
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                controls.update(node.decorator_list)
        for node in ast.walk(tree):
            if isinstance(node, (ast.Module, ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                docs = ast.get_docstring(node, clean=False)
                if docs is not None:
                    start = node.body[0].lineno
                    public = isinstance(node, ast.Module) or not node.name.startswith("_")
                    self.comment(start, docs, doc=public)
            if isinstance(node, ast.Attribute) and node.attr in _PY_SKIP:
                if node.end_lineno in self.added:
                    self.refer(node.end_lineno, "skip")
            if isinstance(node, ast.Name) and node.id in aliases and node.lineno in self.added:
                if node.id in {"__unittest_skip__", "SkipTest"} or node in controls:
                    self.refer(node.lineno, "skip")

    def native(self, source: str, old: bytes | None) -> None:
        tree = _parser(self.language).parse(source.encode())
        if tree.root_node.has_error:
            raise ValueError("source parse failed")
        rust = self.language == "rust"
        previous = Counter()
        if rust and old and b"#" in old:
            original = _parser("rust").parse(old.replace(b"\r\n", b"\n"))
            previous.update(n.text for n in _walk(original.root_node) if _attribute(n))
        for node in _walk(tree.root_node):
            line = node.start_point.row + 1
            kind = node.type
            if kind in {"line_comment", "block_comment", "comment"}:
                raw = _text(node)
                block = raw.startswith("/*")
                if rust:
                    doc = node.child_by_field_name("doc")
                    if doc is not None:
                        self.comment(line, _text(doc), doc=_rust_documented(node))
                        continue
                successor = node.next_named_sibling
                public = (raw.startswith("/**") and successor is not None
                          and successor.type in {"export_statement", "method_definition", "method_signature",
                                                 "property_signature", "public_field_definition"})
                self.comment(line, raw, doc=public, block=block)
            elif rust and _attribute(node):
                last = node.end_point.row + 1
                touched = self.added.intersection(range(line, last + 1))
                existed = previous[node.text] > 0
                previous[node.text] -= 1
                if touched or (old is not None and not existed):
                    self.attribute(node, min(touched, default=line))
            elif line in self.added:
                if kind in {"identifier", "property_identifier", "type_identifier", "field_identifier"}:
                    name = _text(node)
                    if _MARKER.fullmatch(name.removeprefix("r#")):
                        self.flag(line, "marker")
                if not rust and _js_skip(node):
                    self.refer(line, "skip")

    def attribute(self, node, line: int) -> None:
        items = node.named_children
        for index, item in enumerate(items):
            if item.type not in {"identifier", "scoped_identifier"}:
                continue
            name = _text(item).removeprefix("r#")
            args = items[index + 1] if index + 1 < len(items) else None
            if name == "cfg_attr" and args and args.type == "token_tree":
                self.attribute(args, line)
            if name == "ignore":
                self.refer(max(line, item.start_point.row + 1), "skip")
            if name == "doc" and args and args.type in {"string_literal", "raw_string_literal"}:
                self.comment(args.start_point.row + 1, _rust_string(args), doc=_rust_documented(node.parent))
            if name in {"allow", "expect", "rustfmt::skip"}:
                location = max(line, item.start_point.row + 1)
                self.refer(location, "suppression")
                if not args or args.type != "token_tree" or not _rust_reason(args):
                    self.flag(location, "suppression")


def _js_skip(node) -> bool:
    if node.type not in {"identifier", "property_identifier", "string", "shorthand_property_identifier"}:
        return False
    name = _text(node).strip("'\"")
    if name not in {"skip", "todo", "only", "xit", "xtest", "xdescribe", "fit", "fdescribe"}:
        return False
    parent = node.parent
    if parent.type == "pair":
        if parent.child_by_field_name("key") != node:
            return False
        parent = parent.parent
    if parent.type == "object":
        parent = parent.parent
        if parent.type != "arguments":
            return False
        parent = parent.parent
    while parent and parent.type in {"member_expression", "subscript_expression"}:
        parent = parent.parent
    return parent is not None and parent.type == "call_expression"


def _text(node) -> str:
    return node.text.decode("utf-8")


def _walk(root) -> Iterator:
    stack = [root]
    while stack:
        node = stack.pop()
        yield node
        stack.extend(reversed(node.named_children))


def _attribute(node) -> bool:
    if node.type == "attribute":
        return True
    if node.type != "token_tree" or node.children[0].type != "[":
        return False
    prev = node.prev_sibling
    if prev and prev.type == "!":
        prev = prev.prev_sibling
    return prev is not None and prev.type == "#"


def _rust_documented(node) -> bool:
    if node.type == "inner_attribute_item" or node.child_by_field_name("inner"):
        return node.parent.type == "source_file" or node.parent.type == "declaration_list"
    target = node.next_named_sibling
    while target and target.type in {"line_comment", "block_comment", "attribute_item"}:
        target = target.next_named_sibling
    if target is None:
        return False
    if target.type == "enum_variant" or (target.parent.parent and target.parent.parent.type == "trait_item"):
        target = target.parent.parent
    return any(child.type == "visibility_modifier" and child.text == b"pub" for child in target.named_children)


def _rust_string(node) -> str:
    return _text(node).split('"', 1)[1].rsplit('"', 1)[0]


def _rust_reason(args) -> bool:
    tokens = [n for n in args.children[1:-1] if n.type not in {"line_comment", "block_comment"}]
    if tokens and tokens[-1].type == ",":
        tokens.pop()
    if len(tokens) < 5 or [_text(n) for n in tokens[-4:-1]] != [",", "reason", "="]:
        return False
    reason = tokens[-1]
    if reason.type not in {"string_literal", "raw_string_literal"}:
        return False
    if any(_text(t) in {"warnings", "all"} for t in tokens[:-4]):
        return False
    value = _rust_string(reason)
    return (_reason(value) and not _MARKER.search(value) and not _GRAFFITI.search(value)
            and not _is_code("rust", value))


def inspect_changes(changes: Iterable[changeset.Change]) -> Report:
    findings: set[Finding] = set()
    review: set[Finding] = set()
    checked = 0
    for change in changes:
        if not change.path:
            continue
        language = _LANGUAGES.get(Path(change.path).suffix.lower())
        if not language:
            continue
        if change.new is None or b"\x00" in change.new:
            raise ValueError("unreadable source")
        if not change.added and not (language == "rust" and change.old and change.new != change.old):
            continue
        file = _File(change.path, language, change.added)
        try:
            source = change.new.decode("utf-8-sig").replace("\r\n", "\n")
            if language == "python":
                with warnings.catch_warnings(record=True):
                    file.python(source)
            else:
                file.native(source, change.old)
        except (SyntaxError, ValueError, ImportError, tokenize.TokenError, UnicodeError, RecursionError) as exc:
            raise ValueError(f"cannot analyze source at {change.path!r}") from exc
        findings.update(file.findings)
        review.update(file.review)
        checked += 1
    return Report(checked, tuple(sorted(findings)), tuple(sorted(review)))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--event", required=True)
    parser.add_argument("--base", default="")
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    try:
        root = Path(__file__).resolve().parents[2]
        base, head = changeset.revisions(root, args.event, args.base, args.head)
        raw = changeset.between(root, base, head)
        changes = lineage.for_source_checks(root, base, head, raw)
        result = inspect_changes(changes)
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        print(json.dumps({"error": "hygiene unavailable", "kind": type(exc).__name__}))
        return 2
    print(json.dumps({"head": head, "base": base, "lineage": lineage.report(changes), **asdict(result)}, sort_keys=True))
    return int(bool(result.findings))


if __name__ == "__main__":
    sys.exit(main())
