# SUN SMS1 PSG diagnostic ROM generator

This directory contains an original, standard-library-only Python builder for scenario-isolated SMS1 PSG diagnostic ROMs.

## Build

Run from the repository root:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario cold-start
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario reset-first-data
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario volume-data
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario address-matrix
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone-period --parameter 0
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario noise-control --parameter 0xE0
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-steady --parameter 0xE3
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-boundaries
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario tone2-rewrite --parameter 18

Output defaults to SUN-V2/tests/roms/, which is ignored by Git. Every invocation writes one .sms image and one JSON manifest. Do not commit generated ROMs or per-run manifests. Use --out-dir to select another local output directory.

## Scenarios

- cold-start: first PSG write is a data byte (0x0F) before any latch byte. Run with BIOS disabled/absent.
- reset-first-data: identical ROM bytes, but the manifest records a distinct emulator reset/software-init path before the first data byte. The harness must perform and record that reset path; the ROM cannot trigger it.
- volume-data: selects tone-0 attenuation, then sends data bytes without another latch.
- address-matrix: tests $40, $41, $5E, $5F, $7E, $7F with B=$00/$40/$80/$C0, plus negative controls $C0/$C1.
- tone-period: one cold-start image per Tone-0 period: 0, 1, 2, 3, or 0x3FF.
- tone2-boundaries: Tone-2-derived noise remains active while Tone-2 periods 0, 1 and 2 are written.
- noise-control: one cold-start image per fixed periodic/white rate control: E0, E1, E2, E4, E5, E6. Continue the reference trace after the ROM enters HALT until at least 65,536 LFSR shifts are captured or a complete repeated state cycle is established.
- tone2-steady: one image for periodic (E3) and one for white (E7) Tone-2-derived noise.
- tone2-rewrite: one image per exact gap between Tone-2 noise enable and the Tone-2 rewrite. The gap parameter is 18–4096 T-states; the actual next OUT instruction begins 17 T-states later because of LD BC,nn and LD A,n.
- noise-control-rewrite: same gap mechanism, rewriting the same noise control value.

For a full candidate 2048-T-state Tone-2 rewrite sweep at Tone-2 period 64, generate one ROM per cold-start run:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --batch-tone2-sweep
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --batch-noise-control-rewrite-sweep

This writes 2048 independent ROMs and JSON manifests for gaps 18 through 2065 T-states. The 2048 consecutive values cover a complete candidate 2 * Tone2Period * 16 interval. This is a test-space definition for the candidate model, not a claim about physical silicon timing. Preserve each generated manifest and SHA-256. The noise-control rewrite batch uses the same 2048 gap values to test divider/LFSR restart behavior at distinct phases.

## Determinism and limits

- 32 KiB image, SMS header at $7FF0, reset vector $0000 -> $0100, scenario entry/synchronization marker at $0200.
- CPU timing schedule is expressed in Z80 T-states relative to $0200. The manifest records OUT (C),A instruction start/end boundaries, not a physical PSG latch edge or internal commit subphase.
- BIOS must be disabled/absent for cold-start selected-register tests; otherwise a BIOS may write the PSG before the cartridge.
- The ROM is a stimulus generator, not a hardware oracle. Emulator-internal PSG/LFSR traces require disposable instrumented reference builds. PCM is supplementary.
- Tone periods 0/1 and noise/Tone-2 phase require digital traces; ordinary PCM is insufficient.
- The Tone-2 rewrite sweep must run each offset from a fresh cold start. Do not execute all offsets sequentially in one emulator session.

## Static tests

    python -m unittest discover -s SUN-V2/tools/psg-reference -p "test_*.py" -v

These tests validate ROM size/header/checksum/SHA, scenario isolation, port matrix coverage, exact T-state schedule and the emitted Z80 instruction subset. They do not validate emulator behavior.
