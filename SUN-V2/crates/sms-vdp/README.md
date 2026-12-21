# sun-sms-vdp

SMS1 VDP device-state core for SUN V2.

This crate has no clock, scheduler, host dependency or Z80 dependency. Its pure Mode 4 scanline renderers are stable-state calculations: they do not advance virtual time or mutate device state. The device core models the two-port command/data state and explicit line-boundary transitions; the machine owner supplies initial state and boundary notifications.

## Implemented

- SMS VDP port decode using the current A7/A6/A0 mirror model (OBSERVATION; regression-tested across the 16-bit I/O address space, not a physical measurement).
- Two-byte control command state.
- VRAM address/code state and 14-bit address wrap.
- VRAM read-buffer prefetch and data-port sequencing.
- VRAM and 32-byte SMS CRAM writes.
- VDP registers 0-10.
- Status bits 7/6/5 with an explicit logical known-bit mask; lower bits remain unknown. This mask does not claim electrical bus drive or open-bus behavior.
- Frame/line interrupt pending flags and register-gated INT output.
- Explicit latching of completed sprite-scanline collision/overflow observations into sticky status flags; caller owns the observation boundary.
- Explicit line-counter transition input for 192/224/240-line display modes.
- Pure VCounter sequence mapping for explicit NTSC/PAL region, display-height mode and display-line index; no live counter port or clock.

## Explicitly not implemented

- Z80 I/O M-cycles or bridge integration.
- A physical I/O-write commit edge for the 315-5124 VDP; this remains UNKNOWN under approved R1.
- Live H/V counter ports, HCounter TH latch, dot timing, fetch pipeline, mid-scanline register/CRAM writes, or frame pacing. Background/sprite composition and collision/overflow observations are static per-scanline calculations; they do not model pixel-clock timing or determine when status becomes visible. The pure VCounter mapping does not track a live line.
- Power-on defaults, BIOS behavior, serialized snapshot codec, or SMS2/GG variants.

## Local state snapshots

- `SmsVdpSnapshotV1` captures every mutable field owned by this device core, including VRAM, CRAM, command latch, read buffer, interrupt flags and line counter.
- `SmsVdp::restore` validates schema version, address and command code before mutating the device.
- This is an in-memory device-local snapshot only. It is not a serialized codec, machine-wide snapshot, bus-effect ledger, external side-effect rollback, or proof of exactly-once replay.

All initial VRAM, CRAM, registers, address, code, buffer, status and line-counter state are caller-supplied. Zero-filled arrays are fixture policy, not hardware reset facts.
