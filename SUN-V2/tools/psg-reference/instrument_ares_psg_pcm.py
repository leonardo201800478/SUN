#!/usr/bin/env python3
"""Apply disposable post-resampler PCM capture instrumentation to pinned ares v148."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"

PCM_HEADER = r'''#pragma once

namespace sunpsg_pcm {

#pragma pack(push, 1)
struct Header {
  char magic[8];
  std::uint32_t version;
  std::uint32_t sample_rate_hz;
  std::uint32_t channels;
  std::uint32_t sample_format;  // 1 = IEEE-754 float64 little-endian
  double source_frequency_hz;
  std::uint32_t stream_muted;
  std::uint32_t reserved;
  std::uint64_t sample_frames;
};
#pragma pack(pop)

static_assert(sizeof(Header) == 48);

inline auto record(
  const double samples[],
  std::uint32_t channels,
  double sample_rate,
  double source_frequency,
  bool stream_muted
) -> void {
  static std::FILE* file = nullptr;
  static bool initialized = false;
  static std::uint64_t frames = 0;
  static std::uint64_t max_frames = 0;

  if(!initialized) {
    initialized = true;
    const char* path = std::getenv("SUN_PSG_PCM_FILE");
    if(!path || !*path) return;
    file = std::fopen(path, "wb");
    if(!file) std::abort();
    if(const char* limit = std::getenv("SUN_PSG_PCM_MAX_FRAMES")) {
      auto parsed = std::strtoull(limit, nullptr, 10);
      if(parsed) max_frames = parsed;
    }
    Header header{};
    const char magic[8] = {'S','U','N','P','C','M','1','\0'};
    for(std::uint32_t n = 0; n < 8; ++n) header.magic[n] = magic[n];
    header.version = 1;
    header.sample_rate_hz = static_cast<std::uint32_t>(sample_rate + 0.5);
    header.channels = channels;
    header.sample_format = 1;
    header.source_frequency_hz = source_frequency;
    header.stream_muted = stream_muted ? 1 : 0;
    header.sample_frames = 0;
    if(std::fwrite(&header, sizeof(header), 1, file) != 1) std::abort();
    std::fflush(file);
  }

  if(!file || channels == 0 || (max_frames && frames >= max_frames)) return;
  if(std::fwrite(samples, sizeof(double), channels, file) != channels) std::abort();
  ++frames;

  if((frames & 0xff) == 0 || (max_frames && frames == max_frames)) {
    if(max_frames && frames == max_frames) {
      if(std::fseek(file, 40, SEEK_SET) != 0) std::abort();
      if(std::fwrite(&frames, sizeof(frames), 1, file) != 1) std::abort();
      if(std::fseek(file, 0, SEEK_END) != 0) std::abort();
    }
    std::fflush(file);
  }
}

}  // namespace ares::sunpsg_pcm
'''


def replace_once(path: Path, old: str, new: str) -> None:
    """Replace one exact source anchor and fail closed if upstream source drifted."""
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected exactly one anchor, found {count}: {old[:100]!r}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def main() -> int:
    """Patch only the disposable pinned ares checkout; no SUN production source is touched."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    args = parser.parse_args()

    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected ares source commit: {head}")

    header = root / "ares/ares/node/audio/sun_psg_pcm.hpp"
    if header.exists():
        raise SystemExit(f"Refusing to overwrite existing PCM instrumentation header: {header}")
    header.write_text(PCM_HEADER, encoding="utf-8")

    stream_cpp = root / "ares/ares/node/audio/stream.cpp"
    replace_once(
        stream_cpp,
        "auto Stream::setChannels(u32 channels) -> void {",
        '#include "sun_psg_pcm.hpp"\n\n'
        "auto Stream::setChannels(u32 channels) -> void {",
    )
    replace_once(
        stream_cpp,
        """auto Stream::read(f64 samples[]) -> u32 {
  for(u32 c : range(_channels.size())) {
    samples[c] = _channels[c].resampler.read() * !muted();
  }
  return _channels.size();
}""",
        """auto Stream::read(f64 samples[]) -> u32 {
  for(u32 c : range(_channels.size())) {
    samples[c] = _channels[c].resampler.read() * !muted();
  }
  // The SMS1 core exposes both "PSG" and "YM2413" as mono audio streams.
  // Capture only the PSG node; otherwise Stream::read interleaves both streams.
  if(name() == "PSG") {
    sunpsg_pcm::record(samples, channels(), resamplerFrequency(), frequency(), muted());
  }
  return _channels.size();
}""",
    )

    metadata = {
        "source_commit": head,
        "instrumentation": "post-resampler Core::Audio::Stream::read, filtered by Node::Object::name() == PSG",
        "header": str(header.relative_to(root)),
        "header_sha256": hashlib.sha256(header.read_bytes()).hexdigest(),
        "sample_format": "IEEE-754 float64 little-endian",
        "stream_filter": "name() == PSG; excludes YM2413",
        "header_size": 48,
        "environment": ["SUN_PSG_PCM_FILE", "SUN_PSG_PCM_MAX_FRAMES"],
        "production_code_changed": False,
    }
    output = root / "sun_psg_pcm_instrumentation.json"
    output.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
