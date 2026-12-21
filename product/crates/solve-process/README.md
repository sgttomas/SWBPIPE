# Solve process

The desktop starts one child for a solve. The application enters
`run_solve_worker` before starting Tauri when the first argument is
`WORKER_FLAG`. Normal callers use the job registry in the
[application](../../app/) and keep the job identifier and the input
revision together.

The parent admits the serialized request and an initial memory grant
before launch. The child checks its parent, takes private control pipe
descriptors and closes inherited descriptors. It acknowledges the
revision after reading the request. The parent verifies the acknowledgement
before releasing the worker to solve. A changed open model cannot alter
that input.

The child calls the ordinary case-solving entry in the selected mode.
Inside the capped process it hands the typed result and byte limit to
the application’s publication function. The function consumes the result
and returns bytes for the existing channel or a reason for refusal. The
parent checks the length against the current grant before allocating
storage. Grant requests report the required size and
the physical footprint. The parent checks available resources and
outstanding reservations before permitting growth. The result needs its
own reservation while the worker still holds its grant. The parent checks
the revision, length, bytes, absence of trailing data and successful
child exit before publishing a result. It reaps a cancelled or failed
worker before releasing the grant.

The product launcher clears the inherited environment except for the
home, Core Foundation home and temporary directory. It supplies the
spawning process identity separately. The worker watches that parent
throughout the solve. The grant and the measured lifetime peak are
different quantities. The worker footprint contributes to the total
desktop footprint. A grant test alone cannot establish the end-to-end
memory or responsiveness limits.

From the repository root, run

```sh
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-solve-process
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-app --test solve_session
```

The worker tests exercise both solver modes, revision mismatches, broken
pipes, short frames, grant exhaustion, cancellation, parent loss and
result custody. The application tests compare a signed cantilever with
an independent calculation, then change a load while the original solve
is held in the worker. The repository's numerical comparison separately
checks the recorded cases and the independent reference values.
