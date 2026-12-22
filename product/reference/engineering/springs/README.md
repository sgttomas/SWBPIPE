# Individually locked and omitted springs

DEL-02-03 (e, f) supplies DEL-03-03 with two linear springs, two variable
springs and two constant-effort hangers. All inputs are invented. See the
[shared provenance](../README.md). Copy only `generate.py` into an empty
directory and run `python3 -I -B generate.py` there. It uses the Python
standard library, reads no files and writes `expected.json`. Compare that
file byte for byte with the committed copy. PRD/CON-02 governs every
solved value and the joint state for each case.

## Model and derivation

Use six straight Euler–Bernoulli pipes from the same fixed root to the
six tips in `arms`, with the stated common section. Each tip shares its
support's name. Each input tuple lists kind, XYZ tip coordinates in m,
applied Y force in N, spring rate in N/m and cold force in N, in that
order. All tips are free apart from the specified support.
Use the exact route, no pressure, no gravity load or other loads beyond
the listed tip forces and support laws. Model +Y is up. Each support
acts along +Y. Positive forces act upward **on the pipe**, with the
opposite sign for the pipe's load on the support. Movements are measured
from installation. Every case repeats exactly the same applied loads.

The members lie in the XZ plane. An applied transverse tip force P produces
displacement P/K with K = 3EI/L³ and I = π(OD⁴ − ID⁴)/64, from integrating
the moment P(L − x) twice with zero motion and slope at the root. The
common fixed root prevents one arm's motion from affecting the next.

* As designed, the support applies R = C − k y, where C is the cold force
  and k the rate. Equilibrium gives y = (P + C)/(K + k). A linear spring
  has C = 0 and a constant-effort hanger has k = 0.
* A lock gives y = 0 and its restraint reaction R = −P. Keeping C on the
  pipe would give the lock a reaction −P − C.
* Leaving out the support gives y = P/K. Its state is explicit and it has
  no load row. Keeping C would make y = (P + C)/K.

For each arm the generator checks force balance Ky = P + R separately
from the support law. The checks compare each locked and omitted movement
to the designed one at the physical-effect margin. They separately
detect a retained cold force where applicable. The last two cases
exchange the two settings within every kind. Applying either to both changes a movement and loses
or invents a nonzero reaction. See [omissions](../omissions/README.md) for
the corresponding combinations and extrema.
