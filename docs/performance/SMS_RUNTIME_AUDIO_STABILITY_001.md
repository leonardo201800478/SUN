> **BASELINE HISTÓRICA — 29/12/2026.** Este relatório registra estabilidade/underflow/chiado observados em uma versão anterior à integração final de sessão DSP/host pela PR #2244. Os sintomas continuam úteis como hipótese de regressão, mas não descrevem automaticamente o estado atual. Reexecutar no HEAD atual com configuração de áudio, dispositivo, taxa de amostragem, buffer, workload e logs reproduzíveis antes de declarar estabilidade ou defeito atual. O pipeline PSG/DSP/WASAPI integrado não elimina a necessidade dessa medição.

---

# SUN V2 — SMS runtime audio stability diagnostic

**Date:** 2026-12-29
**Status:** source audit and hypotheses; no audio correction is claimed
**Scope:** PSG digital capture, PCM conversion, WASAPI output queue and host consumption

## 1. Evidence classification

### FACT — current host output path

- The current **Windows x64** desktop output path uses **WASAPI** through `host-wasapi`; no CPAL callback is used on this path. Other platform backends are outside this finding.
- The emulation/session side produces PCM and submits it through a non-blocking sink interface.
- The Windows WASAPI render worker consumes a single-producer/single-consumer ring. If fewer frames are available than the device requests, it fills the remainder with silence and increments the underrun-frame counter.
- The desktop output configuration uses a 4,096-frame queue. At 48 kHz this represents approximately 85.3 ms of queued PCM capacity. Capacity alone does not prove that the producer sustains the required rate.
- Existing output statistics expose cumulative underrun and dropped/overflow frame counts and a point-in-time queue depth. They do not expose a complete underrun-event count, maximum consecutive underrun duration, or a recorded minimum queue depth.
- The PSG PCM pipeline retains resampler state across input blocks. Existing partitioning tests verify equivalent output for the tested one-block versus multi-block processing cases.
- The desktop software-modeled FIR currently uses 32 taps and 64 fractional phases, with a windowed-sinc/Blackman coefficient bank and a cutoff at 90% of output Nyquist.
- The integrated runtime benchmark's current DSP stage uses a synthetic 1:1 rate and one-tap FIR `[1.0]`. It does not measure the desktop 32-tap resampler's alias rejection or physical output quality.

### OBSERVATION — user-reported

The audio is audible and broadly resembles the expected PSG output, but frequent underruns and audible hiss/crackle have been reported. This observation has not been independently reproduced in CI or through a captured WASAPI loopback stream.

### HYPOTHESIS / INFERENCE — underruns

The 4,096-frame queue is not inherently too small. If the emulation producer takes longer than real time per frame, or submits frame-sized PCM bursts too far apart, the WASAPI worker can exhaust the queue. Increasing capacity could delay the first underrun but cannot correct a sustained producer-rate deficit. Current counters cannot distinguish a short isolated gap from repeated long starvation episodes.

### HYPOTHESIS / INFERENCE — hiss

The current 32-tap downsampling filter may provide weak rejection close to the output Nyquist frequency, allowing high-frequency PSG/noise energy to alias into the audible band. A coefficient-response calculation is not a captured-PCM measurement and does not prove that aliasing is the user's audible artifact. The cause remains unconfirmed until a deterministic spectral test and an output capture are available.

## 2. Required measurements

1. Record WASAPI render-event count, underrun-event count, frames requested, frames supplied, silence-filled frames, maximum consecutive underrun frames and minimum observed queue depth.
2. Record producer block size, accepted/dropped frames, submission duration and queue depth before/after each submit.
3. Separate runtime frame production time from audio DSP time and host submission time. Do not add nested inclusive spans.
4. Verify the actual negotiated endpoint sample rate and channel format.
5. Add deterministic resampler tests for passband response, stopband rejection, impulse continuity and block-partition equivalence at 44.1 kHz and 48 kHz.
6. Compare the original and improved filter using the same PSG digital input sequence. Do not add arbitrary gain reduction, noise suppression or DC filtering without evidence.
7. Capture physical/loopback PCM when the runtime is available on the local Windows audio device. CI synthetic output is not a substitute for listening validation.

## 3. Constraints retained

- CHRONOS remains the only authority for guest time. The host audio worker consumes already-produced PCM and never advances emulation.
- `Tone2NoiseClockPolicy::BlockUnresolved` remains the default. No unresolved PSG clock policy is changed by this diagnostic.
- No frame skipping, JIT, temporal shortcut, arbitrary volume reduction or unvalidated audio filter is authorized by this report.
- The current WASAPI implementation is not described as CPAL. A CPAL callback-specific diagnosis is not applicable until a CPAL backend is actually integrated.

## 4. Current disposition

- Underrun cause: **UNKNOWN** pending event-level queue telemetry and producer/consumer measurements.
- Hiss cause: **UNKNOWN**; inadequate anti-alias rejection is a testable hypothesis, not a confirmed user-audio diagnosis.
- No claim of stable physical audio output or zero underruns is made.
