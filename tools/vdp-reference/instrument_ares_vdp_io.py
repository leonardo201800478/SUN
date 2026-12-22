#!/usr/bin/env python3
"""Add disposable VDP I/O read/write tracing to pinned ares v148 SMS source."""
from __future__ import annotations

import argparse
import subprocess
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"{path}: expected one exact source anchor, found {count}: {old[:100]!r}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    args = parser.parse_args()
    root = args.source_root.resolve()
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != args.expected_commit:
        raise SystemExit(f"Unexpected ares source commit: {head}")

    cpu_cpp = root / "ares/ms/cpu/cpu.cpp"
    replace_once(
        cpu_cpp,
        "#include <ms/ms.hpp>\n",
        "#include <ms/ms.hpp>\n#include <cstdio>\n#include <cstdlib>\n",
    )

    memory = root / "ares/ms/cpu/memory.cpp"
    helper = """namespace {
auto sunVdpTrace(char kind, n16 address, n8 data) -> void {
  static std::FILE* file = []() -> std::FILE* {
    const char* path = std::getenv("SUN_VDP_IO_TRACE_FILE");
    if(!path || !*path) return nullptr;
    auto* output = std::fopen(path, "wb");
    if(!output) std::abort();
    std::fputs("kind,address,value\\n", output);
    return output;
  }();
  if(!file) return;
  std::fprintf(file, "%c,%04X,%02X\\n", kind,
    static_cast<unsigned>(address), static_cast<unsigned>(data));
  std::fflush(file);
}
}  // namespace

"""
    replace_once(
        memory,
        "auto CPU::mdr() const -> n8 {\n",
        helper + "auto CPU::mdr() const -> n8 {\n",
    )
    replace_once(
        memory,
        "  debugger.in(address, data);\n  return data;\n",
        """  if((address & 0xc1) == 0x80 || (address & 0xc1) == 0x81) {
    sunVdpTrace('R', address, data);
  }
  debugger.in(address, data);
  return data;
""",
    )
    replace_once(
        memory,
        "  debugger.out(address, data);\n  return;\n",
        """  if((address & 0xc1) == 0x80 || (address & 0xc1) == 0x81) {
    sunVdpTrace('W', address, data);
  }
  debugger.out(address, data);
  return;
""",
    )
    print("PASS: ares v148 exact-anchor VDP I/O trace instrumentation")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
