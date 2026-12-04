#!/usr/bin/env python3
"""Instrument Gearsystem 3.9.27 Audio::EndFrame for disposable PCM capture."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

GEARSYSTEM_COMMIT = "7babc530c30b5bfd06f300a899e44074f8cadcbc"

PCM_HEADER = r'''#pragma once

#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <cstddef>

namespace sun_gearsystem_pcm {

#pragma pack(push, 1)
struct Header {
    char magic[8];
    std::uint32_t version;
    std::uint32_t sample_rate_hz;
    std::uint32_t channels;
    std::uint32_t sample_format;  // 1 = signed 16-bit little-endian
    std::uint32_t flags;           // bit 0 muted, bit 1 PSG enabled, bit 2 YM2413 output enabled
    float master_volume;
    float psg_volume;
    std::uint64_t sample_values;   // interleaved s16 values, not stereo frames
};
#pragma pack(pop)

static_assert(sizeof(Header) == 44);

inline auto record(
    const blip_sample_t* samples,
    std::uint32_t sample_values,
    std::uint32_t sample_rate,
    bool muted,
    float master_volume,
    float psg_volume,
    bool psg_enabled,
    bool fm_enabled
) -> void {
    static std::FILE* file = nullptr;
    static bool initialized = false;
    static std::uint64_t values_written = 0;
    static std::uint64_t max_values = 0;

    if(!initialized) {
        initialized = true;
        const char* path = std::getenv("SUN_GEAR_PCM_FILE");
        if(!path || !*path) return;
        file = std::fopen(path, "wb");
        if(!file) std::abort();
        if(const char* limit = std::getenv("SUN_GEAR_PCM_MAX_VALUES")) {
            auto parsed = std::strtoull(limit, nullptr, 10);
            if(parsed) max_values = parsed;
        }

        Header header{};
        const char magic[8] = {'G','S','P','C','M','1','\0','\0'};
        for(std::uint32_t n = 0; n < 8; ++n) header.magic[n] = magic[n];
        header.version = 1;
        header.sample_rate_hz = sample_rate;
        header.channels = 2;
        header.sample_format = 1;
        header.flags = (muted ? 1u : 0u) | (psg_enabled ? 2u : 0u) | (fm_enabled ? 4u : 0u);
        header.master_volume = master_volume;
        header.psg_volume = psg_volume;
        header.sample_values = 0;
        if(std::fwrite(&header, sizeof(header), 1, file) != 1) std::abort();
        std::fflush(file);
    }

    if(!file || !samples || sample_values == 0 || (max_values && values_written >= max_values)) return;
    std::uint64_t remaining = max_values ? max_values - values_written : sample_values;
    std::uint64_t write_values = sample_values < remaining ? sample_values : remaining;
    write_values &= ~std::uint64_t(1);  // preserve complete interleaved stereo frames
    if(write_values == 0) return;
    if(std::fwrite(samples, sizeof(blip_sample_t), static_cast<std::size_t>(write_values), file) != write_values) std::abort();
    values_written += write_values;

    if((max_values && values_written >= max_values) || (values_written & 0x7ff) == 0) {
        if(max_values && values_written >= max_values) {
            if(std::fseek(file, 36, SEEK_SET) != 0) std::abort();
            if(std::fwrite(&values_written, sizeof(values_written), 1, file) != 1) std::abort();
            if(std::fseek(file, 0, SEEK_END) != 0) std::abort();
        }
        std::fflush(file);
    }
}

}  // namespace sun_gearsystem_pcm
'''


def replace_once(path: Path, old: str, new: str) -> None:
    """Replace one exact source anchor and fail closed on upstream source drift."""
    source = path.read_text(encoding="utf-8")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected exactly one anchor, found {count}: {old[:120]!r}")
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main() -> int:
    """Patch only the disposable pinned Gearsystem source checkout."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--expected-commit", default=GEARSYSTEM_COMMIT)
    args = parser.parse_args()

    root = args.source_root.resolve()
    head = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected Gearsystem source commit: {head}")

    header = root / "src/sun_gearsystem_pcm.hpp"
    if header.exists():
        raise SystemExit(f"Refusing to overwrite existing PCM instrumentation header: {header}")
    header.write_text(PCM_HEADER, encoding="utf-8")

    audio_cpp = root / "src/Audio.cpp"
    replace_once(
        audio_cpp,
        '#include "Audio.h"\n',
        '#include "Audio.h"\n#include "sun_gearsystem_pcm.hpp"\n',
    )
    replace_once(
        audio_cpp,
        "    int psg_count = static_cast<int>(m_pBuffer->read_samples(m_pSampleBuffer, GS_AUDIO_BUFFER_SIZE));",
        """    int psg_count = static_cast<int>(m_pBuffer->read_samples(m_pSampleBuffer, GS_AUDIO_BUFFER_SIZE));
    sun_gearsystem_pcm::record(
        m_pSampleBuffer,
        static_cast<std::uint32_t>(psg_count),
        static_cast<std::uint32_t>(m_iSampleRate),
        m_bMute,
        m_master_volume,
        m_psg_volume,
        m_bPSGEnabled,
        IsYM2413OutputEnabled()
    );""",
    )

    metadata = {
        "source_commit": head,
        "instrumentation": "Audio::EndFrame after Stereo_Buffer::read_samples",
        "tap": "PSG mixed stereo PCM after Blip resampler, before host mute/master/PSG gain and FM mix",
        "header": str(header.relative_to(root)),
        "header_sha256": hashlib.sha256(header.read_bytes()).hexdigest(),
        "sample_format": "signed 16-bit little-endian interleaved stereo",
        "header_size": 44,
        "environment": ["SUN_GEAR_PCM_FILE", "SUN_GEAR_PCM_MAX_VALUES"],
        "production_code_changed": False,
    }
    output = root / "sun_gearsystem_pcm_instrumentation.json"
    output.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
