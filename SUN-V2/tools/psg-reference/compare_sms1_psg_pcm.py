#!/usr/bin/env python3
"""Validate and summarize the independent ares/Gearsystem PCM captures."""
from __future__ import annotations
import argparse, hashlib, json, math, statistics, struct
from pathlib import Path

MAGIC=b"SUNPCM1\0"

def load(path: Path, kind: str) -> list[float]:
    raw=path.read_bytes()
    if not raw.startswith(MAGIC): raise ValueError(f"{path}: invalid PCM magic")
    payload=raw[len(MAGIC):]
    if kind=="f64":
        if len(payload)%8: raise ValueError("ares float64 payload is truncated")
        values=[x[0] for x in struct.iter_unpack("<d",payload)]
    else:
        if len(payload)%2: raise ValueError("Gearsystem int16 payload is truncated")
        values=[x[0]/32768.0 for x in struct.iter_unpack("<h",payload)]
    if not values or not all(math.isfinite(x) for x in values): raise ValueError(f"{path}: empty/non-finite PCM")
    return values

def metrics(values: list[float]) -> dict[str,float|int]:
    mean=statistics.fmean(values)
    centered=[x-mean for x in values]
    peak=max(abs(x) for x in values)
    rms=math.sqrt(sum(x*x for x in values)/len(values))
    ac_peak=max(abs(x) for x in centered)
    ac_rms=math.sqrt(sum(x*x for x in centered)/len(centered))
    crossings=sum(1 for a,b in zip(centered,centered[1:]) if (a<0<=b) or (b<0<=a))\n    transitions=sum(1 for a,b in zip(values,values[1:]) if abs(a-b)>1e-12)
    return {"samples":len(values),"peak":peak,"rms":rms,"mean":mean,
      "dc_removed_peak":ac_peak,"dc_removed_rms":ac_rms,"dc_removed_zero_crossings":crossings,"sample_transitions":transitions}
def main() -> int:
    p=argparse.ArgumentParser()
    p.add_argument("--ares-pcm",required=True,type=Path); p.add_argument("--gearsystem-pcm",required=True,type=Path)
    p.add_argument("--output",required=True,type=Path); p.add_argument("--ares-metadata",required=True,type=Path); p.add_argument("--gearsystem-metadata",required=True,type=Path)
    a=p.parse_args()
    av=load(a.ares_pcm,"f64"); gv=load(a.gearsystem_pcm,"i16")
    am=json.loads(a.ares_metadata.read_text(encoding="utf-8")); gm=json.loads(a.gearsystem_metadata.read_text(encoding="utf-8"))
    if am.get("status")!="PASS" or gm.get("status")!="PASS": raise ValueError("both capture metadata files must report PASS")
    if am.get("rom",{}).get("sha256")!=gm.get("rom",{}).get("sha256"): raise ValueError("ares and Gearsystem ROM SHA-256 values differ")
    if am.get("rom",{}).get("scenario")!=gm.get("rom",{}).get("scenario"): raise ValueError("ares and Gearsystem stimuli differ")
    ametrics=metrics(av); gmetrics=metrics(gv)
    if ametrics["sample_transitions"]<100 or gmetrics["sample_transitions"]<100:
        raise ValueError("one or both PCM captures do not contain a sustained changing signal")
    # No waveform equality or phase claim: pipelines differ and ares is a 4-channel mono mix.
    result={"status":"PASS","classification":"OBSERVATION","stimulus":{"scenario":am["rom"]["scenario"],"sha256":am["rom"]["sha256"]},"comparison_policy":"independent metrics only; no sample-wise equality or physical-hardware verdict",
      "ares":{"sample_rate_hz":315_000_000/(88*16),"pcm_sha256":hashlib.sha256(a.ares_pcm.read_bytes()).hexdigest(),**ametrics},
      "gearsystem":{"sample_rate_hz":110000,"pcm_sha256":hashlib.sha256(a.gearsystem_pcm.read_bytes()).hexdigest(),**gmetrics},
      "limitations":["Different capture topology: ares mono four-channel mix versus Gearsystem isolated Tone 0.","Different signal processing: ares native mixer output versus Gearsystem Blip debug buffer.","Zero-crossing and sample-transition metrics are descriptive only and are not validated pitch estimators for arbitrary waveforms.","No PCM equivalence or silicon behavior is inferred."]}
    a.output.parent.mkdir(parents=True,exist_ok=True); a.output.write_text(json.dumps(result,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    print(json.dumps(result,indent=2,sort_keys=True)); return 0

if __name__=="__main__": raise SystemExit(main())
