#!/usr/bin/env python3
"""Capture native pre-resampler mono PSG PCM from pinned ares v148."""
from __future__ import annotations
import argparse, hashlib, importlib.util, json, math, os, shutil, signal, struct, subprocess, tempfile, time
from pathlib import Path

ARES_COMMIT="0aafd85789215e84e1e43415c07d4c88461b7899"
RATE_NUM=315_000_000
RATE_DEN=88*16
SAMPLES=65536
MAGIC=b"SUNPCM1\0"

def main() -> int:
    parser=argparse.ArgumentParser()
    parser.add_argument("--binary",required=True,type=Path)
    parser.add_argument("--working-dir",required=True,type=Path)
    parser.add_argument("--output-dir",required=True,type=Path)
    parser.add_argument("--expected-commit",default=ARES_COMMIT)
    parser.add_argument("--max-samples",type=int,default=SAMPLES)
    parser.add_argument("--rom-path",type=Path)
    parser.add_argument("--manifest-path",type=Path)
    args=parser.parse_args()
    binary=args.binary.resolve(); cwd=args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary,os.X_OK): raise SystemExit(f"missing ares binary: {binary}")
    if args.max_samples<1024: raise SystemExit("--max-samples must be >=1024")
    builder_path=Path(__file__).with_name("build_sms1_psg_diag.py")
    spec=importlib.util.spec_from_file_location("sms1_psg_diag",builder_path)
    if spec is None or spec.loader is None: raise RuntimeError("cannot import ROM builder")
    builder=importlib.util.module_from_spec(spec); spec.loader.exec_module(builder)
    if bool(args.rom_path) != bool(args.manifest_path): raise SystemExit("--rom-path and --manifest-path must be supplied together")
    if args.rom_path:
        rom=args.rom_path.read_bytes(); manifest=json.loads(args.manifest_path.read_text(encoding="utf-8")); builder.validate_artifacts(rom,manifest)
    else:
        rom,manifest=builder.build_scenario("tone-period",254); builder.validate_artifacts(rom,manifest)
    rom_hash=hashlib.sha256(rom).hexdigest()
    if manifest.get("sha256") != rom_hash: raise RuntimeError("ROM SHA-256 does not match manifest")
    scenario=manifest.get("scenario"); parameter=manifest.get("parameter")
    rom_stem=args.rom_path.stem if args.rom_path else f"{scenario}-{parameter}"
    args.output_dir.mkdir(parents=True,exist_ok=True)
    pcm_out=args.output_dir/f"ares-native-mono-{rom_stem}.pcm"
    trace_out=args.output_dir/f"ares-write-state-{rom_stem}.bin"
    with tempfile.TemporaryDirectory(prefix="sun-ares-psg-pcm-") as temp:
        root=Path(temp); home=root/"home"; home.mkdir()
        rom_path=root/"sms1-diagnostic.sms"; rom_path.write_bytes(rom)
        pcm=root/"ares-native.pcm"; trace=root/"ares-trace.bin"
        env=os.environ.copy(); env["HOME"]=str(home); env["QT_QPA_PLATFORM"]="xcb"
        env["SUN_PSG_TRACE_FILE"]=str(trace); env["SUN_PSG_TRACE_MAX_TICKS"]="1000000000"
        env["SUN_PSG_TRACE_CLOCKS"]="0"
        env["SUN_PSG_TRACE_MAX_WRITES"]=str(len(manifest.get("writes", [])))
        env["SUN_PSG_PCM_FILE"]=str(pcm); env["SUN_PSG_PCM_MAX_SAMPLES"]=str(args.max_samples)
        command=["xvfb-run","-a",str(binary),"--kiosk","--system","Master System","--no-file-prompt",
          "--setting","Video/Driver=None","--setting","Audio/Driver=None","--setting","Input/Driver=None",str(rom_path)]
        log=root/"ares.log"
        with log.open("w",encoding="utf-8") as output:
            proc=subprocess.Popen(command,cwd=cwd,env=env,stdout=output,stderr=subprocess.STDOUT,start_new_session=True)
            expected=len(MAGIC)+args.max_samples*8
            deadline=time.monotonic()+120
            while time.monotonic()<deadline:
                if pcm.is_file() and pcm.stat().st_size>=expected: break
                if proc.poll() is not None: break
                time.sleep(.05)
            complete=pcm.is_file() and pcm.stat().st_size==expected
            if proc.poll() is None:
                os.killpg(proc.pid,signal.SIGTERM)
                try: proc.wait(timeout=10)
                except subprocess.TimeoutExpired: os.killpg(proc.pid,signal.SIGKILL); proc.wait(timeout=5)
            exit_code=proc.returncode
        if not complete:
            tail=log.read_text(encoding="utf-8",errors="replace")[-8000:]
            raise RuntimeError(f"incomplete ares PCM: exists={pcm.exists()} size={pcm.stat().st_size if pcm.exists() else 0} expected={expected} exit={exit_code}\n{tail}")
        raw=pcm.read_bytes()
        if not raw.startswith(MAGIC) or len(raw)!=expected: raise RuntimeError("invalid ares PCM container")
        values=[sample[0] for sample in struct.iter_unpack("<d",raw[len(MAGIC):])]
        mean=sum(values)/len(values)
        centered=[sample-mean for sample in values]
        ac_rms=math.sqrt(sum(sample*sample for sample in centered)/len(centered))
        crossings=sum(1 for left,right in zip(centered,centered[1:]) if (left<0<=right) or (right<0<=left))
        transitions=sum(1 for left,right in zip(values,values[1:]) if abs(left-right)>1e-12)
        if not all(math.isfinite(sample) for sample in values):
            raise RuntimeError("ares PCM contains NaN or infinite samples")
        signal_classification = "ACTIVE" if ac_rms >= 1e-5 and transitions >= 100 else "SILENT_OR_CONSTANT"
        shutil.copy2(pcm,pcm_out)
        if trace.is_file(): shutil.copy2(trace,trace_out)
    if not trace_out.is_file():
        raise RuntimeError("ares write/post-write trace was not captured")
    trace_raw=trace_out.read_bytes()
    trace_record_size=37
    if len(trace_raw)<8 or trace_raw[:8]!=b"SUNPSG1\0" or (len(trace_raw)-8)%trace_record_size:
        raise RuntimeError("invalid ares SUNPSG1 trace container")
    trace_record_count=(len(trace_raw)-8)//trace_record_size
    expected_trace_records=2*len(manifest.get("writes", []))
    if trace_record_count!=expected_trace_records:
        raise RuntimeError(f"incomplete ares write/post-write trace: {trace_record_count} != {expected_trace_records} records")
    trace_meta={"format":"SUNPSG1","format_version":1,"path":str(trace_out),"bytes":len(trace_raw),
      "record_size_bytes":trace_record_size,"record_count":trace_record_count,
      "write_records":len(manifest.get("writes", [])),"post_write_state_records":len(manifest.get("writes", [])),
      "clock_records":0,"sha256":hashlib.sha256(trace_raw).hexdigest(),
      "record_scope":"PSG port writes and post-write digital state only; per-tick records disabled"}
    result={"status":"PASS","classification":"OBSERVATION","reference":{"name":"ares","revision":"v148","commit":args.expected_commit},
      "profile":"Master System NTSC-U; runtime model configured by ROM/system selection","rom":{"scenario":scenario,"parameter":parameter,"sha256":rom_hash,"manifest_sha256":hashlib.sha256(args.manifest_path.read_bytes()).hexdigest() if args.manifest_path else None},
      "capture":{"channel":"PSG mono mixer output before Node::Audio::Stream filters/resampler","sample_format":"IEEE-754 float64 little-endian (runner x86_64)",
        "sample_rate_hz_numerator":RATE_NUM,"sample_rate_hz_denominator":RATE_DEN,"sample_rate_hz":RATE_NUM/RATE_DEN,
        "samples":args.max_samples,"duration_seconds":args.max_samples*RATE_DEN/RATE_NUM,
        "pcm_sha256":hashlib.sha256(raw).hexdigest(),"path":str(pcm_out),"signal_quality":{"dc_removed_rms":ac_rms,"dc_removed_zero_crossings":crossings,"sample_transitions":transitions,"signal_classification":signal_classification,"all_samples_finite":True}},
      "digital_trace":trace_meta,
      "limitations":["Pre-resampler digital mixer output, not analog output.","Mixer combines all four PSG channels; this is not isolated Tone 0.","Host-endian float64 capture is valid for the pinned Linux x86_64 runner.","The runtime implementation is a comparison reference, not a hardware oracle."]}
    (args.output_dir/f"ares-native-mono-{rom_stem}.json").write_text(json.dumps(result,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    print(json.dumps(result,indent=2,sort_keys=True)); return 0

if __name__=="__main__": raise SystemExit(main())
