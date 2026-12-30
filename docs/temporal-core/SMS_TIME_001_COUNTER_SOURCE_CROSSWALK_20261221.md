> **Atualização de estado — 30/12/2026:** a integração de runtime SMS e de PSG advancement sob CHRONOS avançou desde o baseline deste crosswalk. Isso não fecha a relação física de clock/phase por revisão/mercado nem autoriza clocks de YM2413 ou periféricos sem contrato. As conclusões de fontes e UNKNOWNs permanecem como evidência; status operacional atual em OPERATIONAL_STATE_20261230.md.

---

# SMS-TIME-001 — VDP H/V counter and IRQ source crosswalk

- **Audit date:** 21/12/2026
- **Main HEAD audited:** f91e10c75a62fa88eb5c32029a9ff246b7b52cd1 (merge PR #1960)
- **Status:** SOURCE CROSSWALK PARTIAL — runtime differential NOT RUN
- **Scope:** software-visible SMS VDP counter reads, TH-triggered HCounter latch, line IRQ and frame IRQ. No physical timing claim.

## 1. Evidence classification

- **FACT:** source, binary identity, or reproducible calculation at the exact revision stated below.
- **OBSERVATION:** behavior or model structure in an emulator implementation. Agreement between emulators is not physical proof.
- **HYPOTHESIS:** a bounded interpretation that still needs a discriminating observation.
- **UNKNOWN:** not established; dependent SUN behavior remains blocked.

This document does not authorize raster stepping, a live HCounter, TH latch timing, VDP clock/phase/epoch/reset, or CPU IRQ delivery. CHRONOS remains the only temporal authority. No majority vote is used.

## 2. Pinned independent references

### ares v148 — executable reference

- Repository: https://github.com/ares-emulator/ares
- Version: v148
- Source commit: 0aafd85789215e84e1e43415c07d4c88461b7899
- Relevant source:
  - ares/ms/vdp/io.cpp — blob 03c815bee7a246575a7f6e69c538702387c979f0
  - ares/ms/vdp/vdp.cpp — blob dfec06a5776760562221b7cf3b78652e4b424370
  - ares/ms/cpu/memory.cpp — blob 4175770a67d656af14843a736ac45e7245d799ea
- Source/build identity: artifact #16719726694, BUILD_IDENTITY.txt confirms Release, source commit above, x86-64-v2, ARES_ENABLE_MINIMUM_CPU=ON, GCC 13.3.0, CMake 3.31.6 and Ninja 1.13.2.
- **Verified executable SHA-256:** d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e
- **Verified archive SHA-256:** 986cfc7f451cc7ab7957a54c14a72a5d3bd8853b390e829622caacfcc770a78f
- The downloaded artifact was inspected; SHA-256 was recomputed over bin/ares and matched BUILD_IDENTITY.txt.

### Gearsystem 3.9.28 — independent source cross-check

- Repository: https://github.com/drhelius/Gearsystem
- Release/tag: 3.9.28; tag resolves to commit 7191b4357f31cc113c3a898c6880e65e04ce9cd8.
- Relevant source:
  - src/Video.cpp — blob 440e62b76100219e8b1383c0d7108cff31745bff
  - src/Video.h — blob 196557098b305c8e35886c421cc9e6f2198857db
  - src/SmsIOPorts.h — blob 89b4578642808afa330b9bbaaf440358c9b2021b
- Official Ubuntu 24.04 x64 release archive digest: f3f512b144c2e3b5d55462c3b08223886c3e8b1038e1cfba1fe8794d74095c26.
- The Gearsystem executable itself was not downloaded or built in this audit; no executable SHA is claimed. Gearsystem is a source-level cross-check here, not a runtime result.

### MAME — source-only reference

- Repository: https://github.com/mamedev/mame
- Commit: 00d56f0689c9beb86d9a61faeeac1d279f9de673
- File: 315_5124.cpp.
- No new MAME execution is claimed.

## 3. HCounter table crosswalk

**FACT about pinned source:** Gearsystem uses 228 cycle positions per line and a 228-entry kVdpHCounter table. LatchHCounter captures the table entry at m_iCycleCounter modulo 228. ares models 684 clocks per line; hcounterLatch captures io.hcounter, and hcounterQuery applies:

- if hcounter is at least 592, add 340;
- return the result shifted right by two.

**Reproducible source-model calculation:** for every Gearsystem table index i from 0 through 227, the ares query returns the same byte when evaluated at:

`ares_hcounter = (3 × i + 593) mod 684`

An exhaustive search over all 684 possible offsets finds 593 as the only offset that matches all 228 entries. This is an exact equivalence between the two software representations after a coordinate transform.

**Limit:** the offset 593 is not a measured physical phase, not a hardware epoch, and not proof of the TH-to-latch edge. It only relates two pinned source models.

## 4. VCounter readback crosswalk and divergence

The pinned source implementations agree for these readback mappings:

| Profile/mode | Gearsystem 3.9.28 | ares v148 | Result |
|---|---|---|---|
| NTSC 192 lines | Above 0xDA subtract 6 | Through 218 unchanged; above subtract 6 | Same mapping |
| NTSC 224 lines | Above 0xEA subtract 6 | Through 234 unchanged; above subtract 6 | Same mapping |
| PAL 192 lines | Above 0xF2 subtract 0x39 | Through 242 unchanged; above subtract 57 | Same mapping |

**OBSERVATION — PAL 224 divergence:** Gearsystem returns 0x00–0x02 for internal counter values 0x100–0x102 because it has a special branch above 0xFF that subtracts 0x100. ares returns 0x100–0x102 unchanged because its 224-line branch preserves values through 0x102 and only subtracts 57 above that threshold. Above 0x102 the mappings converge again.

This three-value difference is a required discriminating test case. Neither implementation is selected as hardware truth.

**Not comparable:** ares has a PAL 240-line mapping; the inspected Gearsystem SMS 192/224 path does not provide the corresponding 240-line mode.

## 5. TH-triggered HCounter latch divergence

**FACT about Gearsystem source:** SmsIOPorts::DoOutput requests LatchHCounter on a TH low-to-high transition only when the corresponding direction bit is set to output. The A and B channels are checked separately.

**FACT about ares source:** on NTSC-U/PAL, controller TH levels are assigned directly from data bits 5/7, while direction bits are assigned separately; hcounterLatch is called on a low-to-high TH transition without checking the direction bit in that condition. On NTSC-J, TH level is derived from the direction bit, so the transition path differs.

**OBSERVATION:** the two models disagree on whether a TH low-to-high transition while configured as input can latch HCounter, and ares behavior is region-dependent. This is a source-model difference, not proof of the physical circuit.

Required test dimensions: channel A/B, direction input/output, TH low/high, and region. Do not extrapolate Gearsystem's behavior to NTSC-J.

## 6. Line IRQ, frame IRQ and internal event scheduling

**FACT about Gearsystem SMS source branch:** the non-Game-Gear SMS timing table sets VCOUNT and VINT-flag events at cycle 25 and HINT at cycle 27. The VCounter increments when its VCOUNT event is processed. The line counter is decremented at the HINT event; when it reaches zero, the pending line interrupt is set and INT is requested if R0 bit 4 is enabled.

**FACT about ares source:** VDP::main evaluates the line IRQ counter at entry to its per-line coroutine and sets frame pending when io.vcounter equals vlines()+1. VDP::step advances hcounter one clock at a time and increments vcounter on the 684-clock rollover.

**OBSERVATION:** these are different internal scheduling representations. They may or may not produce different CPU-visible reads or interrupt acceptance for a particular program. No exact physical line IRQ, VINT, VCounter edge, or CPU sampling latency follows from these source details.

## 7. Re-executable software-visible protocol — pending

Use only an original SUN-generated synthetic diagnostic fixture. Do not use a commercial game, BIOS, or proprietary ROM. Generate the ROM in the test workflow; do not commit its bytes. Record the generated artifact SHA-256 and the generator source SHA.

1. Fix an emulator test profile explicitly (initially SMS NTSC-U, no BIOS, deterministic cold reset). This is a software test profile, not a claim about a physical PCB or silicon revision.
2. TH/HCounter: configure A and B independently; exercise TH transitions with direction input and output; read port 0x7F at controlled Z80 T-state offsets after each transition; record the byte and whether it remains latched until the next accepted transition.
3. VCounter: sample port 0x7E at a fixed cadence around line transitions. Record the last old value and first new value as a bounded interval; do not report an exact physical edge.
4. Include a dedicated PAL 224 sweep covering internal/readback values around 0xFF–0x103 to discriminate the source divergence above.
5. Line IRQ: program R10 with discriminating values 0, 1 and 255; enable HINT through R0; use a minimal IM1 handler that records a RAM marker and loop counter. Record handler entry as software-visible behavior.
6. Frame IRQ: enable VINT through R1; record the first software-visible status/handler observation. Account for the destructive status read; do not use repeated status reads as if they were passive.
7. Repeat at least three cold starts per runtime reference. Record emulator version, source commit, executable SHA-256, test ROM SHA-256, region/profile, BIOS absence, reset method, exact instruction sequence, read values, loop/T-state brackets and artifacts.
8. Compare only software-visible results. Preserve every divergence; do not vote by emulator count.

### Current execution status

- ares v148 source + executable pinning: PASS; binary SHA verified from artifact #16719726694.
- Gearsystem 3.9.28 source pinning: PASS; executable SHA and runtime: NOT RUN.
- Static HCounter source crosswalk: PASS (228/228 table values under the documented coordinate transform).
- VCounter source crosswalk: PARTIAL; PAL 224 has the explicit 0x100–0x102 divergence.
- TH latch source crosswalk: PARTIAL; direction/region divergence identified.
- Synthetic H/V/TH/HINT/VINT test ROM: NOT GENERATED; test ROM SHA: NOT AVAILABLE.
- Runtime differential on H/V reads and IRQ behavior: NOT RUN.

## 8. SUN implementation boundary

Until the software-visible protocol is executed and the relevant profile/operation is accepted:

- do not add a live HCounter or autonomous raster stepping;
- do not infer TH latch phase or VCounter transition phase;
- do not connect VDP HINT/VINT to Z80 IRQ acceptance;
- do not create a VDP clock domain, phase, epoch, or reset alignment;
- keep unsupported I/O operations and temporal effects as BlockUnresolved;
- preserve UNKNOWNs and the existing CHRONOS authority boundary.

**S01-2 disposition:** source pinning and source-model analysis are completed; executable differential remains open. No production behavior or gate is promoted.
