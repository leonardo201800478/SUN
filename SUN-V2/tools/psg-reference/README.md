# SUN SMS1 PSG diagnostic ROM generator

This directory contains an original, standard-library-only Python builder for scenario-isolated SMS1 PSG diagnostic ROMs.

## Build

Run from the repository root:

    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario cold-start
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario reset-first-data --reset-procedure "<exact external emulator reset API/path>"
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario volume-data
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario address-matrix
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario address-protocol
    python SUN-V2/tools/psg-reference/build_sms1_psg_diag.py --scenario fast-burst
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
- address-matrix: tests $40, $41, $5E, $5F, $7E, $7F with B=$00/$40/$80/$C0, plus negative controls $C0/$C1. This is the bounded legacy address-state subtest.
- address-protocol: for each of the 24 positive low-byte/high-byte candidates, sends the complete Tone-0 setup (period latch/data, channel-0 mute/unmute and the other channel mutes) through that same candidate address, then sends four alternating channel-0 volume writes. BC is loaded once per candidate; each subsequent write is LD A,n; OUT (C),A, with 7 T-states from the end of one OUT to the start of the next and no explicit delay. It is a software-generated stimulus schedule, not a silicon edge claim. The Gearsystem runtime API discards B before the SMS handler; only ares directly observes the full 16-bit I/O address.
- fast-burst: emits six preloaded-register writes through each low-byte port 7E and 7F using consecutive `OUT (C),r` instructions (`B,D,E,H,L,A`). OUT starts are exactly 12 Z80 T-states apart, with no instruction between writes. The first `OUT (C),B` uses B=0x9F as both data and the high byte of BC; subsequent writes use the preloaded D/E/H/L/A registers while BC remains 0x9Fxx. The sequence alternates channel-0 volume latch bytes 0x9F (attenuation 15) with continuation data bytes 0x00, 0x05 and 0x0A, expecting the 4-bit volume register to become 0, 5 and 10 respectively. This deliberately discriminates whether the reference applies data bytes to the latched 4-bit volume register. This is the fastest ordinary consecutive OUT-register CPU stimulus in this fixture; it does not assert a silicon acceptance edge or prove absence of hardware WAIT.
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
- CPU timing schedule is expressed in Z80 T-states relative to $0200. The manifest records OUT instruction start/end boundaries, including OUT (C),A and OUT (C),r, not a physical PSG latch edge or internal commit subphase.
- BIOS must be disabled/absent for cold-start selected-register tests; otherwise a BIOS may write the PSG before the cartridge.
- The ROM is a stimulus generator, not a hardware oracle. Emulator-internal PSG/LFSR traces require disposable instrumented reference builds. PCM is supplementary.
- Tone periods 0/1 and noise/Tone-2 phase require digital traces; ordinary PCM is insufficient.
- The Tone-2 and noise-control rewrite sweeps must run each offset from a fresh cold start. Do not execute all offsets sequentially in one emulator session.
- MAME machine shortname is sms1; sms1_ntsc is the machine configuration, not the shortname.

## Static tests

    python -m unittest discover -s SUN-V2/tools/psg-reference -p "test_*.py" -v

These tests validate ROM size/header/checksum/SHA, reset metadata, scenario isolation, port matrix coverage, exact T-state schedule and the emitted Z80 instruction subset. They do not validate emulator behavior.


## Address-matrix runtime differential

The SMS1 address-matrix stimulus is also exercised by the pinned ares v148 and Gearsystem 3.9.27 runtime workflows. ares records PSG-dispatched writes and post-write channel-0 state; Gearsystem samples channel-0 state at debugger breakpoints after each diagnostic OUT instruction. MAME remains source-only and is not built or executed. See [PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md](../../docs/sms/PSG_SMS1_ADDRESS_MATRIX_RUNTIME_001.md) for exact scope, acceptance and limitations.

These are post-instruction emulator observations. Agreement is OBSERVATION only and does not establish the physical 315-5124 latch edge, analog/PCM equivalence, or a hardware timing contract. The address-protocol scenario extends both pinned runtime probes to sample every candidate-specific setup and back-to-back write; its 7T inter-write instruction spacing is the emitted Z80 stimulus schedule only.

## Pinned reference builds

The pinned reference workflow builds **ares v148 only**, with `ARES_CORES=ms`. It does not build MAME.

The exact source revisions are recorded in `reference-pins.json`. The MAME commit and SMS1 source locations remain pinned for source inspection only; **MAME is source-only and must not be built** in SUN V2.

To run the ares-only build workflow, use Actions → SMS1 PSG pinned ares reference build → Run workflow, or update the workflow/build script on `main`. The script verifies the pinned ares commit, builds the Master System core, records compiler/CMake/Ninja versions and the binary SHA-256, and packages ares runtime staging files and metadata.

The build workflow performs no diagnostic ROM execution, reset-path validation, PSG trace capture or PCM comparison. These remain separate test activities. A successful ares build is not a compatibility verdict.


## Fastest consecutive OUT burst

The `fast-burst` scenario uses six consecutive 12T `OUT (C),r` operations for each low-byte port 7E and 7F. It uses preloaded registers to avoid the 7T `LD A,n` between writes in `address-protocol`. The runtime workflows capture every dispatch and post-instruction channel-0 volume state in ares and Gearsystem. Gearsystem's 8-bit I/O API still discards B; only ares records the full 16-bit BC address. This is an emulator software differential only. The Sega integrated PSG's internal acceptance edge and any physical bus/WAIT behavior remain UNKNOWN.
