#!/usr/bin/env python3
"""Apply disposable binary trace instrumentation to the pinned ares v148 SMS PSG."""
from __future__ import annotations

import argparse
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"

TRACE_HEADER = r'''#pragma once

#include <cstdio>
#include <cstdlib>
#include <cstdint>

namespace ares::sunpsg {

#pragma pack(push, 1)
struct Record {
  std::uint8_t kind;
  std::uint64_t tick;
  std::uint16_t address;
  std::uint8_t data;
  std::uint8_t latch_type;
  std::uint8_t latch_channel;
  std::uint16_t tone0_counter;
  std::uint16_t tone0_pitch;
  std::uint8_t tone0_output;
  std::uint8_t tone0_volume;
  std::uint16_t tone2_counter;
  std::uint16_t tone2_pitch;
  std::uint8_t tone2_output;
  std::uint8_t tone2_volume;
  std::uint16_t noise_counter;
  std::uint16_t noise_pitch;
  std::uint16_t noise_lfsr;
  std::uint8_t noise_rate;
  std::uint8_t noise_enable;
  std::uint8_t noise_flip;
  std::uint8_t noise_output;
  std::uint8_t noise_volume;
};
#pragma pack(pop)

inline std::FILE* file = nullptr;
inline bool initialized = false;
inline bool started = false;
inline std::uint64_t ticks = 0;
inline std::uint64_t max_ticks = 65536;
inline std::uint64_t max_writes = 0;
inline std::uint64_t writes = 0;
inline bool record_clocks = true;
inline std::uint16_t last_address = 0;

inline auto initialize() -> void {
  if(initialized) return;
  initialized = true;
  const char* path = std::getenv("SUN_PSG_TRACE_FILE");
  if(!path || !*path) return;
  file = std::fopen(path, "wb");
  if(!file) std::abort();
  const char magic[8] = {'S','U','N','P','S','G','1','\0'};
  if(std::fwrite(magic, sizeof(magic), 1, file) != 1) std::abort();
  if(const char* limit = std::getenv("SUN_PSG_TRACE_MAX_TICKS")) {
    auto parsed = std::strtoull(limit, nullptr, 10);
    if(parsed) max_ticks = parsed;
  }
  if(const char* limit = std::getenv("SUN_PSG_TRACE_MAX_WRITES")) {
    max_writes = std::strtoull(limit, nullptr, 10);
  }
  if(const char* enabled = std::getenv("SUN_PSG_TRACE_CLOCKS")) {
    record_clocks = std::strtol(enabled, nullptr, 10) != 0;
  }
}

inline std::FILE* pcm_file = nullptr;
inline bool pcm_initialized = false;
inline std::uint64_t pcm_samples = 0;
inline std::uint64_t pcm_max_samples = 0;

inline auto recordPcm(double sample) -> void {
  if(!pcm_initialized) {
    pcm_initialized = true;
    const char* path = std::getenv("SUN_PSG_PCM_FILE");
    if(!path || !*path) return;
    pcm_file = std::fopen(path, "wb");
    if(!pcm_file) std::abort();
    const char magic[8] = {'S','U','N','P','C','M','1','\\0'};
    if(std::fwrite(magic, sizeof(magic), 1, pcm_file) != 1) std::abort();
    pcm_max_samples = 65536;
    if(const char* limit = std::getenv("SUN_PSG_PCM_MAX_SAMPLES")) {
      auto parsed = std::strtoull(limit, nullptr, 10);
      if(parsed) pcm_max_samples = parsed;
    }
  }
  if(!pcm_file || pcm_samples >= pcm_max_samples) return;
  if(std::fwrite(&sample, sizeof(sample), 1, pcm_file) != 1) std::abort();
  ++pcm_samples;
  if(pcm_samples >= pcm_max_samples) {
    std::fflush(pcm_file);
    std::fclose(pcm_file);
    pcm_file = nullptr;
  }
}

inline auto recordPortWrite(std::uint16_t address, std::uint8_t data) -> void {
  initialize();
  if(!file) return;
  if(!started) {
    started = true;
    ticks = 0;
  }
  last_address = address;
  ++writes;
  Record record{};
  record.kind = 1;
  record.tick = ticks;
  record.address = address;
  record.data = data;
  if(std::fwrite(&record, sizeof(record), 1, file) != 1) std::abort();
}

inline auto recordState(
  std::uint8_t kind,
  std::uint8_t data,
  std::uint8_t latch_type,
  std::uint8_t latch_channel,
  std::uint16_t tone0_counter,
  std::uint16_t tone0_pitch,
  std::uint8_t tone0_output,
  std::uint8_t tone0_volume,
  std::uint16_t tone2_counter,
  std::uint16_t tone2_pitch,
  std::uint8_t tone2_output,
  std::uint8_t tone2_volume,
  std::uint16_t noise_counter,
  std::uint16_t noise_pitch,
  std::uint16_t noise_lfsr,
  std::uint8_t noise_rate,
  std::uint8_t noise_enable,
  std::uint8_t noise_flip,
  std::uint8_t noise_output,
  std::uint8_t noise_volume
) -> void {
  if(!file || !started) return;
  Record record{};
  record.kind = kind;
  record.tick = ticks;
  record.address = last_address;
  record.data = data;
  record.latch_type = latch_type;
  record.latch_channel = latch_channel;
  record.tone0_counter = tone0_counter;
  record.tone0_pitch = tone0_pitch;
  record.tone0_output = tone0_output;
  record.tone0_volume = tone0_volume;
  record.tone2_counter = tone2_counter;
  record.tone2_pitch = tone2_pitch;
  record.tone2_output = tone2_output;
  record.tone2_volume = tone2_volume;
  record.noise_counter = noise_counter;
  record.noise_pitch = noise_pitch;
  record.noise_lfsr = noise_lfsr;
  record.noise_rate = noise_rate;
  record.noise_enable = noise_enable;
  record.noise_flip = noise_flip;
  record.noise_output = noise_output;
  record.noise_volume = noise_volume;
  if(std::fwrite(&record, sizeof(record), 1, file) != 1) std::abort();
}

inline auto recordWriteState(
  std::uint8_t data,
  std::uint8_t latch_type,
  std::uint8_t latch_channel,
  std::uint16_t tone0_counter,
  std::uint16_t tone0_pitch,
  std::uint8_t tone0_output,
  std::uint8_t tone0_volume,
  std::uint16_t tone2_counter,
  std::uint16_t tone2_pitch,
  std::uint8_t tone2_output,
  std::uint8_t tone2_volume,
  std::uint16_t noise_counter,
  std::uint16_t noise_pitch,
  std::uint16_t noise_lfsr,
  std::uint8_t noise_rate,
  std::uint8_t noise_enable,
  std::uint8_t noise_flip,
  std::uint8_t noise_output,
  std::uint8_t noise_volume
) -> void {
  recordState(2, data, latch_type, latch_channel, tone0_counter, tone0_pitch,
    tone0_output, tone0_volume, tone2_counter, tone2_pitch, tone2_output,
    tone2_volume, noise_counter, noise_pitch, noise_lfsr, noise_rate,
    noise_enable, noise_flip, noise_output, noise_volume);
  if(max_writes && writes >= max_writes) {
    std::fflush(file);
    std::fclose(file);
    file = nullptr;
  }
}

inline auto recordClockState(
  std::uint8_t latch_type,
  std::uint8_t latch_channel,
  std::uint16_t tone0_counter,
  std::uint16_t tone0_pitch,
  std::uint8_t tone0_output,
  std::uint8_t tone0_volume,
  std::uint16_t tone2_counter,
  std::uint16_t tone2_pitch,
  std::uint8_t tone2_output,
  std::uint8_t tone2_volume,
  std::uint16_t noise_counter,
  std::uint16_t noise_pitch,
  std::uint16_t noise_lfsr,
  std::uint8_t noise_rate,
  std::uint8_t noise_enable,
  std::uint8_t noise_flip,
  std::uint8_t noise_output,
  std::uint8_t noise_volume
) -> void {
  if(!file || !started) return;
  ++ticks;
  if(record_clocks) {
    recordState(3, 0, latch_type, latch_channel, tone0_counter, tone0_pitch,
      tone0_output, tone0_volume, tone2_counter, tone2_pitch, tone2_output,
      tone2_volume, noise_counter, noise_pitch, noise_lfsr, noise_rate,
      noise_enable, noise_flip, noise_output, noise_volume);
  }
  if(ticks >= max_ticks) {
    std::fflush(file);
    std::fclose(file);
    file = nullptr;
  }
}

}  // namespace ares::sunpsg
'''

def replace_once(path: Path, old: str, new: str) -> None:
    """Replace one exact anchor while preserving the upstream file's line endings."""
    raw = path.read_bytes()
    newline = b"\\r\\n" if b"\\r\\n" in raw else b"\\n"
    source = raw.decode("utf-8").replace("\\r\\n", "\\n")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected exactly one anchor, found {count}: {old[:120]!r}")
    updated = source.replace(old, new, 1)
    path.write_bytes(updated.replace("\\n", newline.decode("ascii")).encode("utf-8"))

def main() -> int:
    """Patch only the checked-out disposable ares source tree; fail closed on drift."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    args = parser.parse_args()
    root = args.source_root.resolve()
    head = __import__("subprocess").check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected ares source commit: {head}")

    header = root / "ares/component/audio/sn76489/sun_psg_trace.hpp"
    if header.exists():
        raise SystemExit(f"Refusing to overwrite existing instrumentation header: {header}")
    header.write_text(TRACE_HEADER, encoding="utf-8")

    sn_header = root / "ares/component/audio/sn76489/sn76489.hpp"
    replace_once(sn_header, "#pragma once\n", '#pragma once\n\n#include "sun_psg_trace.hpp"\n')

    sn_cpp = root / "ares/component/audio/sn76489/sn76489.cpp"
    replace_once(
        sn_cpp,
        "  noise.clock();\n\n  array<n4[4]> output{15, 15, 15, 15};",
        """  noise.clock();
  sunpsg::recordClockState(
    static_cast<std::uint8_t>(latch.type), static_cast<std::uint8_t>(latch.channel),
    static_cast<std::uint16_t>(tone0.counter), static_cast<std::uint16_t>(tone0.pitch),
    static_cast<std::uint8_t>(tone0.output), static_cast<std::uint8_t>(tone0.volume),
    static_cast<std::uint16_t>(tone2.counter), static_cast<std::uint16_t>(tone2.pitch),
    static_cast<std::uint8_t>(tone2.output), static_cast<std::uint8_t>(tone2.volume),
    static_cast<std::uint16_t>(noise.counter), static_cast<std::uint16_t>(noise.pitch),
    static_cast<std::uint16_t>(noise.lfsr), static_cast<std::uint8_t>(noise.rate),
    static_cast<std::uint8_t>(noise.enable), static_cast<std::uint8_t>(noise.flip),
    static_cast<std::uint8_t>(noise.output), static_cast<std::uint8_t>(noise.volume)
  );

  array<n4[4]> output{15, 15, 15, 15};""",
    )
    replace_once(
        sn_cpp,
        """  } else if(!latch.type) {
    switch(latch.channel) {
    case 0: tone0.pitch.bit(4,9) = data.bit(0,5); break;
    case 1: tone1.pitch.bit(4,9) = data.bit(0,5); break;
    case 2: tone2.pitch.bit(4,9) = data.bit(0,5); noise.pitch = tone2.pitch; break;
    case 3: noise.rate   = data.bit(0,1);
            noise.enable = data.bit(2);
            noise.lfsr   = 0x8000;
            break;
    }
  }
}

auto SN76489::power() -> void {""",
        """  } else if(!latch.type) {
    switch(latch.channel) {
    case 0: tone0.pitch.bit(4,9) = data.bit(0,5); break;
    case 1: tone1.pitch.bit(4,9) = data.bit(0,5); break;
    case 2: tone2.pitch.bit(4,9) = data.bit(0,5); noise.pitch = tone2.pitch; break;
    case 3: noise.rate   = data.bit(0,1);
            noise.enable = data.bit(2);
            noise.lfsr   = 0x8000;
            break;
    }
  }
  sunpsg::recordWriteState(
    static_cast<std::uint8_t>(data), static_cast<std::uint8_t>(latch.type),
    static_cast<std::uint8_t>(latch.channel),
    static_cast<std::uint16_t>(tone0.counter), static_cast<std::uint16_t>(tone0.pitch),
    static_cast<std::uint8_t>(tone0.output), static_cast<std::uint8_t>(tone0.volume),
    static_cast<std::uint16_t>(tone2.counter), static_cast<std::uint16_t>(tone2.pitch),
    static_cast<std::uint8_t>(tone2.output), static_cast<std::uint8_t>(tone2.volume),
    static_cast<std::uint16_t>(noise.counter), static_cast<std::uint16_t>(noise.pitch),
    static_cast<std::uint16_t>(noise.lfsr), static_cast<std::uint8_t>(noise.rate),
    static_cast<std::uint8_t>(noise.enable), static_cast<std::uint8_t>(noise.flip),
    static_cast<std::uint8_t>(noise.output), static_cast<std::uint8_t>(noise.volume)
  );
}

auto SN76489::power() -> void {""",
    )

    psg_cpp = root / "ares/ms/psg/psg.cpp"
    replace_once(
        psg_cpp,
        """    if(io.mute) output = 0.0;

    stream->frame(output / 4.0);""",
        """    if(io.mute) output = 0.0;
    sunpsg::recordPcm(output / 4.0);

    stream->frame(output / 4.0);""",
    )

    memory = root / "ares/ms/cpu/memory.cpp"
    replace_once(
        memory,
        """  else if((address & 0xc0) == 0x40) {
    psg.write(data);
  }""",
        """  else if((address & 0xc0) == 0x40) {
    sunpsg::recordPortWrite(static_cast<std::uint16_t>(address), static_cast<std::uint8_t>(data));
    psg.write(data);
  }""",
    )

    print("PASS: ares v148 write-state trace and native post-mix PCM instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
