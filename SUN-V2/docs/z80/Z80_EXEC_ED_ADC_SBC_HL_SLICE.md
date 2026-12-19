# Z80-EXEC-ED — ADC/SBC HL,ss

**Status:** implementation candidate on branch `feat/z80-adc-sbc-hl-ss-20261219`; exact-HEAD CI and final review pending.

## Scope

Implement only the eight documented ED-prefixed 16-bit arithmetic encodings:

| Encoding | Instruction | Operation |
|---|---|---|
| `ED 4A` | `ADC HL,BC` | `HL ← HL + BC + C` |
| `ED 5A` | `ADC HL,DE` | `HL ← HL + DE + C` |
| `ED 6A` | `ADC HL,HL` | `HL ← HL + HL + C` |
| `ED 7A` | `ADC HL,SP` | `HL ← HL + SP + C` |
| `ED 42` | `SBC HL,BC` | `HL ← HL - BC - C` |
| `ED 52` | `SBC HL,DE` | `HL ← HL - DE - C` |
| `ED 62` | `SBC HL,HL` | `HL ← HL - HL - C` |
| `ED 72` | `SBC HL,SP` | `HL ← HL - SP - C` |

`ss` selects BC, DE, HL, or SP. Both source and destination values are captured before the arithmetic continuation begins; this is required for the `ss=HL` forms.

## Evidence classification

### FACT — documented instruction contract

Primary source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000, sections **ADC HL,ss** and **SBC HL,ss**, printed pages 180–181.

- Both instructions use four M-cycles and 15 T-states: `(4,4,4,3)`.
- ADC adds the source pair and carry-in to HL; SBC subtracts the source pair and carry-in from HL.
- The documented source-pair selector is BC/DE/HL/SP.
- S and Z follow the 16-bit result.
- H reflects carry from bit 11 for ADC and borrow from bit 12 for SBC.
- P/V reflects signed overflow.
- ADC resets N; SBC sets N.
- C reflects carry out for ADC and borrow for SBC.

Reference: https://www.zilog.com/docs/z80/z80cpu_um.pdf

### INFERENCE — executable software decomposition

- The existing prefix state machine performs two M1 fetches: `ED` followed by the arithmetic subopcode.
- The remaining seven T-states are represented as CPU-local `InternalTState` obligations T9–T15, granted one at a time by CHRONOS.
- The arithmetic result and F are committed at completion of modeled T15.
- These internal actions do not create bus-adapter transactions, device effects, or WAIT samples in this software model.

This decomposition is an executable representation of the documented total duration. It does **not** assert physical pin levels, external-bus inactivity, a sub-T-state latch edge, or a silicon-specific commit edge for T9–T15.

### UNKNOWN — deliberately preserved

- F3/F5 behavior is not specified by the cited instruction descriptions. SUN preserves their stored values verbatim; this is not a claim about silicon behavior.
- Physical bus-pin behavior and any sub-T-state edges during the internal portion remain UNKNOWN.
- No undocumented revision-specific behavior is inferred.

## Flags

Only the documented S/Z/H/PV/N/C bits are calculated. F3/F5 are preserved verbatim.

- ADC: S/Z from result, H from bit-11 carry, P/V from signed overflow, N=0, C from bit-15 carry.
- SBC: S/Z from result, H from bit-11 borrow, P/V from signed overflow, N=1, C from unsigned borrow.
- Carry-in is sampled from the pre-instruction C flag.
- Arithmetic wraps to 16 bits.

## Temporal and snapshot contract

- Both opcode fetches use the existing M1/typed WAIT path; R increments once per M1 and PC advances over the two-byte instruction.
- Seven CPU-local obligations T9–T15 use the existing CHRONOS grant path. No subsystem advances time independently.
- Snapshot version advances to v12. The continuation records the subopcode, selected source pair, captured HL/source operands, result, previous/result flags, refresh state and current internal phase.
- Restore validates the operation, source pair, captured operands, computed result/flags, PC/R and phase. Versions 1–11 are rejected; no migration is defined.
- `ss=HL` is validated with both operands captured before HL is updated.

## Validation matrix

The implementation adds:
- All eight encodings and all four source-pair selectors.
- Carry-in and borrow-in cases, bit-11 half-carry/half-borrow, signed overflow, sign, zero, bit-15 carry/borrow and 16-bit wraparound.
- Preservation of F3/F5 and the documented N behavior.
- Exactly 15 T-states: two M1 fetches plus seven CPU-local obligations.
- Snapshot/restore continuation at every internal phase T9–T15 and rejection of corrupted result, flags or source snapshots.
- SMS machine/CHRONOS integration proving the 15-tick duration and no bus-adapter transaction during the seven internal obligations.

## Explicitly out of scope

- `ADD IX/IY,pp`, DD/FD arithmetic, and undocumented aliases.
- Other ED arithmetic, including 8-bit I/O, block operations and special-register transfers.
- IRQ/NMI, HALT/EI/DI, CALL/RET/RST, stack operations, mapper behavior or peripheral I/O.
- Any change to CHRONOS, the bus adapter, VDP, PSG, device authorization registries or gate status.
- ROM/BIOS artifacts and gameplay claims.

`BlockUnresolved` and all existing UNKNOWN classifications remain unchanged.
