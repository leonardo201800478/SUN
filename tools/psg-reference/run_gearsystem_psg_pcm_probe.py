#!/usr/bin/env python3
"""Capture isolated Tone 0 PCM from pinned Gearsystem's disposable debug buffer."""
from __future__ import annotations
import argparse, hashlib, importlib.util, json, math, os, select, struct, subprocess, sys, tempfile, time
from pathlib import Path
from typing import Any

PROTOCOL_VERSION = "2025-11-25"
GEARSYSTEM_COMMIT = "7babc530c30b5bfd06f300a899e44074f8cadcbc"
RATE = 110000
FRAMES = 18
MAGIC = b"SUNPCM1\0"

class McpProcess:
    def __init__(self, binary: Path) -> None:
        self.stderr_file = tempfile.TemporaryFile(mode="w+t")
        env = os.environ.copy()
        env.setdefault("SDL_AUDIODRIVER", "dummy")
        env.setdefault("SDL_VIDEODRIVER", "dummy")
        self.process = subprocess.Popen([str(binary), "--headless", "--mcp-stdio", "--portable"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr_file,
            text=True, bufsize=1, env=env)
        self.next_id = 1
    def close(self) -> None:
        if self.process.poll() is None:
            self.process.terminate()
            try: self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill(); self.process.wait(timeout=5)
        self.stderr_file.close()
    def request(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        ident = self.next_id; self.next_id += 1
        msg = {"jsonrpc":"2.0","id":ident,"method":method}
        if params is not None: msg["params"] = params
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps(msg,separators=(",",":"))+"\n"); self.process.stdin.flush()
        assert self.process.stdout is not None
        deadline = time.monotonic()+60
        while time.monotonic()<deadline:
            if self.process.poll() is not None: raise RuntimeError(f"Gearsystem exited: {self.process.returncode}")
            ready,_,_=select.select([self.process.stdout],[],[],max(0,deadline-time.monotonic()))
            if not ready: break
            line=self.process.stdout.readline()
            if not line: continue
            try: response=json.loads(line)
            except json.JSONDecodeError: continue
            if response.get("id")==ident: return response
        raise TimeoutError(f"timeout waiting MCP response {ident}")
    def notify(self, method: str) -> None:
        assert self.process.stdin is not None
        self.process.stdin.write(json.dumps({"jsonrpc":"2.0","method":method})+"\n"); self.process.stdin.flush()
    def tool(self, name: str, args: dict[str, Any] | None = None) -> dict[str, Any]:
        response=self.request("tools/call",{"name":name,"arguments":args or {}})
        if "error" in response: raise RuntimeError(f"{name}: {response['error']}")
        result=response.get("result",{})
        if result.get("isError"): raise RuntimeError(f"{name}: {result}")
        content=result.get("content",[])
        if not content or not isinstance(content[0].get("text"),str): raise RuntimeError(f"{name}: missing JSON text")
        payload=json.loads(content[0]["text"])
        if not isinstance(payload,dict) or "error" in payload: raise RuntimeError(f"{name}: {payload}")
        return payload

def main() -> int:
    parser=argparse.ArgumentParser()
    parser.add_argument("--binary",required=True,type=Path)
    parser.add_argument("--output-dir",required=True,type=Path)
    parser.add_argument("--frames",type=int,default=FRAMES)
    parser.add_argument("--expected-commit",default=GEARSYSTEM_COMMIT)
    parser.add_argument("--max-samples",type=int,default=32000)
    parser.add_argument("--rom-path",type=Path)
    parser.add_argument("--manifest-path",type=Path)
    args=parser.parse_args()
    if not 1<=args.frames<=1000: raise SystemExit("--frames must be 1..1000")
    binary=args.binary.resolve()
    if not binary.is_file() or not os.access(binary,os.X_OK): raise SystemExit(f"missing executable: {binary}")
    builder_path=Path(__file__).with_name("build_sms1_psg_diag.py")
    spec=importlib.util.spec_from_file_location("sms1_psg_diag",builder_path)
    if spec is None or spec.loader is None: raise RuntimeError("cannot import diagnostic ROM builder")
    builder=importlib.util.module_from_spec(spec); spec.loader.exec_module(builder)
    if bool(args.rom_path) != bool(args.manifest_path): raise SystemExit("--rom-path and --manifest-path must be supplied together")
    if args.rom_path:
        rom=args.rom_path.read_bytes(); manifest=json.loads(args.manifest_path.read_text(encoding="utf-8")); builder.validate_artifacts(rom,manifest)
    else:
        rom,manifest=builder.build_scenario("tone-period",254); builder.validate_artifacts(rom,manifest)
    rom_hash=hashlib.sha256(rom).hexdigest()
    if manifest.get("sha256") != rom_hash: raise RuntimeError("ROM SHA-256 does not match manifest")
    scenario=manifest.get("scenario"); parameter=manifest.get("parameter")
    channel=min(int(parameter)//2,3) if scenario=="register-data-sweep" else 0
    channel_name=("tone0","tone1","tone2","noise")[channel]
    rom_stem=args.rom_path.stem if args.rom_path else f"{scenario}-{parameter}"
    if not 1024 <= args.max_samples <= 1_000_000: raise SystemExit("--max-samples must be in 1024..1000000")
    args.output_dir.mkdir(parents=True,exist_ok=True)
    pcm_path=args.output_dir/f"gearsystem-{channel_name}-{rom_stem}.pcm"
    config_text="[General]\nVersion=10\n\n[Emulator]\nSystem=1\nZone=2\nRegion=1\nSMSBootrom=false\nSMSBootromPath=\n"
    (binary.parent/"config.ini").write_text(config_text,encoding="utf-8")
    os.environ["SUN_PSG_PCM_FILE"]=str(pcm_path)
    os.environ["SUN_PSG_PCM_MAX_SAMPLES"]=str(args.max_samples)
    os.environ["SUN_PSG_PCM_CHANNEL"]=str(channel)
    client=McpProcess(binary)
    try:
        initialized=client.request("initialize",{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{"name":"sun-psg-pcm-capture","version":"1.0.0"}})
        if "error" in initialized: raise RuntimeError(initialized["error"])
        info=initialized.get("result",{}).get("serverInfo",{})
        if info.get("name")!="gearsystem-mcp-server" or info.get("version") not in ("3.9.27",f"{args.expected_commit[:7]}-dirty"): raise RuntimeError(f"unexpected server: {info}")
        client.notify("notifications/initialized")
        listed=client.request("tools/list")
        names={x.get("name") for x in listed.get("result",{}).get("tools",[]) if isinstance(x,dict)}
        required={"load_media","debug_step_frame","get_media_info"}
        if not required.issubset(names): raise RuntimeError(f"missing tools: {sorted(required-names)}")
        with tempfile.TemporaryDirectory(prefix="sun-gearsystem-tone0-") as temp:
            rom_path=Path(temp)/"sms1-diagnostic.sms"; rom_path.write_bytes(rom)
            loaded=client.tool("load_media",{"file_path":str(rom_path),"stop_at_start":True})
            if loaded.get("success") is not True: raise RuntimeError(f"load_media failed: {loaded}")
            media=client.tool("get_media_info")
            if media.get("ready") is not True or media.get("is_game_gear") or media.get("is_sg1000") or media.get("is_pal"):
                raise RuntimeError(f"unexpected runtime profile: {media}")
            stepped=client.tool("debug_step_frame",{"frames":args.frames,"mode":"sync"})
            if int(stepped.get("frames_executed",args.frames)) != args.frames:
                raise RuntimeError(f"incomplete frame stepping: {stepped}")
        if not pcm_path.is_file(): raise RuntimeError("instrumentation did not create PCM output")
        raw=pcm_path.read_bytes()
        if not raw.startswith(MAGIC) or (len(raw)-len(MAGIC))%2: raise RuntimeError("invalid Gearsystem PCM container")
        count=(len(raw)-len(MAGIC))//2
        if count!=args.max_samples: raise RuntimeError(f"incomplete bounded PCM capture: {count} != {args.max_samples} samples")
        values=[sample[0] for sample in struct.iter_unpack("<h",raw[len(MAGIC):])]
        mean=sum(values)/count
        centered=[sample-mean for sample in values]
        ac_rms=math.sqrt(sum(sample*sample for sample in centered)/count)
        crossings=sum(1 for left,right in zip(centered,centered[1:]) if (left<0<=right) or (right<0<=left))
        transitions=sum(1 for left,right in zip(values,values[1:]) if left!=right)
        if ac_rms<1e-5 or transitions<100:
            raise RuntimeError(f"{channel_name} PCM is not demonstrably active: dc_removed_rms={ac_rms}, transitions={transitions}")
        result={"status":"PASS","classification":"OBSERVATION","reference":{"name":"Gearsystem","version":"3.9.27","commit":args.expected_commit},
          "profile":"SMS NTSC Export; SMS1 ASIC identity not exposed by runtime","rom":{"scenario":scenario,"parameter":parameter,"sha256":rom_hash,"manifest_sha256":hashlib.sha256(args.manifest_path.read_bytes()).hexdigest() if args.manifest_path else None},
          "capture":{"channel":f"{channel_name} isolated debug buffer","channel_index":channel,"sample_format":"signed int16 little-endian","sample_rate_hz":RATE,
            "samples":count,"duration_seconds":count/RATE,"frames_stepped":args.frames,"pcm_sha256":hashlib.sha256(raw).hexdigest(),"signal_quality":{"dc_removed_rms":ac_rms,"dc_removed_zero_crossings":crossings,"sample_transitions":transitions},
            "path":str(pcm_path)},"limitations":["Blip-buffer debug stream, not analog output.","The selected PSG channel is isolated from the normal stereo mixer.","The diagnostic sample rate is research-only and does not change normal output.","This runtime does not identify SMS1 versus SMS2 silicon."]}
        (args.output_dir/f"gearsystem-{rom_stem}.json").write_text(json.dumps(result,indent=2,sort_keys=True)+"\n",encoding="utf-8")
        print(json.dumps(result,indent=2,sort_keys=True)); return 0
    finally: client.close()

if __name__=="__main__": raise SystemExit(main())
