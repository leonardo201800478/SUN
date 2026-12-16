# SMS-IO-001 — I/O decode evidence ledger

**Date:** 2026-12-03
**Status:** RESEARCH IN PROGRESS — no production SMS I/O decoder or VDP write integration authorized
**Related issue:** [#1506](https://github.com/leonardo201800478/SUN/issues/1506)
**Baseline main:** `f838fa322042b6b6f85f25ce68f5cc94cdd29cbf`

## 1. Purpose and evidence rules

Establish the software-visible SMS I/O map and the limits of current hardware evidence before composing `sun-sms-memory`, `sun-sms-vdp`, PSG and controllers behind the Z80 I/O bridge.

Classifications used here:

- **FACT:** directly specified by Sega's Mark III Software Reference Manual for the documented interface.
- **OBSERVATION:** reverse-engineering reports, board tracing, emulator documentation, or code comparison. Useful, but not a standalone hardware fact.
- **HYPOTHESIS:** a plausible interpretation not yet independently established.
- **UNKNOWN:** insufficient evidence; production behavior must remain blocked or explicitly unresolved.

The manual is for the Mark III software-visible interface. Board-specific 315-5216 observations must not automatically be generalized to every SMS revision, SMS2/315-5246, Brazilian integrated variants, Game Gear or Genesis.

## 2. FACT — canonical software-visible ports

Sega's *Software Reference Manual for the SEGA Mark III Console*, Rev. 1, Appendix B (printed pages 22-25), lists:

| Port | Direction | Manual function |
|---|---|---|
| `$3E` | OUT | Memory enables |
| `$3F` | OUT | Joystick port control |
| `$7E` | IN | Gun spot / vertical position |
| `$7F` | IN | Gun spot / horizontal position |
| `$7F` | OUT | PSG |
| `$BE` | I/O | VDP data register |
| `$BF` | I/O | VDP command on write / status on read |
| `$DC` | IN | Joystick port |
| `$DD` | IN | Joystick port |

VDP programming details in printed pages 12-14:

- `$BF` is the command register on write and status register on read; `$BE` is the data register for reads and writes.
- A VRAM/CRAM address command is a two-byte sequence: the first byte contains the low address byte, and the second supplies the upper address bits and operation code. The register-write form uses the first byte as register data and the second byte for the register-write command and index.
- Reading status clears the VDP interrupt request. The manual explicitly warns that an interrupt routine reading status can disrupt a pending two-byte command sequence.
- The manual gives minimum VDP access intervals of 16 Z80A T-states during VBLANK and 29 during active video. These are documented throughput constraints. They do **not** locate the physical acceptance edge of an individual I/O write.

Sega's manual, printed page 24, says ports `$DC/$DD` work with `$3F`, which sets the direction of four bits and supplies two Sports Pad strobe bits. It identifies `$3F` bits 1 and 3 as P1/P2 latch enables in the joystick/gun table. This is not a complete electrical description of all controller-line behavior.

Appendix A, printed page 30, identifies status bits 7/6/5 as VBLANK interrupt, sprite overflow and sprite collision. Bits 4-0 are shown as X. X means unspecified in this software reference; it does not prove high impedance, a pull-up, a bus keeper, or any particular open-bus value.

## 3. OBSERVATION — address decode and mirrors

Charles MacDonald's unpublished *SMS/GG hardware notes* (2000-2002; reproduced in Gearsystem's `smstech.md`) and the SMS Power 315-5216 discussion report that the SMS I/O decode uses A7, A6 and A0, with the other low-byte address bits ignored. The notes also say the high byte of the Z80 I/O address is ignored. The SMS Power participant describes board tracing and software tests on real hardware using an EPROM development cartridge.

This is an **OBSERVATION**, not a Sega-published logic specification. The Sega service schematic for IC BOARD P3 PAL VA1 (drawing 171-5534, sheet 13) identifies IC4 as 315-5216 and shows address/control connections between the Z80, gate array and 315-5124. A schematic of the chip's external connections cannot by itself establish which connected address inputs affect the internal decode.

The current decode hypothesis can be written as:

`decode_key = low_port & 0xC1`

| A7 A6 A0 | Candidate function | Read | Write |
|---|---|---|---|
| `000` | Memory control (`$3E` family) | Readback unresolved/profile-dependent | Memory enables |
| `001` | I/O control (`$3F` family) | Readback unresolved/profile-dependent | Controller port control |
| `010` | Counter / PSG (`$7E` family) | V counter / vertical gun position | PSG |
| `011` | Counter / PSG (`$7F` family) | H counter / horizontal gun position | PSG |
| `100` | VDP data (`$BE` family) | VDP data buffer | VDP data |
| `101` | VDP control (`$BF` family) | VDP status | VDP command |
| `110` | Controller port 1 (`$DC` family) | Port A/B input register | No effect reported; exact decode/gating remains profile-specific |
| `111` | Controller port 2 (`$DD` family) | Port B/misc input register | No effect reported; exact decode/gating remains profile-specific |

Under this candidate model, A1-A5 are ignored and each low-byte function is mirrored across its 32 matching addresses. The VDP portion is therefore even addresses in `$80-$BF` for data and odd addresses for control/status. The high-byte-insensitive behavior is also reported by the reverse-engineering notes.

The `sun-sms-vdp` crate currently implements the VDP subset of this model. A regression test exhausts all 65,536 16-bit Z80 I/O addresses. That test proves consistency of the implementation with the selected model; it is **not** a measurement of the 315-5124/315-5216.

### 3.1 Conflicting older mirror table

The 2000 SMS Power thread titled *SMS I/O mirrors* contains an internally transposed illustrative row: its A0=0/even row is labelled VDP control and its A0=1/odd row VDP data, while the parenthetical canonical examples `$BD` (control) and `$BE` (data) actually agree with the correct odd/even mapping. The row labels are reversed relative to:

1. Sega's manual, which explicitly identifies `$BE` as data and `$BF` as command/status.
2. Charles MacDonald's VDP notes, which say even ports in `$80-$BF` are data and odd ports are control.
3. The 2002 315-5216 discussion, which maps A7/A6/A0 = `100` to data (`$BE`) and `101` to command/status (`$BF`).

The 2000 row is therefore treated as a swapped/erroneous illustrative row, not as an alternative mapping. The canonical `$BE/$BF` direction is not ambiguous.

## 4. OBSERVATION — 315-5216 ports $3E/$3F

The Sega Mark III manual gives the following `$3E` memory-enable fields (printed p. 19):

| Bit | Manual meaning | 0 | 1 |
|---|---|---|---|
| 7 | External slot | Enabled | Disabled |
| 6 | Cartridge ROM | Enabled | Disabled |
| 5 | Card ROM | Enabled | Disabled |
| 4 | Internal 8K RAM | Enabled | Disabled |
| 3 | Base-unit 8K ROM | Enabled | Disabled |
| 2 | Joysticks | Enabled | Disabled |
| 1-0 | Don't care | — | — |

The 2002 SMS Power discussion reports that `$3E` also controls whether controller data is output when `$DC/$DD` are read. Charles MacDonald's notes describe bit 2 as disabling the I/O chip; disabling controller I/O readback allows other peripherals, including FM, to use the `$C0-$FF` region. Keep the Sega manual's joystick-enable wording as FACT for its documented interface and the broader gate-array/FM interpretation as OBSERVATION.

For `$3F`, Sega's manual (printed pp. 23-25) says it controls the direction of four controller bits and two Sports Pad strobe outputs. The manual's joystick/gun table uses bits 1 and 3 as P1/P2 latch enables for gun operation; the trackball procedure configures bits 1 and 3 as output directions and uses bits 5 and 7 as strobe values.

Charles MacDonald's notes provide this more explicit TH/TR bit-level candidate:

| Bit | Candidate function |
|---|---|
| 7 | Port B TH output level |
| 6 | Port B TR output level |
| 5 | Port A TH output level |
| 4 | Port A TR output level |
| 3 | Port B TH direction |
| 2 | Port B TR direction |
| 1 | Port A TH direction |
| 0 | Port A TR direction |

The 2002 SMS Power discussion reports that `$3F` controls direction/output state for TH and button-2/TR lines, and that Japanese/domestic hardware may return TH readback inverted relative to export hardware. These observations align with software nationality-detection routines but must remain profile-specific until independently reproduced on identified boards.

Do not collapse these into a single generic boolean called `controllers_enabled`: `$3E` controls memory slots and controller-data visibility, while `$3F` controls line direction, output state and strobe behavior.

Do not collapse these into a single generic boolean called `controllers_enabled`: the port affects memory slot enables and controller-data visibility, while `$3F` affects line direction/output/strobe state.

## 5. OBSERVATION — counter/PSG and FM overlap

- Sega's manual documents `$7E` as vertical gun position, `$7F` as horizontal gun position, and PSG writes to `$7F`.
- Charles MacDonald's notes and the SMS VDP reverse-engineering document report mirrored counter reads across `$40-$7F`: even addresses read V counter, odd addresses read H counter; writes in that region reach PSG. This mirror behavior is an OBSERVATION pending a board/profile-specific test.
- The same notes report Japanese SMS FM ports `$F0` (YM2413 address), `$F1` (YM2413 data) and `$F2` (availability/readback), with the I/O chip's controller read path disabled via `$3E` bit 2 for `$F2` detection. This is not permission to implement YM2413 now; the FM path remains out of scope until PSG and audio contracts are stable.

## 6. VDP status data and electrical bus ownership

The current VDP API returns status value bits 7/6/5 and a `known_mask = 0xE0`. This is a **logical defined-bit mask**: it says which status flags have documented meanings. It is not a physical drive mask.

- FACT: the Mark III manual names bits 7/6/5 and marks bits 4-0 as X.
- OBSERVATION: Charles MacDonald's notes say lower status bits are not set by the VDP and can return garbage on SMS2.
- UNKNOWN: whether the 315-5124 drives each lower bit, leaves it high impedance, weakly biases it, or interacts with a board-level keeper/pull-up.
- UNKNOWN: whether the 315-5216 or another device also drives any of those bits during the same read.
- UNKNOWN: the resolved value when no device drives a bit.

A future bus API must distinguish at least:
1. A device's semantic known-bit mask.
2. Its electrical drive mask (which bits it actively drives).
3. The values driven on those bits.
4. The bus-level resolution/hold policy for undriven bits.

Do not feed the VDP's logical `known_mask` directly into an electrical bus resolver.

## 7. VDP write acceptance edge

The Mark III manual's 16/29 T-state access intervals constrain how quickly software may issue VDP accesses. They do not say when the 315-5124 captures a byte within an I/O cycle.

The service schematic shows the CPU's I/O/control wiring and the 315-5124 connection, but it does not specify the internal write latch edge. Reverse-engineered emulator code can be compared but cannot independently prove the physical edge.

**Status: UNKNOWN / BLOCKED.** The Z80-IO-001 adapter continues to require a peripheral-owned `DeviceSpecific` plan. Do not provide a VDP plan, map it to T3, or advance MachineTime based on a guessed edge.

## 8. Discriminating tests required before integration

1. Exhaust all low-byte mirrors for the VDP data/control ports and vary the high byte independently.
2. Verify read/write direction asymmetry at `$7E/$7F`, `$BE/$BF`, `$3E/$3F`, `$DC/$DD`.
3. Exercise the VDP command-pair flag: partial first byte, second byte, status read, data read, and data write cancellation.
4. Reproduce the VDP test cases `1byte wr sets rd adr` and `1byte wr sets wr adr` from the supplied comparison report; record ROM SHA-256 and hardware profile.
5. Test `$3E/$3F` readback and Japanese/export TH behavior separately on documented board revisions.
6. Test FM `$F0-$F2` overlap only on a Japanese SMS profile with the relevant hardware present.
7. Determine per-bit bus drive/hold behavior with a logic analyzer/oscilloscope or a source that explicitly establishes electrical behavior.
8. The pinned VDP source audit is recorded in `SMS_IO_PINNED_SOURCE_AUDIT_20261216.md`. The five N02 runtime fixtures were already compared against Mesen2 2.1.1 and ares v148 (three cold starts each, 30/30 expected software-visible results). R4 accepted operation-completion only for those five scenarios. Internal VDP scheduling and the physical 315-5124 acceptance edge remain UNKNOWN; do not infer a slot, T-state, WR edge or sub-T-state. Additional differential is needed only for a new discriminating scenario.

## 9. References

### Primary Sega documentation

- Sega, *Software Reference Manual for the SEGA Mark III Console*, Rev. 1, printed pp. 12-14 (VDP), 19 (memory control), 22-25 (I/O and controls), 27-29 (PSG), 30 (VDP status appendix): https://segaretro.org/images/d/d6/SoftwareReferenceManualForSegaMarkIIIEU.pdf
- Sega, *Master System Service Manual*, IC BOARD P3 PAL VA1, drawing 171-5534, sheet 13 (external connections of 315-5216 and 315-5124): https://markfixesstuff.com/wp-content/uploads/2026/11/Sega-Master-System-Service-Manual.pdf

### Reverse-engineering observations (not standalone hardware proof)

- SMS Power, *315-5216 I/O Chip information needed* (2002; A7/A6/A0 connection and initial address table): https://www.smspower.org/forums/1913-3155216IOChipInformationNeeded
- SMS Power, *Minimum circuit necessary to drive the VDP* (2012; Charles MacDonald explicitly maps A7:A6:A0 = 010 and 011 to counter reads / PSG writes): https://www.smspower.org/forums/13947-MinimumCircuitNecessaryToDriveTheVDP
- SMS Power, *I/O complete mapping* (2016; quotes writes to any address in $40-$7F as PSG writes): https://www.smspower.org/forums/16468-IOCompleteMapping
- SMS Power, *I/O Port Map* (per-profile SMS1/SMS2/Mark III read/write table): https://www.smspower.org/Development/IOPortMap
- SMS Power, *SMS I/O mirrors* (2000; contains the transposed A0 row labels noted above, while its parenthetical $BD/$BE examples align with the later mapping): https://www.smspower.org/forums/1069-SMSIOMirrors
- SMS Power, *Any other Z80 I/O Mirrors?* (2006; lists the even/odd mirror sets and identifies A0/A6/A7 as decoded bits): https://www.smspower.org/forums/9286-AnyOtherZ80IOMirrors
- Charles MacDonald, *SMS/GG hardware notes*, reproduced in Gearsystem: https://github.com/drhelius/Gearsystem/blob/master/skills/gearsystem-debugging/references/smstech.md
- Charles MacDonald, *Sega Master System VDP documentation* (unpublished reverse-engineering notes, revision 04/14): https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt

### Comparison only

- MAME 315-5124 implementation: https://github.com/mamedev/mame/blob/master/src/devices/video/315_5124.cpp
- Supplied VDP test comparison report: `comparativo_de_testes_vdp_sega_emulator_vs_ares.md` (user-provided test observations; not physical hardware proof).

## 10. Acceptance boundary

This document does not close issue #1506. It establishes a provisional decode model, corrects the swapped legacy mirror row, and explicitly separates logical status knowledge from electrical bus drive.

No production SMS I/O decoder, controller integration, PSG/FM integration, VDP write commit plan, electrical bus resolver, composite snapshot, ROM compatibility, or physical hardware validation is introduced by this increment.


## 11. Validation and publication

- **PR:** [#1507](https://github.com/leonardo201800478/SUN/pull/1507) — MERGED.
- **Merge SHA:** `4fb9e4ae70dc3625f7fe8a9955b131e095bf3ca4`.
- **Validated HEAD:** `31dec2e075eed3f9c573d4ad9c58168c4aee6542`.
- **CI:** [#47170367467](https://github.com/leonardo201800478/SUN/actions/runs/47170367467) — Windows x64 Rustfmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, documentation patch hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED.
- **Issue #1506:** remains OPEN because physical bus drive/hold and the 315-5124 write-acceptance edge are still UNKNOWN.
- **Interpretation:** the exhaustive 65,536-address test is a regression of the current mirror model, not physical decoder validation.


## 12. PSG write-select equation and acceptance-edge discrepancy

SMS Power's [Bus Signals](https://www.smspower.org/Development/BusSignals) page describes its active-low notation and gives a console-internal PSG write equation:

`#(psg write) = #IOREQ + !A7 + A6 + A0 + #WR`

Under the page's stated logic conventions, and assuming A7/A6/A0 are raw Z80 address bits, the equation asserts for A7=1, A6=0, A0=0: the `$BE` VDP-data address class. This conflicts with the software-visible `$7F` PSG port and the reported `$40-$7F` write range.

However, Charles MacDonald's 2012 SMS Power response explicitly maps both `A7:A6:A0 = 0:1:0` and `0:1:1` to counter reads / PSG writes. The 2002 315-5216 discussion says those three address lines are connected to the I/O decoder, and the 2016 I/O mapping post states that writes to any address in `$40-$7F` reach the PSG. Charles MacDonald's VDP notes independently describe the same mirrored range. Taken together, these sources support the provisional write-select class `A7=0, A6=1, A0=don't-care` (low-byte region `$40-$7F`) as an **OBSERVATION**.

**Assessment:** the Bus Signals equation row is inconsistent with the more explicit address table and mirror descriptions, and likely contains a transcription/polarity error or an undocumented signal convention. We retain it as a source discrepancy rather than silently correcting the published page. The preferred provisional SMS1 compatibility decode is the cross-corroborated `$40-$7F` write class; it is not a Sega-published internal logic specification or physical capture.

**Correction note:** an earlier draft called the equation's result the `$7E` class by considering only A0; that omitted A7/A6 and was incorrect. The literal raw-bit result is `$BE`.

The TI SN76489AN's discrete `CE/WE/READY` handshake and approximately 32-clock load interval are not imported into the Sega integrated PSG. Game Gear documentation's “immediately latched/no wait” statement is a separate profile comparison, not SMS1 proof.

The exact physical SMS1 internal write-acceptance edge, pulse width and setup/hold remain UNKNOWN. See [PSG_SMS1_WRITE_ACCEPTANCE_001.md](PSG_SMS1_WRITE_ACCEPTANCE_001.md). R4/N02 accepted a bounded completed-I/O-write operation for the 12T Tone-0 volume-latch/DATA sequence only. PR #1788/#1789 now implement the Z80 OUT (C),r subset and replay the six-write N02 instruction subsequence in a `cfg(test)` machine path. This selects a software-visible compatibility event, not a physical edge. The production registry and general PSG writes remain blocked; new hardware measurements are not required for the test-only path.


## Atualização — auditoria de fontes pinadas (16/12/2026)

A auditoria de fonte dos três releases independentes foi registrada em [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md), com commits exatos Gearsystem 3.9.27, ares v148 e Mesen2 2.1.1.

**Resultado:** os três softwares classificam os ports selecionados N02 7E/7F e BE/BF de modo compatível nas direções exercitadas, mas isso não fecha a matriz completa de mirrors/drive mask. Há divergência de scheduling VDP: Gearsystem/ares aplicam writes no handler do port; Mesen2 registra write pendente e aplica em VDP slot posterior. Os cinco fixtures N02 já foram executados contra Mesen2/ares, três cold starts por referência, 30/30 resultados software-visible esperados. PSG apresenta divergência de parser: Gearsystem/Mesen2 aplicam DATA continuation após volume latch; ares v148 ignora esses bytes no writer genérico. O diferencial PSG 12T já foi executado (12/12 Gearsystem, 12/12 Mesen2, 6/12 ares), e a divergência foi explicada por source pinned. Catch-up pré-write difere entre os emuladores, sem estabelecer clock ratio/fase/edge física. Tudo isso é OBSERVATION de software, não prova de hardware.

**Disposição:** R4 aceitou o evento software-visible de conclusão da operação apenas para os cinco cenários VDP e a sequência PSG 12T. Isso não cria decoder de produção, não adiciona token ao registry e não habilita IoRead/IoWrite na máquina. Manter essas operações `BlockUnresolved` até resolver a autorização BUS-A07 no contexto ativo e integrar efeitos específicos. UNKNOWNs de edge física, clock ratio, fase, status flags ativos, read-ahead exaustivo e bus drive permanecem.

## 13. R4/N02 accepted operation boundaries — 16/12/2026

- **VDP writes:** the five fixtures `write-then-read`, `write-status-write-readback`, `one-byte-control-read-address`, `one-byte-control-write-address` and `vram-back-to-back-readback` passed against ares v148 and Mesen2 2.1.1, three cold starts per reference (30/30 expected software-visible results). R4 accepted completed I/O write operation as the compatibility event only for these scenarios. Do not import Mesen2's internal slot as hardware truth; no T-state, WR edge or physical latch edge is claimed.
- **PSG writes:** the 12T Tone-0 volume-latch/DATA sequence produced 12/12 expected transitions in Gearsystem 3.9.27 and Mesen2 2.1.1, and 6/12 in ares v148. The ares source path ignores DATA continuation after a volume latch. R4 accepted the bounded N02 operation event; this does not generalize to other PSG registers.
- **Integration gate:** the test-only PSG volume-latch/DATA path is now integrated by PR #1789. It uses one-use fixture tokens with exact profile/device/owner/operation/port binding, applies the six-write N02 subsequence once at the completed-I/O-write operation, and delivers the receipt through `CpuBridgeCompletion`. The rendezvous is internal, not a physical edge. Production `IoRead`/`IoWrite` remain `BlockUnresolved`; BUS-A07 production registry remains empty.
- **Reads:** VDP data/status reads remain destructive operations and require a separate read-effect plan and per-bit bus-drive policy. They remain `BlockUnresolved`.
- **Source audit:** see [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](SMS_IO_PINNED_SOURCE_AUDIT_20261216.md) and [PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md](PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md).
