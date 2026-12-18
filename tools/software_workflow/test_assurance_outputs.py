"""A green matrix must account for each ordinary mutation and interruption in order."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import shutil

import pytest

import assurance_outputs as assurance


BASE, HEAD, TARGET = "a" * 40, "b" * 40, "c" * 40
PARTS = ("first", "second", "third", "fourth")
PATH = "product/crates/units/src/lib.rs"
MEMBER = Path("tools/software_workflow/assurance_outputs.py")


def copy_publisher(root, destination):
    (destination / MEMBER.parent).mkdir(parents=True, exist_ok=True)
    shutil.copyfile(root / MEMBER, destination / MEMBER)


def fingerprint(data):
    return sha256(json.dumps(data, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def observations(count):
    return [dict(site=f"{PATH}:1:{i + 1}", change="interrupt" if i % 3 == 2 else "change operator",
                 outcome="interrupted" if i % 3 == 2 else "killed") for i in range(count)]


def expected(rows):
    killed = sum(row["outcome"] == "killed" for row in rows)
    return [killed, len(rows) - killed, fingerprint(rows)]


def outputs(event, base=BASE, head=HEAD, *, target=None, count=9):
    """Invent evidence independently, including an uneven last group and empty assignments."""
    candidate = event in ("pull_request", "merge_group")
    names = ("whole",) if candidate else PARTS
    rows = observations(count)
    plan = {name: expected(rows[index::len(names)]) for index, name in enumerate(names)}
    return {name: json.dumps(dict(event=event, base=base, head=head, target=(target or base) if candidate else None,
                                  coverage="f" * 64, mode="coverage+mutation" if count else "not-applicable",
                                  plan=plan, part=name, actual=plan[name])) for name in names}


def matches(reports, event="push", target=None):
    return assurance.matched({"outputs": reports}, event, BASE, HEAD, target)


@pytest.mark.parametrize("event", ["pull_request", "merge_group", "push", "schedule", "workflow_dispatch"])
def test_each_assignment_publishes_only_its_verified_results(tmp_path, monkeypatch, event):
    candidate = event in ("pull_request", "merge_group")
    names = ("whole",) if candidate else PARTS
    target = TARGET if candidate else None
    for count in (0, 1, 3, 4, 9, 497):
        reports = {}
        rows = observations(count)
        for offset, name in enumerate(names):
            writer = assurance.Assignment(event, name)
            for i, row in enumerate(rows):
                assert writer.assign(PATH, i, row["site"], row["change"], row["outcome"] == "interrupted") == (
                    i % len(names) == offset)
            assert writer.total == count
            assert writer.selected == {(PATH, i) for i in range(offset, count, len(names))}
            portion = rows[offset::len(names)]
            killed, interrupted, _ = expected(portion)
            summary = dict(event=event, part=name, base=BASE, head=HEAD, target=target, results=portion,
                           total_sites=count, mode="coverage+mutation" if count else "not-applicable",
                           killed=killed, mutants=killed, interrupted=interrupted, interruptions=interrupted,
                           coverage={PATH: {"lines": [1], "branches": []}} if count else {}, lineage=[],
                           files=int(bool(count)), lines=int(bool(count)), branches=0, inherited=[])
            output = tmp_path / f"{count}-{name}"
            monkeypatch.setenv("GITHUB_OUTPUT", str(output))
            if portion:
                for damaged in ({"results": portion[:-1]}, {"results": portion + portion[:1]},
                                {"results": [{**portion[0], "outcome": "survivor"}, *portion[1:]]},
                                {"results": [{**portion[0], "change": "different"}, *portion[1:]]},
                                {"killed": killed + 1}, {"interrupted": interrupted + 1}, {"mutants": False},
                                {"part": "wrong"}, {"total_sites": count - 1}, {"event": "local"},
                                {"coverage": {}}, {"files": 0}, {"files": True}, {"mode": "not-applicable"}):
                    with pytest.raises(ValueError):
                        writer.publish({**summary, **damaged})
                if len(portion) > 1:
                    with pytest.raises(ValueError, match="assigned sites"):
                        writer.publish({**summary, "results": portion[::-1]})
                assert not output.exists()
            writer.publish(summary)
            [line] = output.read_text().splitlines()
            key, value = line.split("=", 1)
            assert key == name and key not in reports
            assert json.loads(value)["actual"] == expected(portion)
            reports[key] = value
        assert matches(reports, event, target)
        assert not matches(reports, event, BASE)
        if candidate:
            assert matches({**reports, **dict.fromkeys(PARTS, "")}, event, target)
        else:
            assert matches({**reports, "whole": ""}, event)
        for name in names:
            assert not matches({k: v for k, v in reports.items() if k != name}, event, target)


def test_the_hosted_part_option_cannot_shorten_local_or_candidate_work():
    for event, part in [("push", "whole"), ("push", ""), ("schedule", "fifth"), ("unknown", "whole"),
                        ("pull_request", "first"), ("merge_group", "fourth"), ("local", "second"), ("local", "whole")]:
        with pytest.raises(ValueError):
            assurance.Assignment(event, part)


def test_malformed_inconsistent_and_stale_reports_do_not_complete_the_matrix():
    good = outputs("push")
    assert matches(good)
    for bad in (None, [], {}, {**good, "fifth": ""}, {**good, "whole": "other"},
                {**good, "third": good["second"]}, outputs("workflow_dispatch"), outputs("pull_request"),
                outputs("push", head=TARGET), outputs("push", base=TARGET)):
        assert not matches(bad)
    for name in PARTS:
        for bad in ("", "false", "{", "{}", "null", "[]", True, 1, b"{}", None,
                    '{"part":"' + name + '",' + good[name][1:]):
            assert not matches({**good, name: bad})
        entry = json.loads(good[name])
        for field in entry:
            reduced = dict(entry)
            del reduced[field]
            assert not matches({**good, name: json.dumps(reduced)})
        for changes in ({"coverage": "1" * 64}, {"coverage": "x"}, {"target": TARGET},
                        {"extra": False}, {"plan": {}}, {"mode": "coverage"}, {"part": "whole"},
                        {"actual": [1, 0, "1" * 64]}, {"actual": {"invalid": True}}):
            assert not matches({**good, name: json.dumps({**entry, **changes})})
        other = PARTS[(PARTS.index(name) + 1) % len(PARTS)]
        assert not matches({**good, name: json.dumps({**json.loads(good[other]), "part": name})})
        # Why: Two runners can agree on their own results while disagreeing about a third assignment.
        entry["plan"][other][2] = "2" * 64
        assert not matches({**good, name: json.dumps(entry)})
    for malformed in ([True, 0, "f" * 64], [1.0, 0, "f" * 64], [1, 0, None], [1, 0, "f" * 63], [1, -1, "e" * 64],
                      [0, 0, "e" * 64], [1, 0, fingerprint([])], [1, 0], [1, 0, "f" * 64, 4], "123"):
        # Why: True and 1 compare equal in Python but only the integer is a valid count.
        reports = {key: json.loads(value) for key, value in outputs("push", count=1).items()}
        for part in reports.values():
            part["plan"]["first"] = malformed
        reports["first"]["actual"] = malformed
        assert not matches({key: json.dumps(value) for key, value in reports.items()})
    one = outputs("push", count=1)
    first = json.loads(one["first"])
    for invalid in (True, 1.0):
        first["actual"][0] = invalid
        assert not matches({**one, "first": json.dumps(first)})


def test_even_matching_wrong_plans_or_modes_are_refused():
    def altered(event, count, edit):
        reports = {name: json.loads(value) for name, value in outputs(event, count=count).items()}
        for entry in reports.values():
            edit(entry)
            entry["actual"] = entry["plan"][entry["part"]]
        return {name: json.dumps(item) for name, item in reports.items()}

    for mode in ("coverage", "not-applicable", "unknown"):
        assert not matches(altered("push", 4, lambda item: item.update(mode=mode)))
    for mode in ("coverage", "coverage+mutation"):
        assert not matches(altered("push", 0, lambda item: item.update(mode=mode)))
    assert matches(altered("pull_request", 0, lambda item: item.update(mode="coverage")), "pull_request", BASE)
    assert not matches(altered("push", 1, lambda item: item["plan"].update(fourth=expected(observations(1)))))
    assert not matches(altered("push", 1, lambda item: item["plan"].update(whole=expected([]))))


def test_effective_comparison_uses_the_matching_numerical_base_and_event_coordinates():
    for event in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch"):
        target = TARGET if event in ("pull_request", "merge_group") else BASE
        env = {"HEAD_SHA": HEAD, "BASE_SHA": target, "GITHUB_EVENT_NAME": event}
        results = {"assurance": {"outputs": outputs(event, target=target)},
                   "numerical": {"outputs": {"clean_base": f"base:{BASE}:{HEAD}:no-worker"}}}
        assert assurance.complete(results, env)
        assert assurance.complete(results, {**env, "BASE_SHA": ""}) == (event in ("schedule", "workflow_dispatch"))
        different = deepcopy(results)
        different["numerical"]["outputs"]["clean_base"] = f"base:{TARGET}:{HEAD}:no-worker"
        assert not assurance.complete(different, env)
        for key, value in (("HEAD_SHA", BASE), ("BASE_SHA", HEAD), ("GITHUB_EVENT_NAME", "local")):
            assert not assurance.complete(results, {**env, key: value})
        for invalid in (None, {}, {"outputs": {}}, {"outputs": {"clean_base": "broken"}}):
            assert not assurance.complete({**results, "numerical": invalid}, env)


def test_a_matching_invalid_pair_or_target_is_still_invalid():
    for base, head in [(HEAD, HEAD), ("short", HEAD), (BASE, "z" * 40)]:
        job = {"outputs": outputs("push", base, head)}
        assert not assurance.matched(job, "push", base, head, None)
    for target in ("short", "z" * 40, "a" * 39, "a" * 41):
        assert not matches(outputs("pull_request", target=target), "pull_request", target)
