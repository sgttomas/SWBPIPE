"""Build invented claims in memory. Only line numbers and kinds enter assertions."""

from pathlib import Path

from product.checks import safeguards_wording


_EXTERNAL = "ORCHID"
_LOCAL = "LINDEN"
_NAMES = safeguards_wording._names(_EXTERNAL, _LOCAL)
_DOCUMENT = "The report"
_REFERENCE = "code"
_SPEC = "standard"
_OUTPUT = "results"
_LABEL = "code compliance"


def _detect(*fragments):
    return list(safeguards_wording._findings("".join(fragments), _NAMES))


def _expect(kind, *fragments):
    found = _detect("Notes\n\n", *fragments)
    assert found == [(3, kind)]


def test_evaluations_and_comparisons():
    kind = "evaluation"
    _expect(kind, "Evaluation of ", _EXTERNAL)
    _expect(kind, _EXTERNAL, " was assessed")
    _expect(kind, "We evaluated ", _EXTERNAL)
    _expect(kind, "Comparison of ", _EXTERNAL, " results with ", _LOCAL, " results")
    _expect(kind, "We compared ", _LOCAL, "’s outputs against ", _EXTERNAL, "'s")
    _expect(kind, "Compare results from ", _EXTERNAL, " with the results of ", _LOCAL)
    _expect(kind, "Private comparison of ", _EXTERNAL, " and ", _LOCAL)
    _expect(kind, _EXTERNAL, " vs. ", _LOCAL)
    _expect(kind, _EXTERNAL, " is ", "excellent")
    _expect(kind, "def compare_", _EXTERNAL.lower(), "_", _LOCAL.lower(), "():")
    _expect(kind, "assert ", _LOCAL, "_results == ", _EXTERNAL, "_results")
    _expect(kind, _EXTERNAL, "_values - ", _LOCAL, "_values")
    _expect(kind, '{"program": "', _EXTERNAL, '", "score": 6}')
    _expect(kind, _LOCAL, "_result: 7, ", _EXTERNAL, "_result: 8")
    _expect(kind, _EXTERNAL, ": 7.5 vs ", _LOCAL, ": 8.1")


def test_speed_accuracy_and_performance():
    kind = "public-performance"
    _expect(kind, _EXTERNAL, " performs ", "well")
    _expect(kind, _EXTERNAL, " did not perform ", "well")
    _expect(kind, _EXTERNAL, "’s performance is ", "poor")
    _expect(kind, "The accuracy of ", _EXTERNAL, " was ", "excellent")
    _expect(kind, _EXTERNAL, " is ", "inaccurate")
    _expect(kind, _EXTERNAL, " isn't ", "fast")
    _expect(kind, _EXTERNAL, " ran in ", "92 seconds")
    _expect(kind, _EXTERNAL, " solved in ", "12ms")
    _expect(kind, _LOCAL, " is faster than ", _EXTERNAL)
    _expect(kind, _EXTERNAL, " is ", "25% slower")
    separated = " ".join(_EXTERNAL)
    _expect(kind, separated, " runs ", "slowly")
    _expect(kind, _EXTERNAL.lower(), "SolveTime = ", "55")
    _expect(kind, _EXTERNAL, " achieved ", "68% accuracy")


def test_agreement_and_disagreement():
    kind = "public-agreement"
    _expect(kind, _EXTERNAL, " and ", _LOCAL, " agree ", "closely")
    _expect(kind, _LOCAL, " does not agree with ", _EXTERNAL)
    _expect(kind, _LOCAL, " matches ", _EXTERNAL)
    _expect(kind, _EXTERNAL, " and ", _LOCAL, " don't ", "match")
    _expect(kind, _EXTERNAL, " differs from ", _LOCAL, " by 14%")
    _expect(kind, _LOCAL, " results are within 3% of ", _EXTERNAL)
    _expect(kind, _LOCAL, " agrees to within 5% of ", _EXTERNAL)
    _expect(kind, _EXTERNAL, "’s outputs are ", "identical")
    _expect(kind, "No agreement between ", _LOCAL, " and ", _EXTERNAL)
    _expect(kind, '{"', _EXTERNAL.lower(), '_agreement": ', '0.9}')
    _expect(kind, _EXTERNAL, " and ", _LOCAL, " show ", "poor agreement")
    _expect(kind, _EXTERNAL, " and ", _LOCAL, " are in ", "close agreement")
    _expect(kind, _LOCAL, " differs by 4% from ", _EXTERNAL)
    _expect(kind, "Results matched ", _EXTERNAL)


def test_compliance_claims():
    kind = "compliance"
    _expect(kind, _LOCAL, " is ", _REFERENCE, "-compliant")
    _expect(kind, "The ", _OUTPUT, " comply with the ", _REFERENCE)
    _expect(kind, _DOCUMENT, " complies with the ", _REFERENCE)
    _expect(kind, "The rule outcome ", "conforms to the ", _SPEC)
    _expect(kind, _DOCUMENT, " is a statement of ", _LABEL)
    _expect(kind, "Rule checks ", "satisfy all applicable ", _REFERENCE, "s")
    _expect(kind, "The design ", "meets the piping ", _SPEC)
    _expect(kind, _DOCUMENT, " meets the requirements of the governing ", _REFERENCE)
    _expect(kind, "The analysis ", "demonstrates ", _LABEL)
    _expect(kind, _REFERENCE.title(), "-compliant ", _OUTPUT)
    _expect(kind, '{"', _LABEL.replace(" ", "_"), '": ', "true}")


def test_wrapping_line_numbers_and_duplicate_phrases():
    found = _detect(
        "Subject\r\n\r\n**", _EXTERNAL, "** and\r\n> ", _LOCAL, " agree ",
        "closely.\n\n", _EXTERNAL, " performs\n# poorly.\n", _DOCUMENT, "\n",
        "complies with the ", _REFERENCE, ". Results ", "meet the ", _SPEC, ".",
    )
    assert found == [(3, "public-agreement"), (6, "public-performance"), (8, "compliance"),
                     (9, "compliance")]
    found = _detect(_EXTERNAL, " is ", "fast. ", _EXTERNAL, " is ", "accurate.")
    assert found == [(1, "public-performance")]


def test_format_facts_and_boundaries():
    assert not _detect(_EXTERNAL, " 15.10 MBF stores model data.")
    assert not _detect(_LOCAL, " imports ", _EXTERNAL, " results files.")
    assert not _detect(_EXTERNAL, "'s CSV includes displacements, forces and moments.")
    assert not _detect("Match ", _EXTERNAL, " result rows by node number.")
    assert not _detect("The ", _EXTERNAL, " file format matches the documented schema.")
    assert not _detect("Review ", _EXTERNAL, " MBF field names.")
    assert not _detect("No evaluation of ", _EXTERNAL, " may enter the repository.")
    assert not _detect("Nothing of the private ", _EXTERNAL, " evaluation enters Git.")
    assert not _detect("Any comparison with ", _EXTERNAL, "’s results stays private.")
    assert not _detect("Do not publish how closely ", _EXTERNAL, " and ", _LOCAL, " agree.")
    assert not _detect("This report is not a statement of code compliance.")
    assert not _detect("No claim of code compliance is made.")
    assert not _detect(_LOCAL, " does not claim code compliance.")
    assert not _detect("The results do not demonstrate code compliance.")


def test_a_disclaimer_does_not_hide_a_claim():
    _expect("public-performance", "File format facts only. ", _EXTERNAL, " runs ", "slowly")
    _expect("compliance", "No code compliance asserted. ", _LOCAL, " meets the ", "code")


def test_detector_and_its_fixtures_are_clean():
    for path in (__file__, safeguards_wording.__file__):
        found = list(safeguards_wording.findings(Path(path).read_text(encoding="utf-8")))
        assert not found


def test_agreement_policy_and_import_feature_are_distinct_from_claims():
    assert not _detect("The owner forbids publishing anything about agreement with ", _EXTERNAL)
    assert not _detect("No public text claims agreement with ", _EXTERNAL, ".")
    assert not _detect("The comparison with ", _EXTERNAL, " stays the person's.")
    assert not _detect("Show the difference between ", _EXTERNAL, " and ", _LOCAL, " values side by side.")
    assert not _detect("The difference between ", _EXTERNAL, " values and ", _LOCAL, " for the same nodes.")
    _expect("public-agreement", "We observed how closely ", _EXTERNAL, " and ", _LOCAL, " agree: 97%")
    _expect("public-agreement", "How closely ", _LOCAL, " and ", _EXTERNAL, " agree within 3 percent.")
    _expect("public-agreement", "Do not publish how closely ", _EXTERNAL, " and ", _LOCAL, " agree: 97%")
    _expect("public-agreement", "The difference between ", _EXTERNAL, " and ", _LOCAL, " values is 7%.")
    _expect("public-agreement", "No public text claims agreement with ", _EXTERNAL, " within 4%.")
    _expect("public-performance", "The owner forbids publishing anything about ", _EXTERNAL, " speed is high.")


def test_more_comparisons_and_outcomes():
    _expect("public-performance", _EXTERNAL, " results are higher than ours.")
    _expect("public-performance", _EXTERNAL, " crashes.")
    _expect("public-agreement", "Deviation from ", _EXTERNAL, " is 8%.")
    _expect("public-agreement", _LOCAL, " values line up with ", _EXTERNAL, ".")
    _expect("compliance", _LOCAL, " output satisfies the governing ", _SPEC, ".")


def test_qualifying_a_difference_is_a_claim():
    for description in ("No", "Zero", "Negligible", "Small", "Large", "A significant", "A tiny"):
        _expect("public-agreement", description, " difference between ", _EXTERNAL, " and ", _LOCAL, " values.")
    assert not _detect("The difference between ", _EXTERNAL, " and ", _LOCAL, " values.")
    assert not _detect("Display the difference between ", _EXTERNAL, " and ", _LOCAL, " values.")


def test_feature_or_policy_language_does_not_qualify_a_verdict():
    for qualifier in ("with a difference of 3 percent", "shows agreement within 2 percent",
                      "is under 1 percent", "is small", "is negligible", "shows a very large gap",
                      ". It is insignificant.", ". A significant deviation.", "; the difference is 4%.", ": 5%."):
        _expect("evaluation", "Side by side comparison with ", _EXTERNAL, " in the product ", qualifier)
        _expect("public-agreement", "The difference between ", _EXTERNAL, " and ", _LOCAL,
                " values side by side ", qualifier)
        _expect("public-agreement", "The difference between ", _EXTERNAL, " and ", _LOCAL,
                " values shown ", qualifier)
    _expect("public-agreement", "No doubt about how closely ", _EXTERNAL, " and ", _LOCAL, " agree.")
    _expect("public-agreement", "The owner forbids publishing anything about agreement with ",
            _EXTERNAL, ", which was excellent.")
    assert not _detect("Do not publish how closely ", _EXTERNAL, " and ", _LOCAL, " agree.")
    assert not _detect("Show the difference between ", _EXTERNAL, " and ", _LOCAL, " values side by side.")
