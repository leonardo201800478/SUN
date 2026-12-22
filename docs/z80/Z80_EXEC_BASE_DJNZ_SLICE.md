# Z80 base execution slice — DJNZ e (0x10)

**Status:** MERGED via PR #1860 at `8debd398806d441474eba1053991b24af64159ca`; post-merge SUN V2 CI #50442908147 SUCCESS.
**Scope:** only the unprefixed DJNZ opcode. No other relative-control-flow family or SMS I/O authorization is changed.

## 1. Authoritative behavior

Primary source: [ZiLOG UM008001-1000, Z80 CPU User Manual, “DJNZ,e”](https://www.zilog.com/docs/z80/z80cpu_um.pdf).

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
- M1 T5: one CPU-local obligation represented as `InternalTStatePhase::T5`; it completes the documented five-T M1 before M2 begins.
- M2 T1: at its completion, the participant commits the modeled 8-bit decrement of B and advances PC to the sequential operand-complete address. This boundary matches the **OBSERVATION** in the Z80 netlist trace below; it is not promoted to an independently verified physical latch edge.
- M2 T2/TW/T3: normal memory-read WAIT and sample path using the existing typed bus contract.
- If decremented B is zero, instruction boundary follows M2: 8 nominal T-states.
- If decremented B is nonzero, M3 is represented by five CPU-local obligations T9–T13; PC is committed to the branch target at completion of T13: 13 nominal T-states.

The primary ZiLOG manual establishes the operation and cycle totals, but does not specify the exact B latch edge. The netlist simulation trace shows B changing at the end of M2 T1 (trace rows T6/0–T6/1); this is classified as OBSERVATION, not a FACT about every physical Z80 revision. The implementation uses the M2 T1 completion as its deterministic architectural commit boundary for both B decrement and sequential PC and makes no sub-T-state claim. Source: [floooh, Z80 instruction timing — DJNZ](https://floooh.github.io/2021/12/06/z80-instruction-timing.html#djnz-d).

## 3. Suspended state and snapshots

Snapshot version is v11; v1–v10 are rejected because no migration is defined.

- `DjnzPreRead`: preserves the original and decremented B values, flags, M1 transaction identity, instruction address and refresh state before T5 completes.
- `DjnzDisplacement`: preserves the same identity across M2, including WAIT suspension and the typed memory sample.
- `DjnzTaken`: preserves signed displacement, computed target, decremented B, flags, refresh state and T9–T13 phase.
- Restore validates PC/address relationships, transaction IDs, B decrement, unchanged flags, refresh state, branch target and allowed phase.

The decrement is committed once, at M2 T1 completion. A snapshot during M2 T1 retains original B; snapshots at T2/TW/T3 retain decremented B. Resuming an M2 WAIT or a taken M3 continuation must not repeat it.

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
