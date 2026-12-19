# Z80 base execution slice — DJNZ e (0x10)

**Status:** implementation candidate on branch `feat/z80-djnz-20261219`; not merged.
**Scope:** only the unprefixed DJNZ opcode. No other relative-control-flow family or SMS I/O authorization is changed.

## 1. Authoritative behavior

Primary source: [ZiLOG UM008011-0816, Z80 CPU User Manual, “DJNZ,e”](https://www.zilog.com/docs/z80/um0080.pdf#page=292).

The instruction operation is:

- `B ← B − 1` (8-bit wrapping).
- If the result is zero, continue at the sequential PC.
- If the result is nonzero, add the signed displacement to the sequential PC.
- Flags are not modified.

The manual specifies the exact M-cycle/T-state totals:

| Path | M-cycles | T-states | Cycle breakdown |
|---|---:|---:|---|
| B becomes zero (not taken) | 2 | 8 | M1=5T, M2=3T |
| B remains nonzero (taken) | 3 | 13 | M1=5T, M2=3T, M3=5T |

The displacement is relative to the PC after the opcode and displacement have been fetched. PC arithmetic wraps at 16 bits.

## 2. Deterministic participant mapping

CHRONOS remains the only authority that grants local T-states. The Z80 exposes obligations; it does not advance common machine time.

- M1 T1–T4: opcode fetch, existing M1 protocol and WAIT handling.
- M1 T5: one CPU-local obligation represented as `InternalTStatePhase::T5`. At its completion, the participant commits the modeled 8-bit decrement of B and opens the displacement M2 read.
- M2: normal memory-read T1/T2/TW/T3 path. WAIT observations and the sampled displacement use the existing typed bus contract.
- If decremented B is zero, instruction boundary follows M2: 8 nominal T-states.
- If decremented B is nonzero, M3 is represented by five CPU-local obligations T9–T13; PC is committed to the branch target at completion of T13: 13 nominal T-states.

The end of T5 is the deterministic architectural commit boundary used by this model. The manual establishes cycle totals and operation semantics, but does not provide evidence for a finer electrical latch edge here. No sub-T-state edge is claimed.

## 3. Suspended state and snapshots

Snapshot version is v11; v1–v10 are rejected because no migration is defined.

- `DjnzPreRead`: preserves the original and decremented B values, flags, M1 transaction identity, instruction address and refresh state before T5 completes.
- `DjnzDisplacement`: preserves the same identity across M2, including WAIT suspension and the typed memory sample.
- `DjnzTaken`: preserves signed displacement, computed target, decremented B, flags, refresh state and T9–T13 phase.
- Restore validates PC/address relationships, transaction IDs, B decrement, unchanged flags, refresh state, branch target and allowed phase.

The decrement is committed once, at T5 completion. Resuming an M2 WAIT or a taken M3 continuation must not repeat it.

## 4. Regression coverage

- B=0 wraps to 0xFF and takes the branch.
- B=1 becomes zero and does not branch.
- B=2 and B=0xFF remain nonzero and branch.
- Signed positive/negative displacement and 16-bit PC wrap.
- Exact nominal totals: 8T not taken / 13T taken.
- Flags and unrelated registers remain unchanged.
- WAIT suspension/resumption during displacement read.
- Snapshot/restore before T5, during M2 and through every M3 phase.
- Malformed snapshot mutations for decrement result, B and branch target.

## 5. Explicit non-claims

This slice does not establish complete Z80 coverage, electrical timing beyond the cited M-cycle totals, SMS gameplay compatibility, interrupt acceptance, HALT behavior, or any new device/port authorization. UNKNOWN hardware edges remain UNKNOWN; unresolved operations remain `BlockUnresolved`.
