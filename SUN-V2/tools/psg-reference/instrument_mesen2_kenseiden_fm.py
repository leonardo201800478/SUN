#!/usr/bin/env python3
"""Apply non-functional FM telemetry to a pinned Mesen2 source checkout.

The patch counts SMS YM2413 port writes and generated OPLL samples, then emits
one summary line when the emulator closes. It does not alter emulation state,
timing, register values, or audio samples.
"""
from __future__ import annotations

import argparse
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    args = parser.parse_args()

    source = args.source_root / "Core/SMS/SmsFmAudio.cpp"
    text = source.read_text(encoding="utf-8-sig")

    if "SUN_KENSEIDEN_FM_SUMMARY" in text:
        print("Mesen2 FM telemetry already applied")
        return 0

    replacements = [
        (
            '#include "Utilities/Serializer.h"\n',
            '#include "Utilities/Serializer.h"\n'
            '#include <cstdio>\n\n'
            'namespace {\n'
            'uint64_t sunKenseidenFmRegisterWrites = 0;\n'
            'uint64_t sunKenseidenFmGeneratedSamples = 0;\n'
            '}\n',
        ),
        (
            'SmsFmAudio::~SmsFmAudio()\n{\n',
            'SmsFmAudio::~SmsFmAudio()\n{\n'
            '    std::fprintf(stderr, '
            '"SUN_KENSEIDEN_FM_SUMMARY fm_option=%d fm_enabled=%d '
            'fm_writes=%llu fm_generated_samples=%llu audio_control=%u\\n",\n'
            '        _emu->GetSettings()->GetSmsConfig().EnableFmAudio ? 1 : 0,\n'
            '        _fmEnabled ? 1 : 0,\n'
            '        static_cast<unsigned long long>(sunKenseidenFmRegisterWrites),\n'
            '        static_cast<unsigned long long>(sunKenseidenFmGeneratedSamples),\n'
            '        static_cast<unsigned>(_audioControl));\n'
            '    std::fflush(stderr);\n',
        ),
        (
            '            _samplesToPlay.push_back(output);\n'
            '            _samplesToPlay.push_back(output);\n',
            '            _samplesToPlay.push_back(output);\n'
            '            _samplesToPlay.push_back(output);\n'
            '            ++sunKenseidenFmGeneratedSamples;\n',
        ),
        (
            '        case 0xF1:\n'
            '            _fmEnabled = true;\n',
            '        case 0xF1:\n'
            '            ++sunKenseidenFmRegisterWrites;\n'
            '            _fmEnabled = true;\n',
        ),
    ]

    for old, new in replacements:
        count = text.count(old)
        if count != 1:
            raise SystemExit(
                f"Expected exactly one patch anchor in {source}, found {count}: "
                f"{old[:100]!r}"
            )
        text = text.replace(old, new, 1)

    source.write_text(text, encoding="utf-8")
    print(f"Applied FM telemetry to {source}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
