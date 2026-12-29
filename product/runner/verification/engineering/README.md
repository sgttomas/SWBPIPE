# Engineering comparisons at the two release builds

Call `engineering.verify(tools, folder)` from the numerical comparison
with the two existing `expected.runtime.Build` objects in base and head
order and a private scratch directory. Print the returned report. Run the
adverse controls from the repository root with
`python3 -B -m unittest product.runner.verification.engineering.test_engineering`.

The helper reads the 15 original independent JSON records and the
separate [component weight reference](../../../reference/engineering/component_weight/README.md).
It checks the
inventory, original values and request mappings independently of which
cases succeed. It calls the existing admission, value and typed probes in
each mode and links one direct observer against each build's libraries.
It never builds a solver. Each measurement uses DEL-02-01 on a single case
or combination. The report keeps original publications and binary64
readings of misses. An unchanged miss stays unmet. A missing reading,
state mismatch, new miss, or changed answer still outside its allowance
fails. Check `unmet` and the outstanding work even when the helper returns.

## What the readings mean

- Component weight keeps its own data and request pins. Only the base
  with the original reference checker can lack the package. Both builds
  use the same 16 new cases even on introduction. Each builds its own
  gravity actions with the weight probe and generates seismic actions
  in the solve. Keep the nominal mechanical wall mark and omit the
  corrosion allowance and pressure declaration. Compare all 87 readings
  per cantilever case and 93 per fixed-fixed case, including zeros, at
  both entries in each mode. This adds 1,440 readings per entry and mode
  to the numerical comparison. The separate pre-removal measurement
  retains its original population.

- Cancellation uses the three actual tip forces or six separate full-span
  intensities and one joint couple, with both signs and both orders. The
  direct ledger checks formation. The solver supplies rotations, movements,
  end actions and reactions. The joint rotation has its own scale. Each
  mode needs all 88 typed measurements. An unchanged failure of this
  correction also fails the change. Separately require the net to agree
  with the signed sum of the terms and with the small applied residual.
  The ordinary value entry still
  reports the checked number refusal until DEL-03-02 step (b).
- The F1a cantilever uses the archived compensating actions. Evaluate
  the root torque on their exact binary values. The end loads for a
  uniform action q are qL/2 and opposite moments of (chord × q)L/12.
  Use the three root spring rates and the free cantilever flexibility
  to check the six rotations, three tip translations and tip magnitude.
  The original warning check still uses its own generated loads.
  While the four families are deferred at the head, check the 21
  available typed controls in both modes. Two contain a loaded joint and
  have their rotation checked directly. The other 19 keep the same
  replies. Once the head restores those families, `four_entries` compares
  all 26 typed controls instead.
- Balance and contact use published reactions. The test translates to P,
  projects on the independent support axes and forms totals. Signed up
  affects that projection. The solver's own along-direction reading is
  checked where available. The exact bend uses the given directional
  factors. Under this pure couple the axial term vanishes, so the elastic
  maximum checks bending. The reference supplies the location band.
- For the direct span and dry line, the cut on the i side is opposite
  the action on the member. Equality includes the point load. The next
  representable station below it checks the left limit. The dry line's
  two interior stations follow from zero shear on each side. Checking
  values there gives no credit for a product search.
- Direct spring controls isolate independent arms at a common clamp.
  They use the stated rate and cold action. Vertical sizing obtains the
  cold setting from that build's rigid weight solve. Device records lacking
  hot loads or travel remain refused. No support with a changing state is
  credited through a direct linear calculation. Each product solve checks
  its actual state rows against the admitted set.
- `resolved-actions` checks reactions separately. The test resolves the
  given elevations, bare source, layers, fill and component actions.
  Native load functions project wind and form seismic line loads. These
  controls do not establish native profile generation, weight selection,
  audit or source reporting. Only the combination controls use the
  explicitly supplied force operands, never as solve actions.
- The report names the first consumers for remaining work. Keep later
  capabilities separate until their real inputs and results exist. A
  changed refusal or newly available case without a reader requires
  examination. When coverage grows, reconcile the reference, request
  and direct-input inventories against their source before changing a pin.
