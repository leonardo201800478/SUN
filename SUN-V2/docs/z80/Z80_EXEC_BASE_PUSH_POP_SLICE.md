# Z80-EXEC-BASE — PUSH/POP register pairs

**Status:** implementation candidate on branch `feat/z80-push-pop-20261219`; exact-HEAD CI and final review pending.

**Base:** PR #1863 (CALL nn / RET) merged to `main` at `532e44277b66a1603d4f1b9441f942b395567c01`.

## Scope

Implement the eight documented base opcodes:

| Opcode | Instruction | Register pair |
|---|---|---|
| `C5` | `PUSH BC` | BC |
| `D5` | `PUSH DE` | DE |
| `E5` | `PUSH HL` | HL |
| `F5` | `PUSH AF` | AF |
| `C1` | `POP BC` | BC |
| `D1` | `POP DE` | DE |
| `E1` | `POP HL` | HL |
| `F1` | `POP AF` | AF |

The `qq` selector is BC, DE, HL, or AF. AF is represented separately from the ordinary register-pair type because F belongs to the architectural-state record, not the general register file.

## Evidence classification

### FACT — documented instruction contract

Primary source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000, sections **PUSH qq** and **POP qq**.

- PUSH takes 11 T-states across three M-cycles `(5,3,3)`.
- POP takes 10 T-states across three M-cycles `(4,3,3)`.
- PUSH stores the high byte first at the decremented stack address, then the low byte at the next decremented address.
- POP reads the low byte first, then the high byte, incrementing SP after each read.
- The supported pair selector is BC/DE/HL/AF.
- PUSH does not alter flags. POP BC/DE/HL does not alter flags; POP AF restores F from the low stack byte.

Reference: https://www.zilog.com/docs/z80/z80cpu_um.pdf

### INFERENCE — executable software decomposition

- PUSH's 5-T first M-cycle is represented as the existing 4-T M1 fetch followed by one CPU-local T5 obligation; the two stack writes then consume three T-states each.
- POP is represented as the 4-T M1 fetch followed by low-byte and high-byte memory reads, three T-states each.
- PUSH captures the source pair at M1 completion; the high/low write sequence uses that captured value.
- POP commits the destination pair only after the high-byte read completes.
- These are software continuation boundaries. They do not assert physical pin levels, external-bus inactivity during T5, a silicon latch edge, or sub-T-state timing.

### UNKNOWN — deliberately preserved

- Physical pin behavior during PUSH's fifth T-state remains UNKNOWN.
- No undocumented silicon revision behavior, hidden flags, or interrupt-acceptance boundary is inferred.
- Any behavior not stated in the cited instruction contract remains UNKNOWN.

## Register and stack semantics

- PUSH writes high byte to `SP-1`, then low byte to `SP-2`; final SP is `original SP-2`.
- POP reads low byte from `SP`, then high byte from `SP+1`; final SP is `original SP+2`.
- All SP arithmetic wraps at 16 bits.
- AF is packed as A in the high byte and F in the low byte.
- PUSH AF captures A/F before the stack sequence and preserves F.
- POP AF updates A/F together after the high-byte sample; POP BC/DE/HL leaves A/F unchanged.
- CALL/RET behavior remains unchanged.

## Temporal and snapshot contract

- M1 and memory read/write WAIT behavior reuse existing typed transactions and CHRONOS grants.
- PUSH has one CPU-local T5 obligation, followed by two 3-T write transactions.
- POP has two 3-T read transactions after M1.
- No device or mapper transaction is added. The SMS integration test uses only the existing system-RAM stack window.
- Snapshot version advances to v13. PUSH pre-write, both PUSH write stages, and both POP read stages are validated for opcode/pair, captured value, SP/address, flags, PC/R, transaction IDs and phase.
- Versions 1–12 are rejected; no migration is defined.

## Validation matrix

The implementation adds:
- All four PUSH and all four POP encodings.
- High-before-low PUSH and low-before-high POP.
- AF packing/unpacking and flags preservation/restoration.
- Exact 11-T PUSH and 10-T POP durations.
- SP wraparound at `0000/FFFF`.
- Snapshot/restore for PUSH pre-write, high/low writes, and low/high reads.
- Corrupted snapshot rejection.
- WAIT/resume tests proving SP is not decremented/incremented twice.
- SMS machine/CHRONOS integration: PUSH BC followed by POP DE through system RAM, with exact time and adapter transaction terminality.

## Explicitly out of scope

- Conditional CALL/RET, RST, EX (SP),HL, LD SP,HL and other stack-related instructions.
- IX/IY stack forms, undocumented aliases, interrupts/NMI/HALT and prefix variants.
- Mapper/cartridge writes, I/O, VDP, PSG, YM2413, or CHRONOS redesign.
- Gameplay/compatibility claims or gate promotion.
- ROM/BIOS artifacts.

`BlockUnresolved`, UNKNOWN classifications and all existing operation authorizations remain unchanged.
