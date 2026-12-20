"""Find overlapping work using the same graph and declarations as the change checks."""
from fnmatch import fnmatchcase
from pathlib import Path
import subprocess

from tools.deliverables import cli
from tools.validation.validate_run_record_leaks import sensitive_path

from . import changeset, selection, structure


def names(root, *args):
    raw = changeset.git(root, *args).decode()
    return set(raw.rstrip("\0").split("\0")) if raw else set()


def edits(root):
    if names(root, "ls-files", "-u", "-z"):
        raise ValueError("Resolve the unmerged index before planning.")
    return (names(root, "diff", "--no-ext-diff", "--no-renames", "--name-only", "-z", "HEAD", "--")
            | names(root, "diff", "--cached", "--no-renames", "--name-only", "-z", "HEAD", "--")
            | names(root, "ls-files", "-z", "--others", "--exclude-standard"))


def changed(root, target, ref):
    head = changeset.commit(root, ref)
    bases = changeset.git(root, "merge-base", "--all", target, head).decode().splitlines()
    if len(bases) != 1:
        raise ValueError("No unique merge base for the other branch.")
    return names(root, "diff", "--no-renames", "--no-ext-diff", "--name-only", "-z", bases[0], head, "--")


def units(graph, paths):
    roots = sorted(graph, key=len, reverse=True)
    result = set()
    for path in paths:
        for unit in roots:
            if path.startswith(f"product/{unit}/"):
                result.add(unit)
                break
    return result


def subjects(documents, paths):
    return {key for key, doc in documents.items()
            if any(path.startswith(str(Path(doc["source"]).parent) + "/")
                   or any(fnmatchcase(path, rule) for rule in doc.get("code_paths", []))
                   for path in paths)}


def suppliers(documents, keys):
    found = set()
    queue = list(keys)
    while queue:
        for need in documents[queue.pop()]["needs"]:
            other = need["from"]
            if other in documents and other not in found and need.get("gating", True):
                found.add(other)
                queue.append(other)
    return found


def overlaps(documents, graph, current, other, left, right):
    if current & other:
        return "shared files"
    a, b = units(graph, current), units(graph, other)
    if a & b:
        return "shared build units: " + ", ".join(sorted(a & b))
    downstream_a = selection.dependents(graph, a)
    downstream_b = selection.dependents(graph, b)
    if a & downstream_b or b & downstream_a:
        return "build dependency"
    if downstream_a & downstream_b:
        return "shared consumers"
    if left & right:
        return "shared deliverable paths"
    if suppliers(documents, left) & right or suppliers(documents, right) & left:
        return "deliverable prerequisite"
    if not left or not right:
        return "unmapped work"
    return None


def worktrees(root):
    raw = changeset.git(root, "worktree", "list", "--porcelain", "-z").decode()
    for entry in raw.strip("\0").split("\0\0"):
        record = dict(field.partition(" ")[::2] for field in entry.split("\0"))
        if "bare" in record or "branch" not in record:
            continue
        directory = Path(record["worktree"])
        if directory.resolve() != root:
            yield record["branch"].removeprefix("refs/heads/"), directory


def advice(root, graph, paths, target, checks, tracked, locations, fallback, refs, candidates, scan):
    documents, errors = cli.load(root, root)
    if errors or not documents:
        raise ValueError("Cannot read deliverable needs. Run tools.deliverables check.")
    left = subjects(documents, paths)
    print("Matched deliverables:", *sorted(left) or ["none"])
    if units(graph, paths) and any(path.startswith(("tools/", ".github/", "product/checks/"))
                                   or path in selection.SHARED | {structure.RECORD, "software-workflow.json"}
                                   for path in paths):
        print("Mixed product and shared tooling or structure. Keep them together only when one needs the other.")
    linked = dict(worktrees(root))
    watched = linked.copy() if scan else {}
    for ref in refs:
        watched.setdefault(ref, linked.get(ref))
    for ref, directory in watched.items():
        try:
            other = changed(root, target, ref)
            if directory is not None:
                if changeset.commit(directory, "HEAD") != changeset.commit(root, ref):
                    raise ValueError("Worktree moved")
                other |= edits(directory)
            if not other:
                if ref not in refs:
                    continue
                reason = "no changes against target"
            elif fallback or not paths or selection.select(
                    graph, checks, tracked, other, locations=locations).fallback:
                reason = "broad or unknown impact"
            else:
                reason = overlaps(documents, graph, paths, other, left, subjects(documents, other))
        except (OSError, ValueError, subprocess.CalledProcessError):
            reason = "comparison unavailable"
        print("Against", ref if not sensitive_path(ref) else "<redacted>", "—", reason or "no overlap found")
    if candidates:
        known = names(root, "ls-files", "-z") | paths
    for key in candidates:
        if key not in documents:
            raise ValueError(f"Unknown deliverable {key}")
        doc = documents[key]
        rules = doc.get("code_paths", [])
        potential = {path for path in known if any(fnmatchcase(path, rule) for rule in rules)}
        reason = overlaps(documents, graph, paths, potential, left, {key})
        if fallback or not paths or (not potential and not reason):
            reason = "broad or unknown impact"
        print("Consider", key, "—", reason or "no overlap found")
        print("  Verify prerequisites:", *sorted({n["from"] for n in doc["needs"] if n.get("gating", True)}))
    if watched or candidates:
        print("Overlap is advisory. Confirm outstanding inputs, assignments, holds and shared consumers before starting.")
