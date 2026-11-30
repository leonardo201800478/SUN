# sun-chronos-time

Isolated Rust workspace crate for the SUN V2 CHRONOS temporal foundation.

This first production slice implements profile-defined integer master time, reduced rational local-clock ratios, local cycle counters with retained conversion remainder, exact rational future-edge coordinates, monotonic checked advancement, non-mutating previews, stale-preview rejection and validated clock-history snapshots.

It does not implement a scheduler, deadline agenda, device execution, bus, CPU or hardware phase arbitration. It has no dependency on V1 crates.

The integer/rational width in this initial implementation is a candidate encoding, not a frozen architectural choice. It remains subject to supported-profile range proof, differential/property tests against the independent R2 model, serialization/replay validation and hot-path benchmarks.
