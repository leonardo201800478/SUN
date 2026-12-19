#!/usr/bin/env python3
"""Run original SMS1 VDP readback fixtures on pinned Gearsystem via its MCP stdio API."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import queue
import re
import subprocess
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

GEARSYSTEM_COMMIT = "7191b4357f31cc113c3a898c6880e65e04ce9cd8"
GEARSYSTEM_VERSION = "3.9.28"
SCENARIOS = (
    "vram-back-to-back-readback",
    "write-status-write-readback",
    "one-byte-control-read-address",
    "one-byte-control-write-address",
    "write-then-read",
)


def load_builder():
    path = Path(__file__).with_name("build_sms1_vdp_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_vdp_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import SMS1 VDP diagnostic builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class McpStdio:
    def __init__(self, binary: Path, isolated_home: Path):
        env = os.environ.copy()
        env["HOME"] = str(isolated_home)
        env["XDG_CONFIG_HOME"] = str(isolated_home / ".config")
        self.process = subprocess.Popen(
            [str(binary), "--headless", "--mcp-stdio"],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
        )
        self.lines: queue.Queue[str | None] = queue.Queue()
        self.stderr_tail: list[str] = []
        threading.Thread(target=self._read_stdout, daemon=True).start()
        threading.Thread(target=self._read_stderr, daemon=True).start()
        self.next_id = 1
        self._request("initialize", {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "sun-vdp-reference-runner", "version": "1.0"},
        })
        self._notify("notifications/initialized")
        self.tools = self._request("tools/list", {}).get("tools", [])
        self.tool_map = {item["name"]: item for item in self.tools}

    def _read_stdout(self):
        assert self.process.stdout is not None
        for line in self.process.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def _read_stderr(self):
        assert self.process.stderr is not None
        for line in self.process.stderr:
            self.stderr_tail.append(line.rstrip())
            if len(self.stderr_tail) > 80:
                del self.stderr_tail[:20]

    def _notify(self, method: str, params: dict[str, Any] | None = None):
        assert self.process.stdin is not None
        message: dict[str, Any] = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            message["params"] = params
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()

    def _request(self, method: str, params: dict[str, Any]):
        request_id = self.next_id
        self.next_id += 1
        assert self.process.stdin is not None
        message = {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}
        self.process.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.process.stdin.flush()
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            try:
                line = self.lines.get(timeout=max(0.1, deadline - time.monotonic()))
            except queue.Empty:
                break
            if line is None:
                break
            try:
                response = json.loads(line)
            except json.JSONDecodeError:
                continue
            if response.get("id") != request_id:
                continue
            if "error" in response:
                raise RuntimeError(f"MCP {method} error: {response['error']}")
            return response.get("result", {})
        raise TimeoutError(
            f"Gearsystem MCP request timed out: {method}; stderr tail: {' | '.join(self.stderr_tail[-12:])}"
        )

    def call(self, name: str, arguments: dict[str, Any] | None = None):
        if name not in self.tool_map:
            raise RuntimeError(f"Gearsystem MCP tool is missing: {name}")
        return self._request("tools/call", {"name": name, "arguments": arguments or {}})

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)


def unpack_result(result: dict[str, Any]) -> Any:
    if "structuredContent" in result:
        return result["structuredContent"]
    blocks = result.get("content", [])
    texts = [block.get("text", "") for block in blocks if block.get("type") == "text"]
    if not texts:
        return result
    joined = "\n".join(texts)
    try:
        return json.loads(joined)
    except json.JSONDecodeError:
        return {"text": joined}


def tool_schema(client: McpStdio, name: str) -> dict[str, Any]:
    return client.tool_map[name].get("inputSchema", {"type": "object", "properties": {}, "required": []})


def pick_property(schema: dict[str, Any], candidates: tuple[str, ...]) -> str | None:
    properties = schema.get("properties", {})
    for candidate in candidates:
        if candidate in properties:
            return candidate
    return None


def read_values_from_result(value: Any, expected_count: int) -> list[int]:
    if isinstance(value, dict):
        for key in ("bytes", "data", "values", "memory", "hex", "contents", "result"):
            if key in value:
                try:
                    return read_values_from_result(value[key], expected_count)
                except (ValueError, TypeError):
                    pass
        if "text" in value:
            return read_values_from_result(value["text"], expected_count)
    if isinstance(value, list):
        if len(value) == expected_count and all(isinstance(item, int) for item in value):
            return [item & 0xFF for item in value]
        for item in value:
            if isinstance(item, dict):
                for key in ("value", "byte", "data"):
                    if key in item and isinstance(item[key], int):
                        break
        flattened = []
        for item in value:
            if isinstance(item, int):
                flattened.append(item & 0xFF)
            elif isinstance(item, dict):
                byte_value = item.get("value", item.get("byte"))
                if isinstance(byte_value, int):
                    flattened.append(byte_value & 0xFF)
            elif isinstance(item, str):
                flattened.extend(int(token, 16) for token in re.findall(r"(?i)(?<![0-9a-f])[0-9a-f]{2}(?![0-9a-f])", item))
        if len(flattened) >= expected_count:
            return flattened[-expected_count:]
    if isinstance(value, str):
        tokens = re.findall(r"(?i)(?<![0-9a-f])[0-9a-f]{2}(?![0-9a-f])", value)
        if len(tokens) >= expected_count:
            return [int(token, 16) for token in tokens[-expected_count:]]
    raise ValueError(f"cannot decode {expected_count} bytes from Gearsystem read_memory result: {value!r}")


def invoke_load_media(client: McpStdio, rom_path: Path):
    schema = tool_schema(client, "load_media")
    properties = schema.get("properties", {})
    path_key = pick_property(schema, ("path", "file_path", "rom_path", "media_path", "filename"))
    if path_key is None:
        required_strings = [
            key for key in schema.get("required", [])
            if properties.get(key, {}).get("type") == "string"
        ]
        if len(required_strings) != 1:
            raise RuntimeError(f"cannot identify load_media path argument: {schema}")
        path_key = required_strings[0]
    args: dict[str, Any] = {path_key: str(rom_path)}
    if "stop_at_start" in properties:
        args["stop_at_start"] = True
    return unpack_result(client.call("load_media", args))


def start_trace(client: McpStdio):
    if "set_trace_log" not in client.tool_map:
        return None
    schema = tool_schema(client, "set_trace_log")
    props = schema.get("properties", {})
    args: dict[str, Any] = {}
    for key, value in (
        ("action", "start"),
        ("enabled", True),
        ("output", "memory"),
        ("memory_size", "2M"),
        ("filters", ["io.control", "io.counters", "vdp.registers", "vdp.status", "vdp.data", "vdp.state"]),
    ):
        if key in props:
            args[key] = value
    if not args:
        return None
    try:
        return unpack_result(client.call("set_trace_log", args))
    except Exception:
        return None


def capture_trace(client: McpStdio):
    if "get_trace_log" not in client.tool_map:
        return None
    schema = tool_schema(client, "get_trace_log")
    props = schema.get("properties", {})
    args = {}
    if "start" in props:
        args["start"] = -1000
    if "count" in props:
        args["count"] = 1000
    try:
        return unpack_result(client.call("get_trace_log", args))
    except Exception as exc:
        return {"capture_error": str(exc)}


def find_system_ram_area(client: McpStdio) -> tuple[int, Any]:
    if "list_memory_areas" not in client.tool_map:
        raise RuntimeError("Gearsystem MCP does not expose list_memory_areas")
    raw = unpack_result(client.call("list_memory_areas", {}))

    def walk(value: Any, fallback_index: int | None = None):
        if isinstance(value, dict):
            label = str(value.get("name", value.get("label", value.get("description", "")))).lower()
            normalized = label.replace("vram", "").replace("cram", "")
            if "ram" in normalized or "system memory" in normalized:
                for key in ("id", "index", "area"):
                    if isinstance(value.get(key), int):
                        return value[key]
                if fallback_index is not None:
                    return fallback_index
            for key, child in value.items():
                result = walk(child, fallback_index)
                if result is not None:
                    return result
        elif isinstance(value, list):
            for index, item in enumerate(value):
                result = walk(item, index)
                if result is not None:
                    return result
        elif isinstance(value, str):
            normalized = value.lower().replace("vram", "").replace("cram", "")
            if "ram" in normalized and fallback_index is not None:
                return fallback_index
            match = re.search(r"(?im)^\\s*(\\d+)\\s*[:.)-]\\s*([^\\n]*ram[^\\n]*)", value)
            if match:
                return int(match.group(1))
            reverse_match = re.search(r"(?im)^[^\\n]*ram[^\\n]*[:=]\\s*(\\d+)", value)
            if reverse_match:
                return int(reverse_match.group(1))
        return None

    area_id = walk(raw)
    if area_id is None:
        raise RuntimeError(f"cannot identify Gearsystem ROM/RAM memory area from list_memory_areas: {raw!r}")
    client.memory_area_catalog = raw
    client.system_ram_area_id = area_id
    return area_id, raw


def read_memory(client: McpStdio, addresses: list[int]) -> list[int]:
    if "read_memory" not in client.tool_map:
        raise RuntimeError("Gearsystem MCP does not expose read_memory")
    schema = tool_schema(client, "read_memory")
    props = schema.get("properties", {})
    # The ROM stores IN results at Z80 $C000.. in system WRAM. Gearsystem's
    # read_memory API uses the physical 0-based WRAM offset, not the Z80 address.
    offsets = [address - 0xC000 for address in addresses]
    if any(offset < 0 or offset >= 0x2000 for offset in offsets):
        raise ValueError(f"fixture readback address is outside the SMS WRAM window: {addresses}")
    start = min(offsets)
    length = max(offsets) - start + 1
    args: dict[str, Any] = {}
    address_key = pick_property(schema, ("address", "start_address", "start", "offset"))
    length_key = pick_property(schema, ("length", "size", "count", "bytes", "byte_count"))
    if address_key:
        args[address_key] = start
    if length_key:
        args[length_key] = length
    area_key = pick_property(schema, ("area", "memory_area", "region", "memory"))
    memory_areas = None
    if area_key:
        area_schema = props[area_key]
        if area_schema.get("type") == "integer":
            args[area_key], memory_areas = find_system_ram_area(client)
        else:
            choices = area_schema.get("enum", [])
            preferred = ("rom_ram", "ram", "system_ram")
            selected = next((item for name in preferred for item in choices if str(item).lower() == name), None)
            if selected is None:
                selected = next((item for item in choices if "ram" in str(item).lower()), None)
            args[area_key] = selected or "rom_ram"
    if address_key and props[address_key].get("type") == "string":
        args[address_key] = f"{start:04X}"
    bank_key = pick_property(schema, ("bank", "rom_bank"))
    if bank_key:
        args[bank_key] = 0
    format_key = pick_property(schema, ("format", "display_format"))
    if format_key and "hex" in props[format_key].get("enum", ["hex"]):
        args[format_key] = "hex"
    required = schema.get("required", [])
    missing = [key for key in required if key not in args]
    if missing:
        raise RuntimeError(f"unsupported required read_memory arguments {missing}; schema={schema}")
    raw = unpack_result(client.call("read_memory", args))
    all_values = read_values_from_result(raw, length)
    return [all_values[offset - start] for offset in offsets]


def run_once(binary: Path, output_dir: Path, builder, scenario: str, run_index: int) -> dict[str, Any]:
    rom, manifest = builder.build_scenario(scenario)
    builder.validate_artifacts(rom, manifest)
    rom_sha = hashlib.sha256(rom).hexdigest()
    read_events = [event for event in manifest["events"] if event["kind"] == "IN"]
    addresses = [int(event["store_address"]) for event in read_events]
    scenario_dir = output_dir / scenario / f"run-{run_index}"
    scenario_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="sun-gearsystem-vdp-") as temp:
        temp_path = Path(temp)
        rom_path = temp_path / f"{scenario}.sms"
        rom_path.write_bytes(rom)
        client = McpStdio(binary, temp_path)
        try:
            media = invoke_load_media(client, rom_path)
            trace_start = start_trace(client)
            step = unpack_result(client.call("debug_step_frame", {"frames": 2, "mode": "sync"}))
            values = read_memory(client, addresses) if addresses else []
            trace = capture_trace(client)
            media_info = unpack_result(client.call("get_media_info", {})) if "get_media_info" in client.tool_map else media
            vdp_status = unpack_result(client.call("get_vdp_status", {})) if "get_vdp_status" in client.tool_map else None
            trace_lines = trace.get("lines", []) if isinstance(trace, dict) else trace if isinstance(trace, list) else []
            trace_count = (
                int(trace.get("count", len(trace_lines)))
                if isinstance(trace, dict)
                else len(trace_lines)
            )
            trace_available = bool(trace_count > 0 and not (
                isinstance(trace, dict) and trace.get("capture_error")
            ))
            result = {
                "status": "CAPTURED",
                "classification": "OBSERVATION — Gearsystem software-visible readback",
                "reference": {
                    "name": "Gearsystem",
                    "version": GEARSYSTEM_VERSION,
                    "commit": GEARSYSTEM_COMMIT,
                    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                },
                "fixture_profile": manifest["profile"],
                "reference_profile": "Gearsystem SMS media mode; exact physical VDP part identity is not established by this emulator result",
                "scenario": scenario,
                "rom_sha256": rom_sha,
                "manifest_events": manifest["events"],
                "read_values_all": values,
                "expected_readback_stages": manifest["expected_readback_stages"],
                "expected_readback": manifest["expected_readback"],
                "observed_readback": [
                    values[{event["stage"]: index for index, event in enumerate(read_events)}[stage]]
                    for stage in manifest["expected_readback_stages"]
                ] if manifest["expected_readback_stages"] else [],
                "state_trace_structure_reproducible": trace_available,
                "trace_entry_count": trace_count,
                "trace_capture": {
                    "start": trace_start,
                    "result": trace,
                },
                "media_info": media_info,
                "vdp_status_after_fixture": vdp_status,
                "memory_area_catalog": getattr(client, "memory_area_catalog", None),
                "system_ram_area_id": getattr(client, "system_ram_area_id", None),
                "runner": {"step_result": step},
            }
        finally:
            client.close()

    result_path = scenario_dir / "gearsystem-vdp.json"
    result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return result


def run_scenario(binary: Path, output_dir: Path, builder, scenario: str) -> dict[str, Any]:
    runs = [run_once(binary, output_dir, builder, scenario, index) for index in range(1, 4)]
    baseline = runs[0]
    if not baseline["state_trace_structure_reproducible"]:
        raise RuntimeError(f"{scenario}: Gearsystem native VDP trace returned no entries")
    for index, current in enumerate(runs[1:], start=2):
        if current["rom_sha256"] != baseline["rom_sha256"]:
            raise RuntimeError(f"{scenario}: ROM SHA changed on cold start {index}")
        if current["read_values_all"] != baseline["read_values_all"]:
            raise RuntimeError(f"{scenario}: Gearsystem readback changed on cold start {index}")
        if current["trace_entry_count"] != baseline["trace_entry_count"]:
            raise RuntimeError(f"{scenario}: Gearsystem trace structure changed on cold start {index}")
        if current["reference"] != baseline["reference"]:
            raise RuntimeError(f"{scenario}: Gearsystem binary identity changed on cold start {index}")
    summary = {
        **baseline,
        "status": "PASS",
        "cold_start_runs": len(runs),
        "runs": runs,
    }
    result_path = output_dir / scenario / "gearsystem-vdp.json"
    result_path.parent.mkdir(parents=True, exist_ok=True)
    result_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2, sort_keys=True))
    return summary


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing Gearsystem executable: {binary}")
    builder = load_builder()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for scenario in SCENARIOS:
        run_scenario(binary, args.output_dir, builder, scenario)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
