#!/usr/bin/env python3
"""Apply disposable event-level SN76489 noise/latch instrumentation to pinned ares v148."""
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

namespace ares::sunpsg_events {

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
  std::uint8_t data;
  std::uint8_t latch_type;
  std::uint8_t latch_channel;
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
inline std::uint64_t ticks = 0;
inline std::uint64_t max_ticks = 4096;

inline auto initialize() -> void {
  if(initialized) return;
  initialized = true;
  const char* path = std::getenv("SUN_PSG_OUTPUT_TRACE_FILE");
  if(!path || !*path) return;
  file = std::fopen(path, "wb");
  if(!file) std::abort();
  if(const char* limit = std::getenv("SUN_PSG_OUTPUT_TRACE_MAX_TICKS")) {
    auto parsed = std::strtoull(limit, nullptr, 10);
    if(parsed) max_ticks = parsed;
  }
  Header header{};
  const char magic[8] = {'S','U','N','P','S','G','E','1'};
  for(unsigned n = 0; n < 8; ++n) header.magic[n] = magic[n];
  header.version = 1;
  header.record_size = sizeof(Record);
  if(std::fwrite(&header, sizeof(header), 1, file) != 1) std::abort();
  std::fflush(file);
}

inline auto record(
  std::uint8_t event, std::uint64_t tick, std::uint8_t data,
  std::uint8_t latch_type, std::uint8_t latch_channel,
  std::uint16_t counter, std::uint16_t pitch, std::uint16_t lfsr,
  std::uint8_t rate, std::uint8_t enable, std::uint8_t flip,
  std::uint8_t output, std::uint8_t volume
) -> void {
  initialize();
  if(!file) return;
  Record item{};
  item.sequence = ++sequence;
  item.tick = tick;
  item.event = event;
  item.data = data;
  item.latch_type = latch_type;
  item.latch_channel = latch_channel;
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
  // Event 7 is the end of a complete PSG clock. Close only after that record.
  if(event == 7 && tick >= max_ticks) {
    std::fclose(file);
    file = nullptr;
  }
}

inline auto nextTick() -> std::uint64_t {
  initialize();
  return ++ticks;
}

}  // namespace ares::sunpsg_events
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
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    parser.add_argument("--instrumenter", action="append", type=Path, default=[])
    args = parser.parse_args()

    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected ares source commit: {head}")

    header = root / "ares/component/audio/sn76489/sun_psg_output_events.hpp"
    if header.exists():
        raise SystemExit(f"Refusing to overwrite existing event instrumentation header: {header}")
    header.write_text(HEADER, encoding="utf-8")

    sn_header = root / "ares/component/audio/sn76489/sn76489.hpp"
    replace_once(sn_header, "#pragma once\n", '#pragma once\n\n#include "sun_psg_output_events.hpp"\n')

    sn_cpp = root / "ares/component/audio/sn76489/sn76489.cpp"
    replace_once(
        sn_cpp,
        """auto SN76489::Noise::clock() -> void {
  if(!counter || !--counter) {
    counter = array<n10[4]>{0x10, 0x20, 0x40, pitch}[rate];
    if(flip ^= 1) {  //0->1 transition
      output = lfsr.bit(0);
      lfsr = (lfsr.bit(0) ^ lfsr.bit(3) & enable) << 15 | lfsr >> 1;
    }
  }
}""",
        """auto SN76489::Noise::clock() -> void {
  const auto tick = sunpsg_events::nextTick();
  auto emit = [&](std::uint8_t event) {
    sunpsg_events::record(event, tick, 0, 0, 3,
      static_cast<std::uint16_t>(counter), static_cast<std::uint16_t>(pitch),
      static_cast<std::uint16_t>(lfsr), static_cast<std::uint8_t>(rate),
      static_cast<std::uint8_t>(enable), static_cast<std::uint8_t>(flip),
      static_cast<std::uint8_t>(output), static_cast<std::uint8_t>(volume));
  };
  emit(1);  // noise_clock_entry
  if(!counter || !--counter) {
    counter = array<n10[4]>{0x10, 0x20, 0x40, pitch}[rate];
    emit(2);  // divider_terminal, after reload
    if(flip ^= 1) {  //0->1 transition
      emit(3);  // latch_before_assignment; LFSR still pre-shift
      output = lfsr.bit(0);
      emit(4);  // latch_after_assignment
      emit(5);  // lfsr_before_shift
      lfsr = (lfsr.bit(0) ^ lfsr.bit(3) & enable) << 15 | lfsr >> 1;
      emit(6);  // lfsr_after_shift
    }
  }
  emit(7);  // noise_clock_exit
}""",
    )

    replace_once(
        sn_cpp,
        """auto SN76489::write(n8 data) -> void {
  if(data.bit(7)) {""",
        """auto SN76489::write(n8 data) -> void {
  auto emit_write = [&](std::uint8_t event) {
    sunpsg_events::record(event, sunpsg_events::ticks,
      static_cast<std::uint8_t>(data), static_cast<std::uint8_t>(latch.type),
      static_cast<std::uint8_t>(latch.channel),
      static_cast<std::uint16_t>(noise.counter), static_cast<std::uint16_t>(noise.pitch),
      static_cast<std::uint16_t>(noise.lfsr), static_cast<std::uint8_t>(noise.rate),
      static_cast<std::uint8_t>(noise.enable), static_cast<std::uint8_t>(noise.flip),
      static_cast<std::uint8_t>(noise.output), static_cast<std::uint8_t>(noise.volume));
  };
  emit_write(8);  // psg_write_before
  if(data.bit(7)) {""",
    )
    replace_once(
        sn_cpp,
        """  );
}

auto SN76489::power() -> void {
  tone0 = {};""",
        """  );
  emit_write(9);  // psg_write_after
}

auto SN76489::power() -> void {
  sunpsg_events::record(10, sunpsg_events::ticks, 0,
    static_cast<std::uint8_t>(latch.type), static_cast<std::uint8_t>(latch.channel),
    static_cast<std::uint16_t>(noise.counter), static_cast<std::uint16_t>(noise.pitch),
    static_cast<std::uint16_t>(noise.lfsr), static_cast<std::uint8_t>(noise.rate),
    static_cast<std::uint8_t>(noise.enable), static_cast<std::uint8_t>(noise.flip),
    static_cast<std::uint8_t>(noise.output), static_cast<std::uint8_t>(noise.volume));
  tone0 = {};""",
    )
    replace_once(
        sn_cpp,
        """  noise = {};
  latch = {};
}""",
        """  noise = {};
  latch = {};
  sunpsg_events::record(11, sunpsg_events::ticks, 0,
    static_cast<std::uint8_t>(latch.type), static_cast<std::uint8_t>(latch.channel),
    static_cast<std::uint16_t>(noise.counter), static_cast<std::uint16_t>(noise.pitch),
    static_cast<std::uint16_t>(noise.lfsr), static_cast<std::uint8_t>(noise.rate),
    static_cast<std::uint8_t>(noise.enable), static_cast<std::uint8_t>(noise.flip),
    static_cast<std::uint8_t>(noise.output), static_cast<std::uint8_t>(noise.volume));
}""",
    )

    # Include newly created instrumentation headers in the reproducibility patch.
    new_files = [
        "ares/component/audio/sn76489/sun_psg_trace.hpp",
        "ares/ares/node/audio/sun_psg_pcm.hpp",
        "ares/component/audio/sn76489/sun_psg_output_events.hpp",
    ]
    subprocess.run(
        ["git", "-C", str(root), "add", "-N", "--", *new_files],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    patch = subprocess.check_output(
        ["git", "-C", str(root), "diff", "--binary"], stderr=subprocess.STDOUT
    )
    instrumenters = []
    for path in args.instrumenter:
        resolved = path.resolve()
        instrumenters.append({
            "path": str(resolved),
            "sha256": sha256(resolved.read_bytes()),
        })
    metadata = {
        "source_commit": head,
        "profile": "SMS1 NTSC-U",
        "trace": "SUNPSGE1 packed event records; per-clock and write/power boundary events",
        "event_ids": {
            "1": "noise_clock_entry",
            "2": "divider_terminal_after_reload",
            "3": "latch_before_assignment",
            "4": "latch_after_assignment",
            "5": "lfsr_before_shift",
            "6": "lfsr_after_shift",
            "7": "noise_clock_exit",
            "8": "psg_write_before",
            "9": "psg_write_after",
            "10": "power_before",
            "11": "power_after",
        },
        "header_sha256": sha256(header.read_bytes()),
        "instrumenters": instrumenters,
        "patch_sha256": sha256(patch),
        "patched_files": [
            "ares/ares/node/audio/stream.cpp",
            "ares/ares/node/audio/sun_psg_pcm.hpp",
            "ares/component/audio/sn76489/sn76489.hpp",
            "ares/component/audio/sn76489/sn76489.cpp",
            "ares/component/audio/sn76489/sun_psg_trace.hpp",
            "ares/component/audio/sn76489/sun_psg_output_events.hpp",
            "ares/ms/cpu/memory.cpp",
        ],
        "production_code_changed": False,
    }
    output = root / "sun_psg_output_events_instrumentation.json"
    output.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
