#!/usr/bin/env python3
"""Add disposable digital write-state tracing to pinned Mesen2 SMS PSG."""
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
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True, type=Path)
    args = parser.parse_args()
    psg = args.source.resolve() / "Core/SMS/SmsPsg.cpp"

    replace_once(
        psg,
        '#include "Utilities/Serializer.h"\n',
        '#include "Utilities/Serializer.h"\n#include <cstdio>\n#include <cstdlib>\n',
    )
    replace_once(
        psg,
        """\t\tcase 3:
\t\t\tif(volReg) {
\t\t\t\t_state.Noise.Volume = value & 0x0F;
\t\t\t} else {
\t\t\t\t_state.Noise.Control = value & 0x07;
\t\t\t\t_state.Noise.Lfsr = 0x8000;
\t\t\t}
\t\t\tbreak;
\t}
}""",
        """\t\tcase 3:
\t\t\tif(volReg) {
\t\t\t\t_state.Noise.Volume = value & 0x0F;
\t\t\t} else {
\t\t\t\t_state.Noise.Control = value & 0x07;
\t\t\t\t_state.Noise.Lfsr = 0x8000;
\t\t\t}
\t\t\tbreak;
\t}

\t// Disposable SUN R4 trace: software state immediately after each PSG write.
\tstatic bool traceInitialized = false;
\tstatic std::FILE* traceFile = nullptr;
\tif(!traceInitialized) {
\t\ttraceInitialized = true;
\t\tif(const char* path = std::getenv("SUN_MESEN2_PSG_TRACE_FILE")) {
\t\t\ttraceFile = std::fopen(path, "wb");
\t\t\tif(!traceFile) std::abort();
\t\t\tstd::fprintf(traceFile, "master_clock,value,selected_reg,tone0_volume\\n");
\t\t}
\t}
\tif(traceFile) {
\t\tstd::fprintf(
\t\t\ttraceFile,
\t\t\t"%llu,%u,%u,%u\\n",
\t\t\tstatic_cast<unsigned long long>(_masterClock),
\t\t\tstatic_cast<unsigned>(value),
\t\t\tstatic_cast<unsigned>(_state.SelectedReg),
\t\t\tstatic_cast<unsigned>(_state.Tone[0].Volume)
\t\t);
\t\tstd::fflush(traceFile);
\t}
}""",
    )
    print("PASS: exact-anchor Mesen2 SMS PSG digital trace instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
