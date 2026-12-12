# Refutation record: F2B-VAC-LIFT addition and rejected-trial relabelling

This is the bounded refuting TASK's record for the two post-refutation commits
on branch `claude/confirmation-references` (`22e3a2a121` to `5df5db49a79630205fa7d64039afbc693b54c0fd`)
across `validation/references/rt_a3_friction_pressure`, `validation/references/kd5_gap`,
and `validation/references/friction_lift_off_normal`. It covers:

1. the added case `F2B-VAC-LIFT` in `rt_a3_friction_pressure`;
2. the relabelling of rejected active-rest trials with `s·R ≤ 0` across all three packages;
3. the new sentences in the three READMEs; and
4. generator determinism and `SHA256SUMS` at `5df5db49a7`.

Governing texts: `execution/PKG-04/DEL-04-04/ScopeOfWork.md` (state names,
state-switched test, friction law, friction normal source, admissibility confirmation,
REQ-013) and `execution/PKG-04/DEL-04-01/ScopeOfWork.md` (REQ-016 and Output and
Evaluation Matrix row 137).

Reviewed bytes at `5df5db49a79630205fa7d64039afbc693b54c0fd`:

| Package | File | SHA-256 |
|---|---|---|
| `rt_a3_friction_pressure` | `README.md` | `e6405c63957edf30fdbb3981b1836e7582a119f90ce49c9ca5d0a94a8677d0d0` |
| `rt_a3_friction_pressure` | `generators/rt_a3_friction_pressure_reference.py` | `1b64c16bd1d01e2b98e2c2a9d93a41564fad8218135a686ab3361a9fe674eae4` |
| `rt_a3_friction_pressure` | `references.json` | `a4e0909e962a8cde5a15846ef493d078b2e05b8ceb5f80d804fdea6147398275` |
| `kd5_gap` | `README.md` | `65085e482f30bfbb7f3a859671a9ae586ff1c10fd68f7127bfb49189d9b99a04` |
| `kd5_gap` | `generators/kd5_gap_reference.py` | `7d6246c84956e5a29fa83f5cf68f2885ecfad309050ed3d4cca9aaf57ec6d01f` |
| `kd5_gap` | `references.json` | `600f73bb47a4b409c0d20945fe0c82f4d7cb6513792f7b806abf1275a96db20d` |
| `friction_lift_off_normal` | `README.md` | `e728b84692d758825618971a88cb0766af6a2ff4e2ab17bb1396fd209e4e942f` |
| `friction_lift_off_normal` | `generators/friction_lift_off_normal_reference.py` | `86a9016b8311fe2bdfefe8b9473d7c28455b0dbf2b46b1536197b431ead49b63` |
| `friction_lift_off_normal` | `references.json` | `00fc7c18dde120c74a7189501877c08c5543a80db446dc298f5fb447c5142ad3` |

Standard claim fence applies. This record makes no acceptance, compliance, or
release statement, performs no product comparison, and sets no product comparison
tolerance.

## Independence

- The refuting scripts read, imported, and ran no product code: nothing under
  `core/`, `apps/`, `api/`, `tests/`, `schemas/`, or `fixtures/`.
- They did not read, inspect in `git diff`, import, or reuse any generator source
  file. Each package's generator was executed once with `--write` solely for the
  determinism check in a detached worktree at `5df5db49a7` (removed on cleanup).
- Of the delegating lane's working files, only this refutation's brief and the
  first refuter's three records (now `REFUTATION.md` in each of the three
  packages) were read.
- All refuting scripts (`refute_f2b_vac_lift.py`, `check_json_diffs.py`,
  `audit_relabelling_and_dump.py`, `verify_relabelling_and_audit.py`) use the
  Python standard library only (`fractions`, `json`, `math`, `pathlib`, `re`,
  `subprocess`) and ran with `python3 -I -B` in the scratch directory outside
  the repository. Nothing was written into the repository.

## Method of the refuting scripts

- **Exact `Q(π)` arithmetic and independent `π` enclosure (`refute_f2b_vac_lift.py`).**
  Quantities are represented as reduced rational functions `P(π)/Q(π)` with exact
  `Fraction` coefficients and polynomial GCD reduction. Signs and IEEE binary64
  rounding are decided by an independent 80-term positive-tail Bailey–Borwein–Plouffe
  (BBP) rational enclosure of `π` (interval width `3.116e-99`), never using `math.pi`
  or Machin's formula.
- **First-principles O-1 kinematics and cut equilibrium (`refute_f2b_vac_lift.py`).**
  From O-1's geometry (`A(0,0) → B1(0,1)` riser, 90° bend `B1 → B2(0.3,1.3)` with
  center `(0.3,1)`, `R = 3/10 m`, bending flexibility factor `k = 2`, runs
  `B2 → S(1.3,1.3)` and `S → C(1.8,1.3)`), annulus (`D = 1/5 m`, `t = 1/100 m`,
  `A_n = 19π/10000 m²`, `A_i = 81π/10000 m²`, `I = 3439π/400000000 m⁴`), and
  material (`E = 2×10¹¹ Pa`, `ν = 3/10`), internal axial force and moment are
  carried from `S` back to `A` by static equilibrium and curvature `kM/(EI)` plus
  axial strain `ε_p + N_axial/(EA)` are integrated forward from fixed anchor `A`
  (positive `RY` turns `+Z` toward `+X`). This yields:
  - the stress-free pressure displacement field by direct integration (independently
    verifying the homothetic expansion `u_free(P) = ε_p·(P − A)` and `RY = 0`);
  - the 3×3 flexibility matrix at `S` by unit loads (checked for Maxwell–Betti
    symmetry and compared entrywise against the published 3×3 flexibility and
    frozen O-1 `f_SS`);
  - all 12 state combinations for `F2B-VAC-LIFT` (`rest S` active/inactive with
    `s = −1`, `shoe S` inactive, stick, or slide `d ∈ {+1, −1}` with derived-normal
    sign `β ∈ {+1, −1}`), solving coupled sliding `R_x = −d·μ·β·R_z` analytically
    and recovering all 5 nodal poses and anchor reactions;
  - strict and weak admissibility under both the source-first reading of DEL-04-04
    and the literal confirmation parenthesis at `DEL-04-04/ScopeOfWork.md:32`;
  - an additional check at `p = +1 MPa`, `s = −1`, zero nodal loads to verify the
    README's statement that positive pressure presses the same overhead stop.
- **Structural diff and full-corpus trial audit (`check_json_diffs.py`,
  `verify_relabelling_and_audit.py`).**
  Every key and leaf of `references.json` at `22e3a2a121` and `5df5db49a7` is
  compared recursively across all three packages. All 188 enumeration trials across
  all 19 cases at `5df5db49a7` are scanned to verify exact coverage of active-rest
  trials with `s·R ≤ 0`, absence of missed or falsely relabelled trials, and exact
  value invariance across all 18 pre-existing cases.

## Results

### 1. New case `F2B-VAC-LIFT` (`rt_a3_friction_pressure`)

- **Model flexibility.** All 9 entries of the 3×3 flexibility at `S` match the
  independent forward-integration derivation identically in `Q(π)` and bit-for-bit
  in binary64, including `f_zz = (1506429π + 11461720)/(8253600000000π) m/N`.
- **Free pressure contraction.** At `p = −1 MPa`,
  `ε_p = (1 − 2ν)·p·A_i/(E·A_n) = −81/9500000`. Direct integration confirms
  `u_free(P) = ε_p·(P − A)` and `RY = 0` at every node:
  - `A`: `(0, 0, 0)`
  - `B1`: `(0, −81/9500000, 0)`
  - `B2`: `(−243/95000000, −1053/95000000, 0)`
  - `S`: `(−1053/95000000, −1053/95000000, 0)` (`−1.1084210526315789e-05 m`)
  - `C`: `(−729/47500000, −1053/95000000, 0)`
  - Anchor A reaction `(FX, FZ, MY) = (0, 0, 0)`; `R_rest = 0`, `R_shoe = 0`, `N = T = 0`.
- **All 12 state combinations (`s = −1`, `μ = 3/10`, `p = −1 MPa`, `Px = Pz = 0`):**

| # | Rest / Shoe | Verdict (source-first) | Independent deciding quantities |
|---|---|---|---|
| 0 | inactive / inactive | **strict** | separation `s·u_z = +1053/95000000 m` (`+1.108421e-05 m > 0`); `N = 0`, `T = 0` |
| 1 | inactive / stick | inadmissible | `s·u_z = (661314537π + 7612834086)/(18622755000000π + 282655400000000) = +2.840427e-05 m > 0`; shoe inconsistent with released source (`N = 0`) |
| 2–5 | inactive / slide `±`, `β = ±1` | inadmissible | `s·u_z = +1053/95000000 m > 0`; shoe inconsistent with released source (`N = 0`) |
| 6 | active / inactive | inadmissible | `s·R = (−91484640π)/(1506429π + 11461720) = −17.747440 N < 0`; shoe inactive inconsistent with active rest |
| 7 | active / stick | inadmissible | `s·R = (−57455006974560π² − 661403025391680π)/(108679770441π² + 3053186354160π + 16002858897436) = −99.181837 N < 0`; signed trial stick margin `μ(sR) − |T| = −264.766798 N < 0` |
| 8 | active / slide+, `β = +1` | inadmissible | `s·R = (−457423200π)/(8180145π + 63690113) = −16.076258 N < 0`; `β·R = +16.076258 N`; slip `d·u_x = −1.523130e-05 m < 0` |
| 9 | active / slide+, `β = −1` | inadmissible | `s·R = (−457423200π)/(6884145π + 50927087) = −19.806380 N < 0`; `β·R = −19.806380 N < 0`; slip `d·u_x = −1.454766e-05 m < 0` |
| 10 | active / slide−, `β = +1` | inadmissible | `s·R = −19.806380 N < 0`; `β·R = +19.806380 N`; slip `d·u_x = +1.454766e-05 m` |
| 11 | active / slide−, `β = −1` | inadmissible | `s·R = −16.076258 N < 0`; `β·R = −16.076258 N < 0`; slip `d·u_x = +1.523130e-05 m` |

- **Exact comparison.** All 63 numeric leaves of `F2B-VAC-LIFT` in `references.json`
  match the independent `Q(π)` formulas identically and agree bit-for-bit in IEEE
  binary64. Under the source-first reading of DEL-04-04, exactly 1 of 12
  combinations (`inactive / inactive`) is strictly admissible and 0 are weakly
  admissible.
- **Strict-inequality judgment under DEL-04-04.**
  - Under DEL-04-04 lines 26–29 read source-first (establish the one-way source's
    release first by strict separation `s·u_z > 0`, whence `N = +0` and the shoe is
    inactive with `T = 0`), `F2B-VAC-LIFT` is strictly established.
  - Under the literal confirmation parenthesis at `execution/PKG-04/DEL-04-04/ScopeOfWork.md:32`
    ("a friction normal derived from a reaction, which must be established as
    nonzero"), `N = 0` cannot be established nonzero, leaving 0 confirmed
    combinations. The physical state (strict separation `1053/95000000 m`, `N = T = 0`)
    is identical under both readings.
- **Coverage of `DEL-04-01/ScopeOfWork.md:137`.**
  Row 137 names "a friction support whose normal source is a one-way stop that
  stays active (F-2a) or lifts off under vacuum (F-2b)". `F2B-VAC-LIFT` covers the
  vacuum lift-off witness: it places a friction support whose normal source is a
  one-way stop on the pressurized O-1 bend line, and under vacuum (`p = −1 MPa`,
  zero nodal load) the contraction draws `S` away from the overhead stop (`s = −1`)
  so the stop lifts off with strictly positive separation and the shoe becomes
  inactive. At positive pressure (`p = +1 MPa`, zero nodal load, `s = −1`), the
  same stop is pressed rather than lifted: released `s·u_z = −1053/95000000 m < 0`,
  and the unique strict state is `active / slide+` (`β = −1`) with
  `s·R = +19.806380 N` and `u_x(S) = +1.454766e-05 m`. Reversing the rest's
  bearing sense to `s = −1` is within DEL-04-04's one-way support definition and
  is declared explicitly in the JSON and README.

### 2. Relabelling and value invariance (`22e3a2a121` → `5df5db49a7`)

| Package | Cases / Trials audited | Existing active-rest `s·R ≤ 0` trials relabelled | New-case active-rest `s·R ≤ 0` trials | Missed / False positive | Value or admitted-record value changes |
|---|---|---|---|---|---|
| `kd5_gap` | 11 / 104 | 5 (`MIX-CLOSED-LIFTED`: trials 5, 12, 13, 14, 15; 7 strings) | 0 | 0 / 0 | 0 |
| `friction_lift_off_normal` | 3 / 24 | 4 (`LIFT-0-LIFT-OFF`: trials 4, 5, 6, 7; 5 strings) | 0 | 0 / 0 | 0 |
| `rt_a3_friction_pressure` | 5 / 60 | 6 (`F2B-LIFT`: trials 6, 7, 8, 9, 10, 11; 7 strings) | 6 (`F2B-VAC-LIFT`: trials 6–11; 7 rows) | 0 / 0 | 0 |
| **Total** | **19 / 188** | **15 existing trials (19 strings)** | **6 trials (7 rows)** | **0 / 0** | **0** |

- In `kd5_gap` `MIX-CLOSED-LIFTED`, the other 3 active-rest trials (indices 4, 6, 7,
  with `gap B` open) have `s·R > 0` (`+9933.09 N`, `+7518.80 N`, `+14631.17 N`)
  and properly retain `normal N`.
- Every active-rest trial with `s·R ≤ 0` (all 21 across the 3 packages) now labels
  its source-reaction row `signed trial source reaction s*R_source (not > 0, so
  the physical N is +0)` and, on stick trials, its margin row `signed trial stick
  margin mu*(s*R_source) - |T| (the physical N is +0)`. No such trial labels a
  non-positive `s·R` as `normal N` or its stick quantity as `stick margin mu*N - |T|`.
- **Other non-value JSON changes** occur only in `rt_a3_friction_pressure/references.json`
  (`kd5_gap/references.json` and `friction_lift_off_normal/references.json` have
  zero other JSON diffs):
  - `"rest S bearing sense s": 1` added on the 4 pre-existing cases (`F2B-VAC-STICK`,
    `F2B-VAC-SLIDE`, `F2B-LIFT`, `F2B-VAC-SLIDE-NEG`), matching O-1's `s = +1`;
  - 14 rational-constant `.exact` strings simplified from `(±a)/(b)` to `±a/b`
    (`-81/19000000`, `-1053/95000000`, `1053/9500000`), all parsing to the exact
    same `Fraction` with bit-identical binary64 `value`;
  - metadata updates in `model.supports[0].bears`, `conventions.one-way`, added
    `conventions["trial normal"]`, and `checks.count` (`326 → 399`).
  - None of these changes any numerical value a consumer reads.

### 3. Determinism

In the detached checkout at `5df5db49a79630205fa7d64039afbc693b54c0fd`:
- `shasum -a 256 -c SHA256SUMS` passed before running generators for all three
  packages (3 files each).
- Each generator ran once with `python3 -I -B generators/<name>.py --write`:
  - `kd5_gap`: `wrote references.json and SHA256SUMS; 492 checks pass`
  - `friction_lift_off_normal`: `wrote references.json and SHA256SUMS; 295 checks pass`
  - `rt_a3_friction_pressure`: `wrote references.json and SHA256SUMS; 399 checks pass`
- `shasum -a 256 -c SHA256SUMS` passed after for all three packages.
- `git status --short` and `git diff --stat` were empty: every regenerated byte
  matched `5df5db49a7`.

## Consistency with governing text and READMEs

- **Status sentences.**
  - `kd5_gap/README.md:16–19` and `friction_lift_off_normal/README.md:22–25`:
    accurate for both packages (no mechanical solution was refuted in the first
    refutation; the post-refutation relabelling changed no value).
  - `rt_a3_friction_pressure/README.md:20–24`: accurate at `5df5db49a7` prior to
    this refutation (the first four cases had no mechanical solution refuted;
    `F2B-VAC-LIFT` and the relabelling were added in answer to the first refuter's
    findings and had not yet been refuted when written).
- **Source-first standing sentences.**
  - The added bullets in `kd5_gap/README.md:214–221` (`MIX-CLOSED-LIFTED`) and
    `rt_a3_friction_pressure/README.md:208–215` (`F2B-LIFT`, `F2B-VAC-LIFT`),
    together with the existing bullet in `friction_lift_off_normal/README.md:136–140`
    (`LIFT-0-LIFT-OFF`), are true of the packages and accurately reflect both
    `DEL-04-04/ScopeOfWork.md:26,29,32` and the fact that the JSON `standing`
    strings carry the source-first reading.
- **Other new README statements.**
  - `rt_a3_friction_pressure/README.md:119–121` properly qualifies `"With s = +1,
    β = −1 is never admissible"` (under `s = −1`, `β = +1` is the contradictory
    sign).
  - `rt_a3_friction_pressure/README.md:163–174` accurately states all `F2B-VAC-LIFT`
    quantities, including the active-rest trial `s·R` range (`−16.08` to `−99.18 N`,
    verified as `−16.076258` to `−99.181837 N`) and positive-pressure contact.

Non-value wording/metadata observations (none changes a mechanical value or
refutes a case):

1. **JSON `"status"` strings lag READMEs.** Line 3 of `references.json` in all
   three packages still reads `"candidate frozen references, derived by their
   author; not yet independently refuted"`, whereas the three READMEs were
   updated to record the first refutation.
2. **Cosmetic backtick quote in `Rejected trials`.** All three READMEs quote the
   stick-trial margin label as `` `signed trial stick margin mu*(s*R_source) - |T|` ``,
   omitting the trailing ` (the physical N is +0)` that appears in the JSON
   `quantity` strings.
3. **Asymmetry in JSON `conventions`.** `rt_a3_friction_pressure/references.json`
   adds `conventions["trial normal"]`; `kd5_gap/references.json` and
   `friction_lift_off_normal/references.json` do not (consistent with keeping
   those two JSON diffs strictly to the relabelled trial rows).

## What is not established

- No product run, product convergence check, error enclosure, or comparison
  tolerance is established.
- Under the literal confirmation parenthesis at `DEL-04-04/ScopeOfWork.md:32`,
  the released cases (`F2B-VAC-LIFT`, `F2B-LIFT`, `MIX-CLOSED-LIFTED`,
  `LIFT-0-LIFT-OFF`) have zero derived normal and are unconfirmed until that
  parenthesis is aligned with the source-first reading; the JSON `standing` field
  encodes only the source-first reading.
- As in the first refutation of `rt_a3_friction_pressure`, the O-1 pressure
  formulation is the uniform eigenstrain `ε_p` model (no wall end actions or
  `N_w`), and ideal rational inputs such as `3/10` are not binary64-exact in SI
  units (`p = −1 MPa` and zero nodal loads are binary64-exact).
- Only the `22e3a2a121..5df5db49a7` additions and relabelling were independently
  re-derived here; the 18 pre-existing mechanical solutions were verified unchanged
  by exact diff against `22e3a2a121` rather than re-derived from scratch (they
  were independently refuted at `39dc4e63d1`).

## Verdicts

| Scope | Verdict |
|---|---|
| `F2B-VAC-LIFT` mechanical solution, all 12 trial states, margins, and 63 leaves | **not refuted** |
| `F2B-VAC-LIFT` strict admissibility under DEL-04-04 | **not refuted under source-first reading**; conditional on that reading (unconfirmed under literal `DEL-04-04:32`) |
| `F2B-VAC-LIFT` coverage of `DEL-04-01:137` ("lifts off under vacuum") | **not refuted** (covered via `s = −1` overhead stop on O-1) |
| Relabelling of the 15 existing active-rest `s·R ≤ 0` trials + 6 new trials | **not refuted (correct)**; 0 missed, 0 false positives, 0 value or admitted-record changes |
| Non-value JSON changes (`rest S bearing sense s`, `-a/b` formatting, conventions) | **not refuted**; change no value a consumer reads |
| New README sentences (status, source-first standing, `F2B-VAC-LIFT` narrative) | **not refuted** (3 minor non-value metadata/wording notes recorded above) |
| Determinism and `SHA256SUMS` (all three packages at `5df5db49a7`) | **not refuted** |
