# SUN SMS1 VDP diagnostic ROM generator

This directory contains original, standard-library-only Python tooling for deterministic SMS1 VDP port stimuli.

## Generate

From the repository root:

```powershell
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario vram-write
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario vram-back-to-back
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario cram-write
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario write-status-write
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario write-then-read
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario read-ahead
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario control-first-status-second
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario vram-wrap
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --scenario status-repeat
python SUN-V2/tools/vdp-reference/build_sms1_vdp_diag.py --batch
```

Output defaults to `SUN-V2/tests/roms/`, which is ignored by Git. Use `--out-dir` for a different local output directory. Each invocation writes a 32 KiB `.sms` image and a JSON manifest with the ROM SHA-256 and ordered I/O event schedule. Never commit generated ROMs or per-run manifests.

## Scenarios

| Scenario | Stimulus | Main discriminator |
|---|---|---|
| `vram-write` | Set VRAM write address and write two bytes | Basic command/data-port sequence |
| `vram-back-to-back` | Write four consecutive bytes without intervening I/O | Back-to-back write behavior |
| `cram-write` | Set CRAM write address and write three bytes | CRAM path versus VRAM path |
| `write-status-write` | VRAM write, status read, another data write | Status read between data writes |
| `write-then-read` | VRAM write, issue read command, read twice | Write/read interaction and buffered read |
| `read-ahead` | Issue VRAM read command and read three bytes | Return buffer and prefetch sequence |
| `control-first-status-second` | First control byte, status read, then another control byte | Status read's effect on two-byte command toggle |
| `vram-wrap` | Write at address `$3FFF`, then write again | Address wrap behavior |
| `status-repeat` | Read status twice consecutively | Destructive status-read behavior |

The optional parameter is a 14-bit address for `vram-write`, `vram-back-to-back`, `cram-write`, and `read-ahead`; for `control-first-status-second` it selects the first control byte. Use a `0x` prefix for hexadecimal.

## Test and validation

```powershell
python -m unittest discover -s SUN-V2/tools/vdp-reference -p "test_*.py" -v
```

The tests validate the SMS header/checksum, deterministic ROM bytes, manifest hashes, generated Z80 I/O schedule, port addresses, data values and readback stores. The test interpreter implements only the small opcode subset emitted by this generator; it is not a Z80 conformance test.

## Capture contract and limitations

- Target profile is SMS1 NTSC-U / VDP 315-5124. Other revisions and regions require separate identities.
- The ROM begins its scenario at PC `$0200`; the manifest records each `OUT (C),A` and `IN A,(C)` instruction boundary in Z80 T-states.
- The timestamps are CPU instruction-boundary coordinates only. They do not identify the physical SAMPLE point, the 315-5124 write-capture edge, a VDP slot, or the device's irreversible boundary.
- The base fixtures do not perform a display-phase sweep. Their consecutive operations are useful for finding implementation divergences, not for inferring silicon timing.
- IN results are stored sequentially at RAM `$C000..`; a reference harness must capture those bytes or instrument the emulator's I/O callback.
- VRAM/CRAM mutations, pending write state, read-buffer transitions, address increments and status flags require disposable instrumentation in the reference emulator. Record each separately from CPU I/O timestamps.
- Snapshot/restore is an external harness operation. The ROM does not trigger or validate save states.
- No generated ROM has been executed against Mesen2, MAME, ares, physical SMS1 hardware, or SUN V2 as part of creating these fixtures.
- Emulator source/runtime observations are not hardware facts. Preserve disagreements as observations and leave the physical acceptance boundary UNKNOWN unless independent evidence closes it.


## Access-rate caveat

The current `vram-back-to-back` fixture reloads BC (10T), loads A (7T), then executes OUT (C),A (12T). Its OUT start-to-start interval is 29 T-states; 17 T-states separate the previous OUT end from the next OUT start. It is not a minimum-possible Z80 OUT cadence and does not synchronize to active display. Keep this baseline unchanged. Follow-up cadence variants must separately identify the Sega Mark III manual's 16T blanking / 29T active-video intervals and any below-limit stress stimulus, with controlled VDP display state and phase. Do not infer a physical 315-5124 COMMIT edge from access-rate success or corruption.
