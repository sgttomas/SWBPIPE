"""Check the one-line reason attached to each hosted step."""
from __future__ import annotations

from pathlib import Path
import re
import sys

import yaml


LOADER = getattr(yaml, "CBaseLoader", yaml.BaseLoader)
WARRANT = re.compile(
    r"( *)# Warrant: (?:(?:CON|IF)-(?!00)[0-9]{2}|(?:REQ|AC|VER|OBJ|SOW)-(?!000)[0-9]{3}|Defect): (.+)"
)


GENERIC = frozenset("a all an and as be build by check checks ci do ensure every for gate in is it job jobs "
                    "must of on or pass passes passing perform pull request required run runs running should "
                    "step steps test tests that the this to validate validation verify workflow works".split())


def _reason(text):
    words = set(re.findall(r"[a-z]+", text.lower()))
    return len(words) >= 3 and bool(words - GENERIC) and "# Warrant:" not in text


def _fields(node):
    if not isinstance(node, yaml.MappingNode) or not node.value:
        raise ValueError("expected a nonempty mapping")
    fields = {}
    for key, value in node.value:
        if not isinstance(key, yaml.ScalarNode) or key.value in fields or key.value == "<<":
            raise ValueError(f"{key.start_mark.line + 1}: duplicate or ambiguous key")
        if value.start_mark.index < key.end_mark.index and key.value in {"jobs", "runs", "steps", "uses"}:
            raise ValueError(f"{key.start_mark.line + 1}: aliased step source")
        fields[key.value] = value
    return fields


def _steps(document, action):
    if action:
        runs = _fields(document.get("runs"))
        if not isinstance(runs.get("using"), yaml.ScalarNode) or not runs["using"].value:
            raise ValueError("missing action runtime")
        if runs["using"].value != "composite":
            if "steps" in runs:
                raise ValueError("step list outside a composite action")
            return
        jobs = [runs]
    else:
        jobs = []
        for job in _fields(document.get("jobs")).values():
            if job.start_mark.index < document["jobs"].start_mark.index:
                raise ValueError("aliased job")
            jobs.append(_fields(job))
    for job in jobs:
        if "uses" in job:
            if action or "steps" in job or "run" in job:
                raise ValueError("ambiguous reusable job")
            yield job["uses"].start_mark.line, job["uses"], True
            continue
        steps = job.get("steps")
        if not isinstance(steps, yaml.SequenceNode) or steps.flow_style or not steps.value:
            raise ValueError("expected a nonempty block list of steps")
        for step in steps.value:
            if step.start_mark.index < steps.start_mark.index:
                raise ValueError("aliased step")
            fields = _fields(step)
            if ("run" in fields) == ("uses" in fields):
                raise ValueError(f"{step.start_mark.line + 1}: expected exactly one of run and uses")
            if "run" in fields and (not isinstance(fields["run"], yaml.ScalarNode) or not fields["run"].value.strip()):
                raise ValueError(f"{step.start_mark.line + 1}: empty step")
            yield step.start_mark.line, fields.get("uses"), False


def _check_file(path: Path, local: set[Path], action: bool) -> int:
    source = path.read_text(encoding="utf-8")
    if not source.endswith("\n"):
        source += "\n"
    lines = source.splitlines()
    document = _fields(yaml.compose(source, Loader=LOADER))
    # Why: a '#' inside any scalar's span, even on a quoted scalar's final line, is text, not a warrant.
    starts, offset = [], 0
    for line in source.splitlines(keepends=True):
        starts.append(offset)
        offset += len(line)
    warrants = {number: starts[number] + len(line) - len(line.lstrip())
                for number, line in enumerate(lines) if line.lstrip().startswith("# Warrant:")}
    spans = [(token.start_mark.index, token.end_mark.index)
             for token in yaml.scan(source, Loader=LOADER) if isinstance(token, yaml.tokens.ScalarToken)]
    warrants = {number for number, mark in warrants.items()
                if not any(start <= mark < end for start, end in spans)}
    count = 0
    for number, uses, job in _steps(document, action):
        prefix = re.match(r"^( *)(?:uses:|['\"]uses['\"]:)" if job else r"^( *)- +", lines[number])
        previous = number - 1
        match = WARRANT.fullmatch(lines[previous]) if previous in warrants else None
        if not prefix or not match or prefix[1] != match[1] or not _reason(match[2]):
            raise ValueError(f"{number + 1}: missing or invalid warrant")
        warrants.remove(previous)
        count += 1
        if uses is not None:
            if not isinstance(uses, yaml.ScalarNode) or not uses.value:
                raise ValueError(f"{number + 1}: invalid uses")
            if uses.value.startswith("./") and Path(uses.value) not in local:
                raise ValueError(f"{number + 1}: missing local action or workflow {uses.value}")
    if warrants:
        raise ValueError(f"{min(warrants) + 1}: orphaned or duplicate warrant")
    return count


def check(root: Path) -> int:
    github = root / ".github"
    workflows = {p for p in (github / "workflows").glob("*") if p.suffix in {".yml", ".yaml"}}
    if not workflows:
        raise ValueError("no workflows found")
    actions = {p for p in (github / "actions").rglob("*") if p.name in {"action.yml", "action.yaml"}}
    local = {p.parent.relative_to(root) for p in actions}
    if len(local) != len(actions):
        raise ValueError("ambiguous local action manifests")
    local.update(p.relative_to(root) for p in workflows)
    count = 0
    for path in sorted(workflows | actions):
        try:
            if path.resolve() != root.resolve() / path.relative_to(root) or not path.is_file():
                raise ValueError("expected a regular file")
            count += _check_file(path, local, path in actions)
        except (ValueError, yaml.YAMLError, OSError) as error:
            raise ValueError(f"{path.relative_to(root)}:{error}") from error
    return count


def main() -> int:
    try:
        count = check(Path.cwd())
    except ValueError as error:
        print(f"Step warrants: {error}", file=sys.stderr)
        return 1
    print(f"Step warrants: {count} checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
