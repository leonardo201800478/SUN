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
- VRAM/CRAM mutations, pending write state, read-buffer transitions, address increments and status flags require native trace capture or disposable instrumentation in the reference emulator. Record each separately from CPU I/O timestamps.
- Snapshot/restore is an external harness operation. The ROM does not trigger or validate save states.
- The CI harness is configured to execute the generated fixtures in pinned Mesen2, ares and Gearsystem builds; do not claim a run PASS until the exact-HEAD workflow artifacts exist. A PASS applies only to the exact software-visible cases and HEAD recorded in its artifacts; it is not a physical SMS1 result and does not mean SUN V2 was executed.
- Emulator source/runtime observations are not hardware facts. Preserve disagreements as observations and leave the physical acceptance boundary UNKNOWN unless independent evidence closes it.


## Access-rate caveat

The current `vram-back-to-back` fixture reloads BC (10T), loads A (7T), then executes OUT (C),A (12T). Its OUT start-to-start interval is 29 T-states; 17 T-states separate the previous OUT end from the next OUT start. It is not a minimum-possible Z80 OUT cadence and does not synchronize to active display. Keep this baseline unchanged. Follow-up cadence variants must separately identify the Sega Mark III manual's 16T blanking / 29T active-video intervals and any below-limit stress stimulus, with controlled VDP display state and phase. Do not infer a physical 315-5124 COMMIT edge from access-rate success or corruption.


See [VDP-W03/W04/W05 internal trace protocol](../../docs/sms/VDP_W03_W04_W05_INTERNAL_TRACE_PROTOCOL_20261219.md) for the event contract, pinned revisions and current runtime limitations.

## Disposable reference instrumentation

The pinned-source instrumenters are intentionally separate from SUN production code:

- `instrument_mesen2_vdp_state.py` requires Mesen2 commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`. It records CPU I/O callback entry, queued writes, pending VDP slot entry/exit, memory application, address increment, buffered data reads and status-read clearing.
- `run_gearsystem_vdp_readback.py` uses the pinned Gearsystem 3.9.28 release (source commit `7191b4357f31cc113c3a898c6880e65e04ce9cd8`) through its documented headless MCP stdio interface. It captures RAM readback and native VDP trace events; the downloaded executable SHA-256 is recorded per run.
- Mesen2 uses disposable source instrumentation at exact commit `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`; ares v148 uses its pinned I/O callback instrumentation at exact commit `0aafd85789215e84e1e43415c07d4c88461b7899`. All three source/runtime identities are pinned.
- Gearsystem was selected as the third reference after the MAME SMS-only build remained in progress beyond the bounded compile window. The workflow downloads the official Ubuntu 26.04 x64 release instead of compiling Gearsystem.
- The runner uses the MCP tools `load_media`, `debug_step_frame`, `read_memory`, `set_trace_log` and `get_trace_log` when exposed by the pinned release. Each fixture starts a fresh process and runs three cold starts.
- Trace timestamps and state are each emulator's internal software model and must be classified as OBSERVATION. They are not physical VDP timing.
- A Mesen2 pending-slot callback or Gearsystem VDP trace event is not a physical 315-5124 SAMPLE/COMMIT edge. Do not use these traces to enable production VDP I/O, clocks, phases, or microtiming.
