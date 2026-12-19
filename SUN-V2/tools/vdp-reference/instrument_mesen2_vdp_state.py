#!/usr/bin/env python3
"""Apply disposable, exact-revision VDP state tracing to pinned Mesen2 SMS source.

The trace is an emulator-internal OBSERVATION. It is not a physical 315-5124 edge.
"""
from __future__ import annotations

import argparse
import subprocess
from pathlib import Path

MESEN2_COMMIT = "b9fa69ddc6d0a331fb103fdb5eef6904305703c2"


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
    parser.add_argument("--expected-commit", default=MESEN2_COMMIT)
    args = parser.parse_args()
    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected Mesen2 source commit: {head}")

    source = root / "Core/SMS/SmsVdp.cpp"
    replace_once(
        source,
        '#include "pch.h"\n',
        '#include "pch.h"\n#include <cstdio>\n#include <cstdlib>\n',
    )

    helper = r'''namespace {
void sunVdpTrace(
    const char* event, unsigned cycle, unsigned scanline, unsigned address,
    unsigned code, unsigned buffer, unsigned pending, unsigned readPending,
    unsigned port, unsigned value, unsigned extra)
{
    static std::FILE* file = []() -> std::FILE* {
        const char* path = std::getenv("SUN_VDP_STATE_TRACE_FILE");
        if(!path || !*path) return nullptr;
        auto* output = std::fopen(path, "wb");
        if(!output) std::abort();
        std::fputs(
            "event,cycle,scanline,address,code,buffer,pending,read_pending,port,value,extra\n",
            output);
        return output;
    }();
    if(!file) return;
    std::fprintf(file, "%s,%u,%u,%04X,%u,%02X,%u,%u,%02X,%02X,%u\n",
        event, cycle, scanline, address, code, buffer, pending, readPending,
        port, value, extra);
    std::fflush(file);
}
} // namespace

'''
    replace_once(
        source,
        "void SmsVdp::Init(Emulator* emu, SmsConsole* console, SmsCpu* cpu, SmsControlManager* controlManager, SmsMemoryManager* memoryManager)\n",
        helper
        + "void SmsVdp::Init(Emulator* emu, SmsConsole* console, SmsCpu* cpu, SmsControlManager* controlManager, SmsMemoryManager* memoryManager)\n",
    )

    replace_once(
        source,
        "void SmsVdp::WritePort(uint8_t port, uint8_t value)\n{\n",
        """void SmsVdp::WritePort(uint8_t port, uint8_t value)
{
    sunVdpTrace("io_write.enter", _state.Cycle, _state.Scanline,
        _state.AddressReg, _state.CodeReg, _state.VramBuffer,
        static_cast<unsigned>(_writePending), _readPending, port, value, 0);
""",
    )
    replace_once(
        source,
        "\t\t\t_writePending = SmsVdpWriteType::Palette;\n\t\t\t}\n\t\t} else {\n\t\t\t//VRAM write\n\t\t\t_writePending = SmsVdpWriteType::Vram;\n\t\t}\n\t}\n}\n",
        """\t\t\t_writePending = SmsVdpWriteType::Palette;
\t\t\t}
\t\t} else {
\t\t\t//VRAM write
\t\t\t_writePending = SmsVdpWriteType::Vram;
\t\t}
        sunVdpTrace("io_write.queued", _state.Cycle, _state.Scanline,
            _state.AddressReg, _state.CodeReg, _state.VramBuffer,
            static_cast<unsigned>(_writePending), _readPending, port, value, 0);
\t}
    sunVdpTrace("io_write.exit", _state.Cycle, _state.Scanline,
        _state.AddressReg, _state.CodeReg, _state.VramBuffer,
        static_cast<unsigned>(_writePending), _readPending, port, value, 0);
}
""",
    )

    replace_once(
        source,
        "void SmsVdp::ProcessVramAccess()\n{\n",
        """void SmsVdp::ProcessVramAccess()
{
    const bool sunTracePending =
        _writePending != SmsVdpWriteType::None || _readPending;
    if(sunTracePending) {
        sunVdpTrace("vram_slot.enter", _state.Cycle, _state.Scanline,
            _state.AddressReg, _state.CodeReg, _state.VramBuffer,
            static_cast<unsigned>(_writePending), _readPending, 0, 0, 0);
    }
""",
    )
    replace_once(
        source,
        "\t} else if(_readPending) {\n\t\t_readPending = false;\n\t\t_state.VramBuffer = _videoRam[_state.AddressReg];\n\t\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;\n\t}\n}\n\nvoid SmsVdp::ProcessVramWrite()",
        """\t} else if(_readPending) {
\t\t_readPending = false;
\t\t_state.VramBuffer = _videoRam[_state.AddressReg];
\t\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;
\t}
    if(sunTracePending) {
        sunVdpTrace("vram_slot.exit", _state.Cycle, _state.Scanline,
            _state.AddressReg, _state.CodeReg, _state.VramBuffer,
            static_cast<unsigned>(_writePending), _readPending, 0, 0, 0);
    }
}

void SmsVdp::ProcessVramWrite()""",
    )
    replace_once(
        source,
        "void SmsVdp::ProcessVramWrite()\n{\n",
        """void SmsVdp::ProcessVramWrite()
{
    sunVdpTrace("write.apply.enter", _state.Cycle, _state.Scanline,
        _state.AddressReg, _state.CodeReg, _state.VramBuffer,
        static_cast<unsigned>(_writePending), _readPending, 0, 0, 0);
""",
    )
    replace_once(
        source,
        "\t}\n\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;\n\t_writePending = SmsVdpWriteType::None;\n}\n\nint SmsVdp::GetVisiblePixelIndex()",
        """\t}
    sunVdpTrace("write.memory_applied", _state.Cycle, _state.Scanline,
        _state.AddressReg, _state.CodeReg, _state.VramBuffer,
        static_cast<unsigned>(_writePending), _readPending, 0, 0, 0);
\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;
\t_writePending = SmsVdpWriteType::None;
    sunVdpTrace("write.apply.exit", _state.Cycle, _state.Scanline,
        _state.AddressReg, _state.CodeReg, _state.VramBuffer,
        static_cast<unsigned>(_writePending), _readPending, 0, 0, 0);
}

int SmsVdp::GetVisiblePixelIndex()""",
    )

    replace_once(
        source,
        "\t\tcase 0x80: {\n\t\t\t//Data Port\n",
        """\t\tcase 0x80: {
            sunVdpTrace("data_read.enter", _state.Cycle, _state.Scanline,
                _state.AddressReg, _state.CodeReg, _state.VramBuffer,
                static_cast<unsigned>(_writePending), _readPending, port, 0, 0);
\t\t\t//Data Port
""",
    )
    replace_once(
        source,
        "\t\t\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;\n\t\t\treturn value;\n\t\t}\n\n\t\tcase 0x81: {",
        """\t\t\t_state.AddressReg = (_state.AddressReg + 1) & 0x3FFF;
            sunVdpTrace("data_read.exit", _state.Cycle, _state.Scanline,
                _state.AddressReg, _state.CodeReg, _state.VramBuffer,
                static_cast<unsigned>(_writePending), _readPending, port, value, 0);
\t\t\treturn value;
\t\t}

\t\tcase 0x81: {""",
    )
    replace_once(
        source,
        "\t\tcase 0x81: {\n\t\t\t//Control Port\n",
        """\t\tcase 0x81: {
            sunVdpTrace("status_read.enter", _state.Cycle, _state.Scanline,
                _state.AddressReg, _state.CodeReg, _state.VramBuffer,
                static_cast<unsigned>(_writePending), _readPending, port, 0, 0);
\t\t\t//Control Port
""",
    )
    replace_once(
        source,
        "\t\t\t_state.SpriteOverflowIndex = 0;\n\t\t\tUpdateIrqState();\n\t\t\treturn value;\n",
        """\t\t\t_state.SpriteOverflowIndex = 0;
            sunVdpTrace("status_read.cleared", _state.Cycle, _state.Scanline,
                _state.AddressReg, _state.CodeReg, _state.VramBuffer,
                static_cast<unsigned>(_writePending), _readPending, port, value, 0);
\t\t\tUpdateIrqState();
\t\t\treturn value;
""",
    )

    print("PASS: Mesen2 pinned-source VDP state trace instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
