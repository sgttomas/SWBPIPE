# VP-ROBUST: `numerical_robustness`

R1's frozen references (T3 `REFERENCES/references.json`, sha256 `7b176dbb…`)
as committed case files, with the exact predicate, the zero-scale floor check
and the binary64 sparse gate's parity checks. This crate was T3 slice V-K, the
kernel lane (T3 D1 §4.10), which checked R1 against the W1a kernel method. That
method left the build with the retained-precision route (R-1), and with it the
lane, its records writer, the seeded-fault and harness-mutant runs and the
scale runs; they remain in the repository's history, and their committed
records stay in `observations/`.

## What it checks

- **The case files.** Their SHA-256, R1's case counts per family, and the
  expected-unresolved list (`cases/expected_unresolved.json`).
- **The predicate.** `|obs − exp| ≤ 1e-9·max(|exp|, scale)`, with R1's class
  scales, decided exactly (`src/exact.rs`): R1's decimal strings against
  binary64 values, bending magnitudes without forming a square root. The
  engine is checked against the generator's Fractions on sampled rows.
  Retained-source recovery's J7 census (`core/product_physics`) includes
  `src/exact.rs`.
- **The controls.** Every frozen value control runs through the exact predicate against its
  case's reference row (`src/controls.rs`): each discriminating control fails it (481 in the
  small cases, 38 in the large) and each non-discriminating one (171) passes. Constructed inputs
  (`tests/engine.rs`) show that a discriminating control that passes is listed, never dropped. Every
  R1 key resolves, and its structural zeros are exact zeros (`Model::resolve`).
- **The floor.** The zero-scale floor R·S\*, R = 2^-34, reproduces the committed
  not-covered list (`cases/not_covered.json`); C1's pre-scaled coefficients
  equal the design's wherever it is defined.
- **The binary64 parity checks.** RF-LARGE (up to 100 members) and RF-MECH run
  through the binary64 sparse gate, for D1 §4.8's parity items 1–3.
  - The pattern assembly must equal the dense assembly bit for bit.
  - The M03 outcome class must be the same in both modes.
  - Where both modes are Passed, the displacements must agree within the
    DEC-053 basis (1e-9 of the dense magnitude).
  - RF-MECH is refused in both modes.

## Files

- `cases/gen_vk_cases.py` is the generator, standard library only. It reads
  R1's pinned files, which CI never checks out, and writes `cases/*`.
  - `python3 cases/gen_vk_cases.py --check` regenerates in memory and compares
    with the committed files.
  - `--large <dir>` writes the RF-LARGE models at 1,000 and 10,000 members,
    checked against `cases/large_models.sha256`.
- `observations/` holds the kernel lane's, the seeded faults' and the harness
  mutants' committed records, as they were recorded.

## Running

```
cargo test --offline --locked --manifest-path validation/benchmarks/numerical_robustness/Cargo.toml
```

No threshold, time or memory bound is asserted anywhere.
