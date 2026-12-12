"""Find publication claims in one file or message, retaining only location and kind."""

from bisect import bisect_right
from collections.abc import Iterator
import re
import unicodedata


def _phrases(*patterns: str) -> re.Pattern:
    return re.compile(r"\b(?:" + "|".join(patterns) + r")\b")


_RESULT = r"(?:results?|outputs?|values?|answers?|predictions?|solutions?|displacements?|stresses|forces?)"
_EXTERNAL = rf"(?:{_RESULT} (?:from|of) )?caepipe(?: {_RESULT})?"
_LOCAL = rf"(?:{_RESULT} (?:from|of) )?swbpipe(?: {_RESULT})?"
_LINK = r" (?:and |with |against |to |versus |vs |v |from |between )?(?:the )?"
_PAIR = rf"(?:{_EXTERNAL}{_LINK}{_LOCAL}|{_LOCAL}{_LINK}{_EXTERNAL})"
_AUX = r"(?:(?:is|are|was|were|do|does|did|has|have|had|been|can|cannot|not|never|no) ){0,4}"
_DEGREE = r"(?:(?:very|extremely|highly|quite|more|less|much|too|nearly|almost|fully|exactly|closely|poorly|\d+) ){0,2}"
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
    r"correlate[ds]?|coincide[ds]?|deviate[ds]?|track(?:s|ed)?|equal(?:s|ed)?|"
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
    rf"{_EXTERNAL} (?:has |had |achieves? |achieved )?{_DEGREE}{_VALUE} {_METRIC}",
    rf"{_EXTERNAL} {_AUX}(?:outperform(?:s|ed)?|beats?|lags?|underperform(?:s|ed)?|struggles?|excels?)",
    rf"{_LOCAL} {_AUX}(?:outperform(?:s|ed)?|beats?|lags?|{_DEGREE}{_QUALITY} than) {_EXTERNAL}",
)

_AGREEMENT = _phrases(
    rf"(?:{_PAIR}|{_EXTERNAL}) {_AUX}{_DEGREE}{_AGREE}",
    rf"(?:{_LOCAL}|results?) {_AUX}{_DEGREE}{_AGREE} (?:by )?{_DEGREE}(?:with |from |to )?{_EXTERNAL}",
    rf"(?:{_PAIR}|{_EXTERNAL}) {_AUX}(?:shows? |showed |have |in )?(?:a )?{_DEGREE}"
    rf"(?:{_VALUE} |close |strong |weak )?{_DIFFERENCE}",
    rf"(?:{_DIFFERENCE}|correlation) (?:of|for|between|with|against|to) (?:{_PAIR}|{_EXTERNAL})",
    rf"(?:{_PAIR}|{_EXTERNAL}) correlation (?:is )?{_VALUE}",
    rf"(?:{_LOCAL}|results?) {_AUX}(?:{_AGREE} (?:to )?)?within \d+ (?:of |from )?{_EXTERNAL}",
    rf"(?:{_LOCAL}|results?) {_AUX}(?:in |a )?{_DEGREE}(?:{_VALUE} |close )?{_DIFFERENCE} (?:with |to )?{_EXTERNAL}",
)

_SUBJECT = r"(?:swbpipe|results?|reports?|(?:rule )?(?:outcomes?|checks?|verdicts?)|analysis|design|model)"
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

_NAME = r"(?:c[\W_]*a[\W_]*e|s[\W_]*w[\W_]*b)[\W_]*p[\W_]*i[\W_]*p[\W_]*e"
_RELEVANT = re.compile(rf"{_NAME}|compl|conform|meet|satisf|accordance", re.IGNORECASE)
_TOKEN = re.compile(rf"{_NAME}(?![^\W_])|[^\W_]+|==|!=|(?<=\s)-(?=\s)|[.!?;](?=\s|$)")
_SYMBOLS = {"==": "eq", "!=": "neq", "-": "minus"}
_RULES = (
    ("evaluation", _EVALUATION),
    ("public-performance", _PERFORMANCE),
    ("public-agreement", _AGREEMENT),
    ("compliance", _COMPLIANCE),
)


def _words(text: str) -> tuple[str, list[int]]:
    text = re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])|(?<=\d)(?=[a-zA-Z])", " ", text).casefold()
    text = re.sub(r"n['’]t\b", " not", text)
    text = re.sub(r"['’]s\b|\b(vs?)\.(?=\s)|\\[nr]", r"\1", text)
    words = []
    starts = []
    position = previous = 0
    for token in _TOKEN.finditer(text):
        word = token.group()
        if word.startswith(("c", "s")):
            word = re.sub(r"[\W_]", "", word)
        starts.extend([position] * text.count("\n", previous, token.start()))
        previous = token.start()
        word = _SYMBOLS.get(word, word)
        words.append(word)
        position += len(word) + 1
    return " ".join(words), starts


def _mentions_only(kind: str, match: re.Match) -> bool:
    before = match.string[max(0, match.start() - 80):match.start()]
    after = match.string[match.end():match.end() + 80]
    if kind == "public-agreement":
        return before.endswith("how closely ")
    if kind == "compliance":
        return bool(re.match(r" (?:or standard )?is (?:refused|forbidden|prohibited)\b", after))
    if kind != "evaluation":
        return False
    if re.match(r" (?:file formats?|formats?|file layouts?|csv|mbf)\b", after):
        return match.group().endswith(("caepipe", "swbpipe"))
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
    text = unicodedata.normalize("NFKC", text)
    if not _RELEVANT.search(text):
        return
    words, starts = _words(text)
    found = set()
    for kind, rule in _RULES:
        if kind != "compliance" and "caepipe" not in words:
            continue
        for match in rule.finditer(words):
            if not _mentions_only(kind, match):
                found.add((bisect_right(starts, match.start()) + 1, kind))
    yield from sorted(found)
