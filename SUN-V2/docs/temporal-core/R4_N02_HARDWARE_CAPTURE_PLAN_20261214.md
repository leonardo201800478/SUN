# R4-N02 — SMS1 hardware capture plan (14/12/2026)

**Status:** PLAN ONLY — NOT EXECUTED  
**Target profile:** Sega Master System I, NTSC-U, VDP marking to be recorded (expected 315-5124 only if physically verified).  
**Gate effect:** evidence acquisition for R4-N02; this document does not close N02, change R1/R2, select a candidate or authorize production code.

## 1. Purpose and evidence boundary

The software-reference campaign has identified incompatible internal scheduling models for VDP writes and a PSG volume DATA-byte divergence. These comparisons do not reveal the physical 315-5124 device acceptance edge.

The hardware campaign must distinguish:
- CPU-visible I/O cycle envelope and data values;
- externally observable device effects (VRAM/CRAM readback, status flags, audio output and video pixels);
- any measurable WAIT/INT behavior;
- what remains UNKNOWN because the internal VDP/PSG latch or memory-commit node is not externally exposed.

**Do not label the Z80 `/IORQ` or `/WR` edge as device COMMIT without evidence.** If the internal acceptance point cannot be observed, report a bounded interval or UNKNOWN; do not invent a physical subphase.

## 2. DUT identity and provenance (mandatory)

Before each capture, record:
- console model and region marking;
- PCB revision/silkscreen and board photographs;
- VDP top marking and package revision (do not infer from console shell);
- Z80 marking and clock source;
- PSG implementation/board path (integrated Sega VDP PSG versus a discrete SN76489 board);
- BIOS presence and hash, cartridge/adapter, mapper and any bus-affecting hardware;
- supply voltage and test environment;
- diagnostic ROM filename, SHA-256, build commit and scenario;
- instrument make/model, probe points, sample rate/bandwidth, trigger and raw capture filename.

A result without exact board/VDP identity is an OBSERVATION for an unspecified SMS profile, not SMS1 FACT.

### 2.1 Clock-profile check

For an NTSC-U DUT, the Sega service procedure lists 10.738635 MHz ±100 Hz at IC5 pin 30 and 3.579545 MHz ±30 Hz at IC5 pin 34. A PAL VA1 service-manual-derived schematic instead identifies a 53.203424 MHz oscillator, a 10.640684 MHz VDP clock and a 3.546893 MHz CPU/Z80 clock; a PAL tolerance is not specified in that source. Do not apply the NTSC tolerances to PAL. PAL-M remains a separate UNKNOWN profile. Record the measured clock and source-board revision for every run.

## 3. Instrumentation

Use the board schematic corresponding to the identified PCB revision to establish probe points. Do not infer pin numbers from another board revision.

Capture, where physically accessible:
- Z80 clock;
- `/IORQ`, `/WR`, `/RD`, `/MREQ`, `/WAIT`, `/INT`, `/M1`;
- I/O address and data bus lines;
- VDP interrupt/synchronization outputs exposed by the board;
- composite video (or an electrically isolated video capture);
- PSG/audio output through a high-impedance, appropriately isolated input.

The acquisition system must resolve individual Z80 T-states and retain raw traces. Record probe loading and any signal conditioning. Do not attach probes to undocumented internal nodes or assume a test pad is a device COMMIT signal.

## 4. PSG discriminants

Use the generated `fast-burst` diagnostic ROM (12T OUT-start spacing) and retain a slower control stimulus. The current sequence writes channel-0 volume latch/data values 15,0,15,5,15,10 through both low-byte ports 7E and 7F.

Capture:
1. The complete Z80 I/O bus transaction for each `OUT (C),r`, including full BC, data, start/end T-state and any observed WAIT extension.
2. The analog audio output while a stable tone is active, with enough settling/measurement window to distinguish the requested attenuation steps.
3. A slower 19T control sequence and a reset/repeat run to detect state carry-over.
4. The same sequence with the board's actual VDP/PSG identity recorded.

The SMS Power report of volume DATA-byte behavior is an OBSERVATION on an SMS of unspecified revision. The TI SN76489AN's discrete READY/attenuator protocol is not a substitute for measuring the integrated Sega VDP PSG.

**Interpretation:** if audio changes at the expected sequence, that establishes an externally observable response to those writes on that DUT. It does not identify the internal latch edge unless an internal signal is independently exposed and validated.

## 5. VDP discriminants

Use the Sega Mark III Software Reference Manual Rev. 1 access intervals only as software-stimulus constraints: 16T during VBlank and 29T during active video. They do not define the internal VDP COMMIT edge.

Required cases:
1. Establish and record a known VDP register/display state; do not rely on power-on defaults or an unverified BIOS state.
2. Synchronize separate test blocks to VBlank and to a repeatable active-display position. Record the synchronization method and measured phase uncertainty.
3. Exercise VRAM data writes at 16T and 29T OUT-start intervals in their corresponding blanking/active contexts.
4. Exercise a below-limit stress sweep separately and label it stress-only; do not treat corruption thresholds as legal timing or as a latch-edge measurement.
5. Verify VRAM writes by reading back in a safe, documented window; record read-buffer/address side effects separately.
6. Exercise CRAM writes with a deterministic palette pattern and capture video output, including mid-line effects.
7. Exercise control-port partial writes, data-port reads and status reads; record address, buffer, VINT/line status and interrupt effects before and after each operation.

For every case, report the CPU bus envelope, the first point at which the effect is externally observable, readback result, display phase uncertainty and repeatability. A video pixel or readback change bounds the effect; it does not automatically expose the internal VRAM latch/commit node.

## 6. Required repetitions and controls

- Cold boot and warm reset runs, each with the same ROM hash.
- At least one repeated capture per scenario to detect unstable setup.
- Blanking/display-disabled control versus active-display case.
- No-cartridge/known-simple cartridge control where the board permits it.
- Preserve unfiltered raw captures alongside decoded CSV/JSON.
- Any disagreement between repeated runs remains OBSERVATION/UNKNOWN until explained.

## 7. R4-N02 decision rule

The campaign can strengthen operation/profile-specific observable boundaries and reject unsupported software assumptions. It closes R4-N02 only if the evidence establishes the required device acceptance/irreversibility boundaries and their composition with the global A(E) frontier for the supported profile.

If the internal boundary is not externally observable or cannot be distinguished by the available hardware, retain N02 OPEN/HIGH under Option A. Do not promote a software callback, the next available VDP slot, a Z80 T-state or insertion order to physical COMMIT.

**Current result:** NOT RUN. No hardware capture, board identity or raw physical trace is claimed by this plan.
