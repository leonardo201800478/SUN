# Z80-EXEC-BASE — INC/DEC 16-bit register-pair slice

## Scope

Implement only the eight unprefixed base opcodes:

| Opcode | Instruction | Pair |
|---|---|---|
| 03 | INC BC | BC |
| 13 | INC DE | DE |
| 23 | INC HL | HL |
| 33 | INC SP | SP |
| 0B | DEC BC | BC |
| 1B | DEC DE | DE |
| 2B | DEC HL | HL |
| 3B | DEC SP | SP |

The `ss` encoding is BC, DE, HL, SP. IX/IY-prefixed INC/DEC remain outside this slice.

## Evidence classification

- **FACT:** ZiLOG 1982/83 Data Book, Z80 CPU, “16-Bit Arithmetic Group”: INC ss and DEC ss each use one M-cycle and six T-states; the table identifies `ss = BC, DE, HL, SP`. It marks S, Z, P/V and C as unaffected, and H/N as undefined.
- **FACT:** opcode pattern is `00 ss0 011` for INC ss and `00 ss1 011` for DEC ss.
- **INFERENCE / software decomposition:** the current base M1 fetch is four T-states. To represent the documented six-T-state total without fabricating bus activity, the model emits two CPU-local internal T-state obligations after M1 (named T5 and T6). This is a scheduler-facing decomposition, not a claim about physical pins, an external M-cycle, or a proven silicon register-write edge.
- **UNKNOWN:** physical bus-pin values and WAIT behavior during the internal-only portion are not asserted. No WAIT observation is accepted by the internal action. The exact physical edge at which the pair register changes is also UNKNOWN; the software model commits the result at completion of its final internal T-state.
- **Policy:** H and N are undefined in the source table. The implementation retains the existing stored F byte deterministically; this is a software preservation policy, not a claim that physical Z80 silicon preserves those bits. F3/F5 remain UNKNOWN and are not reinterpreted.

Primary references:
- [ZiLOG Z80 1982/83 Data Book — 16-Bit Arithmetic Group](https://bitsavers.trailing-edge.com/components/zilog/_dataBooks/1982_Zilog_Data_Book.pdf), printed CPU table section; rows INC ss / DEC ss.
- [ZiLOG Z80 CPU User Manual UM008001-1000](https://www.zilog.com/docs/z80/z80cpu_um.pdf), instruction encoding and register-pair definitions.

## Execution contract

1. M1 fetch remains the existing four-T-state bus transaction; opcode sample stays at the existing M1 T3 boundary and the M1 transaction closes at M1 T4.
2. At M1 T4, decode the pair and capture original value, result, flags, instruction address, refresh state, and instruction identity.
3. Emit two persistent `Z80Action::InternalTState` obligations. They carry no physical pin model and create no `PendingBusTransaction` in the bus adapter.
4. CHRONOS grants one local T-state per obligation. The bridge advances common time and completes the CPU continuation without admitting or completing a bus transaction.
5. At the final internal-state completion, commit the pair result and expose the instruction boundary. PC/R follow the existing M1 completion contract; flags are not modified.
6. SMS machine stepping consumes the internal action without memory access, I/O decode, WAIT token, device side effect, or bus ledger entry.

## Snapshot and validation

- Snapshot schema advances to v5. Versions 1–4 are rejected; no migration is defined.
- Snapshot stores the pending opcode, pair, original value, result, prior flags, instruction address, M1 identity, refresh value and internal phase.
- Restore validates opcode/pair correspondence, arithmetic result, unmodified pair/flags, PC/R relationship and transaction-ID progression.
- Tests cover all eight opcodes, wraparound, unchanged flags, exact six-T-state model duration, T5/T6 restore equivalence, malformed snapshot rejection and rejection of unexpected bus/WAIT input.
- SMS machine tests verify CHRONOS time advances by six ticks while the bus adapter has no pending transaction and its terminal transaction identity does not advance during T5/T6.

## Boundaries

- No ADD HL,ss; ADC/SBC HL,ss; IX/IY arithmetic; stack operations; exchange; branch; rotate/shift; HALT; IRQ/NMI; or ED/CB/DD/FD semantics are added.
- No mapper, cartridge write, I/O, VDP, or PSG behavior is enabled.
- `BlockUnresolved` and all existing unresolved bus/device boundaries remain unchanged.
- This slice does not claim full Z80 conformance, physical microtiming, or SMS gameplay readiness.
