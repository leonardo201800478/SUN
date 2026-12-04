#!/usr/bin/env python3
"""Apply disposable, observability-only instrumentation to pinned Gearsystem source."""

from __future__ import annotations

import argparse
from pathlib import Path


def replace_once(path: Path, old: str, new: str) -> None:
    """Replace one exact source fragment and fail closed if the pin has drifted."""
    source = path.read_text(encoding="utf-8")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected one instrumentation anchor, found {count}")
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main() -> None:
    """Expose private noise timing fields and the pre-mutation write boundary."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    root = parser.parse_args().source_root.resolve()

    replace_once(
        root / "src/audio/Sms_Apu.h",
        "\tunsigned noise_shifter;\n\tunsigned noise_feedback;",
        "\tunsigned noise_shifter;\n"
        "\tint noise_delay;\n"
        "\tint noise_period_ticks;\n"
        "\tint apu_last_time;\n"
        "\tint pre_mutation_noise_delay;\n"
        "\tint pre_mutation_noise_period_ticks;\n"
        "\tunsigned pre_mutation_noise_shifter;\n"
        "\tint pre_mutation_apu_last_time;\n"
        "\tunsigned noise_feedback;",
    )
    replace_once(
        root / "src/audio/Sms_Apu.h",
        "\tSms_Noise   noise;\n\tunsigned    noise_feedback;",
        "\tSms_Noise   noise;\n"
        "\tint debug_pre_mutation_noise_delay;\n"
        "\tint debug_pre_mutation_noise_period_ticks;\n"
        "\tunsigned debug_pre_mutation_noise_shifter;\n"
        "\tint debug_pre_mutation_apu_last_time;\n"
        "\tunsigned    noise_feedback;",
    )
    replace_once(
        root / "src/audio/Sms_Apu.cpp",
        "\tdebug_enabled = false;\n\tti_chip_mode = false;",
        "\tdebug_enabled = false;\n"
        "\tdebug_pre_mutation_noise_delay = 0;\n"
        "\tdebug_pre_mutation_noise_period_ticks = 0;\n"
        "\tdebug_pre_mutation_noise_shifter = 0;\n"
        "\tdebug_pre_mutation_apu_last_time = 0;\n"
        "\tti_chip_mode = false;",
    )
    replace_once(
        root / "src/audio/Sms_Apu.cpp",
        "\tstate.noise_shifter = noise.shifter;\n\tstate.noise_feedback = noise.feedback;",
        "\tstate.noise_shifter = noise.shifter;\n"
        "\tstate.noise_delay = noise.delay;\n"
        "\tstate.noise_period_ticks = noise.period ? (*noise.period * 2) : 0;\n"
        "\tstate.apu_last_time = last_time;\n"
        "\tstate.pre_mutation_noise_delay = debug_pre_mutation_noise_delay;\n"
        "\tstate.pre_mutation_noise_period_ticks = debug_pre_mutation_noise_period_ticks;\n"
        "\tstate.pre_mutation_noise_shifter = debug_pre_mutation_noise_shifter;\n"
        "\tstate.pre_mutation_apu_last_time = debug_pre_mutation_apu_last_time;\n"
        "\tstate.noise_feedback = noise.feedback;",
    )
    replace_once(
        root / "src/audio/Sms_Apu.cpp",
        "\trun_until( time );\n\t\n\tif ( data & 0x80 )",
        "\trun_until( time );\n"
        "\tdebug_pre_mutation_noise_delay = noise.delay;\n"
        "\tdebug_pre_mutation_noise_period_ticks = noise.period ? (*noise.period * 2) : 0;\n"
        "\tdebug_pre_mutation_noise_shifter = noise.shifter;\n"
        "\tdebug_pre_mutation_apu_last_time = last_time;\n"
        "\t\n\tif ( data & 0x80 )",
    )
    replace_once(
        root / "platforms/shared/desktop/mcp/mcp_debug_adapter.cpp",
        '            channel["noise_shifter"] = psg_state.noise_shifter;\n\n'
        "            if (psg_state.noise_rate < 3)",
        '            channel["noise_shifter"] = psg_state.noise_shifter;\n'
        '            channel["noise_delay"] = psg_state.noise_delay;\n'
        '            channel["noise_period_ticks"] = psg_state.noise_period_ticks;\n'
        '            channel["apu_last_time"] = psg_state.apu_last_time;\n'
        '            channel["pre_mutation_noise_delay"] = psg_state.pre_mutation_noise_delay;\n'
        '            channel["pre_mutation_noise_period_ticks"] = psg_state.pre_mutation_noise_period_ticks;\n'
        '            channel["pre_mutation_noise_shifter"] = psg_state.pre_mutation_noise_shifter;\n'
        '            channel["pre_mutation_apu_last_time"] = psg_state.pre_mutation_apu_last_time;\n\n'
        "            if (psg_state.noise_rate < 3)",
    )
    print("PASS: instrumented noise timing and exact pre-mutation write boundary")


if __name__ == "__main__":
    main()
