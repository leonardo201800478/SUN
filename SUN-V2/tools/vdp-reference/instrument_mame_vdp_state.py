#!/usr/bin/env python3
"""Add disposable state tracing to the pinned MAME SMS1 315-5124 source.

Trace rows describe MAME's software execution path, never a physical chip edge.
"""
from __future__ import annotations

import argparse
import subprocess
from pathlib import Path

MAME_COMMIT = "20d278a27f121c8ef0ca561622267775fa9cab9d"


def replace_once(path: Path, old: str, new: str) -> None:
    source = path.read_text(encoding="utf-8")
    count = source.count(old)
    if count != 1:
        raise RuntimeError(
            f"{path}: expected one exact source anchor, found {count}: {old[:120]!r}"
        )
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--expected-commit", default=MAME_COMMIT)
    args = parser.parse_args()
    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected MAME source commit: {head}")

    source = root / "src/devices/video/315_5124.cpp"
    replace_once(
        source,
        '#include "emu.h"\n',
        '#include "emu.h"\n#include <cstdio>\n#include <cstdlib>\n' + "namespace {\nvoid sunVdpTrace(\n    const char* event, unsigned frame, unsigned vpos, unsigned hpos,\n    unsigned address, unsigned mode, unsigned buffer, unsigned pendingControl,\n    unsigned value, unsigned extra)\n{\n    static std::FILE* file = []() -> std::FILE* {\n        const char* path = std::getenv(\"SUN_VDP_STATE_TRACE_FILE\");\n        if(!path || !*path) return nullptr;\n        auto* output = std::fopen(path, \"wb\");\n        if(!output) std::abort();\n        std::fputs(\n            \"event,frame,vpos,hpos,address,mode,buffer,pending_control,value,extra\\n\",\n            output);\n        return output;\n    }();\n    if(!file) return;\n    std::fprintf(file, \"%s,%u,%u,%u,%04X,%u,%02X,%u,%02X,%u\\n\",\n        event, frame, vpos, hpos, address, mode, buffer, pendingControl,\n        value, extra);\n    std::fflush(file);\n}\n} // namespace\n\n",
    )


    replace_once(
        source,
        "void sega315_5124_device::control_write(u8 data)\n{\n",
        """void sega315_5124_device::control_write(u8 data)
{
    sunVdpTrace("control_write.enter", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, data, 0);
""",
    )
    replace_once(
        source,
        "\t}\n}\n\n\nvoid sega315_5124_device::draw_leftmost_pixels_mode4",
        """\t}
    sunVdpTrace("control_write.exit", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, data, 0);
}


void sega315_5124_device::draw_leftmost_pixels_mode4""",
    )
    replace_once(
        source,
        "void sega315_5124_device::data_write(u8 data)\n{\n",
        """void sega315_5124_device::data_write(u8 data)
{
    sunVdpTrace("data_write.enter", screen().frame_number(), screen().vpos(),
        screen().hpos(), m_addr, m_addrmode, m_buffer, m_pending_control_write,
        data, 0);
""",
    )
    replace_once(
        source,
        "\twrite_memory(data);\n\tm_addr += 1;\n}\n\n\nvoid sega315_5124_device::load_vram_addr",
        """\twrite_memory(data);
    sunVdpTrace("data_write.memory_return", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, data, 0);
\tm_addr += 1;
    sunVdpTrace("data_write.address_incremented", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, data, 0);
}


void sega315_5124_device::load_vram_addr""",
    )
    replace_once(
        source,
        "void sega315_5124_device::write_memory(u8 data)\n{\n",
        """void sega315_5124_device::write_memory(u8 data)
{
    sunVdpTrace("write_memory.enter", screen().frame_number(), screen().vpos(),
        screen().hpos(), m_addr, m_addrmode, m_buffer, m_pending_control_write,
        data, 0);
""",
    )
    replace_once(
        source,
        "\t\tthis->space().write_byte(m_addr & 0x3fff, data);\n\t\tbreak;\n\n\tcase 0x03:\n\t\tcram_write(data);\n\t\tbreak;",
        """\t\tthis->space().write_byte(m_addr & 0x3fff, data);
        sunVdpTrace("memory.vram.applied", screen().frame_number(),
            screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
            m_pending_control_write, data, 0);
\t\tbreak;

\tcase 0x03:
\t\tcram_write(data);
        sunVdpTrace("memory.cram.applied", screen().frame_number(),
            screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
            m_pending_control_write, data, 0);
\t\tbreak;""",
    )
    replace_once(
        source,
        "\tm_buffer = data;\n}\n\n\nvoid sega315_5313_mode4_device::write_memory",
        """\tm_buffer = data;
    sunVdpTrace("write_memory.buffer_loaded", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, data, 0);
}


void sega315_5313_mode4_device::write_memory""",
    )
    replace_once(
        source,
        "u8 sega315_5124_device::data_read()\n{\n",
        """u8 sega315_5124_device::data_read()
{
    sunVdpTrace("data_read.enter", screen().frame_number(), screen().vpos(),
        screen().hpos(), m_addr, m_addrmode, m_buffer, m_pending_control_write,
        0, 0);
""",
    )
    replace_once(
        source,
        "\t}\n\treturn temp;\n}\n\n\nvoid sega315_5124_device::check_pending_flags",
        """\t}
    sunVdpTrace("data_read.exit", screen().frame_number(), screen().vpos(),
        screen().hpos(), m_addr, m_addrmode, m_buffer, m_pending_control_write,
        temp, 0);
\treturn temp;
}


void sega315_5124_device::check_pending_flags""",
    )
    replace_once(
        source,
        "u8 sega315_5124_device::control_read()\n{\n\tcheck_pending_flags();\n\tconst u8 result = m_status;\n",
        """u8 sega315_5124_device::control_read()
{
\tcheck_pending_flags();
\tconst u8 result = m_status;
    sunVdpTrace("status_read.sampled", screen().frame_number(),
        screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
        m_pending_control_write, result, m_status);
""",
    )
    replace_once(
        source,
        "\t\tm_status = u8(~(STATUS_VINT | STATUS_SPROVR | STATUS_SPRCOL));\n\n\t\tif (m_n_int_state == 0)",
        """\t\tm_status = u8(~(STATUS_VINT | STATUS_SPROVR | STATUS_SPRCOL));
        sunVdpTrace("status_read.cleared", screen().frame_number(),
            screen().vpos(), screen().hpos(), m_addr, m_addrmode, m_buffer,
            m_pending_control_write, result, m_status);

\t\tif (m_n_int_state == 0)""",
    )

    print("PASS: MAME pinned-source VDP state trace instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
