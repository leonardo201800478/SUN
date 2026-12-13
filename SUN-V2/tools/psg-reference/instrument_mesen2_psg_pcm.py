#!/usr/bin/env python3
"""Apply disposable, exact-anchor PCM capture instrumentation to pinned Mesen2 SMS PSG."""
from __future__ import annotations

import argparse
from pathlib import Path

MESEN2_COMMIT = "137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1"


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
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--expected-commit", default=MESEN2_COMMIT)
    args = parser.parse_args()
    root = args.source.resolve()

    import subprocess
    head = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected Mesen2 source commit: {head}")

    source = root / "Core/SMS/SmsPsg.cpp"
    replace_once(
        source,
        '#include "Utilities/Serializer.h"\n',
        '#include "Utilities/Serializer.h"\n#include <cstdio>\n#include <cstdlib>\n',
    )
    replace_once(
        source,
        """\tblip_read_samples(_rightChannel, _soundBuffer + 1, SmsPsg::MaxSamples, 1);

\tif(_console->IsPsgAudioMuted()) {""",
        """\tblip_read_samples(_rightChannel, _soundBuffer + 1, SmsPsg::MaxSamples, 1);

\t// Research-only mono PCM tap after the native PSG Blip resampler and before host mixing.
\tstatic FILE* sunPsgPcm = nullptr;
\tstatic bool sunPsgPcmInitialized = false;
\tstatic uint64_t sunPsgPcmSamples = 0;
\tstatic uint64_t sunPsgPcmMaxSamples = 0;
\tif(!sunPsgPcmInitialized) {
\t\tsunPsgPcmInitialized = true;
\t\tconst char* path = std::getenv("SUN_MESEN2_PSG_PCM_FILE");
\t\tif(path && *path) {
\t\t\tsunPsgPcm = std::fopen(path, "wb");
\t\t\tif(!sunPsgPcm) std::abort();
\t\t\tconst char magic[8] = {'S','U','N','P','C','M','1','\\0'};
\t\t\tif(std::fwrite(magic, sizeof(magic), 1, sunPsgPcm) != 1) std::abort();
\t\t\tsunPsgPcmMaxSamples = 32000;
\t\t\tif(const char* limit = std::getenv("SUN_MESEN2_PSG_PCM_MAX_SAMPLES")) {
\t\t\t\tconst uint64_t parsed = std::strtoull(limit, nullptr, 10);
\t\t\t\tif(parsed) sunPsgPcmMaxSamples = parsed;
\t\t\t}
\t\t}
\t}
\tif(sunPsgPcm) {
\t\tuint32_t remaining = (uint32_t)(sunPsgPcmMaxSamples - sunPsgPcmSamples);
\t\tuint32_t count = sampleCount < remaining ? sampleCount : remaining;
\t\tfor(uint32_t i = 0; i < count; i++) {
\t\t\tint32_t mono = ((int32_t)_soundBuffer[i * 2] + (int32_t)_soundBuffer[i * 2 + 1]) / 2;
\t\t\tint16_t sample = (int16_t)mono;
\t\t\tif(std::fwrite(&sample, sizeof(sample), 1, sunPsgPcm) != 1) std::abort();
\t\t}
\t\tsunPsgPcmSamples += count;
\t\tif(sunPsgPcmSamples >= sunPsgPcmMaxSamples) {
\t\t\tstd::fflush(sunPsgPcm);
\t\t\tstd::fclose(sunPsgPcm);
\t\t\tsunPsgPcm = nullptr;
\t\t}
\t}

\tif(_console->IsPsgAudioMuted()) {""",
    )
    print("PASS: Mesen2 pinned SMS PSG PCM instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
