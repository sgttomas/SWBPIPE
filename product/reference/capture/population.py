"""Join complete inputs across suites. Membership comes from source, then solve."""
from collections import defaultdict

from ..archive import BOUND, identity
from ..translator import translate
from . import groups
from ..records import extract
from .replay import SOLVED, differences


def collect(attempts):
    origins = defaultdict(lambda: defaultdict(set))
    requests = {}
    calls = []
    for attempt in attempts:
        request = attempt["request"]
        event = attempt if request is not None else dict(attempt, request=attempt["input"])
        packages = groups.classify(event)
        call = dict(attempt, packages=sorted(packages))
        if not packages:
            call["excluded"] = groups.disposition(event)
        calls.append(call)
        if request is None:
            continue  # Original raw refusal, never a synthesized typed call.
        key = identity(request)
        origins.setdefault(key, defaultdict(set))
        for package, candidate in packages.items():
            origins[key][candidate].add(package)
        requests[key] = request

    items = {}
    for key, sources in origins.items():
        if not sources:
            items[key] = dict(id=key, request=requests[key], packages=[], origin="outside",
                              reason="no carried package", outcome="see original calls")
            continue
        if len(sources) != 1:
            raise ValueError(f"conflicting origins for {key}: {sources}")
        ((candidate, names),) = sources.items()
        items[key] = dict(id=key, request=requests[key], packages=sorted(names), origin=candidate)
    return items, calls


def case_ids(request):
    return [case["id"] for case in request["model"]["load_cases"]]


def translated(item):
    request = item["request"]
    try:
        model = translate(request)
        if case_ids(model) != case_ids(request):
            raise ValueError("changed load cases")
        return model
    except Exception as error:
        raise ValueError(f"translation failed for {item['id']}") from error


def solve(runner, item):
    key, request, origin = item["id"], item["request"], item["origin"]
    if item.get("reason") == "typed only":
        return replay_control(runner, item)
    model = translated(item)
    if not item["packages"]:
        return [], {}
    envelope = runner.value(request)
    outcome = envelope["status"]["mechanics"]
    item["outcome"] = outcome
    if outcome != SOLVED:
        dense = runner.value(request, dense=True)
        item["dense"] = dense["status"]["mechanics"]
        item["reason"] = ("dense only" if item["dense"] == SOLVED else
                          "runner refusal" if outcome == "refused" else
                          "declared control" if origin != "none" else "undeclared control")
        item["diagnostics"] = [[d["code"], d["message"]] for d in envelope["diagnostics"]
                               if d["severity"] in {"blocking", "error", "fatal"}]
        if outcome == "refused" or origin in BOUND:
            item["typed"] = runner.typed(request)["status"]["mechanics"]
        if origin in BOUND and item.get("typed") == SOLVED:
            return [], {"outcome": [outcome, SOLVED]}
        return [], {}
    item["group"] = origin
    if origin not in BOUND:
        item["reason"] = {"none": "no pressure declaration", "G4": "from undeclared model"}[origin]
        return [], {}
    records = extract(key, request, envelope)
    if identity(model) != key:
        other = extract(key, model, runner.value(model))
        if identity(records) != identity(other):
            raise ValueError(f"translation changed results for {key}")
    for record in records:
        record.update(group=origin, packages=item["packages"])
    return records, differences(envelope, runner.typed(request))


def prepare(items, calls):
    from ..translator import typed_only

    original = defaultdict(list)
    for call in calls:
        if call["request"] is not None:
            original[identity(call["request"])].append(call)
    tags = []
    for key, item in items.items():
        control = typed_only.validate(item, original[key])
        if control:
            tags.append(control)
            item.update(reason="typed only", outcome="unrepresentable",
                        replay={call["mode"]: dict(call["outcome"]) for call in original[key]})
    typed_only.check_population(tags)


def replay_control(runner, item):
    """Supply the original f64 at the typed entry. The tag never reaches solve."""
    from ..translator.typed_only import marker
    from ..raw.sources import MODES

    name, bits = marker(item["request"])
    for mode, original in item["replay"].items():
        env = runner.typed(item["request"], MODES[mode], (bits, name))
        blocking = [[d["code"], d["message"]] for d in env["diagnostics"]
                    if d["severity"] == "blocking"]
        replay = {"mechanics": env["status"]["mechanics"], "blocking": blocking,
                  "published_rows": len(env["results"]), "diagnostics": env["diagnostics"]}
        if (original["published_rows"] != 0 or replay["published_rows"] != 0
                or identity(replay) != identity(original)):
            raise ValueError(f"changed refusal {item['id']} in {mode}")
    return [], {}
