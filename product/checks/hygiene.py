"""Check changed source and report review-sensitive directives without printing source text."""
from __future__ import annotations

import argparse
import ast
from collections.abc import Iterable, Iterator
from dataclasses import asdict, dataclass
from difflib import SequenceMatcher
from functools import cache
from io import StringIO
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tempfile
import tomllib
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


class _SourceError(ValueError):
    def __init__(self, path: str):
        self.path = path
        super().__init__(f"cannot analyze source at {path!r}")


_LANGUAGES = {
    ".py": "python", ".pyi": "python", ".rs": "rust",
    ".ts": "typescript", ".tsx": "tsx", ".mts": "typescript", ".cts": "typescript",
    ".js": "javascript", ".jsx": "javascript", ".mjs": "javascript", ".cjs": "javascript",
}
SOURCE_SUFFIXES = frozenset(_LANGUAGES)
_MARKER = re.compile(r"\b(?:TODO|FIXME|HACK|XXX|WORKAROUND|DEPRECATED)\b", re.I)
_GRAFFITI = re.compile(
    r"\b(?:DEL-\d+-\d+|SOW-\d+|(?:PR|pull[ -]request)\s*[-(]?\s*#?\s*\d+|"
    r"(?:review[ -]round|round[ -]of[ -]review|review[ -]pass)[ -]*#?\d+|"
    r"(?:first|second|third|round[ -]?\d+)\s+(?:round\s+(?:of\s+)?)?review|"
    r"(?:in|during|from) (?:this|the|our|last|previous) (?:session|turn|review)|"
    r"(?:review|round|session)[- ](?:r?\d+|one|two|three)\b|"
    r"(?:agent|reviewer)\s*\d+|(?:claude|codex|gemini|the agent|I|we) "
    r"(?:changed|added|removed|fixed|updated|wrote|implemented|reviewed)\b)|"
    r"(?<!\w)#\d+\b|/pull/\d+\b", re.I)
_WARRANT = re.compile(
    r"Warrant:\s+(?:(?:DEL-\d+-\d+\s+)?(?:AC|REQ|VER|OBJ|SOW|CON|IF)-\d+|Defect)[: ]\s*(\w.+)"
)
_REASON = re.compile(r"[^\W\d_]{2,}", re.UNICODE)
_DIRECTIVE = re.compile(
    r"(?<![\w-])(?:noqa|(?:type|pyright|mypy)\s*:\s*ignore|"
    r"mypy\s*:\s*(?:disable-error-code|ignore-errors)|pyright\s*:\s*report\w+\s*=\s*(?:false|none)|"
    r"(?:ruff|flake8)\s*:\s*noqa|pylint\s*:\s*(?:disable|skip-file)|"
    r"pragma\s*:\s*no\s*(?:cover|branch)|(?:fmt|yapf|isort)\s*:\s*(?:off|skip(?:_file)?|disable)|"
    r"no[- ]?cover|nosec|nosonar|noinspection|istanbul\s+ignore|[vc]8\s+ignore|"
    r"node:coverage\s+(?:disable|ignore)|"
    r"eslint\s+[^\n]*?:\s*['\"]?(?:off|0)\b|"
    r"eslint-disable(?:-next-line|-line)?|@ts-(?:ignore|expect-error|nocheck)|"
    r"prettier-ignore|biome-ignore|deno-lint-ignore|tslint:disable|\$FlowFixMe)\b", re.I)
_PY_SKIP = {"skip", "skipTest", "skipif", "skipIf", "skipUnless", "SkipTest",
            "importorskip", "xfail", "__unittest_skip__", "expectedFailure"}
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
    return (_reason(reason) and not _has_code(language, reason)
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


def parse_source(path: str, data: bytes):
    """Parse native source, preserving byte ranges into the original blob on retry."""
    language = _LANGUAGES[Path(path).suffix.lower()]
    parser = _parser(language)
    tree = parser.parse(data)
    while tree.root_node.has_error:
        retry = bytearray(data)
        for node in _walk(tree.root_node):
            if language == "rust":
                if node.type == "identifier" and node.text == b"raw" and data[node.end_byte:node.end_byte + 3] == b"::<":
                    retry[node.start_byte:node.end_byte] = b"r_w"
                if (node.is_error and node.parent and node.parent.type == "parameters"
                        and node.parent.parent.type == "function_type"
                        and re.fullmatch(rb"&\s*mut\s+_", node.text)):
                    retry[node.end_byte - 1] = ord("T")
            elif language in {"typescript", "tsx"}:
                _typescript_retry(node, data, retry)
        if retry == data:
            raise ValueError("source parse failed")
        data = bytes(retry)
        tree = parser.parse(data)
    return tree


def _typescript_retry(node, data: bytes, retry: bytearray) -> None:
    if node.is_error and node.parent:
        context = node.parent.type
        if context == "jsx_element" and re.fullmatch(rb"&[ \t]+[\w \t]+", node.text):
            retry[node.start_byte] = ord(" ")
        if (context, node.text) in {("binary_expression", b"unique."), ("tuple_type", b"symbol:")}:
            retry[node.start_byte] = ord("_")
    if node.type != "call_expression" or node.has_error:
        return
    function = node.child_by_field_name("function")
    args = node.child_by_field_name("arguments")
    if not (function and function.type == "import" and args and args.named_child_count == 1
            and args.named_children[0].type == "string" and node.named_child_count == 2):
        return
    prefix = node.prev_sibling
    if prefix and prefix.type == "typeof" and re.compile(rb"\s*>").match(data, node.end_byte):
        retry[prefix.start_byte:prefix.end_byte] = b"      "
        retry[function.start_byte:function.end_byte] = b"      "
    elif node.parent.type == "member_expression" and node.parent.parent.type in {
        "type_alias_declaration", "subscript_expression"
    } and b"\n" not in node.text:
        retry[node.start_byte:node.end_byte] = b"M".ljust(len(node.text))


def _has_code(language: str, text: str) -> bool:
    if _is_code(language, text):
        return True
    start = 0
    depth = 0
    for match in re.finditer(r"[(){}\[\]]|(?<=;)\s+|(?:\.|:|,|//|#| [-–—])\s+", text):
        token = match[0]
        if token in ("(", "{", "["):
            if not depth and token == "(" and match.start() and text[match.start() - 1].isspace():
                if text.endswith(")") and _is_code(language, text[match.end():-1]):
                    return True
            depth += 1
        elif token in (")", "}", "]"):
            depth = max(0, depth - 1)
            if not depth and token == "}" and _is_code(language, text[start:match.end()]):
                return True
        elif depth == 0:
            part = text[start:match.start()]
            if part and _is_code(language, part):
                return True
            start = match.end()
    return bool(start and text[start:] and _is_code(language, text[start:]))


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
            "if_expression", "while_expression", "for_expression", "loop_expression", "match_expression",
            "call_expression", "macro_invocation", "assignment_expression",
            "update_expression", "return_expression", "augmented_assignment_expression",
        }:
            return True
    return False


class _File:
    def __init__(self, path: str, language: str, added: frozenset[int]):
        self.path = path
        self.language = language
        self.check_file = (path.startswith(("product/checks/", "tools/ci/", "tools/software_workflow/",
                                            "tools/validation/", ".github/"))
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
        shebang = header and first == 1 and raw.startswith("!")
        lines = [s.strip() for s in raw.split("\n")]
        if block:
            lines = [s.removeprefix("*").strip() for s in lines]
        documented = doc and any(lines)
        for number, text in enumerate(lines, first):
            if number not in self.added:
                continue
            if _MARKER.search(text) or re.match(r"(?:Why:\s+)?work[ -]around\b", text, re.I):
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
            if header and self.language == "javascript" and text == "@ts-check":
                continue
            if header and self.language in {"typescript", "tsx"} and re.fullmatch(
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
            if _has_code(self.language, body):
                self.flag(number, "dead-code")
            if documented or (warrant and _reason(body)):
                continue
            if not (explanation and (explanation[1] == "Why" or self.language == "rust")
                    and len(lines) == 1 and len(text) <= 120 and _reason(body)):
                self.flag(number, "comment")

    def python(self, source: str) -> None:
        tree = ast.parse(source)
        aliases = set(_PY_SKIP)
        controls = {}
        docs = {}
        for node in ast.walk(tree):
            if isinstance(node, (ast.Module, ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                if ast.get_docstring(node, clean=False) is not None:
                    value = node.body[0].value
                    public = isinstance(node, ast.Module) or not node.name.startswith("_")
                    for row in range(value.lineno, value.end_lineno + 1):
                        docs[row] = (value, public)
            if isinstance(node, ast.ImportFrom) and node.module in {"pytest", "unittest"}:
                aliases.update(a.asname for a in node.names if a.name in _PY_SKIP and a.asname)
            if isinstance(node, ast.Call):
                controls[node.func] = node
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                controls.update((d, d) for d in node.decorator_list)
        for node in ast.walk(tree):
            if ((isinstance(node, ast.Attribute) and node.attr in _PY_SKIP)
                    or (isinstance(node, ast.Name) and node.id in aliases
                        and (node.id in {"__unittest_skip__", "SkipTest"} or node in controls))):
                end = controls.get(node, node).end_lineno
                edited = self.added.intersection(range(node.end_lineno, end + 1))
                if edited:
                    self.refer(min(edited), "skip")
            if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute):
                name = getattr(node.func.value, "id", None)
                if name in {"collect_ignore", "collect_ignore_glob"} and node.func.attr in {"append", "extend", "insert"}:
                    edited = self.added.intersection(range(node.lineno, node.end_lineno + 1))
                    if edited:
                        self.refer(min(edited), "skip")
            if isinstance(node, (ast.Assign, ast.AnnAssign, ast.AugAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                for target in targets:
                    name = getattr(target, "id", getattr(target, "attr", None))
                    if name in {"collect_ignore", "collect_ignore_glob"} or (
                        name == "__test__" and isinstance(node.value, ast.Constant) and node.value.value is False
                    ):
                        edited = self.added.intersection(range(node.lineno, node.end_lineno + 1))
                        if edited:
                            self.refer(min(edited), "skip")
            if (isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)
                    and isinstance(node.value.value, str) and node.value.lineno not in docs):
                segment = ast.get_source_segment(source, node.value)
                for token in tokenize.generate_tokens(StringIO("(" + segment + ")").readline):
                    if token.type != tokenize.STRING:
                        continue
                    first = node.value.lineno + token.start[0] - 1
                    for row, part in enumerate(_python_string(token.string).split("\n"), first):
                        if row in self.added and part.strip() and _has_code("python", part.strip()):
                            self.flag(row, "dead-code")
        for token in tokenize.generate_tokens(StringIO(source).readline):
            row, col = token.start
            if token.type == tokenize.STRING and row in docs:
                value, public = docs[row]
                offset = len(token.line[:col].encode())
                if ((value.lineno, value.col_offset) <= (row, offset)
                        < (value.end_lineno, value.end_col_offset)):
                    self.comment(row, _python_string(token.string), doc=public)
            elif row in self.added:
                if token.type == tokenize.COMMENT:
                    self.comment(row, token.string[1:], header=col == 0)
                elif token.type == tokenize.NAME and _MARKER.fullmatch(token.string):
                    self.flag(row, "marker")

    def native(self, source: str, old: bytes | None) -> None:
        tree = parse_source(self.path, source.encode())
        rust = self.language == "rust"
        if rust:
            for block in _examples(tree.root_node):
                self.example_controls(block)
        previous = None
        options = {} if rust else _js_options(tree.root_node)
        first_code = next((n.start_byte for n in tree.root_node.named_children
                           if n.type not in {"comment", "hash_bang_line"}), len(tree.root_node.text))
        for node in _walk(tree.root_node):
            line = node.start_point.row + 1
            kind = node.type
            if kind in {"line_comment", "block_comment", "comment", "html_comment"}:
                raw = _text(node)
                block = raw.startswith("/*")
                if rust:
                    doc = node.child_by_field_name("doc")
                    if doc is not None:
                        public = _rust_documented(node)
                        if public and not block and not doc.text.strip() and _paragraph_break(node):
                            continue
                        self.comment(line, _text(doc).removesuffix("\n"), doc=public, block=block)
                        continue
                public = raw.startswith("/**") and not rust and _js_documented(node.next_named_sibling)
                body = raw[2:-2] if block else raw[2:].removesuffix("\n")
                if kind == "html_comment":
                    body = raw[4:] if raw.startswith("<!--") else raw[3:]
                self.comment(line, body, doc=public, block=block, header=node.start_byte < first_code and not block)
            elif rust and _attribute(node):
                last = node.end_point.row + 1
                touched = self.added.intersection(range(line, last + 1))
                if not touched:
                    if old is None:
                        continue
                    if previous is None:
                        previous = _unchanged_attributes(old, source)
                    if (tuple(node.start_point), node.text) in previous:
                        continue
                self.attribute(node, min(touched, default=line), node.parent)
            elif line in self.added:
                if kind in {"identifier", "property_identifier", "type_identifier", "field_identifier",
                            "shorthand_property_identifier", "shorthand_property_identifier_pattern",
                            "private_property_identifier"}:
                    name = _text(node).removeprefix("#")
                    if _MARKER.fullmatch(name.removeprefix("r#")):
                        self.flag(line, "marker")
            if not rust:
                for row in _js_skip_lines(node, options, self.added):
                    if row in self.added:
                        self.refer(row, "skip")

    def example_controls(self, block) -> None:
        if not self.added.intersection(range(block.opening, block.opening + len(block.body) + 1)):
            return
        if block.opening in self.added and re.search(r"\b(?:ignore|no_run)\b", block.mode):
            self.refer(block.opening, "skip")
        snippet = "\n".join(block.body)
        if not any(symbol in snippet for symbol in ("#", "//", "/*")):
            return
        tree = _parser("rust").parse(("\n" * block.opening + snippet).encode())
        for node in _walk(tree.root_node):
            if _attribute(node):
                edited = self.added.intersection(range(node.start_point.row + 1, node.end_point.row + 2))
                if edited:
                    self.attribute(node, min(edited), node.parent)
            if node.type in {"line_comment", "block_comment"}:
                block_comment = node.type == "block_comment"
                body = _text(node)[2:-2] if block_comment else _text(node)[2:].removesuffix("\n")
                self.comment(node.start_point.row + 1, body, block=block_comment)

    def attribute(self, node, line: int, owner) -> None:
        for item, name, args in _rust_attributes(node):
            if name == "ignore":
                self.refer(max(line, item.start_point.row + 1), "skip")
            if name == "doc" and args and args.type in {"string_literal", "raw_string_literal"}:
                self.comment(args.start_point.row + 1, _rust_string(args), doc=_rust_documented(owner))
            coverage_off = name == "coverage" and args and any(
                n.text == b"off" for n in args.named_children)
            if (coverage_off or name in {"allow", "expect", "rustfmt::skip", "no_coverage"}
                    or name.startswith("rustfmt::skip::")):
                location = max(line, item.start_point.row + 1)
                self.refer(location, "suppression")
                if name not in {"allow", "expect"} or not args or args.type != "token_tree" or not _rust_reason(args):
                    self.flag(location, "suppression")


@dataclass(frozen=True)
class _Example:
    opening: int
    mode: str
    body: tuple[str, ...]
    closed: bool
    target: object


def _examples(root) -> Iterator[_Example]:
    opened = None
    for node in _walk(root):
        if node.type != "line_comment" or not node.child_by_field_name("outer"):
            continue
        line = node.start_point.row + 1
        text = _text(node.child_by_field_name("doc")).removesuffix("\n").removeprefix(" ")
        fence = re.fullmatch(r"(`{3,}|~{3,})(.*)", text)
        if opened and line != opened + len(body) + 1:
            yield _Example(opened, mode, tuple(body), False, None)
            opened = None
        if not opened:
            if fence:
                opened, delimiter, mode, body = line, fence[1], fence[2].strip(), []
        elif fence and fence[1] == delimiter and not fence[2].strip():
            target = node.next_named_sibling
            while target and target.type in {"line_comment", "attribute_item"}:
                target = target.next_named_sibling
            yield _Example(opened, mode, tuple(body), delimiter == "```", target)
            opened = None
        else:
            body.append(text)
    if opened:
        yield _Example(opened, mode, tuple(body), False, None)


def _attributes(item):
    previous = item.prev_named_sibling
    while previous and previous.type in {"attribute_item", "line_comment", "block_comment"}:
        if previous.type == "attribute_item":
            yield _text(previous)
        previous = previous.prev_named_sibling


def _unconditional(item) -> bool:
    return not any(re.search(r"\b(?:cfg|cfg_attr|doc)\b", attr) for attr in _attributes(item))


def _api_name(target):
    if not target or not _unconditional(target) or not _public(target):
        return None
    name = target.child_by_field_name("name")
    if name is None:
        return None
    if target.parent.type == "source_file":
        return _text(name)
    owner = target.parent.parent
    if owner.type != "impl_item" or owner.parent.type != "source_file" or not _unconditional(owner):
        return None
    receiver = owner.child_by_field_name("type")
    if receiver and receiver.type == "type_identifier":
        for item in owner.parent.named_children:
            if (item.type in {"struct_item", "enum_item", "union_item"} and _public(item)
                    and _unconditional(item) and item.child_by_field_name("name").text == receiver.text):
                return f"{_text(receiver)}::{_text(name)}"
    return None


def _public(item):
    return any(c.type == "visibility_modifier" and c.text == b"pub" for c in item.named_children)


def _reachable(files, entry: str):
    remaining = [(PurePosixPath(entry), "")]
    visited = set()
    while remaining:
        path, prefix = remaining.pop()
        if path in visited or str(path) not in files:
            continue
        visited.add(path)
        tree = parse_source(str(path), files[str(path)]).root_node
        if any(n.type == "inner_attribute_item" and re.search(r"\b(?:cfg|cfg_attr|doc)\b", _text(n))
               for n in tree.named_children):
            continue
        yield str(path), prefix, tree
        for node in tree.named_children:
            if (node.type != "mod_item" or not _public(node) or not _unconditional(node)
                    or node.child_by_field_name("body")):
                continue
            name = _text(node.child_by_field_name("name"))
            override = [a for a in _attributes(node) if re.search(r"\bpath\b", a)]
            if override:
                match = re.fullmatch(r'#\[path\s*=\s*"([\w./-]+)"\]', override[0])
                if match and len(override) == 1:
                    remaining.append((path.parent / match[1], prefix + name + "::"))
            else:
                for child in (name + ".rs", name + "/mod.rs"):
                    remaining.append((path.parent / child, prefix + name + "::"))
                    if path.name not in {"lib.rs", "mod.rs"}:
                        remaining.append((path.with_suffix("") / child, prefix + name + "::"))


def _listed(files, entry, name, edition, package):
    with tempfile.TemporaryDirectory() as temporary:
        stage = Path(temporary)
        home = stage / "home"
        home.mkdir()
        source = stage / "source"
        for path, data in files.items():
            destination = source / path
            if not destination.is_relative_to(source) or ".." in destination.parts:
                raise ValueError("invalid committed crate path")
            destination.parent.mkdir(parents=True, exist_ok=True)
            with destination.open("xb") as stream:
                stream.write(data)
        tool = subprocess.run(["rustup", "which", "--toolchain", "1.97.1", "rustdoc"],
                              cwd=stage, capture_output=True, check=True, timeout=20,
                              env=dict(os.environ, RUSTUP_AUTO_INSTALL="0")).stdout.decode().strip()
        if not Path(tool).is_absolute():
            raise ValueError("missing pinned rustdoc")
        env = {"HOME": str(home), "PATH": "/usr/bin:/bin", "CARGO_HOME": str(home),
               "CARGO_NET_OFFLINE": "true", "CARGO_MANIFEST_DIR": str(source),
               "CARGO_PKG_NAME": package["name"], "CARGO_PKG_VERSION": package["version"]}

        def listing(*flags):
            result = subprocess.run([tool, "--edition", edition, "--test", "--crate-name", name,
                                     entry, "--test-args=--list", *flags], cwd=source, env=env,
                                    capture_output=True, check=True, timeout=60)
            return set(result.stdout.decode().splitlines())

        return listing() - listing("--test-args=--ignored")


def _active_examples(files, workspace):
    manifest = tomllib.loads(files["Cargo.toml"].decode())
    package = manifest.get("package", {}).copy()
    library = manifest.get("lib", {})
    kinds = library.get("crate-type", library.get("crate_type", ["lib"]))
    if (not package or library.get("doctest", True) is not True or library.get("proc-macro")
            or library.get("proc_macro") or manifest.get("target")
            or not isinstance(kinds, list) or not {"lib", "rlib"}.intersection(kinds)
            or ("lib" not in manifest and not package.get("autolib", True))
            or package.get("build", "build.rs" in files)
            or manifest.get("dependencies") or manifest.get("build-dependencies") or manifest.get("dev-dependencies")
            or manifest.get("features", {}).get("default")):
        return
    for key in ("edition", "version"):
        if package.get(key) == {"workspace": True}:
            package[key] = workspace.get("package", {}).get(key)
    entry = library.get("path", "src/lib.rs")
    name = library.get("name", package["name"].replace("-", "_"))
    if (entry not in files or entry.startswith("-") or not re.fullmatch(r"\w+", name)
            or not isinstance(package.get("version"), str)):
        return
    listed = None
    for path, prefix, tree in _reachable(files, entry):
        for block in _examples(tree):
            if not block.closed or block.mode not in {"", "rust", "compile_fail", "rust,compile_fail"}:
                continue
            item = _api_name(block.target)
            if not item or not block.body:
                continue
            snippet = _parser("rust").parse("\n".join(block.body).encode()).root_node
            if snippet.has_error or any(n.type in {"attribute_item", "inner_attribute_item",
                                                   "line_comment", "block_comment"} for n in _walk(snippet)):
                continue
            if listed is None:
                listed = _listed(files, entry, name, package.get("edition", "2015"), package)
            if f"{path} - {prefix}{item} (line {block.opening}): test" in listed:
                for line, text in enumerate(block.body, block.opening + 1):
                    if _has_code("rust", text.strip()):
                        yield path, line


def _doc_inputs(root, revision, crates):
    raw = changeset.git(root, "ls-tree", "-rz", "--full-tree", revision, "--", "product/")
    paths = {}
    for record in raw.split(b"\0")[:-1]:
        info, path = record.decode().split("\t", 1)
        mode, _, oid = info.split()
        if mode not in {"100644", "100755"}:
            continue
        if path == "product/Cargo.toml" or (path.startswith(("product/crates/", "product/app/"))
                                           and (not crates or _crate(path) in crates)):
            paths[path] = oid
    if "product/Cargo.toml" not in paths:
        return {}, set()
    data = changeset._blobs(root, set(paths.values()))
    workspace = tomllib.loads(data[paths["product/Cargo.toml"]].decode()).get("workspace", {})
    sources = {p: data[oid] for p, oid in paths.items() if p.endswith(".rs")}
    active = set()
    for crate in {_crate(p) for p, raw in sources.items() if b"///" in raw and b"```" in raw}:
        member = PurePosixPath(crate).relative_to("product")
        if (not any(member.full_match(pattern) for pattern in workspace.get("members", ()))
                or any(member.full_match(pattern) for pattern in workspace.get("exclude", ()))):
            continue
        files = {p[len(crate) + 1:]: data[oid] for p, oid in paths.items() if p.startswith(crate + "/")}
        if "Cargo.toml" not in files:
            continue
        for path, line in _active_examples(files, workspace):
            active.add(Finding(f"{crate}/{path}", line, "dead-code"))
    return sources, active


def _crate(path):
    parts = path.split("/")
    return "/".join(parts[:3] if path.startswith("product/crates/") else parts[:2])


def _with_doctests(root, base, head, changes, report):
    paths = {p for c in changes for p in (c.path, c.old_path) if p}
    crates = {_crate(p) for p in paths if p.startswith(("product/crates/", "product/app/"))
              and (p.endswith(".rs") or p.endswith("/Cargo.toml"))}
    if "product/Cargo.toml" in paths:
        crates.clear()
    elif not crates:
        return report
    before, previous = _doc_inputs(root, base, crates)
    after, active = _doc_inputs(root, head, crates)
    findings = set(report.findings)
    for path in {f.path for f in previous} & after.keys():
        old = before[path].split(b"\n")
        new = after[path].split(b"\n")
        if old == new:
            findings.update(f for f in previous if f.path == path)
            continue
        for a, b, count in SequenceMatcher(None, old, new).get_matching_blocks():
            for item in previous:
                if item.path == path and a < item.line <= a + count:
                    findings.add(Finding(path, b + item.line - a, "dead-code"))
    failures = findings - active
    changed = {c.path for c in changes if c.added or (c.old and c.old != c.new)}
    rechecked = {f.path for f in failures - set(report.findings)} - changed
    return Report(report.checked + len(rechecked), tuple(sorted(failures)), report.review)


def _python_string(text: str) -> str:
    match = re.match(r"""([rRuU]?)('{3}|"{3}|'|")""", text)
    body = text[match.end():-len(match[2])]
    return body if match[1].lower() == "r" else _physical_text(body)


def _physical_text(text: str) -> str:
    return re.sub(r"\\(?:\\|[nrt])", " ", text)


def _js_documented(target) -> bool:
    if not target:
        return False
    if target.type == "export_statement":
        return target.child_by_field_name("declaration") is not None
    if target.type not in {"method_definition", "method_signature", "abstract_method_signature", "property_signature",
                           "public_field_definition", "field_definition"}:
        return False
    if any(n.type == "private_property_identifier" or n.text in {b"private", b"protected"}
           for n in target.named_children):
        return False
    owner = target.parent.parent
    return owner.parent is not None and owner.parent.type == "export_statement"


def _js_options(root) -> dict[bytes, set[int]]:
    names = {}
    for node in _walk(root):
        if node.type == "call_expression":
            function = node.child_by_field_name("function")
            args = node.child_by_field_name("arguments")
            if function and args and function.text in {b"test", b"it", b"describe", b"suite"}:
                for arg in args.named_children:
                    if arg.type == "identifier":
                        names.setdefault(arg.text, set()).add(arg.start_point.row + 1)
    return names


def _js_skip_lines(node, options: dict[bytes, set[int]], added: frozenset[int]) -> Iterator[int]:
    if node.type not in {"identifier", "property_identifier", "string", "shorthand_property_identifier"}:
        return
    name = _text(node).strip("'\"")
    if name not in {"skip", "skipIf", "runIf", "todo", "only", "xit", "xtest", "xdescribe", "fit", "fdescribe"}:
        return
    line = node.start_point.row + 1
    parent = node.parent
    if parent.type == "computed_property_name":
        node, parent = parent, parent.parent
    if parent.type == "pair":
        if parent.child_by_field_name("key") != node:
            return
        parent = parent.parent
    if parent.type == "object":
        parent = parent.parent
        if parent.type == "variable_declarator":
            uses = options.get(parent.child_by_field_name("name").text)
            if uses:
                if line in added:
                    yield line
                else:
                    yield from uses
            return
        if parent.type != "arguments":
            return
        parent = parent.parent
    while parent and parent.type in {"member_expression", "subscript_expression"}:
        parent = parent.parent
    if parent is not None and parent.type == "call_expression":
        yield line


def _text(node) -> str:
    return node.text.decode("utf-8")


def _walk(root) -> Iterator:
    stack = [root]
    while stack:
        node = stack.pop()
        yield node
        stack.extend(reversed(node.named_children))


def _previous_token(node):
    prev = node.prev_sibling
    while prev and prev.type in {"line_comment", "block_comment"}:
        prev = prev.prev_sibling
    return prev


def _attribute(node) -> bool:
    if node.type == "attribute":
        return True
    if node.type != "token_tree" or node.children[0].type != "[":
        return False
    prev = _previous_token(node)
    if prev and prev.type == "!":
        prev = _previous_token(prev)
    return prev is not None and prev.type == "#"


def _rust_attributes(node, *, conditional: bool = False) -> Iterator:
    tokens = node.children if node.type == "attribute" else node.children[1:-1]
    parts = [[]]
    for token in tokens:
        if token.type == ",":
            parts.append([])
        elif token.type not in {"line_comment", "block_comment"}:
            parts[-1].append(token)
    if conditional:
        parts = parts[1:]
    for part in parts:
        if not part or part[0].type not in {"identifier", "scoped_identifier"}:
            continue
        name = "::".join(_text(n).removeprefix("r#") for n in _walk(part[0]) if n.type == "identifier")
        for index in range(1, len(part) - 1, 2):
            if part[index].type != "::":
                break
            name += "::" + _text(part[index + 1])
        args = part[-1] if len(part) > 1 else None
        if name == "cfg_attr" and args and args.type == "token_tree":
            yield from _rust_attributes(args, conditional=True)
        else:
            yield part[0], name, args


def _unchanged_attributes(old: bytes, source: str) -> set:
    original = old.removeprefix(b"\xef\xbb\xbf").replace(b"\r\n", b"\n")
    before, after = original.split(b"\n"), source.encode().split(b"\n")
    rows = {}
    for a, b, count in SequenceMatcher(None, before, after, autojunk=False).get_matching_blocks():
        rows.update(zip(range(a, a + count), range(b, b + count)))
    try:
        tree = parse_source("before.rs", original)
    except ValueError:
        tree = _parser("rust").parse(original)
    return {((rows[n.start_point.row], n.start_point.column), n.text)
            for n in _walk(tree.root_node)
            if _attribute(n) and n.start_point.row in rows}


def _paragraph_break(node) -> bool:
    for direction in ("prev_named_sibling", "next_named_sibling"):
        sibling = getattr(node, direction)
        while sibling and sibling.type == "line_comment" and sibling.text[:3] == node.text[:3]:
            doc = sibling.child_by_field_name("doc")
            if not doc:
                return False
            if doc.text.strip():
                break
            sibling = getattr(sibling, direction)
        else:
            return False
    return True


def _rust_documented(node) -> bool:
    if node.type == "inner_attribute_item" or node.child_by_field_name("inner"):
        if node.parent.type == "source_file":
            return True
        if node.parent.type != "declaration_list" or node.parent.parent.type not in {"trait_item", "mod_item"}:
            return False
        target = node.parent.parent
    else:
        target = node.next_named_sibling
        while target and target.type in {"line_comment", "block_comment", "attribute_item"}:
            target = target.next_named_sibling
    if target is None:
        return False
    if target.type == "enum_variant" or (target.parent.parent and target.parent.parent.type == "trait_item"):
        target = target.parent.parent
    while target:
        if not _public(target):
            return False
        target = target.parent
        while target and target.type not in {"mod_item", "struct_item", "union_item"}:
            target = target.parent
    return True


def _rust_string(node) -> str:
    body = _text(node).split('"', 1)[1].rsplit('"', 1)[0]
    return _physical_text(body) if node.type == "string_literal" else body


def _rust_reason(args) -> bool:
    tokens = [n for n in args.children[1:-1] if n.type not in {"line_comment", "block_comment"}]
    if tokens and tokens[-1].type == ",":
        tokens.pop()
    if len(tokens) < 5 or [_text(n) for n in tokens[-4:-1]] != [",", "reason", "="]:
        return False
    reason = tokens[-1]
    if reason.type not in {"string_literal", "raw_string_literal"}:
        return False
    groups = {"warnings", "all", "unused", "nonstandard_style", "future_incompatible",
              "pedantic", "nursery", "restriction", "cargo", "correctness", "complexity",
              "perf", "style", "suspicious"}
    if any(_text(t) in groups or re.fullmatch(r"rust_\d{4}_(?:idioms|compatibility)", _text(t))
           for t in tokens[:-4]):
        return False
    value = _rust_string(reason)
    return (_reason(value) and not _MARKER.search(value) and not _GRAFFITI.search(value)
            and not _has_code("rust", value))


def inspect_changes(changes: Iterable[changeset.Change]) -> Report:
    findings: set[Finding] = set()
    review: set[Finding] = set()
    checked = 0
    for change in changes:
        if not change.path or change.mode == "120000":
            continue
        if change.path.endswith("/Cargo.toml") and change.new:
            for line, raw in enumerate(change.new.splitlines(), 1):
                if line in change.added and re.match(rb"""\s*["']?doctest["']?\s*=\s*false\b""", raw):
                    review.add(Finding(change.path, line, "skip"))
        language = _LANGUAGES.get(Path(change.path).suffix.lower())
        if not language:
            continue
        if change.new is None or b"\x00" in change.new:
            raise _SourceError(change.path)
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
            raise _SourceError(change.path) from exc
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
        result = _with_doctests(root, base, head, changes, inspect_changes(changes))
    except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        failure = {"error": "hygiene unavailable", "kind": type(exc).__name__}
        if isinstance(exc, _SourceError):
            failure["path"] = exc.path
        print(json.dumps(failure))
        return 2
    print(json.dumps({"head": head, "base": base, "lineage": lineage.report(changes), **asdict(result)}, sort_keys=True))
    return int(bool(result.findings))


if __name__ == "__main__":
    sys.exit(main())
