"""Identify the side by history and the inputs by original bytes."""

import json
from dataclasses import dataclass
from hashlib import sha1, sha256
from pathlib import Path

from product.checks.changeset import git
from product.reference.archive import attempts, encode, identity

from ..expected.population import require
from ..product_source import check_reply
from . import wire

BASE = "cbb3134ff18e10c607ad338e150a5a6a584e3605"
REPAIR = "047f94af0ba953efdc14a69e1edb10f9dd0724c0"
COMPLETED = "63d194ea0332a7b595cb1857cf2e6999b20d220c"
SPARSE, DENSE = MODES = ("sparse_interactive", "dense_scrutiny")
BOUNDARY = "load:BOUNDARY"
BOTH = "9ef75b4df2b07634984906bca0846d88ba724107c7c863e6dd8211fb1a023d60"
SINGLE = "e768b8bbb0910e91df95531d118b90c6b4a6f36f27c8646e09633ad3d92bdab0"
A1 = "465ed73c0c2f9c5a61f998c580e8873d6df86c26f9a2d96c68dfd229ec84fe9d"
S6 = "bd455dfeb9fbc2a8bdf7b5f42806129edcfcacdd0fd2ddc5135b1622e71bba28"
ROT = "7a6ed678bf675346b630ba31b73a8782bf0704323b8676b3b8dd0f3151bc2aaf"
GATE = ("tests/support_law_gate.rs:23", "committed_nonlinear_documents_publish_untouched")
PROP = (
    "src/w16_nonlinear_motion_tests.rs:250",
    "w16_nonlinear_motion_tests::r_a_references_bind_and_match_in_both_modes",
)
RAW = {
    BOTH: ("2f7b00dc87238688a450949f6a95c88a5c9d2f6e3b0677926d7ca3ef0ed9b243", *GATE),
    SINGLE: (
        "dd1c758f02843943fb669d8bc8bafc382a359fa596cb6a5556c307f977d91aae",
        "src/w16_nonlinear_motion_tests.rs:261",
        "w16_nonlinear_motion_tests::r_b_references_bind_and_match_in_both_modes",
    ),
    A1: ("fca85e73cdca7af2639c842371f7ba27bc9522d257f92feb33949095a1a38708", *PROP),
    S6: ("c7130febead2f826b11bce1da71bee63c1c06c9be0ce02eb134119ba8a52e076", *GATE),
    ROT: ("9557bd5ace5cf60f216ebf0efe4d128f01577873c0bdd0d874a81f293a647d0b", *PROP),
}
RELEASE = frozenset((k, m) for k in (BOTH, SINGLE) for m in MODES)
ADDED = frozenset({(A1, SPARSE), (S6, SPARSE)})
SLOTS = {(k, m) for k in RAW for m in MODES}
BLOCKS = ["NONLINEAR_SUPPORT_NONCONVERGENCE", "SOLVER_SYSTEM_BLOCKED"]
MAIN = "82ee4b18d935205ee89c49dfe3a613897f85e45f"
FORK = "40e6e03a9c4020eff41e9f675113deb42d827d4f"
REVIEWED = "56b6991163bdba91607afaf36cbbec74a1e6e265"
PROOF = ("product/runner/verification/moving_contact/__init__.py", "product/runner/verification/test_four_kinds.py")
INPUTS = ("product/crates", "product/reference")


def raw_change(repo, old, new, *paths):
    return git(repo, "diff", "--raw", "--no-abbrev", "-z", "--no-renames", "--no-ext-diff",
               "--no-textconv", "--ignore-submodules=none", old, new, "--", *paths)


def parents(repo, revision):
    return git(repo, "rev-list", "--parents", "-n1", revision).decode().split()[1:]


def integrated(repo, old, new):
    # Why: Only this exact earlier main and this reviewed repair can cross after Store landed.
    require(old == MAIN, "unexamined moving-contact base")
    pair = parents(repo, new)
    require(len(pair) == 2 and pair[0] == old, "wrong moving-contact merge parents")
    second = pair[1]
    require(parents(repo, second) == [REVIEWED], "wrong moving-contact proposal parent")
    paths = git(repo, "diff", "--no-renames", "--name-only", "-z", "--ignore-submodules=none",
                "--no-ext-diff", "--no-textconv", REVIEWED, second).split(b"\0")[:-1]
    require(sorted(p.decode() for p in paths) == sorted(PROOF), "unexamined proposal change")
    executing = Path(__file__).resolve().parents[4]
    for path in PROOF:
        require(git(repo, "ls-tree", second, "--", path).startswith(b"100644 blob "), "changed proof mode")
        require(git(repo, "show", second + ":" + path) == (executing / path).read_bytes(), "different proposal")
    require(git(repo, "merge-base", "--all", old, second).split() == [FORK.encode()],
            "wrong moving-contact fork")
    git(repo, "merge-base", "--is-ancestor", COMPLETED, REVIEWED)
    git(repo, "merge-base", "--is-ancestor", FORK, BASE)
    # Why: Matching deltas alone would allow the same unexamined solver in both builds.
    for rev, crates in ((old, "8abbc5748ee0d961793b6b04959613445bb8e940"),
                        (new, "791abe976abb88dc8d60c6428588f1da92f88ebf")):
        require(git(repo, "rev-parse", rev + ":product/crates").decode().strip() == crates,
                "unexamined integrated crates")
        require(not raw_change(repo, BASE, rev, "product/reference"), "changed contact reference")
    require(raw_change(repo, old, new, *INPUTS) == raw_change(repo, BASE, REVIEWED, *INPUTS),
            "different moving-contact correction")
    require(raw_change(repo, BASE, old, *INPUTS) == raw_change(repo, REVIEWED, new, *INPUTS),
            "different intervening product inputs")
    require(raw_change(repo, old, new) == raw_change(repo, FORK, second), "different applied proposal")


def materialized(repo, revision, source):
    # Why: The two release builds read exported files. Their source directories have no Git index.
    require((source / "product").is_dir() and not (source / "product").is_symlink(), "missing product root")
    files = {}
    for entry in git(repo, "ls-tree", "-rz", revision, "--", "product").split(b"\0")[:-1]:
        header, path = entry.split(b"\t", 1)
        mode, kind, blob = header.split()
        require(mode in (b"100644", b"100755") and kind == b"blob", "unexpected product entry")
        files[path.decode()] = (mode == b"100755", blob.decode())
    for path in (source / "product").rglob("*"):
        require(not path.is_symlink(), "redirected product input")
        if path.is_dir():
            continue
        name = path.relative_to(source).as_posix()
        require(path.is_file() and name in files, "unexpected product input " + name)
        executable, expected = files.pop(name)
        require(bool(path.stat().st_mode & 0o100) == executable, "changed product mode " + name)
        data = path.read_bytes()
        require(sha1(b"blob %d\0" % len(data) + data).hexdigest() == expected, "changed product input " + name)
    require(not files, "missing product inputs")


def check_sources(repo, old, new, builds):
    require(git(repo, "rev-parse", "HEAD").decode().strip() == new, "wrong comparison checkout")
    require(not git(repo, "status", "--porcelain", "--untracked-files=all", "--", "product"),
            "dirty moving-contact checkout")
    for revision, build in zip((old, new), builds, strict=True):
        materialized(repo, revision, build.root)


def sides(repo, old, new):
    # Why: A comparison on the same side must preserve even the repaired replies byte for byte.
    def anchor(rev):
        history = git(repo, "rev-list", rev).splitlines()
        started = REPAIR.encode() in history
        complete = COMPLETED.encode() in history
        require(started == complete, f"{rev}: partial moving-contact repair")
        # Why: The crossing must check the solver and both site tables from the last repair in its history.
        if REVIEWED.encode() in history:
            require(complete, f"{rev}: partial moving-contact repair")
            return REVIEWED
        return COMPLETED if complete else None

    prior, current = anchor(old), anchor(new)
    before, after = prior is not None, current is not None
    require(not before or after, "reversed moving-contact correction")
    if after:
        require(git(repo, "rev-parse", REPAIR + "^").decode().strip() == BASE, "wrong repair parent")
        git(repo, "merge-base", "--is-ancestor", REPAIR, COMPLETED)
    if before != after and old == MAIN:
        integrated(repo, old, new)
    elif before != after:
        git(repo, "merge-base", "--is-ancestor", old, REPAIR)
        require(
            not raw_change(repo, BASE, old, *INPUTS),
            "different solver or evidence at moving-contact base",
        )
        require(
            not raw_change(repo, current, new, *INPUTS),
            "unexamined solver after moving-contact repair",
        )
    return before, after


def requests():
    names = {"DenseScrutiny": DENSE, "SparseInteractive": SPARSE}
    found = {}
    originals = {v[0] for v in RAW.values()}
    for call in attempts():
        raw = identity(call["input"])
        if raw not in originals:
            continue
        k = identity(call["request"])
        slot = k, names[call["mode"]]
        require(
            slot not in found and call["entry"] == "value" and RAW[k] == (raw, call["site"], call["test"]),
            "wrong contact caller or mode",
        )
        found[slot] = encode(call["input"]), encode(call["request"])
    require(found.keys() == SLOTS, "missing moving-contact caller")
    return found


def read(build, key, mode, raw, data):
    label = f"{key} {mode}"
    require(
        mode in MODES and sha256(raw).hexdigest() == RAW[key][0] and sha256(data).hexdigest() == key,
        label + " wrong inputs",
    )
    original = build.call("value", raw, mode)
    value = build.call("value", data, mode)
    typed = build.call("typed", data, mode)
    for entry, body, output in (("value", raw, original), ("value", data, value), ("typed", data, typed)):
        check_reply(entry, body, output)
    require(
        original == value == b'[{"Ok":[[],[]]},{"Ok":' + typed + b"}]", label + " admission or entry disagreement"
    )
    env = wire.load(typed, label)
    require(
        env["model_ref"] == json.loads(data)["model"]["project"]["id"]
        and env["professional_boundary"]
        == dict(
            human_review_required=True,
            software_makes_compliance_claim=False,
            software_makes_certification_claim=False,
            software_makes_sealing_claim=False,
            software_makes_approval_claim=False,
        ),
        label + " wrong model or claims",
    )
    return value, env


@dataclass(frozen=True)
class Evidence:
    corrected: tuple
    replies: dict

    @property
    def crossing(self):
        return self.corrected == (False, True)

    def check(self, slot, left, right):
        require((left, right) == self.replies[slot], f"{slot} inconsistent solver observation")

    def state(self, key, case, left, right):
        if self.crossing and key in (BOTH, SINGLE) and case == BOUNDARY:
            return left == {"support:LIFT": "active"} and right == {"support:LIFT": "inactive"}
        return left == right


def compare(repo, old, new, builds):
    from . import challenge, observe, proof

    roles = sides(repo, old, new)
    if old == MAIN and roles == (False, True):
        check_sources(repo, old, new, builds)
    data = requests()
    outputs = [{slot: read(build, *slot, *body) for slot, body in data.items()} for build in builds]
    left, right = outputs
    result = Evidence(roles, {k: (left[k][0], right[k][0]) for k in SLOTS})
    changed = {k for k, pair in result.replies.items() if pair[0] != pair[1]}
    require(changed == (RELEASE | ADDED if result.crossing else set()), f"unexpected contact changes {changed}")
    if result.crossing:
        traces = [
            observe.observe(repo, rev, {k: (data[k][1], out[k][0]) for k in SLOTS})
            for rev, out in zip((old, new), outputs, strict=True)
        ]
        flips = proof.verify(data, left, right, *traces)
        challenge.challenge(data, left, right, *traces, flips)
    return result


def controls(motion, before, after, earlier, current):
    """Compare original calls, including raw JSON failures and every blocking place."""
    from product.reference.raw.sources import MODES as names

    def indexed(rows, replies):
        result = {(r["input"], r["entry"], names[r["mode"]]): r for r in rows}
        require(len(result) == len(rows) == 319 and result.keys() == replies.keys(), "missing control reply")
        require(sum(len(r["callers"]) for r in rows) == 478, "missing control caller")
        return result

    left, right = indexed(before, earlier), indexed(after, current)
    require(left.keys() == right.keys(), "different control inputs, entries or modes")
    special = (RAW[A1][0], "value", SPARSE)
    require(special in left, "missing sparse A-1 caller")
    motion.check((A1, SPARSE), earlier[special], current[special])
    for slot, old in left.items():
        new = right[slot]
        if slot != special or not motion.crossing:
            require(earlier[slot] == current[slot], f"{slot} changed control reply")
            wire.exact(old, new, f"{slot} changed classification, caller or finding")
            continue
        for field in ("input", "request", "entry", "mode", "packages", "kinds", "expected", "callers"):
            wire.exact(old[field], new[field], "changed sparse A-1 " + field)
        require(
            old["assignment"] == "A-1 sparse nonconvergence"
            and old["codes"] == BLOCKS
            and not old["solved"]
            and not old["published"],
            "lost historical sparse refusal",
        )
        require(
            new["assignment"] == "A-1"
            and new["solved"]
            and new["published"] == 207
            and not new["codes"]
            and not new["formation"]
            and not new["generation"]
            and not new["refusals"],
            "missing new sparse prop response",
        )
