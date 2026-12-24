# SMS runtime audio-session composition

**Status:** implemented host-independent PSG capture-to-PCM session API; desktop factory exposed; runtime gameplay session remains admission-gated.

## Dependency graph

```text
sun-sms-runtime ─────┐
                     ├──> sun-sms-audio-session ──PcmSink trait──> sun-sms-audio-host ──> sun-host-wasapi
sun-sms-audio-dsp ───┘                                                        ^
                                                                              |
apps/desktop ───────────────────── factory / lifecycle / telemetry ──────────┘
```

- `sun-sms-runtime` owns machine state and CHRONOS execution; it does not depend on DSP or host output.
- `sun-sms-audio-session` owns capture storage, the PSG-to-PCM pipeline, continuation policy and per-unit telemetry. It has no Windows or GUI dependency.
- `sun-sms-audio-host` implements the injected sink with the negotiated WASAPI endpoint.
- `sun-host-wasapi` remains a platform-specific endpoint worker and does not know about the SMS runtime.
- `apps/desktop` exposes a construction factory and owns session lifecycle only. It must not construct a session until the SMS runtime has independently passed admission.

## Execution and exactly-once policy

1. The session calls `SmsRuntime::run_sms_until_with_psg_capture` with its preallocated capture slice.
2. Every returned `samples_written` prefix is treated as committed machine output.
3. If the capture slice fills, the session drains that prefix through the DSP and resumes with the remaining T-state budget. The same caller-supplied CHRONOS constraints are reused; no time is synthesized.
4. If the runtime returns `SmsPsgCaptureRunError`, its committed prefix is drained before the original machine error is propagated.
5. DSP conversion is transactional. If conversion fails, the prefix remains pending and `retry_pending_audio` can retry it without advancing the runtime.
6. After successful DSP conversion, the capture prefix is consumed exactly once. A sink error or partial queue acceptance is recorded as dropped PCM; the DSP state is not rewound and the prefix is never replayed.

Capture-buffer exhaustion and host SPSC queue exhaustion are different conditions. The former causes drain/resume. The latter is non-blocking and affects only PCM delivery. Neither changes CHRONOS time.

## Units and telemetry

| Counter | Unit | Meaning |
|---|---|---|
| `psg_samples_captured` | PSG digital samples | Committed /16 capture events produced by the runtime |
| `psg_samples_consumed` | PSG digital samples | Samples committed through the DSP pipeline |
| `pcm_frames_produced` | Mono PCM frames | Frames emitted by the resampler/optional stage |
| `pcm_frames_delivered` | PCM frames | Frames accepted into the host queue |
| `pcm_frames_dropped` | PCM frames | Queue overflow or host submission failure |
| `underrun_frames` | PCM frames | Host worker silence-fill count |
| `queued_frames` | PCM frames | Current host SPSC occupancy |
| `rendered_frames` | PCM frames | Frames rendered by the endpoint worker |

Host volume and mute are applied only in `WasapiPcmSink`; they do not modify PSG state or DSP phase. Host statistics are read-only observations and never feed back into CHRONOS.

## Explicit configuration

The caller supplies:
- exact rational PSG capture source rate;
- complete FIR coefficient bank;
- explicit `PsgOutputTransfer` (including the optional Ares v148 source-level preset);
- optional analog conditioning, only when explicitly selected;
- bounded capture and PCM capacities.

The WASAPI sink supplies the actual negotiated output sample rate. Capture timestamps are checked for strict monotonicity but are not converted into a rate or used for host pacing.

No source-rate, FIR, analog, gain or board-voltage default is invented. Final PCM equivalence with Ares v148 and physical SMS output calibration remain UNKNOWN.

## Desktop lifecycle

`apps/desktop/src/audio_output.rs` exposes `create_sms_audio_session`. A future admitted SMS session owner calls it after constructing the runtime with the explicit session contract. The current desktop has no admitted executable SMS session; therefore no audio worker is opened and the GUI continues to report audio unavailable. This preserves boot, mapper and I/O admission gates.

## Tests

The crate's fake-sink tests cover:
- capture buffer full, drain and resume;
- non-blocking host queue drops while runtime time advances;
- equality of PCM sequences under continuous and partitioned execution;
- underrun telemetry;
- deterministic sink shutdown.

No physical audio device is required in CI. Benchmarking remains suspended.
