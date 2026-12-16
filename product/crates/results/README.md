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

`Frame::open` takes ownership of the received buffer and checks the frame
boundaries. Row and group reads check their own references. A damaged
unrequested row can therefore remain undetected until it is needed.

`Held::page` returns up to 1,000 rows. The offset and publication ordinal
are zero-based. A nonempty filter combines its conditions before ordering.
The located position is in the filtered order, even when that position
falls outside the requested page. Use the ordinal to distinguish a result
id that recurs in more than one case.

Magnitude order groups rows by stored unit, in first-admitted order.
Equal magnitudes retain their publication order in either direction.
Rows without numbers come last. An unfiltered page in publication order
reads only its slice. Other queries may scan comparison fields and retain
row positions. `Held::array` reads one case or combination and kind from
the directory. A row with no basis remains available through pages.

## Adding a kind

Add a JSON file in [kinds](kinds) with a unique kind name. Follow the
[displacement example](kinds/global_nodal_displacement_y.json) for the
unit map, family, axes, sign, place, section, combination rule and
example row. The example's unit must occur in the declaration. Each
physical unit must resolve for the stated dimension. Discovery checks
each file and rejects duplicate identities. The declaration describes
how the quantity combines. The reader never forms a load combination.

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
