# SMS1 PSG — address-matrix runtime differential 001

**Status:** ADDRESS-MATRIX RUNTIME PASS — PARTIAL PSG PROTOCOL; PHYSICAL EDGE UNKNOWN
**Scope:** SMS1 PSG write address selection and observable channel-0 attenuation state
**Evidence class on successful runs:** OBSERVATION — pinned emulator behavior only
**Physical 315-5124 latch edge:** UNKNOWN

## 1. Question

Do the pinned ares v148 and Gearsystem 3.9.27 runtime implementations show the same observable channel-0 volume-register response for the diagnostic PSG write-address matrix?

The test covers low-byte addresses `$40`, `$41`, `$5E`, `$5F`, `$7E`, `$7F`, high-byte values `$00`, `$40`, `$80`, `$C0`, and negative controls `$C0`/`$C1` with high byte zero.

The ROM varies the full `BC` value, but runtime visibility differs: ares receives the 16-bit address; Gearsystem's Z80 I/O adapter passes only `BC.GetLow()` to the SMS port handler. Therefore Gearsystem's high-byte variants are manifest metadata and do not independently test device-level high-byte decode.

This experiment does not measure an internal latch edge, electrical bus waveform, setup/hold time, or analog output.

## 2. Reference policy and exact pins

- ares v148: `0aafd85789215e84e1e43415c07d4c88461b7899`, SMS core `ms`.
- Gearsystem 3.9.27: `7babc530c30b5bfd06f300a899e44074f8cadcbc`; official Ubuntu 24.04 x64 release asset SHA-256 `ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7`.
- MAME master: `20d278a27f121c8ef0ca561622267775fa9cab9d`, source-only reference. Its source is inspected; no MAME binary is built or executed by this SUN V2 workflow.

The pinned test target is SMS1 NTSC-U. ares is launched with CLI system `Master System` and explicit setting `Boot/Prefer=NTSC-U`. The pinned ares desktop implementation resolves this to `[Sega] Master System (NTSC-U)`, selecting `Model::MasterSystemI` and `Region::NTSCU`. Gearsystem is launched with a version-10 portable config forcing SMS, Export SMS, NTSC and `SMSBootrom=false`; `get_media_info` must report Sega Master System / Export SMS / NTSC. Gearsystem does not expose an SMS1-versus-SMS2 ASIC distinction. The ares runner supplies no external BIOS and isolates HOME, but does not query BIOS state from the running core.

## 3. Stimulus and sampling

The existing `build_sms1_psg_diag.py --scenario address-matrix` generator is reused without changing its ROM bytes or manifest semantics. The generated 32 KiB ROM is not committed. Its manifest SHA-256 is included in both runtime results.

For each candidate address, the ROM restores channel-0 attenuation to zero and sends four alternating latch writes: `0x9F`, `0x90`, `0x9F`, `0x90`. The expected channel-0 volume-register values are 15, 0, 15, 0 when the address selects the PSG. Negative controls must leave the canonical volume state unchanged.

The generator records the full 16-bit `OUT (C),A` address and instruction start/end T-states. Those timestamps identify CPU stimulus boundaries only; they are not interpreted as device acceptance edges.

## 4. Capture methods

### ares

A disposable exact-anchor source instrumentation hook records each PSG-dispatched port write and the PSG software state immediately after the write. For this scenario, clock records are disabled and the trace closes after the 154 PSG-dispatched writes in the generated manifest: six setup writes, the 24 address groups with their canonical restore/end writes and toggles, and four canonical restore/end writes around the negative controls. The first two tone-period setup writes are sequence-checked but excluded from channel-0 volume-state assertions; the remaining 152 writes are state-checked. The raw trace and JSON summary are uploaded as a workflow artifact. The trace records the exact ares system configuration in its manifest; no external BIOS is supplied, although BIOS absence is not independently queried from the running core.

### Gearsystem

The pinned official release is run headless through its debug MCP interface. Execute breakpoints are placed immediately after each diagnostic `OUT (C),A`; the PSG channel-0 volume register is sampled while the CPU is paused. The JSON summary records each address/data pair and observed state.

A breakpoint after the CPU instruction is a post-instruction software observation. It is not a direct capture of the internal PSG latch.

## 5. Acceptance and interpretation

- **PASS:** all expected selected-write records are present, and both implementations report the expected channel-0 volume state for all cases they can expose; the negative controls leave the state unchanged in Gearsystem.
- **FAIL:** a reproducible device-visible state differs from the expected stimulus response or the implementations disagree. Preserve both raw results and investigate; do not choose a compromise boundary.
- **BLOCKED:** build, ROM identity, profile metadata, trace completeness, breakpoint sampling, or provenance is insufficient.

A cross-emulator agreement is classified only as **OBSERVATION**. It can corroborate a bounded software compatibility address class and post-instruction register effect. It cannot establish the physical 315-5124 latch edge or prove exact internal timing.

## 6. Explicit non-claims

This increment does not:

- build or execute MAME;
- claim independent physical evidence;
- establish analog/PCM equivalence;
- establish the exact physical latch edge, pulse width, setup/hold, or sub-T-state timing;
- resolve VDP writes, PSG noise timing, mapper writes, destructive reads, interrupt acknowledge, or complete-machine snapshot boundaries;
- authorize production CHRONOS/V2 changes or promote R4/R5.

## 7. Artifacts

Each runtime workflow uploads its own JSON result and, for ares, the packed digital trace. Record the workflow run ID, tested commit SHA, artifact ID and SHA-256 in the R4-N02 matrix addendum after the run completes. A successful harness execution is not itself a gate approval.

## 8. Runtime result — 2026-12-12

**Disposition:** PASS for the bounded address-matrix software-observation subtest; not full PSG write acceptance.

### 8.1 ares v148

- Workflow run: [#48981759690](https://github.com/leonardo201800478/SUN/actions/runs/48981759690), conclusion SUCCESS on PR HEAD `a99d6fee0d8f8429a4ef56b3909282726a09e21b`.
- Artifact ID: `16620221631`; ZIP SHA-256: `e908609286aea07b516b2e51e63e71145edbf6e30fd7fa09cdc0331928017777`.
- ares PSG trace SHA-256: `09d9fe82d3f86e313cdc09d3fd1a92c98286b9710ddc36cbf8d302625f93d779`.
- Generated ROM SHA-256: `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.
- 154 PSG-dispatched writes matched the generator manifest; 152 channel-0 state assertions PASS, zero FAIL. The two tone-period setup writes were sequence-checked but intentionally excluded from volume-register assertions.
- Runtime launch used `--system Master System` and `Boot/Prefer=NTSC-U`, resolving in the pinned source to `[Sega] Master System (NTSC-U)` / `Model::MasterSystemI` / `Region::NTSCU`. No external BIOS was supplied and HOME was isolated; BIOS state was not queried from the running core.

### 8.2 Gearsystem 3.9.27

- Workflow run: [#48981759740](https://github.com/leonardo201800478/SUN/actions/runs/48981759740), headless MCP runtime job SUCCESS on PR HEAD `a99d6fee0d8f8429a4ef56b3909282726a09e21b`. The separate existing disposable instrumentation job was still running when this addendum was prepared.
- Artifact ID: `16620275453`; ZIP SHA-256: `f960c8a187c5d43592c165fe4ff63c02369f0477b13e8574dc040ecd5dc11374`.
- Generated ROM SHA-256 matches ares: `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.
- 104/104 cases PASS: 96 positive toggle cases and eight negative-control cases.
- Portable config SHA-256: `41463c3612d633a914f25853b0243b736c3fc798c497413fedaf6dfc11989187`. Runtime media info confirms Sega Master System / Export SMS / NTSC; SMS boot ROM disabled by the version-10 portable configuration. The emulator does not expose an SMS1-versus-SMS2 ASIC identity.

### 8.3 Cross-emulator comparison

The downloaded JSON artifacts were compared independently:

- Same generated ROM SHA-256.
- 96/96 common positive toggle stages matched on low-byte port value, data byte and post-write channel-0 volume-register state. ares records the full 16-bit address; Gearsystem passes only BC.GetLow() to its 8-bit SMS I/O API, so its high-byte variants are manifest metadata rather than runtime-observed address bits.
- Zero cross-emulator mismatches.
- All eight negative controls remained unchanged in Gearsystem.
- Ares recorded 154 selected PSG writes; Gearsystem sampled 104 target toggle writes.

**Classification:** OBSERVATION — cross-emulator software compatibility for this bounded address/register-state stimulus only.

### 8.4 Remaining limitations and gate impact

The legacy address-matrix fixture alone is not the full `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md` acceptance campaign: it configures tone through canonical `$7F` before candidate-address toggles. A separate `address-protocol` fixture now sends complete setup and four back-to-back volume writes through each candidate address (runtime result in §9). PCM comparison and other required write/data classes remain outstanding.

No physical bus waveform, 315-5124 internal latch, analog output, setup/hold interval or internal acceptance edge was measured. The post-instruction register state does not identify the physical commit/irreversibility boundary. MAME remains source-only.

The ares and Gearsystem runtime jobs both completed successfully on PR HEAD `a99d6fee0d8f8429a4ef56b3909282726a09e21b`. A subsequent documentation-only addendum changed the PR HEAD; final-HEAD reruns remain pending. Do not treat this as full PSG acceptance or N02 closure. R4-N02 remains OPEN/HIGH; R4 remains NOT APPROVED; R5 remains BLOCKED.


## 9. Candidate-specific setup and back-to-back protocol — 2026-12-12

**Disposition:** PASS for the bounded candidate-specific software-observation subtest in both pinned runtimes; physical acceptance edge remains UNKNOWN.

### 9.1 Stimulus and provenance

- Scenario: `address-protocol`; 24 positive candidates (six low-byte addresses × four high-byte values).
- Generated ROM: 32 KiB; SHA-256 `387bfb57868d81d49b916e3cd5ecb74d4d2e90cb372062616576838b5997f528`, identical in both artifacts.
- Each candidate receives seven setup bytes through that same 16-bit address (Tone-0 period latch/data, channel-0 mute/unmute, and the other channel mutes), followed by four alternating channel-0 volume writes. Total: 11 writes/candidate, 264 writes.
- BC is loaded once per candidate. Each subsequent write is `LD A,n; OUT (C),A`; generated spacing from the end of one OUT to the start of the next is 7 Z80 T-states, with no explicit delay. This is only the CPU stimulus schedule.

### 9.2 Runtime results

- ares v148, commit `0aafd85789215e84e1e43415c07d4c88461b7899`: workflow [#49028828720](https://github.com/leonardo201800478/SUN/actions/runs/49028828720) SUCCESS. Artifact #16640113049; ZIP SHA-256 `3cf11b4d831cda575fa3bef4b76d0a2159031279928183296ad1c2abe03da2ab`; address-protocol trace SHA-256 `cb03a1b6e84a7cfef7e34dbe2176f435472383bef870e730058b02f72b4fe6a1`. All 264 PSG-dispatched writes matched the manifest; 216 channel-0 volume assertions PASS, zero FAIL.
- Gearsystem 3.9.27, commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`: headless job in workflow [#49028828623](https://github.com/leonardo201800478/SUN/actions/runs/49028828623) SUCCESS. Artifact #16640495285; ZIP SHA-256 `ee898be97e6814e82ec972d205407072c45fe55b2ce05b0ae338ca94eb334e05`. All 264 write boundaries captured; 216 channel-0 volume assertions PASS, zero FAIL. Media info confirms Sega Master System / Export SMS / NTSC; SMS boot ROM disabled. ASIC revision identity is not exposed.
- Independent comparison of downloaded JSON artifacts: same ROM SHA-256; 264/264 fixture stages and low-byte/data sequence aligned; 216/216 comparable channel-0 volume states matched; zero state mismatches. ares records the full 16-bit address; Gearsystem exposes only the low-byte port to its SMS handler, so high-byte variants are not an independent cross-emulator test.

### 9.3 Evidence boundary

**OBSERVATION:** two pinned software implementations produced matching post-instruction channel-0 volume-register results for this complete candidate-specific setup and back-to-back stimulus.

This does not establish a physical minimum write interval, silicon latch edge, setup/hold interval, bus waveform, PCM/analog equivalence, or internal SAMPLE/COMMIT/irreversibility boundary. The 7T interval belongs to the generated Z80 instruction sequence only. The scenario has no negative controls (the legacy address-matrix fixture retains them). MAME remains source-only.

**Gate impact:** R4-N02 remains OPEN/HIGH; R4 remains IN PROGRESS / NOT APPROVED; R5 remains BLOCKED. No candidate selected and no production CHRONOS/V2 or R1/R2 change is authorized.
