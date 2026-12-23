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
| `root` | `degree`, a whole number from 2; `operand` | degree 2 is the square root |
| `compare` | `operator` `less_than`, `less_than_or_equal`, `greater_than`, `greater_than_or_equal`, `equal` or `not_equal`; `left`, `right` | true or false |
| `logical` | `operator` `and` or `or`; `left`, `right` | true or false |
| `select` | `condition`, `then`, `else` | the branch the condition chooses |
| `aggregate` | `function` `min` or `max`; `operands` | the least or greatest |
| `interpolate` | `table`, `argument` | a straight line between two rows |
| `lookup` | `table`, `mode` `exact` or `step`; `argument` | the row at the argument, or the last row not above it |

A pack declares the version of the language it uses. This evaluator accepts
1.0.0 and 1.1.0. Version 1.1.0 adds `power` and `root`, keeps every unit
that arithmetic gives, and converts between units.

## Units

- A result has the unit its arithmetic gives. A force over an area is in
  `kN/mm^2` and a stress squared in `MPa^2`. The square root of 9 m is
  3 `m^(1/2)`. When a unit cancels, the result is a plain number.
- Quantities of one kind combine whatever catalogue units they are in. A sum
  or difference is stated in the unit of its first part.
- The exponent of a quantity with a unit is a number written in the
  expression, and an exact fraction such as 1.5. Write one third as a root
  of degree 3. No unit goes beyond the power 64.
- A unit the catalogue does not hold combines only with itself.
- A temperature is a reading on a scale. It can be compared, looked up in a
  table and shifted by a difference. Two of them subtract into a difference.
  A reading cannot be multiplied, divided, negated or raised to a power,
  since twice 20 degC has no one meaning.
- An angle keeps its unit. A length of arc is the radius times the angle
  divided by 1 rad.

## Which of two quantities is larger

The comparison is exact and has no tolerance. A value stands for the
shortest decimal that gives it in binary64, as the product writes every
number. That is the number a person wrote, and a computed value or a result
follows the same rule. A unit stands for its definition. 39.99 ft is therefore 479.88 in, and
1,000,000,000,000,001 N exceeds 1,000,000,000,000 kN.

The same order serves every relation, the ends and keys of a table,
minimum and maximum. A ratio across units is 1, and a difference 0, only
for equal quantities. Minimum and maximum give one of their operands
unchanged, whatever order they are in.

Earlier arithmetic is ordinary binary64 and rounds. 0.1 MPa plus 0.2 MPa
gives 0.30000000000000004 MPa, which is above 0.3 MPa and above 300 kPa
alike.

A degree is the one catalogue unit whose definition is not a fraction. An
angle in degrees never equals one in radians unless both are zero. Where
units formed from degrees leave two quantities too close to order, the
comparison is refused.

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
  2^-1022, the smallest number of full precision.

A condition reads both branches. A missing input or a wrong kind of value
in either gives no result. A reason that depends on a value, such as a zero
divisor, counts only in the branch taken. So a condition can guard a
division. `and` and `or` evaluate both sides and need a value from each.

`check_expression_types` finds what is wrong with an expression whatever
its values are.

## Checks

Run `cargo test -p swbpipe-rules` from `product/`.

- `expression_cases` holds each function to arithmetic done by hand, in SI
  and US customary units, and each refusal to its reason and place.
- `unit_order` orders every pair of catalogue units against whole-number
  arithmetic on their definitions.
- `conformance_corpus` runs the 69 earlier cases in
  `fixtures/rule_expressions/`. Six of them record limits that version
  1.0.0 had, and the test states what each gives now.
- `validator_vocabulary` compares the pack's checksum terms with those the
  model's validator uses.
