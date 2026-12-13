#!/usr/bin/env python3
"""Apply disposable PCM capture instrumentation to pinned Mesen2 SMS PSG."""
from __future__ import annotations
import argparse
from pathlib import Path

def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected one exact instrumentation anchor, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")

def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--source", required=True, type=Path)
    args = p.parse_args()
    source = args.source.resolve()
    psg = source / "Core/SMS/SmsPsg.cpp"
    replace_once(
        psg,
        '#include "Utilities/Serializer.h"\n',
        '#include "Utilities/Serializer.h"\n#include <cstdio>\n#include <cstdlib>\n',
    )
    replace_once(
        psg,
        """\tif(_console->IsPsgAudioMuted()) {
\t\tmemset(_soundBuffer, 0, SmsPsg::MaxSamples * 2 * sizeof(int16_t));
\t}

\t_soundMixer->PlayAudioBuffer(_soundBuffer, sampleCount, SmsPsg::SampleRate);""",
        """\tif(_console->IsPsgAudioMuted()) {
\t\tmemset(_soundBuffer, 0, SmsPsg::MaxSamples * 2 * sizeof(int16_t));
\t}

\t// Disposable SUN research capture: mono downmix of Mesen2's native stereo PSG PCM.
\t{
\t\tstatic bool initialized = false;
\t\tstatic std::FILE* pcm = nullptr;
\t\tstatic uint64_t written = 0;
\t\tstatic uint64_t limit = 32000;
\t\tif(!initialized) {
\t\t\tinitialized = true;
\t\t\tif(const char* path = std::getenv("SUN_MESEN2_PSG_PCM_FILE")) {
\t\t\t\tpcm = std::fopen(path, "wb");
\t\t\t\tif(!pcm) std::abort();
\t\t\t\tconst char magic[8] = {'S','U','N','P','C','M','1','\\0'};
\t\t\t\tif(std::fwrite(magic, sizeof(magic), 1, pcm) != 1) std::abort();
\t\t\t\tif(const char* value = std::getenv("SUN_MESEN2_PSG_PCM_MAX_SAMPLES")) {
\t\t\t\t\tauto parsed = std::strtoull(value, nullptr, 10);
\t\t\t\t\tif(parsed) limit = parsed;
\t\t\t\t}
\t\t\t}
\t\t}
\t\tif(pcm && written < limit) {
\t\t\tuint64_t remaining = limit - written;
\t\t\tuint32_t count = sampleCount < remaining ? sampleCount : (uint32_t)remaining;
\t\t\tfor(uint32_t i = 0; i < count; i++) {
\t\t\t\tint32_t mixed = (int32_t)_soundBuffer[i * 2] + (int32_t)_soundBuffer[i * 2 + 1];
\t\t\t\tint16_t mono = (int16_t)(mixed / 2);
\t\t\t\tif(std::fwrite(&mono, sizeof(mono), 1, pcm) != 1) std::abort();
\t\t\t}
\t\t\twritten += count;
\t\t\tstd::fflush(pcm);
\t\t\tif(written >= limit) {
\t\t\t\tstd::fclose(pcm);
\t\t\t\tpcm = nullptr;
\t\t\t}
\t\t}
\t}

\t_soundMixer->PlayAudioBuffer(_soundBuffer, sampleCount, SmsPsg::SampleRate);""",
    )
    print("PASS: Mesen2 exact-anchor SMS PSG PCM instrumentation")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
