# VDP-SMS1-001 — SMS1 VDP device-state core

**Status:** IMPLEMENTED — device-state core and pure VCounter sequence mapping. Not integrated with Z80 I/O or CHRONOS.

## Scope

This increment creates sun-sms-vdp, a deterministic device-state model for the SMS1 / 315-5124 two-port VDP interface. It does not create a machine clock, scheduler, renderer, host interface or Z80 dependency.

The crate owns no time. The machine/temporal owner supplies explicit initial state and abstract scanline-boundary notifications.

## Implemented behavior

- Decode the VDP port window using A7=1, A6=0 and A0 to distinguish data/control. High address bits and A5-A1 are ignored by this decode.
- Preserve the two-byte control-command state and pending-first-byte flag.
- Update the low address byte on the first control write; update address bits 8-13 and command code on the second.
- Support command codes 0-3: VRAM read, VRAM write, register write, and CRAM write.
- Implement read-buffer prefetch and data-port read sequencing.
- Implement VRAM writes and 14-bit address wrap.
- Implement the 32-byte SMS CRAM window and six-bit stored color value.
- Implement VDP registers 0-10; indices 11-15 are ignored.
- Return status bits 7/6/5 with a logical known-bit mask of 0xE0. Bits 4-0 remain UNKNOWN rather than being forced to zero; this mask does not describe electrical bus drive.
- Clear frame/line interrupt flags, sprite status flags and the pending control-byte flag on status read.
- Gate the INT output using R0 bit 4 (line interrupt enable) and R1 bit 5 (frame interrupt enable).
- Model the line-counter reload/decrement state transition when the caller supplies an abstract scanline boundary and an explicit display-height mode.
- Map the documented VCounter sequence from an explicit display-line index for NTSC 192/224 and PAL 192/224/240 modes. NTSC 240 is rejected as unsupported; PAL-M is not represented. This pure function does not track a live line or provide a VDP port read.
- Capture and restore all VDP-owned mutable state through typed in-memory `SmsVdpSnapshotV1` (schema version 1), with validation-before-mutation.

## Evidence classification

| Behavior | Classification | Source / limitation |
|---|---|---|
| SMS VDP data/control port window and A7/A6/A0 decode | OBSERVATION | Charles MacDonald's SMS VDP notes and the 315-5216 forum discussion report A7/A6/A0 decode; Sega's software manual confirms canonical $BE/$BF function. The service schematic shows 315-5216 address/control connections but cannot expose its internal decode logic. |
| Two-byte control command, command code, register index, VRAM address and read-buffer behavior | OBSERVATION | SMS VDP documentation; software-visible behavior only, not a chip-level timing trace. |
| 32-byte SMS CRAM and six-bit color storage | OBSERVATION | SMS VDP documentation and SMS Power development material. |
| Status bits 7/6/5 and status-read side effects | OBSERVATION | SMS VDP documentation; lower status bits remain UNKNOWN. |
| R0/R1 interrupt-enable bits and line-counter reload behavior | OBSERVATION | SMS VDP documentation; for 192/224/240-line modes frame IRQ is reported at lines C1/E1/F1 respectively; exact within-scanline phase remains UNKNOWN. |
| Typed `SmsVdpSnapshotV1` capture/restore | FACT (code) | Captures all mutable state owned by this crate and validates schema/address/code before mutation; in-memory device-local only, not a serialized or machine-wide snapshot. |
| VCounter per-line value sequence | OBSERVATION (pure mapping implemented) | SMS Power Scanline Counter table; caller supplies the display-line index. No live VCounter read or raster clock is provided. |
| HCounter sampling/TH latch phase, HBlank sub-phase, VDP fetch arbitration and sprite evaluation timing | UNKNOWN / NOT IMPLEMENTED | The reference documentation warns that H-counter timing derives from TMS9918/NTSC Genesis observations, may differ on real SMS, and does not identify exact within-scanline event points. |
| Physical VDP I/O write capture edge | UNKNOWN | Approved R1 v0.3.18 requires a peripheral-defined commit edge. No source inspected here establishes the 315-5124 capture edge. |

The primary implementation reference for this increment is Charles MacDonald's unpublished EmulationResources document, revision 04/14, repository commit b7615f379f6685788a42100d71ba9474e82f783e. It is reverse-engineering documentation, not a Sega chip datasheet or physical trace. Its own timing caveats are retained. The historical V1-versus-ares VDP comparison is retained as OBSERVATION only. Ares or V1 behavior is not treated as independent proof of hardware. The 240-line mode is represented as an explicit state input but is not asserted valid on NTSC; the source says it does not work on NTSC machines.

## Temporal and integration boundary

- No ClockDomain, MachineTime, scheduler, deadline or event queue exists in this crate.
- on_scanline_boundary is a logical state-transition input. The caller supplies one notification per line in increasing index order; the method does not validate frame progression. It carries no timestamp or H-counter phase and does not prove a physical edge.
- VdpStatusRead preserves a logical known-bit mask only. It is not a per-bit electrical drive mask. A future system-bus resolver must independently model which device drives each bit and how undriven bits resolve; those properties remain UNKNOWN.
- sun-z80-core currently has no I/O M-cycle actions; sun-z80-bus-adapter and sun-z80-chronos-bridge do not yet admit I/O transactions.
- R1 permits I/O-read sampling at T3 after the automatic TW as a bounded inference. I/O-write commit remains peripheral-specific. The VDP write API in this crate is a device-state function, not a production bus commit.
- Do not wire VDP writes to the Z80 bridge until the VDP commit edge is evidenced or a formal, reviewed contract amendment resolves it.

## Explicitly out of scope

- Z80 IN/OUT instruction semantics and I/O M-cycle timing.
- SMS I/O bus composition, VDP port transactions through CHRONOS, and IRQ sampling by the CPU.
- Live H/V counter ports, HCounter TH latch, pixel/dot timing, fetch pipeline, tile/sprite rendering, collision/overflow detection. The pure VCounter mapping is not a live read port.
- Physical timing, PAL-M claims, SMS2/315-5246, Game Gear, BIOS/card/expansion arbitration.
- Serialized snapshot codec, machine-wide snapshot/replay, external side-effect rollback, audio, PSG and gameplay validation.

## Acceptance criteria

1. Port decode tests cover mirrored data/control ports and non-VDP ports.
2. Control command tests cover read/write/register/CRAM command codes and command-pending cancellation.
3. Buffer tests prove prefetch, old-buffer return, next-byte prefetch and 14-bit wrap.
4. CRAM tests prove the 32-byte window and six-bit stored values.
5. Status tests prove the logical known-bit mask, flag clearing and IRQ gating; they do not prove electrical bus ownership.
6. Line-counter tests prove decrement/reload state transitions without assigning a horizontal phase.
7. Pure VCounter mapping matches the cited NTSC 192/224 and PAL 192/224/240 sequences; NTSC 240 and out-of-range indices are rejected. No live read or phase is claimed.
8. All initial state is caller-supplied; no universal power-on state is inferred.
9. Local `SmsVdpSnapshotV1` round-trip preserves every VDP-owned field; pending control-byte continuation is identical after restore; invalid version/address/code rejection is atomic.
10. Rustfmt, Clippy, workspace tests and Release build pass on Windows x64 at the exact PR head.
11. R1 v0.3.18, R2, R5 and canonical temporal documents remain unchanged.

## References

- [SMS Power — Control Port](https://www.smspower.org/Development/ControlPort)
- [SMS Power — Data Port](https://www.smspower.org/Development/DataPort)
- [SMS Power — VDP Registers](https://www.smspower.org/Development/VDPRegisters)
- [SMS Power — Interrupts](https://www.smspower.org/Development/Interrupts)
- [SMS Power — Scanline Counter](https://www.smspower.org/Development/ScanlineCounter)
- [SMS Power — Official Docs](https://www.smspower.org/Development/SMSOfficialDocs)
- [EmulationResources — Sega Master System VDP documentation](https://github.com/franckverrot/EmulationResources/blob/master/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt)
- [Zilog Z80 CPU User Manual UM008011-0816](https://www.zilog.com/docs/z80/um008011-0816.pdf)
- [SUN V2 VDP observable boundaries](../architecture/VDP_OBSERVABLE_BOUNDARIES.md)
- [SUN V2 approved R1 temporal contracts](../temporal-core/R1_TEMPORAL_CONTRACTS.md)


## Validation record

- **PR:** #1502 — MERGED by squash.
- **Validated code HEAD:** ed09a087b48ca5c779fd554f1c3951ab8d55427b.
- **Merge SHA:** 826610e144c2cbc367305c5d80a7b26e02993d5f.
- **Windows x64 CI:** run #47143509617 SUCCESS.
- **Rustfmt:** PASS.
- **Clippy:** PASS.
- **Workspace tests:** PASS.
- **sun-sms-vdp unit tests:** 16/16 PASS.
- **Release build:** PASS.
- **V1 isolation, PowerShell tooling, change impact classification, documentation hygiene and quality/unit regression:** PASS.
- **R2, R3 and workflow validation:** SKIPPED; not counted as PASS.
- **Local Rust tests:** NOT RUN.
- **Z80 I/O integration, VDP rendering, physical timing and gameplay:** NOT RUN.
- **F2-SMS-001:** BLOCKED / NOT RUN.

This validation accepts only the device-state core. It does not accept a complete SMS VDP or a machine-integrated VDP.
