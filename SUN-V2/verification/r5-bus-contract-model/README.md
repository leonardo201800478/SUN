# R5-02 — disposable bus transaction contract model

**Status:** experimental reference model; not production implementation and not R5 approval.

## Purpose

Exercise the already-approved R1 transaction semantics that the current bus candidate violates:

- BUS-A01: SAMPLE and COMMIT are independent ordered streams. Each accepts only its first still-pending marker in declared plan order. Marker IDs are identities, not sort keys.
- BUS-A04: an identical identity + descriptor retry returns the recorded pending/failed/terminal transaction state and result. Reusing an identity with a different descriptor is InvalidInput before mutation.
- A failed transaction is not recovered by an identical retry. Recovery is a distinct owner-directed command and processes only the pending suffix.
- Snapshot/restore preserves the registry, marker prefix, terminal result, and retry distinction.
- A bounded registry rejects new admission before mutation when full; it never silently evicts retained identity history.

## Run

No third-party dependencies are required.

```sh
python -m unittest discover -s SUN-V2/verification/r5-bus-contract-model -v
```

The same command is used on Linux and Windows.

## Model boundary

This model is intentionally independent of sun-bus-core and sun-z80-bus-adapter. It is not imported by production crates and does not prove hardware timing, A(E), device atomicity, full-machine snapshot composition, WAIT/TW, IRQ/NMI, or SMS gameplay compatibility.

The model's unbounded registry is a semantic reference: terminal identities/results are retained. A production capacity/retention strategy remains an architecture decision and must preserve the retry contract; no storage strategy is selected here.

BUS-A02, BUS-A03, BUS-A05 beyond the narrow explicit-recovery discriminant, BUS-A06, BUS-A07, and BUS-A08 remain separate R5 work. Passing these tests does not close them.

## Acceptance properties

1. Out-of-order SAMPLE and COMMIT calls fail before invoking the closure and preserve the canonical digest.
2. Non-contiguous marker IDs prove that plan order—not numeric order—is authoritative.
3. An identical applied marker returns its original receipt without a second closure/effect.
4. A transaction cannot complete while any declared SAMPLE/COMMIT marker remains pending; snapshot/restore preserves the accepted prefix and terminal retry registry.
5. Complete and cancel are independently terminal and idempotent.
6. Conflicting same-key descriptors fail without changing the digest.
7. Pending and Failed retries do not advance; only explicit owner recovery resumes the first pending SAMPLE or COMMIT suffix marker.
8. Capacity exhaustion rejects without evicting existing terminal records.
9. Invalid non-prefix snapshots are rejected.

The existing R4 reproduction probes remain unchanged and continue to mean reproduction, not conformance.