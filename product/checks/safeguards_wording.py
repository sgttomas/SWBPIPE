"""Find publication claims in one file or message, retaining only location and kind."""

from bisect import bisect_right
from collections.abc import Iterator
import re
import unicodedata


def _phrases(*patterns: str) -> re.Pattern:
    return re.compile(r"\b(?:" + "|".join(patterns) + r")\b")


_RESULT = r"(?:results?|outputs?|values?|answers?|predictions?|solutions?|displacements?|stresses|forces?)"
_EXTERNAL = rf"(?:{_RESULT} (?:from|of) )?OTHER(?: {_RESULT})?"
_LOCAL = rf"(?:{_RESULT} (?:from|of) )?OURS(?: {_RESULT})?"
_LINK = r" (?:and |with |against |to |versus |vs |v |from |between )?(?:the )?"
_PAIR = rf"(?:{_EXTERNAL}{_LINK}{_LOCAL}|{_LOCAL}{_LINK}{_EXTERNAL})"
_AUX = r"(?:(?:is|are|was|were|do|does|did|has|have|had|been|can|cannot|not|never|no) ){0,4}"
_DEGREE = r"(?:(?:very|extremely|highly|quite|more|less|much|too|nearly|almost|fully|exactly|closely|poorly|\d+(?: percent)?) ){0,2}"
_RATING = r"(?:good|bad|great|excellent|poor|superior|inferior|better|worse|best|worst|terrible|unacceptable)"
_METRIC = r"(?:accuracy|speed|precision|performance|runtime|run time|solve time|throughput|error|efficiency)"
_QUALITY = (
    r"(?:fast(?:er|est)?|slow(?:er|est)?|quick|efficient|inefficient|accurate|inaccurate|precise|imprecise|"
    r"reliable|unreliable|correct|incorrect|wrong|right|stable|unstable|robust|flawed|unusable|"
    r"well|badly|poorly|quickly|slowly|accurately|inaccurately|efficiently)"
)
_VALUE = rf"(?:{_QUALITY}|{_RATING}|high|low|only \d+|\d+)"
_AGREE = (
    r"(?:agree[ds]?|disagree[ds]?|match(?:es|ed)?|differ(?:s|ed)?|diverge[ds]?|align(?:s|ed)?|"
    r"correlate[ds]?|coincide[ds]?|deviate[ds]?|track(?:s|ed)?|equal(?:s|ed)?|line(?:s|d)? up|"
    r"in agreement|identical|similar|different|equivalent|consistent|inconsistent|close|within \d+)"
)
_DIFFERENCE = r"(?:agreement|disagreement|difference|deviation|delta|mismatch|match)"
_ASSESS = r"(?:evaluation|assessment|benchmark(?! models?\b)|rating|review|score|verdict|grade)"
_COMPARE = r"(?:compar(?:e[ds]?|ing|ison)|benchmark(?:s|ed|ing)?|check(?:ed)?|validat(?:ed?|ion)|test(?:ed)?)"
_MEASURED = r" \d+ (?:\d+ )?(?:(?:vs|versus|and) )?"
_EVALUATION = _phrases(
    rf"{_COMPARE} (?:of |between |the )?{_PAIR}",
    rf"(?:{_ASSESS}|comparison) (?:of |for |with |against )?{_EXTERNAL}",
    rf"(?:evaluat|rat|grad|scor)(?:e|ed|ing) (?:the )?{_EXTERNAL}",
    rf"(?:assess|benchmark|review)(?:ed|ing)? (?:the )?{_EXTERNAL}",
    rf"{_EXTERNAL} {_AUX}(?:evaluated|assessed|benchmarked|rated|graded|scored|reviewed|{_ASSESS})",
    rf"{_EXTERNAL} {_AUX}{_DEGREE}{_RATING}",
    rf"{_EXTERNAL} (?:passed|failed|passes|fails|scores|earns|gets)",
    rf"{_PAIR} (?:comparison|{_ASSESS})",
    rf"{_EXTERNAL}{_MEASURED}{_LOCAL} \d+",
    rf"{_LOCAL}{_MEASURED}{_EXTERNAL} \d+",
    rf"{_EXTERNAL} (?:vs|versus|compared|eq|neq|minus) (?:with |to |against )?{_LOCAL}",
    rf"{_LOCAL} (?:vs|versus|compared|eq|neq|minus) (?:with |to |against )?{_EXTERNAL}",
)

_PERFORMANCE = _phrases(
    rf"{_EXTERNAL} {_AUX}{_DEGREE}{_QUALITY}",
    rf"{_EXTERNAL} {_AUX}(?:perform(?:s|ed)?|runs?|ran|works?|solves?|solved|executes?) {_DEGREE}{_VALUE}",
    rf"{_EXTERNAL} {_AUX}(?:takes?|took|needs?|(?:finished|solves?|solved|runs?|ran) in) (?:only |over |under )?\d+",
    rf"{_EXTERNAL} (?:has |had |achieves? |achieved )?{_METRIC} {_AUX}{_DEGREE}{_VALUE}",
    rf"{_METRIC} (?:of |for )?{_EXTERNAL} {_AUX}{_DEGREE}{_VALUE}",
    rf"{_EXTERNAL} (?:has |had |achieves? |achieved )?{_DEGREE}{_VALUE} (?:percent )?{_METRIC}",
    rf"{_EXTERNAL} {_AUX}(?:crash(?:es|ed|ing)?|hangs?|hung|timed? out|times out)",
    rf"{_EXTERNAL} {_AUX}{_DEGREE}(?:higher|lower|larger|smaller) than (?:ours|{_LOCAL})",
    rf"{_EXTERNAL} {_AUX}(?:outperform(?:s|ed)?|beats?|lags?|underperform(?:s|ed)?|struggles?|excels?)",
    rf"{_LOCAL} {_AUX}(?:outperform(?:s|ed)?|beats?|lags?|{_DEGREE}{_QUALITY} than) {_EXTERNAL}",
)

_AGREEMENT = _phrases(
    rf"(?:{_PAIR}|{_EXTERNAL}) {_AUX}{_DEGREE}{_AGREE}",
    rf"(?:{_LOCAL}|results?) {_AUX}{_DEGREE}{_AGREE} (?:by )?{_DEGREE}(?:with |from |to )?{_EXTERNAL}",
    rf"(?:{_PAIR}|{_EXTERNAL}) {_AUX}(?:shows? |showed |have |in )?(?:a )?{_DEGREE}"
    rf"(?:{_VALUE} |close |strong |weak )?{_DIFFERENCE}",
    rf"(?:{_DIFFERENCE}|correlation) (?:of|for|between|with|against|to|from) (?:{_PAIR}|{_EXTERNAL})",
    rf"(?:{_PAIR}|{_EXTERNAL}) correlation (?:is )?{_VALUE}",
    rf"(?:{_LOCAL}|results?) {_AUX}(?:{_AGREE} (?:to )?)?within \d+ (?:percent )?(?:of |from )?{_EXTERNAL}",
    rf"(?:{_LOCAL}|results?) {_AUX}(?:in |a )?{_DEGREE}(?:{_VALUE} |close )?{_DIFFERENCE} (?:with |to )?{_EXTERNAL}",
)

_SUBJECT = r"(?:OURS|outputs?|results?|reports?|(?:rule )?(?:outcomes?|checks?|verdicts?)|analysis|design|model)"
_STANDARD = (
    r"(?:(?:the|a|all|this|governing|applicable|relevant|required|published|piping|engineering|safety|design) ){0,4}"
    r"(?:codes?|standards?|asme|ansi|iso|en \d+|b31)"
)
_POSITIVE = r"(?:verified|confirmed|achieved|true|passed|certified|yes)"
_COMPLIANCE = _phrases(
    rf"{_SUBJECT} (?:(?:is|are|was|were|has|have|been|certified|fully|also|now|in) ){{0,4}}"
    rf"(?:(?:compl(?:y|ies|ied|iant|iance) with|conforms? to|in accordance with|meets?|satisf(?:y|ies)) "
    rf"(?:(?:the )?requirements of )?{_STANDARD}"
    rf"|{_STANDARD} (?:compliant|compliance {_POSITIVE})|compliant)",
    rf"{_SUBJECT} (?:demonstrates?|confirms?|certifies|ensures?|guarantees?|proves?|shows?|claims?|"
    rf"establishes?|attests? to|is a statement of) (?:full )?(?:code compliance|compliance with {_STANDARD})",
    rf"{_STANDARD} compliant {_SUBJECT}",
    rf"(?:code compliance|compliance with {_STANDARD}) (?:is )?{_POSITIVE}",
)

def _names(external: str, local: str):
    def spelling(name):
        return r"[\W_]*".join(re.escape(c) for c in name.casefold())

    names = rf"(?P<OTHER>{spelling(external)})|(?P<OURS>{spelling(local)})"
    relevant = re.compile(rf"{names}|compl|conform|meet|satisf|accordance", re.IGNORECASE)
    tokens = re.compile(rf"(?:{names})(?![^\W_])|[^\W_]+|==|!=|(?<=\s)-(?=\s)|%|[.!?;](?=\s|$)")
    return relevant, tokens


_PUBLIC = _names("CAEPIPE", "SWBPIPE")
_SYMBOLS = {"==": "eq", "!=": "neq", "-": "minus", "%": "percent"}
_RULES = (
    ("evaluation", _EVALUATION),
    ("public-performance", _PERFORMANCE),
    ("public-agreement", _AGREEMENT),
    ("compliance", _COMPLIANCE),
)


def _words(text: str, tokens: re.Pattern) -> tuple[str, list[int]]:
    text = re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])|(?<=\d)(?=[a-zA-Z])", " ", text).casefold()
    text = re.sub(r"n['’]t\b", " not", text)
    text = re.sub(r"['’]s\b|\b(vs?)\.(?=\s)|\\[nr]", r"\1", text)
    words = []
    starts = []
    position = previous = 0
    for token in tokens.finditer(text):
        word = token.lastgroup or token.group()
        starts.extend([position] * text.count("\n", previous, token.start()))
        previous = token.start()
        word = _SYMBOLS.get(word, word)
        words.append(word)
        position += len(word) + 1
    return " ".join(words), starts


_VERDICT = re.compile(
    rf"\b(?:{_RATING}|{_QUALITY}|small|large|tiny|huge|minor|major|insignificant|significant|"
    r"minimal|slight|negligible|substantial|zero|exact|perfect|favourable|favorable|"
    r"exceptional|strong|weak|high|low|marginal|identical|close|closely|percent|"
    r"higher|lower|within \d+|(?:under|over|about|by|below|above|is|was|of) \d+)\b"
)


_END = re.compile(r" [.!?;](?: |$)")


def _qualified(before: str, after: str) -> bool:
    if re.search(r"\bno doubt\b[^.?!;]*$", before):
        return True
    prefix = before.removesuffix("side by side ").removesuffix("how closely ").strip()
    if prefix and _VERDICT.fullmatch(prefix.split()[-1]):
        return True
    clause, *rest = _END.split(after, maxsplit=1)
    if _VERDICT.search(clause.replace("how closely", "")) or re.match(r" \d(?!\d* files\b)", clause):
        return True
    if not rest:
        return False
    following = rest[0].strip()
    return bool(_VERDICT.fullmatch(following)
                or (re.match(r"(?:(?:it|they|this|the|a|an|we|its|their|our|results|difference|agreement)\b|\d)",
                             following) and _VERDICT.search(following)))


def _mentions_only(kind: str, match: re.Match) -> bool:
    before = match.string[max(0, match.start() - 140):match.start()]
    boundary = _END.search(match.string, match.end())
    following = _END.search(match.string, boundary.end()) if boundary else None
    after = match.string[match.end():following.start() if following else None]
    if kind in {"public-agreement", "evaluation"} and _qualified(before, after):
        return False
    words = match.group()
    if words in {"OTHER benchmark", "OTHER fails"} and before.endswith(("validation ", "tests test ")):
        return bool(re.match(r" (?:\.|(?:py|absent|is (?:removed|absent)|validation|as they|[0-9]+ files)\b)", after))
    if (before.endswith(("validation ", "tools ")) and re.fullmatch(r"OTHER correlation \d+", words)
            and after.startswith(" files ")):
        return True
    if kind == "public-agreement":
        if re.match(r" (?:(?:is|was|within|by|to|at|about|of|less|than|over|under|only) )*\d", after):
            return False
        if re.search(r"\b(?:no (?:public )?text claims|(?:forbids?|prohibits?) publishing (?:anything )?about) $", before):
            return words.startswith("agreement with ")
        if words.startswith("difference between ") and re.match(
            r"(?:$| \.| (?:for the same|side by side|in the table|in the view|shown|displayed)\b)", after
        ):
            return not before or bool(re.search(
                r"(?:^|[.!?;] |(?:show|shows|display|displays|view|compute|computes|calculate|list) )(?:the |a )?$",
                before))
        if before.endswith("printed by ") and words in {"OTHER no difference", "OTHER a difference"}:
            return after.startswith(" between ")
        return bool(re.search(
            r"\b(?:no public text|no file|nothing|never|do not|does not|must not|forbids?|prohibits?) "
            r"(?:\w+ ){0,10}how closely $", before))
    if kind == "compliance":
        return bool(re.match(r" (?:or standard )?is (?:refused|forbidden|prohibited)\b", after))
    if kind != "evaluation":
        return False
    if words.startswith("comparison with ") and (
        after.startswith((" stays the person", " remains the person"))
        or (before.endswith("side by side ") and after.startswith(" in the product"))
    ):
        return True
    if words.startswith("compares ") and re.search(r"\bmaterial (?:that )?(?:by its own descriptions )?$", before):
        return bool(re.match(r" (?:decomposition|the account|or prepares|p \d+\b)", after))
    if words == "OTHER evaluation" and (
        after.startswith((" text run on the change", " text and credential", " stays out of git"))
        or re.match(r" owner \d+ \d+ \d+ policy\b", after)
    ):
        return True
    if words.startswith("evaluating ") and before.endswith("text ") and after.startswith(" or saying how "):
        return True
    if words.startswith("comparison of ") and after.startswith(" text that evaluates "):
        return True
    if re.match(r" (?:file formats?|formats?|file layouts?|csv|mbf)\b", after):
        return match.group().endswith(("OTHER", "OURS"))
    if re.search(rf"\b{_METRIC} (?:of |for )?$", before):
        return True
    return bool(
        re.search(r"\b(?:no|never|do not|refuses?|forbids?|prohibits?|planting) (?:an? )?$", before)
        or re.search(r"\b(?:no|nothing|none) (?:\w+ ){0,3}private $", before)
        or re.search(r"\b(?:removing|rejects?|forbids?) (?:\w+ ){0,4}that $", before)
        or re.match(r" (?:(?:is |text )?(?:refused|prohibited|forbidden)|(?:stays?|remains?) private|"
                    r"included|among them|among it|(?:or )?text (?:on|about|saying))\b", after)
    )


def findings(text: str) -> Iterator[tuple[int, str]]:
    """Report each kind once on the first line of a phrase, including wrapped text."""
    yield from _findings(text, _PUBLIC)


def _findings(text: str, names) -> Iterator[tuple[int, str]]:
    relevant, tokens = names
    text = unicodedata.normalize("NFKC", text)
    if not relevant.search(text):
        return
    words, starts = _words(text, tokens)
    found = set()
    for kind, rule in _RULES:
        if kind != "compliance" and "OTHER" not in words:
            continue
        for match in rule.finditer(words):
            if not _mentions_only(kind, match):
                found.add((bisect_right(starts, match.start()) + 1, kind))
    yield from sorted(found)
