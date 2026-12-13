#!/usr/bin/env python3
"""Apply disposable, observability-only instrumentation to pinned Gearsystem source."""

from __future__ import annotations

import argparse
from pathlib import Path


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
    audio = root / "src/Audio.cpp"
    replace_once(
        audio,
        '#include "Cartridge.h"\n',
        '#include "Cartridge.h"\n#include <cstdio>\n#include <cstdlib>\n',
    )
    replace_once(
        audio,
        """    m_bYM2413CartridgeNotSupported = (m_pCartridge->GetFeatures() & GS_DB_FEATURE_DISABLE_YM2413);
    if (m_pApu->is_debug_enabled())
    {
        long clock = m_bPAL ? (m_pCartridge->IsSG1000() ? GS_MASTER_CLOCK_PAL_SG1000 : GS_MASTER_CLOCK_PAL) : GS_MASTER_CLOCK_NTSC;
        m_pApu->init_debug_buffers(m_iSampleRate, clock);
    }""",
        """    m_bYM2413CartridgeNotSupported = (m_pCartridge->GetFeatures() & GS_DB_FEATURE_DISABLE_YM2413);
    {
        const long clock = m_bPAL ? (m_pCartridge->IsSG1000() ? GS_MASTER_CLOCK_PAL_SG1000 : GS_MASTER_CLOCK_PAL) : GS_MASTER_CLOCK_NTSC;
        // Disposable research-only Tone 0 capture at the ares native PSG rate.
        m_pApu->init_debug_buffers(110000, clock);
    }""",
    )
    replace_once(
        audio,
        """        for (int i = 0; i < 4; i++)
            m_pApu->read_debug_samples(m_pDebugChannelBuffer[i], i, GS_AUDIO_BUFFER_SIZE, &m_iDebugChannelSamples[i]);
    }""",
        """        for (int i = 0; i < 4; i++)
            m_pApu->read_debug_samples(m_pDebugChannelBuffer[i], i, GS_AUDIO_BUFFER_SIZE, &m_iDebugChannelSamples[i]);
        // Dump only the isolated Tone 0 debug stream; never alter the normal mixer.
        static std::FILE* pcm = nullptr;
        static bool initialized = false;
        static unsigned long long total_samples = 0;
        static unsigned long long max_samples = 2000000;
        if (!initialized)
        {
            initialized = true;
            if (const char* path = std::getenv("SUN_PSG_PCM_FILE"))
            {
                pcm = std::fopen(path, "wb");
                if (!pcm) std::abort();
                const char magic[8] = {'S','U','N','P','C','M','1','\\0'};
                if (std::fwrite(magic, sizeof(magic), 1, pcm) != 1) std::abort();
                if (const char* limit = std::getenv("SUN_PSG_PCM_MAX_SAMPLES"))
                {
                    const auto parsed = std::strtoull(limit, nullptr, 10);
                    if (parsed) max_samples = parsed;
                }
            }
        }
        static int pcm_channel = 0;
        if (const char* channel = std::getenv("SUN_PSG_PCM_CHANNEL"))
        {
            const int parsed = std::atoi(channel);
            if (parsed >= 0 && parsed <= 3) pcm_channel = parsed;
        }
        if (pcm && m_iDebugChannelSamples[pcm_channel] > 0)
        {
            const int count = m_iDebugChannelSamples[pcm_channel];
            const int remaining = static_cast<int>(max_samples - total_samples);
            const int written = count < remaining ? count : remaining;
            if (written > 0 && std::fwrite(m_pDebugChannelBuffer[pcm_channel], sizeof(blip_sample_t), written, pcm) != static_cast<size_t>(written)) std::abort();
            total_samples += static_cast<unsigned long long>(written);
            if (total_samples >= max_samples)
            {
                std::fflush(pcm);
                std::fclose(pcm);
                pcm = nullptr;
            }
        }
    }""",
    )
    print("PASS: instrumented noise timing and isolated Tone 0 PCM capture")


if __name__ == "__main__":
    main()
