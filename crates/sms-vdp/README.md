# sun-sms-vdp

SMS1 VDP device-state core for SUN V2. Instances and local snapshots carry an explicit silicon part number; construction currently accepts only 315-5124 and rejects 315-5246 until its behavior is implemented. The crate does not own virtual time and has no scheduler, host or Z80 dependency. The machine owner supplies initial state and explicit line-boundary notifications; this crate never advances CHRONOS.

## Implemented device state

- SMS VDP port decode using the current A7/A6/A0 mirror model (OBSERVATION; regression-tested across the 16-bit I/O address space, not a physical measurement).
- Two-byte control command state.
- VRAM address/code state and 14-bit address wrap.
- VRAM read-buffer prefetch and data-port sequencing.
- VRAM and 32-byte SMS CRAM writes.
- VDP registers 0-10.
- Status bits 7/6/5 retain the explicit logical known-bit mask. A separate SMS1 software-compatibility result carries the first overflow SAT index in bits 4–0; it is not a physical electrical-drive claim and the known-bit mask is never used as a drive mask.
- Frame/line interrupt pending flags and register-gated INT output.
- Explicit latching of completed sprite-scanline collision/overflow observations into sticky status flags; caller owns the observation boundary.
- Explicit line-counter transition input for 192/224/240-line display modes.
- Pure VCounter sequence mapping for explicit NTSC/PAL region, display-height mode and display-line index; no live counter port or clock.

## Implemented pure rendering

- Pure Mode 4 register selection uses the raw documented positions R0.2=M4, R0.1=M3, R1.4=M1 and R1.3=M2. For 315-5124, M1=1 selects invalid text mode; M1=0 selects logical 192-line Mode 4. The renderer additionally returns `BlockUnresolved(Mode4M3ClearUnresolved)` when M3=0: the mode matrix lists Mode 4 combinations with M3=0, while the VDP register reference recommends M3=1, so the physical 315-5124 behavior remains conservatively blocked. For 315-5246, M2=1 enables extended-height selection: M1=1/M3=0 selects 224 lines, M1=0/M3=1 selects 240 lines, and M1=M3=1 returns to 192; when M2=0, M1=1 is invalid text mode and M3 has no effect. Sources: [SMS Power Modes](https://www.smspower.org/Development/Modes) and [VDP Registers](https://www.smspower.org/Development/VDPRegisters). This is documentary decoding, not a new hardware measurement. 315-5246 construction and rendering remain disabled.
- SMS1 Mode 4 background scanline rendering for 192-line mode.
- SMS1 fine-scroll leading pixels use the tile-$100 plane-1/pixel-4 palette selector, including the latched R9 low bits and R3 plane-address mask; this is functional pixel selection, not a fetch-timing claim.
- SMS1 Mode 4 sprite scanline evaluation, including 8x16 sprites, collision and overflow observations. `HardwareLimit` (8 sprites, default) and `UnlockedCompatibility` (up to 64 SAT entries) are explicit composition policies; overflow remains observable from the ninth intersecting sprite in both modes.
- Background/sprite priority composition into one 256-pixel scanline. R0.5 left-column masking is applied after layer composition, using the sprite-palette backdrop selected by R7; sprite evaluation, collision and overflow remain unaffected.
- The optional host-side `Crop Left Column` presentation setting removes the first eight pixels from each completed line (256→248) without mutating the VDP frame or its scanline data.
- `SmsVdp::render_mode4_static_frame` composes 192 scanlines from one stable VDP state. The caller supplies the per-line latched vertical-scroll values.

The static-frame method is a bulk pixel calculation, **not** a temporally produced video frame. It does not advance clocks, generate raster events, model mid-frame register/VRAM/CRAM writes, automatically latch sprite status, deliver IRQs or publish a host framebuffer. The caller may explicitly latch a completed scanline observation only after establishing its visibility boundary. If any line encounters unresolved rendering behavior, the complete call returns `BlockUnresolved` and no partial frame is returned.

## Explicitly unresolved / not implemented

- Z80 I/O M-cycles or bridge integration.
- A physical I/O-write commit edge for the 315-5124 VDP; this remains UNKNOWN under approved R1.
- Live H/V counter ports, HCounter TH latch, dot timing, fetch pipeline, VDP clock/phase/epoch/reset alignment and autonomous raster event generation.
- Temporal line-by-line register/VRAM/CRAM effects, frame pacing and host frame publication.
- SMS1 horizontal sprite zoom slot-selection remains `BlockUnresolved`.
- 224/240-line Mode 4 rendering is not supported by the current SMS1 renderer.
- Pure SMS1 CRAM-to-RGB8 conversion. The documented `--BBGGRR` component layout is expanded with the deterministic levels 0, 85, 170 and 255; this is a software presentation mapping, not a measured analogue DAC transfer function.
- Pure conversion of a completed static 192-line frame from palette indices to RGB8 using an explicitly supplied 32-byte CRAM snapshot. Scanline composition metadata is retained.
- Host presentation and framebuffer publication; these remain outside the VDP crate.
- Power-on defaults, BIOS behavior, serialized snapshot codec, or SMS2/GG variants.

## Local state snapshots

- `SmsVdpSnapshotV3` captures the explicit VDP part number and every mutable field owned by this device core, including VRAM, CRAM, command latch, read buffer, interrupt flags and line counter.
- Restore rejects snapshots whose part number differs from the receiving device before mutating any state.
- `SmsVdp::restore` validates schema version, address and command code before mutating the device.
- This is an in-memory device-local snapshot only. It is not a serialized codec, machine-wide snapshot, bus-effect ledger, external side-effect rollback, or proof of exactly-once replay.

All initial VRAM, CRAM, registers, address, code, buffer, status and line-counter state are caller-supplied. Zero-filled arrays are fixture policy, not hardware reset facts.

## Performance evidence

The isolated static-renderer benchmark and mandatory regression protocol are documented in [VDP performance baseline and regression protocol](../../docs/performance/VDP_PERFORMANCE_BASELINE_AND_REGRESSION_PROTOCOL.md). It records the exact mainline baseline/candidate SHAs, five-pair interleaved A/B results, full-output digests, CI provenance and the limits of this VDP-only measurement.

## Evidence boundary

Pure rendering validates deterministic pixel composition from explicitly supplied state. It does not establish hardware timing accuracy, commercial-game compatibility or gameplay readiness.
