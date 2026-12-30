# Quick SMS diagnostic ROMs

Four original, small diagnostic programs for the SUN V2 fast development loop. They reproduce selected observable goals of the external suites without copying their code or ROM data.

## Build and validate

From the repository root:

```powershell
python -m unittest discover -s tools/quick-diagnostics -p "test_*.py" -v
python tools/quick-diagnostics/build_quick_sms_roms.py
```

The builder writes four 32 KiB ROMs and JSON manifests to `tests/roms/` (Git-ignored):

| Generated ROM | Focus | Visible / audible result |
|---|---|---|
| `sun-zexdoc-quick.sms` | Documented ALU results and flags | Green + higher tone on pass; red + lower tone on explicit mismatch |
| `sun-zexall-quick.sms` | Undocumented F3/F5, indexed-CB and ED transfer smoke | Same pass/fail marker |
| `sun-smsvdptest-quick.sms` | VRAM write/read buffer and destructive status read | Blue while running; green + tone after status read completes |
| `sun-smstestsuite-quick.sms` | 64 KiB banked ROM, slot-3 mapper switching, controller read, VCounter and PSG | Blue running screen + audible tone |

Open each generated ROM in SUN with the SMS1 NTSC Japan profile. The SMSVDPTest clone reaches `IN A,($BF)` to exercise the destructive VDP status read. PR #2191 now connects this admitted SMS1 operation to the real CHRONOS/bus sample path using the profile compatibility byte and status-acknowledge effect; this is an implementation change, not yet a PASS until the integrated ROM rerun succeeds.

The audio-session transition fixture deliberately keeps R1.D6 clear (display blanked) while the VDP mode is `Mode4M3ClearUnresolved`, selects the admitted Mode 4 combination with R0, and only then sets R1.D6 to enable display. R1.D6=1 means display enabled; R1.D6=0 means display blanked.

Current quick-ROM captures are solid-color result markers. They demonstrate frame publication and marker delivery, but do not yet prove background tile-pattern or sprite rendering; those visual checks remain open.

## Scope boundary

- ZEXDOC/ZEXALL here are **fast smoke subsets**, not full 79-group CRC conformance.
- SMSVDPTest here covers the first integration path, not the full VDP matrix.
- SMS Test Suite here covers a small system integration path, not all interactive menu cases.
- The Python tests validate ROM structure, checksums, generated opcode/event schedules and manifests in milliseconds. They do **not** validate SUN execution. Runtime PASS requires observing the generated ROM execute in SUN, with actual presented pixels and audible output.
- The original external ROMs remain available only as local, later-stage acceptance tests; never copy their binaries/source into this repository.

## Original diagnostic references

- [ZEXALL-SMS / ZEXDOC](https://github.com/maxim-zhao/zexall-sms)
- [SMSVDPTest](https://github.com/FluBBaOfWard/SmsVdpTest)
- [SMS Test Suite](https://github.com/sverx/SMSTestSuite)

No third-party source or binary is copied into this tooling. Python standard library only.

## Licensed homebrew acceptance in CI

The Windows x64 runtime job also downloads four independently authored homebrew cartridges (SMSmemtest, Raposa do Sol, 2048-SMS and Skyhaul) into the runner temporary directory. Their source/license/release metadata is pinned in `external_sms_roms.json`; the downloader verifies available archive digests, ROM sizes, Git blob identity where applicable, and records the actual ROM SHA-256. No ROM binary is committed or uploaded as a workflow artifact.

Example runtime invocation (the ROM is downloaded separately and remains outside the worktree):

```powershell
cargo run --release --locked -p sun-sms-runtime --example sms_rom_probe -- .\tests\external\skyhaul.sms 360 .\target\sms-probe\skyhaul --acceptance --require-psg
```

The acceptance thresholds are deliberately structural: all requested Mode 4 frames must complete, the framebuffer must contain at least two colors and 512 non-black pixels, at least two distinct frame digests must be observed, and PSG-active channel samples must be non-zero when `--require-psg` is supplied.

These are behavioral acceptance cases, not green-marker diagnostic ROMs. The runtime acceptance mode requires complete Mode 4 frames, non-trivial pixels, changing framebuffer digests, and active PSG samples where the manifest requires sound. A failure remains a failure and must be traced to the first unsupported or divergent operation.
