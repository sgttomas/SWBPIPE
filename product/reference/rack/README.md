# The 1,000-node rack

Open [the generated model](generated/rack.json) as an ordinary model file.
All geometry, properties and actions are invented. The model contains no
previous solve. It has 999 members on a header with 24 expansion loops and
branches with rigid valves and flanges. Alternate loops rise above the header.
Each bend carries an explicit pair of intensification factors for its
whole arc and both ends. Neither neighbouring member inherits the pair.

The sustained case SUS applies weight and pressure. OPE1 and OPE2 add
thermal intervals of 160 K and 100 K. They select the elastic modulus at
180 °C and 120 °C respectively. For each case the weight is already
resolved into distributed forces and nodal forces and couples. The
`is_weight` field identifies each such action. Recomputing weight as well
would count it twice. No case selects an operating condition. The model
also records OPE1 minus SUS, OPE2 minus SUS and OPE1 minus OPE2. This
exercise uses the three solved cases. Product combination arithmetic
belongs to DEL-04-01.

## Run the checks

From the repository root, run the following with a fresh output directory.

```sh
output=$(mktemp -d)
python3 -B product/reference/rack/rack_model.py "$output"
cmp "$output/rack.json" product/reference/rack/generated/rack.json
python3 -B -m product.reference.rack.check
```

The last command exports the committed sources. It opens the model in a
fresh application session and checks every record, identity and hash
against the generator. Both the window and assistant edit a separate
copy, check the affected weight actions and submit the reopened inputs
for admission. They also mirror a branch pipe after a change of up and check
the flange weight and its couple in each case. The check solves all three
original cases with the production case solver. The test reads each final
state from the result rows. It requires at least one gap to close, one rest
to lift off and one friction support to slide. Three separate copies prevent
those behaviours one at a time. The lift-off control moves the rests that
lifted in any of the three cases to loaded valve nodes and checks all the
rests again. Each copy must still solve, with only its intended observation
missing.

To see case counts and warnings directly, use
`cargo test --locked --release --manifest-path product/Cargo.toml -p swbpipe-app --features native-smoke --test rack -- --nocapture`.
The checked build also enables assertions. This test establishes the
model properties. DEL-10-07 measures the application, including the worker
and the display.

## Source and purpose

The generator carries P-19c from `core/solver/performance_harness/rack/rack_model.py`
at `a47e75ffc9` and produces the single invented NI-01 model specified in
PRD §7. The older generator's four profiles belong to the historical
measurements. The separate sparse-loop memory experiment also used
those profiles. Its input generator needs both the original rack
generator and the original model format.

To reproduce the historical inputs from the repository root, export
all three files together. This example builds the short set of 22 models
and checks the generated SHA-256 sums.

```sh
work=$(mktemp -d)
git archive a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1 -- \
  core/solver/nonlinear_integration/tests/sparse_loop_memory/generate_models.py \
  core/solver/performance_harness/rack/rack_model.py \
  core/product_physics/src/model_format.rs | tar -xf - -C "$work"
python3 -B "$work/core/solver/nonlinear_integration/tests/sparse_loop_memory/generate_models.py" "$work/models" --quick
(cd "$work/models" && shasum -a 256 -c SHA256SUMS)
```

The historical inputs stay in `$work`. Use the committed NI-01 rack
above for the current application checks.
