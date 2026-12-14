#!/usr/bin/env python3
"""Apply disposable FM and frame-count telemetry to a pinned Mesen2 checkout.

The patch counts SMS YM2413 port writes, generated OPLL samples, and SMS frames.
It emits summaries at normal emulator shutdown and does not alter emulation
state, timing decisions, register values, or generated audio samples.
"""
from __future__ import annotations

import argparse
from pathlib import Path


def replace_once(text: str, path: Path, old: str, new: str) -> str:
    count = text.count(old)
    if count != 1:
        raise SystemExit(
            f"Expected exactly one patch anchor in {path}, found {count}: {old[:100]!r}"
        )
    return text.replace(old, new, 1)


def instrument_fm(source: Path) -> None:
    text = source.read_text(encoding="utf-8-sig")
    if "SUN_KENSEIDEN_FM_SUMMARY" in text:
        print("Mesen2 FM telemetry already applied")
        return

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
            '\t\t\t_samplesToPlay.push_back(output);\n'
            '\t\t\t_samplesToPlay.push_back(output);\n',
            '\t\t\t_samplesToPlay.push_back(output);\n'
            '\t\t\t_samplesToPlay.push_back(output);\n'
            '\t\t\t++sunKenseidenFmGeneratedSamples;\n',
        ),
        (
            '\t\tcase 0xF1:\n'
            '\t\t\t_fmEnabled = true;\n',
            '\t\tcase 0xF1:\n'
            '\t\t\t++sunKenseidenFmRegisterWrites;\n'
            '\t\t\t_fmEnabled = true;\n',
        ),
    ]
    for old, new in replacements:
        text = replace_once(text, source, old, new)

    source.write_text(text, encoding="utf-8")
    print(f"Applied FM telemetry to {source}")


def instrument_frames(source: Path) -> None:
    text = source.read_text(encoding="utf-8-sig")
    if "SUN_KENSEIDEN_FRAME_SUMMARY" in text:
        print("Mesen2 frame telemetry already applied")
        return

    replacements = [
        (
            '#include "Utilities/CRC32.h"\n',
            '#include "Utilities/CRC32.h"\n'
            '#include <cstdio>\n\n'
            'static uint64_t sunKenseidenFrameCount = 0;\n',
        ),
        (
            'SmsConsole::~SmsConsole()\n{\n}\n',
            'SmsConsole::~SmsConsole()\n{\n'
            '    std::fprintf(stderr, "SUN_KENSEIDEN_FRAME_SUMMARY frames=%llu\\n",\n'
            '        static_cast<unsigned long long>(sunKenseidenFrameCount));\n'
            '    std::fflush(stderr);\n'
            '}\n',
        ),
        (
            'void SmsConsole::RunFrame()\n{\n',
            'void SmsConsole::RunFrame()\n{\n'
            '    ++sunKenseidenFrameCount;\n',
        ),
    ]
    for old, new in replacements:
        text = replace_once(text, source, old, new)

    source.write_text(text, encoding="utf-8")
    print(f"Applied frame telemetry to {source}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    args = parser.parse_args()

    instrument_fm(args.source_root / "Core/SMS/SmsFmAudio.cpp")
    instrument_frames(args.source_root / "Core/SMS/SmsConsole.cpp")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
