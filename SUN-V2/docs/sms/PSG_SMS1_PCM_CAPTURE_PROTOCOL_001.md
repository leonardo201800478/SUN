# PSG SMS1 PCM Capture Protocol 001

Status: research implementation / not hardware evidence
Scope: disposable instrumentation of pinned ares v148 and Gearsystem 3.9.27 builds.
Profile target: SMS NTSC-U diagnostic ROM. Runtime profile checks remain authoritative for each runner.

## Pinned implementations

- ares v148: `0aafd85789215e84e1e43415c07d4c88461b7899`
- Gearsystem 3.9.27: `7babc530c30b5bfd06f300a899e44074f8cadcbc`

Neither implementation is treated as a physical hardware oracle.

### Rejected volume-data stimulus observation

A prior shared `volume-data` ROM produced different channel states in the pinned source implementations. In Gearsystem, `Sms_Apu::write_data` applies the incoming low nibble to the selected oscillator volume whenever the current latch selects a volume register. In ares v148, `SN76489::write` changes volume in the latch-byte branch; a following data byte with the volume latch selected does not change the volume field. This is a source-level implementation observation only. It does not establish which behavior matches physical SMS1 silicon. Consequently, this fixture is excluded from the common PCM waveform comparison and retained only as a separate discriminating test candidate.

## Stimulus

Both probes build the same SUN-authored `tone-period` diagnostic ROM with parameter 254 through `build_sms1_psg_diag.py`. The fixture sets Tone 0 period to 254, enables Tone 0 at maximum volume, mutes the other channels, and then leaves the tone running for the capture window. Period 254 avoids the Gearsystem audio path suppression for periods at or below 128 and yields a sustained, resolvable tone in both references. ROM bytes and SHA-256 are emitted in the capture metadata.

## Capture paths

### ares

The disposable patch records `output / 4.0` in `ares/ms/psg/psg.cpp` after the Master System mono mix is formed and before `Node::Audio::Stream::frame` applies the stream's filters and resampler.

- Format: 8-byte `SUNPCM1\0` magic followed by little-endian IEEE-754 binary64 samples.
- Nominal sample frequency: `(315,000,000 / 88) / 16` Hz.
- Default capture: 65,536 samples (~0.293 s).
- This is the four-channel mono mixer output, not an isolated oscillator buffer.

### Gearsystem

The disposable patch initializes the existing per-oscillator debug Blip buffers at 110,000 samples/s and exports channel 0 after `Sms_Apu::read_debug_samples` in `Audio::EndFrame`.

- Format: 8-byte `SUNPCM1\0` magic followed by signed 16-bit little-endian samples.
- Channel: isolated Tone 0 debug buffer.
- Default capture: up to 32,000 samples over 18 synchronous emulated frames (~0.291 s). The rate is deliberately below the 2,048-sample per-frame debug buffer capacity at NTSC frame cadence.
- This is a Blip-interpolated debug stream, not the normal stereo mixer output.

The debug rate is research-only and does not change the normal audio device sample rate. The capture is bounded to the existing 2,048-sample debug buffer capacity per frame. The runner rejects a capture unless the DC-removed RMS exceeds 1e-5 and at least 100 sample transitions are present. Sample transitions, rather than zero crossings, are used because ares exposes a unipolar digital mixer level before output filtering; its valid square-wave signal does not cross zero.

## Comparison policy

`compare_sms1_psg_pcm.py` validates both containers and reports independent sample count, peak, RMS, DC mean, DC-removed peak/RMS, mean-centered zero crossings, sample transitions, duration and SHA-256.

It intentionally does not:
- compare sample values one-to-one;
- infer phase equivalence;
- treat the Gearsystem Blip stream as equivalent to ares native mixer samples;
- infer physical SMS1 latch or analog behavior from PCM;
- classify either emulator as correct based only on agreement.
- compare captures unless both metadata files report PASS and contain the same ROM SHA-256 and scenario.

The comparator also requires at least 100 sample transitions in each capture. It is invoked with both PCM files and their adjacent JSON metadata files; see the runner CLI arguments.

## Evidence status

Implementation and CI execution are separate statuses. Until both pinned runtime jobs complete and artifacts are inspected, PCM capture and differential comparison remain NOT RUN. A successful build alone does not close R4-N02.
