# Operating conditions and hydrostatic test

[Data provenance](../README.md#provenance) applies to every record.

DEL-02-04 (c), (h) and the test operand of (e), for DEL-03-03 and
DEL-04-01. Copy only `generate.py` into an empty directory. Run
`python3 -I -B generate.py` there to write `expected.json`. It uses only
the standard library and reads no files. All data are invented.
PRD/CON-02 applies in full, including to the algebraic combination.

## Three versions of one line

The nominal straight pipe goes from fixed A to B along +X. Use model
axes, +Y up and right-hand moments and rotations. The spring S acts in Y
at B, with no preload. The friction support F at B has a rigid +Z contact
normal and zero clearance. A point force toward −Z presses the pipe against
it. Friction is explicitly switched off in each case. F balances the
point force and exerts no tangential force. Each case's final states are
one joint reading. Forces and moments are those of supports on the pipe.
The `B` responses give signed displacements and rotation at B.

* `line` has two operating conditions, cool and warm, each used by its
  namesake case, plus a separate hydrostatic test. Numeric inputs are
  explicit. A string names the condition supplying just that quantity.
  The reuse cases take one warm input at a time and then all three.
  A test locks S at installation. In operation S acts as designed.
* `standalone` has no operating conditions. The test matches the one
  on `line`. Another test has no thermal load and needs no temperature.
* `wide` is a numerical range example with finite temperatures up to
  10⁶⁰ K, beyond the earlier bounded decimal resolution. Its fictitious
  material has a constant expansion coefficient of 10⁻⁶³ per kelvin,
  keeping strains small. The same temperature-independent elastic
  constants apply over the whole range. These are arithmetic inputs,
  with no claim about material suitability at those temperatures.

## Derivation

Let b be bore area, Aₛ metal area, I the annular second moment and L the
length. The approach here uses the closed-end exact pressure route with
lengthening enabled. For gauge pressure p the end thrust gives axial
membrane stress `s = p b / Aₛ`. In a thick cylinder radial and hoop
stresses have the forms `s − c/r²` and `s + c/r²` from radial equilibrium,
with radial stress −p on the inside and zero outside. Their sum is 2s.
Hooke's law gives free axial strain `(1 − 2ν) s/E` plus `α ΔT`, with ΔT
relative to installation when the thermal load acts. Multiply by L for
the axial displacement. No support opposes this extension. To check the
published displacement, subtract the thermal strain from displacement
divided by length. Multiplying the remaining strain by E Aₛ/(1−2ν)
must recover the pressure thrust p b.

Bare wall and the selected fill give the downward intensity
`w = g (ρ_wall Aₛ + ρ_fill b)`. Integrating the Euler–Bernoulli curvature
`[R (L−x) − w (L−x)²/2] / (E I)` from the fixed end gives the signed
tip rotation and displacement

    θ = (R L²/2 − w L³/6) / (E I)
    y = R L³/(3 E I) − w L⁴/(8 E I).

Solve for upward tip reaction R with `y = −R/k` for the active spring or
`y = 0` for the lock. Vertical equilibrium and moments about A give
`A_Fy = w L − R` and `A_Mz = w L²/2 − R L`.

The generator suppresses each effect alone, then substitutes each other
operating value alone in the operating pair and the distinct test.
Suppression means no thermal strain, no pressure or an empty bore. Those
are physical controls. Missing required model inputs remain errors for
the consumer. Each control and each wrong spring setting must move a
compared response by the PRD/CON-02 physical effect measure. The
algebraic difference on `line` combines the listed signed responses at
identical places with factors +1 for test and −1 for warm. Omitting either
operand must fail. States are never subtracted.
