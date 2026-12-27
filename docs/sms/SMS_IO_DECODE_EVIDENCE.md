# SMS-IO-001 — I/O decode evidence ledger

**Date:** 2026-12-03
**Status:** HISTORICAL RESEARCH BASELINE — see §8 for the current SMS1 NTSC Japan `$3E/$3F` implementation candidate; `$BF` and H/V counter reads remain blocked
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


## 14. I/O decode matrix consolidation — 2026-12-20

**Disposition:** the documented software-visible port functions and the provisional SMS1 mirror model are now consolidated below. This closes the *documentation/triage pass* for the currently supported evidence. It does **not** promote the reverse-engineered mirror model to a Sega hardware FACT, close issue #1506, or authorize a production decoder.

### 14.1 Canonical direction matrix

| Decode key A7:A6:A0 | Candidate low-byte family | Canonical port | Read operation | Write operation | Evidence / boundary |
|---|---|---|---|---|---|
| `000` | even `$00-$3E` | `$3E` | Readback UNKNOWN / profile-dependent | Memory-enable register | Port purpose and bit meanings FACT from Mark III manual; mirror family OBSERVATION |
| `001` | odd `$01-$3F` | `$3F` | Readback UNKNOWN / profile-dependent | Controller direction/output/strobe control | Port purpose FACT; full bit-level electrical behavior OBSERVATION/UNKNOWN |
| `010` | even `$40-$7E` | `$7E` | V counter / vertical gun position | PSG write (alias) | Canonical counter function FACT; mirrored read and PSG write family OBSERVATION |
| `011` | odd `$41-$7F` | `$7F` | H counter / horizontal gun position | PSG write | Canonical counter function and PSG port FACT; broader write aliases OBSERVATION |
| `100` | even `$80-$BE` | `$BE` | VDP data-buffer read | VDP data write | Canonical port/direction FACT; address family OBSERVATION |
| `101` | odd `$81-$BF` | `$BF` | VDP status read (side effects) | VDP command/control write | Canonical port/direction and status acknowledgement FACT; address family OBSERVATION |
| `110` | even `$C0-$DE` | `$DC` | Controller port A/B input register | No effect reported; exact write decode/gating UNKNOWN | Canonical `$DC` read FACT; family and no-write behavior OBSERVATION |
| `111` | odd `$C1-$DF` | `$DD` | Controller port B/misc input register | No effect reported; exact write decode/gating UNKNOWN | Canonical `$DD` read FACT; family and no-write behavior OBSERVATION |

The family ranges are the low-byte result of the candidate `low_port & 0xC1` model: A7/A6 select one of four 64-byte regions and A0 separates even/odd functions. The candidate also treats A1-A5 as ignored. The reverse-engineering notes report the high byte as ignored. Both are **OBSERVATION**, not a Sega-published internal logic specification.

The canonical functions above are grounded in Sega's *Software Reference Manual for the SEGA Mark III Console*, Rev. 1, Appendix B (printed pp. 22-25), with VDP details on pp. 12-14 and memory-control bits on p. 19. The mirror model is cross-described by Charles MacDonald's hardware notes and the cited SMS Power discussions. The exhaustive 65,536-address VDP regression proves that SUN's VDP helper follows its selected model; it does not independently prove the physical 315-5216/315-5124 decode.

### 14.2 Directional and profile qualifications

- `$3E`: manual-defined memory-enable bits are FACT for the Mark III software interface: bit 7 external slot, bit 6 cartridge ROM, bit 5 card ROM, bit 4 internal 8K RAM, bit 3 base-unit 8K ROM, bit 2 joystick enable, bits 1-0 don't-care. Reverse-engineered controller-data gating and FM interactions are OBSERVATION and profile-dependent; do not reduce the register to a universal controller-enable flag.
- `$3F`: FACT is limited to controller direction control and Sports Pad strobe use described by the manual. The detailed TH/TR bit assignment and Japanese/domestic versus export readback differences are OBSERVATION from Charles MacDonald's notes/SMS Power reports. Exact behavior by board and I/O ASIC revision remains unclosed.
- `$7E/$7F`: read direction is counter/gun-position input; write direction is PSG. The cross-corroborated SMS1 write alias family is `$40-$7F`, but the Bus Signals equation remains a contradictory source record under its published notation. Keep the equation discrepancy explicit; do not turn the preferred OBSERVATION into a physical decode FACT.
- `$BE/$BF`: data/control direction is unambiguous in the Sega manual. Status reads acknowledge/clear VDP interrupt state and reset the two-byte command phase; data reads/writes also cancel the pending control-byte phase according to the Control Port documentation. These are destructive state transitions, not passive peeks.
- `$DC/$DD`: the manual documents controller reads and their relationship with `$3F`. The 315-5216 reports add controller-data gating and regional TH behavior, but exact per-bit ownership and all write-side behavior remain profile-specific.
- FM `$F0-$F2`: do not add as ordinary rows to the generic decoder. The reported YM2413 decode overlaps the candidate `$C0-$DF` controller region and depends on additional address/profile gating, including reported `$3E` bit-2 behavior. This remains OBSERVATION/HYPOTHESIS pending identified-profile evidence; YM2413 integration is out of scope.

### 14.3 Electrical bus ownership matrix

| Read source | Software-visible data meaning | Semantic knowledge | Electrical drive mask | Undriven-bit resolution |
|---|---|---|---|---|
| `$3E/$3F` | Register readback | UNKNOWN / profile-dependent | UNKNOWN | UNKNOWN |
| `$7E` family | V counter / vertical gun position | Function documented; full bit encoding/profile behavior not fully established here | UNKNOWN | UNKNOWN |
| `$7F` family | H counter / horizontal gun position | Function documented; full bit encoding/profile behavior not fully established here | UNKNOWN | UNKNOWN |
| `$BE` family | VDP data buffer | 8-bit data operation documented | UNKNOWN | UNKNOWN |
| `$BF` family | VDP status | Bits 7/6/5 have documented semantic meanings; bits 4-0 are X/unspecified | UNKNOWN for every bit | UNKNOWN |
| `$DC/$DD` family | Controller input registers | Port-level function documented; exact profile/line mapping incomplete | UNKNOWN per bit | UNKNOWN |

**Important distinction:** VDP `known_mask = 0xE0` is a semantic mask for documented status flags, not an electrical drive mask. The manual's X bits and reverse-engineered “garbage” wording do not prove tri-state behavior, pull-ups, keepers, contention, or open-bus values. No row above authorizes filling undriven bits with `0xFF`, zero, or a value borrowed from one emulator.

### 14.4 What is closed, and what remains blocked

| Work package | Result at this checkpoint |
|---|---|
| Canonical documented ports and read/write asymmetry | **DOCUMENTED** for the Mark III software-visible interface |
| Provisional A7/A6/A0 mirror families and high-byte behavior | **OBSERVATION CONSOLIDATED**; not hardware FACT |
| Legacy 2000 mirror-thread transposed row | **RECONCILED**; row labels are transposed, while its parenthetical examples agree with the canonical even=data / odd=control mapping |
| `$3E/$3F` detailed controller and regional behavior | **PARTIAL**; board/profile-specific behavior remains UNKNOWN |
| `$7E/$7F` counter/PSG direction | **DOCUMENTED + OBSERVATION**; PSG Bus Signals equation discrepancy remains unresolved |
| `$BE/$BF` command/data/status software effects | **DOCUMENTED**; five N02 VDP fixtures passed against pinned ares/Mesen2 references, but not exhaustive read semantics |
| FM `$F0-$F2` overlap | **UNKNOWN / profile-dependent** |
| Per-bit bus ownership, drive masks and bus hold/resolution | **UNKNOWN** |
| Physical VDP/PSG acceptance edge, pulse width and setup/hold | **UNKNOWN** |
| Production decoder and production I/O registry | **BLOCKED**; production `IoRead`/`IoWrite` remain `BlockUnresolved` |

The pinned source audit dated 2026-12-16 is the bounded software differential record: Gearsystem 3.9.27, ares v148 and Mesen2 2.1.1. The five VDP fixtures passed 30/30 expected software-visible results across ares/Mesen2 (three cold starts per reference); the PSG Tone-0 volume-latch/DATA sequence passed 12/12 in Gearsystem and Mesen2 and 6/12 in ares, with the ares DATA-continuation divergence explained by its pinned generic writer. These results are OBSERVATION for those exact scenarios, not a vote on silicon timing or a complete I/O oracle. Do not repeat those differentials without a new discriminating scenario.

### 14.5 Required disposition for implementation

1. Keep the candidate mirror table as a research/compatibility model only; do not create a general production decoder from it.
2. Keep production `IoRead` and `IoWrite` as `BlockUnresolved`; the BUS-A07 production registry remains empty.
3. The R4/N02 `CompletedIoWriteOperation` acceptance boundary applies only to the five named VDP fixtures and the exact PSG Tone-0 volume-latch/DATA 12T sequence. It is not a physical latch edge and must not be generalized to other ports, registers, profiles or reads.
4. Keep VDP data/status reads blocked until destructive read effects, status flag combinations and electrical per-bit drive/resolution are specified.
5. Do not infer a VDP slot, T-state, T3, `/WR` edge, clock phase, setup/hold or sub-T-state from emulator implementation differences or the manual's 16/29T access interval.
6. Do not enable FM, controller, PSG-general or VDP-general production I/O in this documentation increment.

**Issue #1506 remains OPEN.** This update closes the evidence-ledger consolidation for the current software-visible port map, not the remaining hardware/profile questions or the production integration gate.


## 8. Implementation candidate update — 27/12/2026

This addendum records the current SMS1 NTSC Japan software-compatibility candidate. It does not retroactively promote the source observations above to physical FACTs.

### 8.1 `$3E` Memory Control and `$3F` Controller Port Control

- PR #2186 MERGED as `11722b870cd5c721c870297c59213e13783cdaed`. PR CI #52187961632 SUCCESS on HEAD `cc97becc20334065352a519d80cf7fb8d2cd32ba`; post-merge CI #52188301759 SUCCESS on the exact merge SHA. `$DC/$DD`, `$3E`, `$3F` are admitted under the SMS1 NTSC Japan software profile; `$BF`, `$7E/$7F` and unknown ports remain blocked pending their own contracts.
- `$3E` decode is limited to even mirrors in the `$00-$3E` range using A7/A6/A0 (`mask 0xC1`). The admitted software profile permits changes only to bit 4 (internal System RAM enable) and bit 2 (joystick/I/O visibility). All slot/BIOS/reserved bits remain `BlockUnresolved`; no `$3E` readback is claimed.
- `$3F` decode is limited to odd mirrors in `$01-$3F` using the same address-line model. The byte is committed into `SmsMachine::controller_port_3f` at the I/O completion boundary. The machine snapshot already includes this register and its round-trip test.
- The explicit TH/TR candidate mapping follows Charles MacDonald's notes reproduced in the SMS Power source ledger: TR1 direction/output = bits 0/4; TH1 = 1/5; TR2 = 2/6; TH2 = 3/7. Tests execute real Z80 OUT/IN instructions and distinguish P1/P2 TR direction and output level.
- For `SMS1_NTSC_JAPAN`, when either TH line is configured as output, its `$DD` readback bit is low independent of the programmed output level. This is an OBSERVATION/software-compatibility rule from SMS Power nationality-detection and peripheral-port material, not a statement that every Japanese board revision has identical electrical behavior. The Sega Mark III manual is retained as a separate source scope; its abbreviated latch/gun table is not silently generalized to SMS1 Japan.
- `$3E` bit 2 gates `$DC/$DD` controller data reads. This implementation does not infer that the I/O-disable bit disables writes to `$3F`; the register write remains a separately admitted operation, consistent with the source distinction between controller read visibility and the control register.

### 8.2 Remaining read boundaries

- `$7E` VCounter and `$7F` HCounter are listed as separate read operations from PSG writes. Current `decode_sms_io_read` still does not expose either counter.
- The existing VCounter sequence helper is pure and requires an explicit full-frame line index; it is not a live CPU port read. A future implementation must bind it to the CHRONOS-owned raster cursor and preserve the profile's line-boundary model.
- HCounter is latched by a TH transition for lightgun use; the current controller model does not yet provide a timestamped external TH edge/latch. Do not substitute a free-running HCounter.
- `$BF` status read remains `BlockUnresolved`. Logical status mask `0xE0` does not define the electrical drive state of bits 4–0, and the read destructively acknowledges status/IRQ state. Do not deliver a fabricated full byte.

### 8.3 Classification

`$3E/$3F` are IMPLEMENTED CANDIDATES under the explicitly admitted SMS1 NTSC Japan software profile, with source-derived OBSERVATION for decode and TR/TH mapping. They are not complete until the exact PR HEAD passes all applicable CI and post-merge gates. Physical board/ASIC identity, internal phase and electrical edge behavior remain UNKNOWN where not established by the cited source.


## 9. VDP A7/A6/A0 mirrors and VCounter line read — 2026-12-27

The earlier canonical-only port decode is superseded for the admitted `SMS1_NTSC_JAPAN` software profile by the following bounded implementation candidate:

- **VDP Data:** read/write decode on even mirrors `$80-$BE` using mask `A7/A6/A0 = 0x80/0xC1`.
- **VDP Control:** write decode on odd mirrors `$81-$BF` using mask `0x81/0xC1`.
- **VDP Status:** odd mirrors `$81-$BF` are now recognized as the Status-read target, but the machine still returns `BlockUnresolved`. No full-byte value such as `0xE0` is fabricated; the lower-bit electrical drive mask and destructive-effect commit boundary remain unresolved.
- **VCounter:** even read mirrors `$40-$7E` use mask `0x40/0xC1`; the PSG write window remains `$40-$7F`. The read returns the current line from the CHRONOS-owned `SmsVdpRasterCursor` and `last_vdp_boundary_at`, through `v_counter_value_for_scanline`, for `SMS1_NTSC_JAPAN` NTSC 192-line mode only. It is a line-level software-compatibility model sampled at the existing T3 inference boundary, not a claim about sub-line HPos or physical ASIC phase.
- **HCounter:** odd read mirrors `$41-$7F` are recognized as the HCounter target but remain `BlockUnresolved` until the TH edge/latch and its sampling contract are implemented.
- **Evidence classification:** A7/A6/A0 port mapping is `OBSERVATION` from the VDP technical documentation; current-line value is a software-compatibility contract bound to the selected raster cursor. Neither establishes the nine-field physical identity or silicon timing.
- **Discriminating tests in PR #2187 candidate:** exhaustive mirror decode loops; registry PortMatch tests; Z80 `OUT ($81),A`/`OUT ($80),A` committing VRAM; Z80 `IN A,($7E)`/mirror reads at NTSC lines 0, 218, 219 and 261; snapshot/restore of cursor plus last boundary; no-cursor VCounter and HCounter fail-closed tests.
- **Candidate:** PR #2187 Draft, branch `feat/sms-vdp-mirrors-vcounter-20261227`, HEAD `082affb92482570ce5ec016ceffdeca4be5a472b`; CI #52190576698 pending. CI #52189788696 found VCounter selector field placement; CI #52190236984 found invalid `TemporalIdentity::new`, missing test imports and an unreachable match arm. Fixed. Current-line sampling validates raster cursor owner/generation. The machine reuses the VDP core's `decode_vdp_port()` implementation; no gate is promoted until exact-HEAD CI completes.
