# SUN SMS1 PSG diagnostic ROM generator

This directory contains an original, standard-library-only Python builder for scenario-isolated SMS1 PSG diagnostic ROMs.

## Build

Run from the repository root:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario cold-start
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario reset-first-data --reset-procedure "<exact external emulator reset API/path>"
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario volume-data
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario address-matrix
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone-period --parameter 0
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-noise-period --parameter 1
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario noise-control --parameter 0xE0
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-steady --parameter 0xE3
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-rewrite --parameter 18
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario noise-control-rewrite --parameter 18

Output defaults to SUN-V2/tests/roms/, which is ignored by Git. Every invocation writes one .sms image and one JSON manifest. Do not commit generated ROMs or per-run manifests. Use --out-dir to select another local output directory.

The reset-first-data ROM has the same bytes as cold-start. Its manifest is distinct and requires --reset-procedure. The value must identify the exact reset API/path actually invoked by the reference harness. Do not assume that ares power/reset or MAME device_start/device_reset are equivalent.

## Scenarios

- cold-start: first PSG write is a data byte (0x0F) before any latch byte. Run with BIOS disabled/absent and no prior PSG writes.
- reset-first-data: same ROM bytes as cold-start, but run after the explicitly named emulator reset/software-init path. The exact path is mandatory manifest metadata.
- volume-data: selects tone-0 attenuation, then sends data bytes without another latch.
- address-matrix: tests $40, $41, $5E, $5F, $7E, $7F with B=$00/$40/$80/$C0, plus negative controls $C0/$C1.
- tone-period: one cold-start image per Tone-0 period: 0, 1, 2, 3, or 0x3FF.
- tone2-noise-period: sets Tone-2 period 64, enables Tone-2-derived periodic noise, then rewrites Tone-2 to period 0, 1 or 2 while that noise mode is active.
- noise-control: one cold-start image per fixed periodic/white rate control: E0, E1, E2, E4, E5, E6.
- tone2-steady: one image for periodic (E3) and one for white (E7) Tone-2-derived noise.
- tone2-rewrite: one image per exact gap between Tone-2 noise enable and the Tone-2 rewrite. The gap parameter is 18–4096 T-states; the actual next OUT instruction begins 17 T-states later because of LD BC,nn and LD A,n.
- noise-control-rewrite: same gap mechanism, rewriting the noise control value.

## Full 2048-offset rewrite sweeps

For a full candidate 2048-T-state Tone-2 rewrite sweep at Tone-2 period 64:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --batch-tone2-sweep

For the corresponding noise-control rewrite sweep:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --batch-noise-control-sweep

Each command writes 2048 independent cold-start ROMs and JSON manifests for gaps 18 through 2065 T-states. The 2048 consecutive values cover a complete candidate 2 * Tone2Period * 16 interval. This is a test-space definition for the candidate model, not a claim about physical silicon timing. Preserve each generated manifest and SHA-256.

## Capture policy

- Fixed-noise scenarios require the reference emulator to continue running after CPU HALT until at least 65,536 LFSR shifts have been recorded, or until a complete repeated state cycle is established.
- Cycle detection must include the LFSR, noise counter, flip/output state, control value and divider phase; matching the LFSR value alone is insufficient.
- Tone-2 steady/boundary scenarios request at least 4,096 PSG ticks after the final noise write.
- Tone-2/noise-control rewrite scenarios request at least 1,024 PSG ticks after the target write.
- HALT stops CPU instruction execution, not the machine scheduler or PSG. The emulator harness must continue the virtual machine according to the manifest capture policy.

## Determinism and limits

- 32 KiB image, SMS header at $7FF0, reset vector $0000 -> $0100, scenario entry/synchronization marker at $0200.
- Header byte at $7FFF is 0x4C: SMS Export region plus 32 KiB checksum range. The checksum field covers bytes $0000-$7FEF. See SMS Power's ROM Header reference: https://www.smspower.org/Development/ROMHeader.
- CPU timing schedule is expressed in Z80 T-states relative to $0200. The manifest records OUT (C),A instruction start/end boundaries, not a physical PSG latch edge or internal commit subphase.
- BIOS must be disabled/absent for cold-start selected-register tests; otherwise a BIOS may write the PSG before the cartridge.
- The ROM is a stimulus generator, not a hardware oracle. Emulator-internal PSG/LFSR traces require disposable instrumented reference builds. PCM is supplementary.
- Tone periods 0/1 and noise/Tone-2 phase require digital traces; ordinary PCM is insufficient.
- The Tone-2 and noise-control rewrite sweeps must run each offset from a fresh cold start. Do not execute all offsets sequentially in one emulator session.
- MAME machine shortname is sms1; sms1_ntsc is the machine configuration, not the shortname.

## Static tests

    python -m unittest discover -s SUN-V2/tools/psg-reference -p "test_*.py" -v

These tests validate ROM size/header/checksum/SHA, reset metadata, scenario isolation, port matrix coverage, exact T-state schedule and the emitted Z80 instruction subset. They do not validate emulator behavior.


## Pinned reference builds

The exact source revisions are recorded in reference-pins.json. Build artifacts are produced by the manual workflow .github/workflows/psg-reference-build.yml.

To run the build script on Ubuntu 24.04 after installing the documented ares/MAME build dependencies:

    bash SUN-V2/tools/psg-reference/build_reference_emulators.sh /tmp/sun-psg-work /tmp/sun-psg-artifacts

The script builds the ares Master System core (ARES_CORES=ms) and a driver-scoped MAME target from src/mame/sega/sms.cpp. It verifies the pinned commits, records compiler/CMake/Ninja versions and binary SHA-256 values, and performs only executable/system-registration smoke checks.

MAME machine shortname is sms1; sms1_ntsc is the machine configuration. The optional MAME 0.289 control revision is pinned but not built by the initial workflow.

The build workflow supports manual dispatch. A main-branch push trigger is configured for changes to the workflow, pin manifest or build script, but its execution has not yet been confirmed; use manual dispatch for the first reference build. The workflow does not run for ordinary pull requests and does not execute ROMs or claim PSG compatibility. ROM execution, reset-path validation and internal state tracing are separate follow-up activities.
