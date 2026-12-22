# sun-chronos-time

Isolated Rust workspace crate for the SUN V2 CHRONOS temporal foundation.

This first production slice implements profile-defined integer master time, reduced rational local-clock ratios, local cycle counters with retained conversion remainder, exact rational future-edge coordinates, monotonic checked advancement, non-mutating previews, stale-preview rejection and validated clock-history snapshots.

It does not implement a scheduler, deadline agenda, device execution, bus, CPU or hardware phase arbitration. It has no dependency on V1 crates.

The integer/rational width in this initial implementation is a candidate encoding, not a frozen architectural choice. It remains subject to supported-profile range proof, differential/property tests against the independent R2 model, serialization/replay validation and hot-path benchmarks.

## Independent R2 candidate comparison

The isolated integration test `tests/r2_reference_vectors.rs` consumes 96 exact vectors generated from the independent Python R2 `ClockDomain` model. The vectors cover integer and fractional local/common ratios, initial phase remainders, non-zero registration times, long advances, future-edge coordinates, and chunked-versus-single advancement. The Python R2 suite regenerates and verifies the committed fixture; the Rust test then compares the candidate implementation to those same exact expectations.

This is candidate-level differential evidence for the clock conversion/edge subset only. It does not freeze the u128 encoding, prove all profile ranges, validate the coordinator/agenda, or approve production CHRONOS by itself.
