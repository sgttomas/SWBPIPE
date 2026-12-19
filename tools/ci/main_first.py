#!/usr/bin/env python3
"""Check blocking incidents on main against the live pull request.

A failed job or an unreadable disposition blocks unrelated work. A trusted
interrupted supplementary run reports a gap without blocking. Missing
required evidence needs a retry on the same commit. A scope decision
after that retry applies only to the exact base and head examined.
The integrator checks the latest runs, open issues and actual impact at merge.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys

ALARM = "nightly"
REPAIR = "repairs-main"
SHOWN = 100
QUERY = ("query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){"
         f'issues(states:OPEN,labels:["{ALARM}"],first:{SHOWN},orderBy:{{field:CREATED_AT,direction:ASC}})'
         "{totalCount nodes{number title body lastEditedAt author{__typename login} "
         "comments(last:10){nodes{author{__typename login} authorAssociation body lastEditedAt}}}} "
         f"pullRequest(number:$number){{baseRefOid headRefOid labels(first:{SHOWN}){{totalCount nodes{{name}}}}}}}}}}")
REPOSITORY = re.compile(r"([A-Za-z0-9-]+)/((?!\.\.?$)[A-Za-z0-9._-]+)")
NUMBER = re.compile(r"[1-9][0-9]{0,9}")


class Unavailable(Exception):
    """GitHub could not be asked, or its answer could not be read."""


def connection(found, what: str, field: str, kind) -> tuple[int, list]:
    """(totalCount, the `field` of each node) of a GraphQL connection of which at most SHOWN nodes were asked for.
    The nodes must be exactly the first min(totalCount, SHOWN): an answer that does not add up is unreadable."""
    if not isinstance(found, dict):
        raise Unavailable(f"{what} are missing from the answer")
    total, nodes = found.get("totalCount"), found.get("nodes")
    if not isinstance(total, int) or isinstance(total, bool) or total < 0 or not isinstance(nodes, list):
        raise Unavailable(f"{what} have no count or no list")
    if len(nodes) != min(total, SHOWN):
        raise Unavailable(f"{what}: {total} counted but {len(nodes)} listed")
    for node in nodes:
        if not isinstance(node, dict) or not isinstance(node.get(field), kind) or isinstance(node.get(field), bool):
            raise Unavailable(f"an entry of {what} has no {field}")
    return total, nodes


REPORT = re.compile(r"<!-- nightly-full-run ([0-9a-f]{40}|[0-9a-f]{64}) -->\r?\n"
                    r"<!-- nightly-run ([1-9][0-9]*)/([1-9][0-9]*) -->\r?\n"
                    r"<!-- incomplete-(full|required)-run -->\r?\n")


def interrupted(item):
    author = item.get("author")
    if (not isinstance(author, dict) or author.get("__typename") != "Bot"
            or author.get("login") not in ("github-actions", "github-actions[bot]")
            or item.get("lastEditedAt", True) is not None or not isinstance(item.get("body"), str)):
        return None
    return REPORT.match(item["body"])


def unaffected(issue, pull):
    report = interrupted(issue)
    if not report:
        return False
    if report[4] == "full":
        return True
    # Why: A later interruption or a different pair cannot reuse a prior impact assessment.
    comments = issue.get("comments")
    nodes = comments.get("nodes") if isinstance(comments, dict) else None
    if (report[3] != "1" or not isinstance(nodes, list) or len(nodes) < 2
            or not all(isinstance(node, dict) for node in nodes) or not isinstance(pull, dict)):
        return False
    decision = nodes[-1]
    attempts = [seen.groups() for item in nodes[:-1] if (seen := interrupted(item))]
    if attempts != [(report[1], report[2], "2", "required")]:
        return False
    base, head = pull.get("baseRefOid"), pull.get("headRefOid")
    if not all(isinstance(ref, str) and re.fullmatch("[0-9a-f]{40}", ref) for ref in (base, head)):
        return False
    body = decision.get("body")
    author = decision.get("author")
    return (isinstance(author, dict) and author.get("__typename") == "User"
            and decision.get("authorAssociation") == "OWNER" and decision.get("lastEditedAt", True) is None
            and isinstance(body, str) and body.splitlines()[:1] == [f"Unaffected {base} {head}"]
            and bool(body.partition("\n")[2].strip()))


def decide(answer) -> tuple[bool, str]:
    """(passes, message) from GitHub's answer to QUERY. Raises Unavailable when the answer cannot be read. The pull
    request's labels are read only when an issue is open."""
    if not isinstance(answer, dict) or answer.get("errors") or not isinstance(answer.get("data"), dict):
        raise Unavailable("the answer is not a result without errors")
    repository = answer["data"].get("repository")
    if not isinstance(repository, dict):
        raise Unavailable("the repository is missing from the answer")
    total, issues = connection(repository.get("issues"), f"the open `{ALARM}` issues", "number", int)
    if total == 0:
        return True, f"No open `{ALARM}` issue: main is not reported failing."
    for issue in issues:
        if not isinstance(issue.get("title"), str):
            raise Unavailable(f"an entry of the open `{ALARM}` issues has no title")
    pull_request = repository.get("pullRequest")
    unseen = total - len(issues)
    issues = [i for i in issues if not unaffected(i, pull_request)]
    if not issues and not unseen:
        return True, "No reported incident blocks this comparison. Check the latest evidence at integration."
    named = "\n".join(f"  #{issue['number']}: {issue['title']}" for issue in sorted(issues, key=lambda i: i["number"]))
    if unseen:
        named += f"\n  and {unseen} more"
    if not isinstance(pull_request, dict):
        raise Unavailable("the pull request is missing from the answer")
    labelled, labels = connection(pull_request.get("labels"), "the pull request's labels", "name", str)
    if REPAIR in {label["name"] for label in labels}:
        return True, f"Open `{ALARM}` issue(s):\n{named}\nThis pull request carries `{REPAIR}`, so it may merge as the repair."
    if labelled > len(labels):
        raise Unavailable(f"the pull request has {labelled} labels and only {len(labels)} were read")
    return False, (f"A failing main comes first. Open `{ALARM}` issue(s):\n{named}\n"
                   f"Nothing merges while one is open except the repair, which carries the label `{REPAIR}`. "
                   f"Re-run this job once the issue is closed, or once the repair is labelled.")


def ask(owner: str, name: str, pull_request: int):
    """QUERY through `gh api graphql`, which authenticates itself (GH_TOKEN in a workflow)."""
    try:
        done = subprocess.run(["gh", "api", "graphql", "-f", f"query={QUERY}", "-f", f"owner={owner}",
                               "-f", f"name={name}", "-F", f"number={pull_request}"],
                              capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Unavailable(f"gh could not be run ({type(error).__name__}: {error})") from error
    if done.returncode != 0:
        raise Unavailable(f"gh api graphql exited {done.returncode}: {done.stderr.strip()[:500]}")
    try:
        return json.loads(done.stdout)
    except ValueError as error:
        raise Unavailable(f"gh api graphql gave no JSON ({error})") from error


def check(repository: str, pull_request: int, ask=ask) -> tuple[bool, str]:
    owner, name = REPOSITORY.fullmatch(repository).groups()
    return decide(ask(owner, name, pull_request))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repository", required=True, help="OWNER/NAME")
    parser.add_argument("--pull-request", required=True, help="The pull request's number")
    args = parser.parse_args(argv)
    if not REPOSITORY.fullmatch(args.repository):
        parser.error("--repository must be OWNER/NAME")
    if not NUMBER.fullmatch(args.pull_request):
        parser.error("--pull-request must be a pull request number")
    try:
        passes, message = check(args.repository, int(args.pull_request))
    except Unavailable as error:
        print(f"The main-first check was unavailable: {error}. It fails rather than assume main is not failing; "
              f"re-run this job.", file=sys.stderr)
        return 1
    print(message, file=sys.stdout if passes else sys.stderr)
    return 0 if passes else 1


if __name__ == "__main__":
    raise SystemExit(main())
