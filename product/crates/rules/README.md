# The engineer's own rules

This part holds the language that rules are written in, the document that
holds a rule pack, and their checks. An outcome is the outcome of the
person's own rules and nothing more. Every limit, expression and table in
its tests is invented.

Evaluation reads the values bound to an expression and nothing else. It
opens no file, network connection or process, and it runs no host code.

## What an expression can compute

An expression is a tree. In a document each part is a JSON object that
names its kind in `node`.

| Kind | Members | Result |
| --- | --- | --- |
| `literal` | `quantity` with `value`, `dimension`, `unit_ref` | the quantity |
| `variable_ref` | `variable_id` | the value bound to it |
| `unary` | `operator` `negate`, `abs` or `not`; `operand` | |
| `binary` | `operator` `add`, `subtract`, `multiply` or `divide`; `left`, `right` | |
| `power` | `base`, `exponent` | the base to the exponent |
| `root` | `degree`, a whole number from 2 to 64; `operand` | degree 2 is the square root |
| `compare` | `operator` `less_than`, `less_than_or_equal`, `greater_than`, `greater_than_or_equal`, `equal` or `not_equal`; `left`, `right` | true or false |
| `logical` | `operator` `and` or `or`; `left`, `right` | true or false |
| `select` | `condition`, `then`, `else` | the branch the condition chooses |
| `aggregate` | `function` `min` or `max`; `operands` | the least or greatest |
| `interpolate` | `table`, `argument` | a straight line between two rows |
| `lookup` | `table`, `mode` `exact` or `step`; `argument` | the row at the argument, or the last row not above it |

A pack declares the version of the language it uses. This evaluator accepts
1.0.0 and 1.1.0. Version 1.1.0 adds `power` and `root`, keeps every unit
that arithmetic gives, and converts between units. A pack that declares 1.0.0 is
evaluated in the same way.

## Units

- A result has the unit its arithmetic gives. A force over an area is in
  `kN/mm^2` and a stress squared in `MPa^2`. The square root of 9 m is
  3 `m^(1/2)`. When a unit cancels, the result is a plain number.
- Quantities of one kind combine whatever catalogue units they are in. A sum
  or difference is stated in the unit of its first part.
- The exponent of a quantity with a unit is a number written in the
  expression, such as 1.5 or 0.3. As a fraction it has no part above 64. Write
  one third as a root of degree 3. No unit goes beyond the power 64.
- A unit the catalogue does not hold combines only with itself.
- A temperature is a reading on a scale. It can be compared, looked up in a
  table and shifted by a difference. Two of them subtract into a difference.
  A reading cannot be multiplied, divided, negated or raised to a power,
  since twice 20 degC has no one meaning.
- An angle keeps its unit. A length of arc is the radius times the angle
  divided by 1 rad.

## Exact arithmetic

Arithmetic is exact and has no tolerance. A value read stands for the
shortest decimal that gives it in binary64, as the product writes every
number. That is the number a person wrote, and a result of a solve follows
the same rule. A unit stands for its definition. So 39.99 ft is 479.88 in,
0.1 MPa and 0.2 MPa make 0.3 MPa, and 1,000,000,000,000,001 N exceeds
1,000,000,000,000 kN. The order of two quantities never depends on the units
they are in.

Only the value given out is rounded, once, to the nearest binary64 number.
A plain number that is not 1 but rounds to it is given as the binary64
number next to 1, so a ratio reads as 1 only when it is 1.

A root keeps what stands under it. The square root of 2, squared, is 2.
Where an answer is no fraction and no root of one, it is enclosed between
two fractions. No value is given out unless they agree to 1 part in 10^18
and round to the same number, nor a plain 1 unless its order against 1 is
known. That happens with a degree, which is pi/180 of a radian, with a sum of
irrational roots, with some powers, and with a fraction over 16,384 bits
long. A comparison stands only when it holds for everything between those
ends. Otherwise there is no value, and the finding is `OrderNotEstablished`.
A nonzero angle entered in degrees and one entered in radians differ by at
least 6.3 parts in 10^40, so their order is always known.

The same order serves every relation, the ends and keys of a table,
minimum and maximum. Minimum and maximum give one of their operands
unchanged, whatever order they are in. They have no value when no operand is
known to be the least or greatest of all.

## When there is no value

An expression that cannot be evaluated gives no value. Each finding has a
code, a message and a path such as `expression.left.operands[1]`. These
have no value:

- a missing input, quantities of different kinds, or units that do not
  convert;
- a zero divisor, zero to a negative power, zero to the power zero, an even
  root of a negative number, or a negative number to a fractional power;
- an argument outside its table, since nothing is extrapolated or clamped;
- a result too large for binary64, or one that is not zero but falls below
  2^-1022, the smallest number of full precision;
- an expression past the limits below.

A condition reads both branches. A missing input or a wrong kind of value
in either gives no result. A reason that depends on a value, such as a zero
divisor, counts only in the branch taken. So a condition can guard a
division. `and` and `or` evaluate both sides and need a value from each.

One expression may have 10,000 parts and table rows together, and nest 64
deep. The evaluator counts the work its numbers take and stops at a fixed
amount, about a tenth of a second in an optimised build. The finding is
`ExpressionTooLarge`. It never depends on the speed of the machine.

`check_expression_types` finds what is wrong with an expression whatever
its values are.

## Evaluating a pack

`rule_check_runner::evaluate_rule_pack` takes a pack, a model and the held
results of that state of the model. It refuses results of another state. It
reads nothing else and changes nothing.

**Where a rule applies.** A rule is evaluated on the load cases and
combinations it names, and on every one that carries a category it names.
A category is compared whole and as typed. A result is read at one place, by
`entity_ref` and `location`, or at every record of a `record_kind` in the
model, at each of the `locations`. Each place on each case has its own
evaluation. A record without the result has no outcome and is named.
Inputs of one rule that read every record must name the same kind and
stations. To use one end of each pipe with the other end, a rule has no form
yet, and it has no outcome.

**What it reads.** Each value comes from where the pack says:

| `source_kind` | Where the value is |
|---|---|
| `solver_result` | the result `solver_result_ref` names |
| `model_input` | the field `model_value_ref` names, of a record, of the record at the place, or of the case; `section.wall_thickness` follows one record to another |
| `user_supplied_rule_value` | `supplied_value` in the pack |
| `owner_design_basis` | `supplied_value` in the pack |
| `private_library_value` | the library value handed in with the pack |

A pressure of the model is read as `gauge` or `absolute`, whichever the rule
names. Where the model holds the other, there is no value. A net pressure on
a surface, such as wind, is neither, and is read without naming one.

**What comes out.** A rule reads `within` or `exceeding`, by the relation it
names: `less_than`, `less_than_or_equal`, `greater_than` or
`greater_than_or_equal`. A rule that names none has no outcome. A rule whose
expression is a condition is within where it holds. When a value is missing,
that evaluation has no outcome and says which value it is.

A ratio shows how near a value is to its limit, above 1 past it. It is formed
only for a limit above zero, and a value that is not negative, or above zero
under a lower limit. It never decides the outcome. Where none is formed the
outcome gives a `NoRatio`, whose words are the ones to show.
`NoRatio::code` gives the unquoted text of the outcome's `no_ratio` field.
`NoRatio::from_code` accepts only that exact spelling. An evaluation with
no outcome carries its own reasons and has no ratio code.

An outcome gives its value and limit in their own units and, where those
differ, the value in the unit of the limit. `readings` and `entered` give each
number read, as it was solved or entered, and `inputs_converted` says whether
quantities of different units met on the way.

A result that is negative and cannot be gives no outcome, with the reason
`RULE_VALUE_IMPOSSIBLE`. The summary says it first.

`PackEvaluation::summary` counts and names every evaluation. What exceeds
without a ratio and any impossible value come first. The greatest ratio is
governing only when every rule chose a case or combination, every evaluation
has an outcome and none exceeds without a ratio. Ties use the six significant
digits shown in the table. Where only some tied rows exceed, the summary names
those rows. Where six digits would show 1 for a ratio on either side,
the table says “just above 1” or “just below 1”. Only equality reads as 1.
The numeric maximum and the outcomes retain their full precision. A long list is counted, such as 996 of 1,000 places, and
`Group::names` gives every name. A name that two rules or two cases share is
given with the id.

What a pack declares twice, or refers to and does not declare, gives no
outcome wherever a rule needs it. A pack without a name or without rules is
refused.

An outcome on a case solved with a warning gives the warning's code and its
case. The solve keeps the text.

**As a table.** `PackEvaluation::cells` gives the words of one row under
`COLUMNS`, and `write_csv` writes the same rows to a file. The window, the
file and the assistant use these cells with spreadsheet formula protection.
For a report, `original_cells` gives the same row with the original labels,
including any apostrophes the person entered. `worst_first` gives
the order: values that look wrong, then what exceeds, what is within and what
has no outcome. Numbers show six significant digits, and each input stands as
it was solved or entered. The place of a ratio is never blank.

## Rule pack files

`pack_file::encode` takes the working document and returns UTF-8 JSON with
one member, `swbpipe_rule_pack_v1`. Its value is the document, including
the grammar version, pack metadata, inputs, named limits, expressions,
case choices, mappings and checks. The optional `metadata.rule_pack_version`
is the person's nonblank version label. A missing label remains absent.
The reader keeps the label exactly, including surrounding spaces. To keep
recorded sources readable, files and checked drafts reject NUL in the pack
name, version label, check ID, referenced case or combination ID and private
library input ID. Categories are compared as typed. Pack names and identifiers
must have no leading or trailing whitespace, so the name on the outcome and
the names used to look up entries agree. Numbers round-trip as binary64,
with their units unchanged. The application owns all file access.

`pack_file::decode` takes a leaf file name and the bytes read. It lists
unreadable declarations by their IDs, or their positions if unnamed.
The leaf name must have no control characters or surrounding whitespace.
Unknown fields and malformed values prevent opening the file. An omitted
reading remains absent, so a rule needing it still gives no outcome.
An empty list of checks can be saved as unfinished work. Evaluation
requires at least one check.

`Pack::evaluate` returns the evaluation with the source that gave it.
The working digest is SHA-256 of the canonical working document. For a
saved file the recorded digest covers every original byte, including
whitespace. `Pack::edited` gives a draft with its own working digest
and keeps the original file name and byte digest across edits.
`Pack::draft` starts without a file. No folder enters either identity.

## Try the invented movement rule

[Invented planar movement](examples/invented_demo.json) is a saved pack.
It checks every node on load cases and combinations in the category
`Blue`. It reads the signed X and Y displacements, in mm, and compares
the square root of the sum of their squares with an invented 5 mm limit.
For example, 3 and 4 mm give 5 mm, within the limit. With 6 and −8 mm
the movement is 10 mm, exceeding it. If either reading is missing there
is no outcome. Change the category and the `travel` limit to try your own
values. This example supplies no engineering design basis.

## Find packs for review

From `product/`, run `cargo run --locked -p swbpipe-rules --example list_packs`.
It reads each tracked blob at the current commit through the pack reader.
Each output line is JSON. A `pack` is a readable file. A `candidate` was
refused and has a matching suffix or contains text worth inspecting.
The report gives repository paths and one-based lines containing the file
key, the earlier format marker or the formula and check lists. This also
finds packs embedded in tests. The reader requires no particular extension.
The search includes `.json`, `.rules`, `.yaml` and `.yml` to cover the
names used by tests and earlier examples, so many unrelated files appear.

The last line gives the commit, total files read and counts of both groups.
Check that the command succeeded and that line names the revision under
review. Review the listed material and the changed text directly. A file
with neither a recognised suffix nor a literal marker can escape the
candidate list. The command makes no judgment about the origin of a rule.

## Checks

Run `cargo test -p swbpipe-rules` from `product/`.

- `example_pack` checks the example's expression and outcomes on two models.
  `pack_population` checks discovery of misnamed, malformed and embedded packs.
- `pack_roundtrip`, `pack_sources` and `pack_unreadable` check file contents,
  selection on two models, saved and draft outcomes, and refused reads.
- `bases_run`, `acceptability_relation_run` and `pack_summary` hold a pack to
  outcomes, counts and ratios worked out by the test.
- `ratio_and_units` holds every reason for no ratio to its words, conversions
  to numbers worked out apart, and values that cannot occur to no outcome.
- `expression_cases` holds each function to arithmetic done by hand, in SI
  and US customary units, and each refusal to its reason and place.
- `unit_order` orders every pair of catalogue units against whole-number
  arithmetic on their definitions, and holds relation, ratio and difference
  to one answer.
- `conformance_corpus` runs the 69 earlier cases in
  `fixtures/rule_expressions/`. Six of them record limits that version
  1.0.0 had, and the test states what each gives now.
- `validator_vocabulary` compares the pack's checksum terms with those the
  model's validator uses.
