#!/usr/bin/env python3
"""Run a controlled Gearsystem Tone-2 noise-delay offset sweep.

This is a disposable runtime probe. It compares same-period and doubled-period
Tone-2 rewrites at identical elapsed CPU T-state offsets.
"""
from __future__ import annotations

import argparse
import json
import os
import tempfile
from pathlib import Path
from typing import Any

from gearsystem_mcp_smoke import (
    McpProcess,
    PROTOCOL_VERSION,
    require_success,
    set_breakpoint,
    tool_payload,
    wait_for_breakpoint,
)

PREFIX = bytes([
    0x3E, 0xC0, 0xD3, 0x7F,  # Tone 2 latch + low nibble 0
    0x3E, 0x04, 0xD3, 0x7F,  # Tone 2 period = 64
    0x3E, 0xF0, 0xD3, 0x7F,  # noise channel volume = 0 (maximum)
    0x3E, 0xE3, 0xD3, 0x7F,  # periodic noise, rate 3 (Tone 2)
])
SUFFIX_PREFIX = bytes([0x3E, 0xC0, 0xD3, 0x7F])  # rewrite Tone 2 latch


def exact_gap(cycles: int) -> bytes:
    """Encode an exact 4T/7T gap using NOP and LD A,0 instructions."""
    if cycles < 18:
        raise ValueError("gap must be at least 18 T-states")
    reachable = [False] * (cycles + 1)
    reachable[0] = True
    for total in range(1, cycles + 1):
        reachable[total] = (
            (total >= 4 and reachable[total - 4])
            or (total >= 7 and reachable[total - 7])
        )
    if not reachable[cycles]:
        raise ValueError(f"gap {cycles} is not representable")
    result = bytearray()
    remaining = cycles
    while remaining:
        if remaining >= 4 and reachable[remaining - 4]:
            result.append(0x00)  # NOP, 4T
            remaining -= 4
        else:
            result.extend((0x3E, 0x00))  # LD A,0, 7T
            remaining -= 7
    return bytes(result)


def make_rom(gap: int, high_period_byte: int, destination: Path) -> tuple[int, int]:
    """Write a minimal ROM and return rewrite and post-write breakpoint PCs."""
    if high_period_byte not in (0x04, 0x08):
        raise ValueError("high period byte must be 0x04 (control) or 0x08 (doubled)")
    padding = exact_gap(gap)
    rewrite_pc = len(PREFIX) + len(padding)
    code = PREFIX + padding + SUFFIX_PREFIX + bytes([0x3E, high_period_byte, 0xD3, 0x7F, 0x18, 0xFE])
    if len(code) >= 0x4000:
        raise ValueError("test program exceeds first 16 KiB ROM bank")
    image = bytearray(0x8000)
    image[:len(code)] = code
    destination.write_bytes(image)
    return rewrite_pc, rewrite_pc + 8


def get_noise_state(client: McpProcess) -> dict[str, int]:
    result = tool_payload(client, "get_psg_status")
    channels = result.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"unexpected PSG status: {result}")
    noise = channels[3]
    fields = ("noise_delay", "noise_period_ticks", "noise_shifter", "apu_last_time", "pre_mutation_noise_delay", "pre_mutation_noise_period_ticks", "pre_mutation_noise_shifter", "pre_mutation_apu_last_time")
    missing = [field for field in fields if field not in noise]
    if missing:
        raise RuntimeError(f"instrumentation fields missing {missing}: {noise}")
    return {field: int(noise[field]) for field in fields}


def run_variant(
    client: McpProcess,
    temp_dir: str,
    gap: int,
    variant: str,
    high_period_byte: int,
) -> dict[str, int]:
    rom_path = Path(temp_dir) / f"tone2_gap_{gap}_{variant}.sms"
    rewrite_pc, post_write_pc = make_rom(gap, high_period_byte, rom_path)
    loaded = tool_payload(
        client, "load_media",
        {"file_path": str(rom_path), "stop_at_start": True},
    )
    if loaded.get("success") is not True:
        raise RuntimeError(f"ROM load failed for {rom_path.name}: {loaded}")

    tool_payload(client, "debug_pause")
    before = f"{rewrite_pc:04X}"
    after = f"{post_write_pc:04X}"
    set_breakpoint(client, before)
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, before)
    before_state = get_noise_state(client)
    tool_payload(client, "remove_breakpoint", {"address": before, "memory_area": "rom_ram"})

    after_latch_pc = f"{rewrite_pc + 4:04X}"
    set_breakpoint(client, after_latch_pc)
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, after_latch_pc)
    after_latch_state = get_noise_state(client)
    tool_payload(client, "remove_breakpoint", {"address": after_latch_pc, "memory_area": "rom_ram"})

    set_breakpoint(client, after)
    tool_payload(client, "debug_continue")
    wait_for_breakpoint(client, after)
    after_period_write_state = get_noise_state(client)
    tool_payload(client, "remove_breakpoint", {"address": after, "memory_area": "rom_ram"})
    return {
        "before_rewrite": before_state,
        "after_latch": after_latch_state,
        "after_period_write": after_period_write_state,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument(
        "--offsets",
        default="18,19,20,31,32,33,64,127,128,255,256,511,512,1024,2048,2065",
        help="comma-separated exact T-state gaps (default: representative sample)",
    )
    parser.add_argument(
        "--full-sweep",
        action="store_true",
        help="test every exact gap from 18 through 2065 T-states",
    )
    parser.add_argument(
        "--repeats",
        type=int,
        default=1,
        help="repeat every control/period-doubled pair from a fresh ROM load",
    )
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"Gearsystem binary is missing or not executable: {binary}")
    if args.repeats < 1:
        raise SystemExit("--repeats must be at least 1")
    offsets = (
        list(range(18, 2066))
        if args.full_sweep
        else [int(value.strip()) for value in args.offsets.split(",") if value.strip()]
    )
    if not offsets or len(offsets) != len(set(offsets)):
        raise SystemExit("offset list must be non-empty and contain no duplicates")
    for offset in offsets:
        exact_gap(offset)

    client = McpProcess(binary)
    try:
        initialized = require_success(
            client.request(
                "initialize",
                {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": {"name": "sun-gearsystem-gear003-sweep", "version": "1.0.0"},
                },
            ),
            "initialize",
        )
        server = initialized.get("serverInfo", {})
        if server.get("name") != "gearsystem-mcp-server" or not str(
            server.get("version", "")
        ).startswith("7babc53"):
            raise RuntimeError(f"unexpected instrumented Gearsystem identity: {server}")
        client.notify("notifications/initialized")
        tools = require_success(client.request("tools/list"), "tools/list").get("tools", [])
        names = {item.get("name") for item in tools if isinstance(item, dict)}
        required = {
            "load_media", "debug_pause", "debug_continue", "debug_get_status",
            "get_psg_status", "set_breakpoint", "remove_breakpoint",
        }
        missing = required - names
        if missing:
            raise RuntimeError(f"required MCP tools missing: {sorted(missing)}")

        results: list[dict[str, Any]] = []
        min_delay: int | None = None
        max_delay: int | None = None
        nonzero_remainder_pairs = 0
        zero_remainder_pairs = 0
        lfsr_states: set[int] = set()
        with tempfile.TemporaryDirectory(prefix="sun-gear003-sweep-") as temp_dir:
            for repeat_index in range(args.repeats):
                for gap in offsets:
                    control = run_variant(client, temp_dir, gap, f"control_r{repeat_index}", 0x04)
                    doubled = run_variant(client, temp_dir, gap, f"doubled_r{repeat_index}", 0x08)
                    control_final = control["after_period_write"]
                    doubled_final = doubled["after_period_write"]
                    checks = {
                        "control_period_ticks_2048": control_final["noise_period_ticks"] == 2048,
                        "doubled_period_ticks_4096": doubled_final["noise_period_ticks"] == 4096,
                        "same_pre_mutation_delay": control_final["pre_mutation_noise_delay"] == doubled_final["pre_mutation_noise_delay"],
                        "same_pre_mutation_period": control_final["pre_mutation_noise_period_ticks"] == doubled_final["pre_mutation_noise_period_ticks"] == 2048,
                        "same_pre_mutation_lfsr": control_final["pre_mutation_noise_shifter"] == doubled_final["pre_mutation_noise_shifter"],
                        "same_pre_mutation_timestamp": control_final["pre_mutation_apu_last_time"] == doubled_final["pre_mutation_apu_last_time"],
                        "same_post_mutation_lfsr": control_final["noise_shifter"] == doubled_final["noise_shifter"],
                        "same_post_mutation_timestamp": control_final["apu_last_time"] == doubled_final["apu_last_time"],
                    }
                    # A zero remainder is a valid equal-state observation, but it
                    # does not discriminate carry from reload. Track it separately.
                    remainder_discriminating = control_final["pre_mutation_noise_delay"] > 0
                    status = "PASS" if all(checks.values()) else "FAIL"
                    result = {
                        "repeat": repeat_index + 1,
                        "offset_tstates": gap,
                        "status": status,
                        "remainder_discriminating": remainder_discriminating,
                        "checks": checks,
                        "control": control,
                        "period_doubled": doubled,
                    }
                    results.append(result)
                    if status != "PASS":
                        print(json.dumps(result, sort_keys=True))
                        raise RuntimeError(f"GEAR-003 offset {gap}, repeat {repeat_index + 1} failed")
                    delay = control_final["pre_mutation_noise_delay"]
                    if delay > 0:
                        nonzero_remainder_pairs += 1
                    else:
                        zero_remainder_pairs += 1
                    min_delay = delay if min_delay is None else min(min_delay, delay)
                    max_delay = delay if max_delay is None else max(max_delay, delay)
                    lfsr_states.add(control_final["noise_shifter"])
                    completed_in_repeat = len(results) - repeat_index * len(offsets)
                    if completed_in_repeat % 64 == 0:
                        print(json.dumps({
                            "repeat": repeat_index + 1,
                            "status": "IN_PROGRESS",
                            "offsets_completed": completed_in_repeat,
                            "offsets_total": len(offsets),
                            "pairs_completed_total": len(results),
                            "pairs_expected_total": len(offsets) * args.repeats,
                            "last_offset_tstates": gap,
                        }, sort_keys=True), flush=True)
                print(json.dumps({
                    "repeat": repeat_index + 1,
                    "status": "PASS",
                    "offsets_completed": len(offsets),
                }, sort_keys=True), flush=True)

        expected_pairs = len(offsets) * args.repeats
        if len(results) != expected_pairs:
            raise RuntimeError(f"coverage mismatch: {len(results)} != {expected_pairs}")
        if args.full_sweep and len(offsets) != 2048:
            raise RuntimeError(f"full-sweep coverage mismatch: expected 2048 offsets, got {len(offsets)}")

        print(json.dumps({
            "status": "PASS",
            "case": "GEAR-003 full offset sweep" if args.full_sweep else "GEAR-003 representative offset sweep",
            "gear_system_commit": "7babc530c30b5bfd06f300a899e44074f8cadcbc",
            "offset_count": len(offsets),
            "repeat_count": args.repeats,
            "pair_count": len(results),
            "offset_range": [offsets[0], offsets[-1]],
            "delay_range": {"min": min_delay, "max": max_delay},
            "remainder_classification": {
                "nonzero_discriminating_pairs": nonzero_remainder_pairs,
                "zero_nondiscriminating_pairs": zero_remainder_pairs,
            },
            "observed_lfsr_states": sorted(lfsr_states),
            "interpretation": (
                "For every tested exact gap and fresh-load repeat, the instrumented Gearsystem runtime "
                "compared the noise delay, effective period, LFSR, and APU timestamp immediately "
                "after run_until(time) and before the Tone-2 data mutation. Post-mutation delay is "
                "reported but is not compared literally because the selected period has changed. "
                "Zero pre-mutation remainders are equality checks but do not discriminate carry "
                "from reload; the summary reports them separately. This is implementation-"
                "specific evidence for the tested offsets, not a physical hardware verdict."
            ),
        }, indent=2, sort_keys=True))
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    raise SystemExit(main())
