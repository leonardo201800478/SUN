#!/usr/bin/env python3
"""Add disposable Ares v148 host-reset call-path instrumentation."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"

HEADER = r'''#pragma once
#include <cstdint>
#include <cstdio>
#include <cstdlib>

namespace ares::sunpsg_reset_events {

#pragma pack(push, 1)
struct Header {
  char magic[8];
  std::uint32_t version;
  std::uint32_t record_size;
};
struct Record {
  std::uint64_t sequence;
  std::uint64_t tick;
  std::uint8_t event;
  std::uint8_t reset;
  std::uint8_t source;
  std::uint8_t mute;
  std::uint16_t counter;
  std::uint16_t pitch;
  std::uint16_t lfsr;
  std::uint8_t rate;
  std::uint8_t enable;
  std::uint8_t flip;
  std::uint8_t output;
  std::uint8_t volume;
};
#pragma pack(pop)

inline std::FILE* file = nullptr;
inline bool initialized = false;
inline std::uint64_t sequence = 0;

inline auto initialize() -> void {
  if(initialized) return;
  initialized = true;
  const char* path = std::getenv("SUN_PSG_RESET_TRACE_FILE");
  if(!path || !*path) return;
  file = std::fopen(path, "wb");
  if(!file) std::abort();
  Header header{};
  const char magic[8] = {'S','U','N','P','S','G','R','1'};
  for(unsigned n = 0; n < 8; ++n) header.magic[n] = magic[n];
  header.version = 1;
  header.record_size = sizeof(Record);
  if(std::fwrite(&header, sizeof(header), 1, file) != 1) std::abort();
  std::fflush(file);
}

inline auto record(
  std::uint8_t event, std::uint64_t tick, std::uint8_t reset,
  std::uint8_t source, std::uint8_t mute, std::uint16_t counter,
  std::uint16_t pitch, std::uint16_t lfsr, std::uint8_t rate,
  std::uint8_t enable, std::uint8_t flip, std::uint8_t output,
  std::uint8_t volume
) -> void {
  initialize();
  if(!file) return;
  Record item{};
  item.sequence = ++sequence;
  item.tick = tick;
  item.event = event;
  item.reset = reset;
  item.source = source;
  item.mute = mute;
  item.counter = counter;
  item.pitch = pitch;
  item.lfsr = lfsr;
  item.rate = rate;
  item.enable = enable;
  item.flip = flip;
  item.output = output;
  item.volume = volume;
  if(std::fwrite(&item, sizeof(item), 1, file) != 1) std::abort();
  std::fflush(file);
}

}  // namespace ares::sunpsg_reset_events
'''


def replace_once(path: Path, old: str, new: str) -> None:
    source = path.read_text(encoding="utf-8")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected exactly one anchor, found {count}: {old[:120]!r}")
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--instrumenter", action="append", type=Path, default=[])
    args = parser.parse_args()

    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != ARES_COMMIT:
        raise SystemExit(f"Unexpected ares source commit: {head}")

    header = root / "ares/component/audio/sn76489/sun_psg_reset_events.hpp"
    if header.exists():
        raise SystemExit(f"Refusing to overwrite existing reset instrumentation header: {header}")
    header.write_text(HEADER, encoding="utf-8")

    reset_include = (
        '#include <component/audio/sn76489/sun_psg_output_events.hpp>\\n'
        '#include <component/audio/sn76489/sun_psg_reset_events.hpp>\\n'
    )
    system_cpp = root / "ares/ms/system/system.cpp"
    replace_once(
        system_cpp,
        '#include <ms/ms.hpp>\n',
        '#include <ms/ms.hpp>\n' + reset_include,
    )
    replace_once(
        system_cpp,
        'auto System::power(bool reset) -> void {\n',
        '''auto System::power(bool reset) -> void {
  sunpsg_reset_events::record(3, ares::sunpsg_events::ticks,
    static_cast<std::uint8_t>(reset), 2, 0, 0, 0, 0, 0, 0, 0, 0, 0);
''',
    )
    replace_once(
        system_cpp,
        '  scheduler.power(cpu);\n}',
        '''  scheduler.power(cpu);
  sunpsg_reset_events::record(4, ares::sunpsg_events::ticks,
    static_cast<std::uint8_t>(reset), 2, 0, 0, 0, 0, 0, 0, 0, 0, 0);
}''',
    )

    psg_cpp = root / "ares/ms/psg/psg.cpp"
    replace_once(
        psg_cpp,
        '#include <ms/ms.hpp>\n',
        '#include <ms/ms.hpp>\n' + reset_include,
    )
    replace_once(
        psg_cpp,
        'auto PSG::power() -> void {\n  SN76489::power();',
        '''auto PSG::power() -> void {
  sunpsg_reset_events::record(5, ares::sunpsg_events::ticks, 0, 2,
    static_cast<std::uint8_t>(io.mute), static_cast<std::uint16_t>(noise.counter),
    static_cast<std::uint16_t>(noise.pitch), static_cast<std::uint16_t>(noise.lfsr),
    static_cast<std::uint8_t>(noise.rate), static_cast<std::uint8_t>(noise.enable),
    static_cast<std::uint8_t>(noise.flip), static_cast<std::uint8_t>(noise.output),
    static_cast<std::uint8_t>(noise.volume));
  SN76489::power();''',
    )
    replace_once(
        psg_cpp,
        '  volume[15] = 0;\n}',
        '''  volume[15] = 0;
  sunpsg_reset_events::record(6, ares::sunpsg_events::ticks, 0, 2,
    static_cast<std::uint8_t>(io.mute), static_cast<std::uint16_t>(noise.counter),
    static_cast<std::uint16_t>(noise.pitch), static_cast<std::uint16_t>(noise.lfsr),
    static_cast<std::uint8_t>(noise.rate), static_cast<std::uint8_t>(noise.enable),
    static_cast<std::uint8_t>(noise.flip), static_cast<std::uint8_t>(noise.output),
    static_cast<std::uint8_t>(noise.volume));
}''',
    )

    program_cpp = root / "desktop-ui/program/program.cpp"
    replace_once(
        program_cpp,
        '#include "../desktop-ui.hpp"\n',
        '#include "../desktop-ui.hpp"\n#include <cstdlib>\n' + reset_include,
    )
    replace_once(
        program_cpp,
        '  inputManager.poll();\n  inputManager.pollHotkeys();\n',
        '''  inputManager.poll();
  inputManager.pollHotkeys();

  // Test-only host adapter: use the same public Node::System API as the
  // Reset System hotkey/menu, after the deterministic PSG tick threshold.
  static bool sunResetTriggered = false;
  const char* sunResetTickText = std::getenv("SUN_PSG_TEST_RESET_AT_TICK");
  if(!sunResetTriggered && sunResetTickText && *sunResetTickText) {
    const auto sunResetTick = std::strtoull(sunResetTickText, nullptr, 10);
    Program::Guard guard;
    if(emulator && ares::sunpsg_events::ticks >= sunResetTick) {
      ares::sunpsg_reset_events::record(1, ares::sunpsg_events::ticks,
        1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0);
      emulator->root->power(true);
      ares::sunpsg_reset_events::record(2, ares::sunpsg_events::ticks,
        1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0);
      sunResetTriggered = true;
    }
  }
''',
    )

    new_files = ["ares/component/audio/sn76489/sun_psg_reset_events.hpp"]
    subprocess.run(
        ["git", "-C", str(root), "add", "-N", "--", *new_files],
        check=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    patch = subprocess.check_output(
        ["git", "-C", str(root), "diff", "--binary"], stderr=subprocess.STDOUT
    )
    instrumenters = []
    for path in args.instrumenter:
        resolved = path.resolve()
        instrumenters.append({"path": str(resolved), "sha256": sha256(resolved.read_bytes())})
    metadata = {
        "source_commit": head,
        "profile": "SMS1 NTSC-U",
        "trace": "SUNPSGR1; host Node::System reset API and System/PSG power boundaries",
        "event_ids": {
            "1": "host_api_reset_request",
            "2": "host_api_reset_return",
            "3": "system_power_entry",
            "4": "system_power_exit",
            "5": "psg_power_entry",
            "6": "psg_power_exit",
        },
        "host_api": "emulator->root->power(true), same expression used by Reset System hotkey/menu",
        "reset_tick_env": "SUN_PSG_TEST_RESET_AT_TICK",
        "header_sha256": sha256(header.read_bytes()),
        "instrumenters": instrumenters,
        "complete_patch_sha256": sha256(patch),
        "patched_files": [
            "ares/ms/system/system.cpp",
            "ares/ms/psg/psg.cpp",
            "ares/component/audio/sn76489/sun_psg_reset_events.hpp",
            "desktop-ui/program/program.cpp",
        ],
        "production_code_changed": False,
    }
    output = root / "sun_psg_reset_events_instrumentation.json"
    output.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
