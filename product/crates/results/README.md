# Reading solved rows

The [reader](src/reader/mod.rs) takes a solve identifier, a model state
identifier and the revision solved. Each page and array returns these
identifiers. Currency belongs to the session. A later edit leaves the
identity of an older table unchanged.

## Storage and queries

Give `Builder::bounded` the row count and the byte allowance for the
finished frame. Push the typed rows once in publication order. A refused
row invalidates the build. The binary frame contains fixed-width slots,
interned UTF-8 labels, source links and a directory of row ordinals by
basis type, basis id and kind. Each measurement keeps its binary64 bits,
including the sign of zero. An absent value has a separate representation.
The byte allowance covers the frame. The caller accounts for transient
allocations while building it.

`Frame::open` takes ownership of the received buffer and checks its length
and word alignment. It checks the directory against the fixed references
for each row, without decoding the readings. An incomplete directory
prevents array reads. Each array lookup checks the entire directory for
invalid labels or a second match, even at a different string offset.
Pages can still read undamaged rows independently.

The table and CSV use one set of cells. A leading apostrophe marks a text
label that a spreadsheet might otherwise evaluate. A label that already
begins with an apostrophe gets a second one. For example, the node `-N1`
appears as `'-N1` in both places. Filtering uses the original identifier.
Use `Held::record_refs` with a table row's publication ordinal to read
its original entity id and optional case or combination id. Result
pages and arrays retain the unmodified source names. The numeric
column and the entered number with its declared unit keep their signs.
`TableRow.value` holds the original number in the stored unit even when
the displayed cells show the converted number and SI unit.
The reader checks optional groups of fields together. An empty label in
a present group is distinct from an absent group.

`Held::page` returns up to 1,000 rows. Each of the kind, entity and ID
filters accepts up to 1,000 keys. The offset and publication ordinal
are zero-based. A nonempty filter combines its conditions before ordering.
The located position is in the filtered order, even when that position
falls outside the requested page. Use the ordinal to distinguish a result
id that recurs in more than one case.

Magnitude order groups rows by stored unit, in first-admitted order.
Equal magnitudes retain their publication order in either direction.
Rows without numbers come last. An unfiltered page in publication order
reads only its slice. Other queries may scan comparison fields and retain
row positions. Text ordering checks all admitted keys before sorting.
`Held::array` reads one case or combination and kind from
the directory. A row with no basis remains available through pages.

## Rows another part keeps

Use `Held::stored` to read a solve whose rows are not in memory, such as one
recorded in a project. The holder implements `Rows`. It reads one row by
ordinal, lists the rows of a case and kind, counts the rows of each such
group, and visits all rows in order with only the parts a query compares. The reader applies the same filters,
orders, units and refusals as for a frame, and never asks for the whole
table. A page in publication order reads only its own rows. A search over
the text of rows, or an order by value, also has to read the values it
compares. `Held::bytes` counts only what the reader itself holds.

## Read a supplied member field

For a signed force, moment or stress component whose declaration includes
`station_sign`, pass the source row's
ordinal, the member length in metres and the producer's ordered quadratic
spans to `Held::retain_member_basis`. The source must
name a member, a load case or combination, a component, a location,
the axes, the basis and the sign convention. The reader matches global
coordinates to model axes and local element and pipe section coordinates
to member axes. A stress with a row-specific section must name the
nominal or reduced section. A recovery token must identify the recovery
method before its section suffix. `section()` returns the resolved section.

The controls use one sign convention along the whole member. A kind
without a station convention still serves its published rows. It cannot
supply a field between them.

- `j_side_action` gives the force or couple exerted by the part toward j
  on the part toward i, in the stated axes. The published node-on-member
  action at i is the negative of the first control. At j it equals the
  last control. A bar pulled with −5 N at i and +5 N at j therefore
  reads +5 N in tension throughout.
- `section_value` uses the section quantity's sign at both ends. For
  example, tensile normal stress is positive at either end.

The spans must end at the member length. After applying the declaration's
convention the bound endpoint must match the published value bit for bit,
including the sign of zero. The holding takes the allocation
once per source ordinal. Retrieve a borrowed field with
`Held::member_basis` using the ordinal from a page or array. The source
row and its declaration remain available with the solve identity.
Recovered magnitudes need their signed operands and a recovery rule.

Stations increase in metres from end i. Each span ends at `end_m` and
starts at the preceding end, initially zero. The three Bernstein
controls describe the quadratic over that interval. Use `at` with
`StationSide::Left` or `StationSide::Right` for the limit from smaller
or larger stations. At a jump the two answers may differ. A side outside
the member has no value. The spans themselves remain available for
consumers that need the complete function. The reader uses the distances
to both ends of a span so a small distance survives near either end.

This entry works in process on supplied data. It does not fit curves to
samples, recover stresses, form combinations or call a solver. Existing
worker frames still carry their original row data. Transport of a solver's
continuous basis needs the corresponding producer. That producer must
reserve the storage for the coefficients before sharing the holding.

Run `python3 -B -m unittest product.checks.result_window.MemberObservation`
from the repository root to exercise both sides of a jump in a temporary
build. A dense solve checks the counter before the reader exercise. The
reader must make zero calls to the instrumented kernel solve functions.

## Adding a kind

Add a JSON file in [kinds](kinds) with a unique kind name. Follow the
[displacement example](kinds/global_nodal_displacement_y.json) for the
unit map, family, axes, sign, place, section, combination rule and
example row. The example's unit must occur in the declaration. Each
physical unit must resolve for the stated dimension. Discovery checks
each file and rejects duplicate identities. The declaration describes
how the quantity combines. `negative` is `never` only where the formula makes
a negative number impossible in every case and combination, and `possible`
otherwise, for a number a person entered as well. In an algebraic sum, signed stress components
combine directly. Resultants require recovery at a common station. Final
active-set diagnostics belong to one solve. The reader never forms a load
combination.

For stress kinds with `published_basis`, read the nominal or reduced
section from the individual row's basis. The moved solver can publish both
for the same member and kind. A member declaration gives the type of
place. The row's location distinguishes the ends and intermediate stations.

## Verification

Run the public boundary tests from the repository root.

```sh
cargo test --locked --manifest-path product/Cargo.toml -p open_pipe_stress_result_export --test reading
```

The [numerical comparison](../../runner/verification/README.md) also
repeats the recorded and independent trials through pages and arrays in a
separate build. The retained evidence readers and standing checks have
their own earlier contracts. They do not determine eligibility to read
these tables.
