# ADR-0014 — Global emulated audio-processing policy

- **Status:** Accepted
- **Date:** 2026-12-29
- **Scope:** Cross-system audio execution policy for SUN V2
- **Authority:** Explicit project-owner decision to provide total audio-processing disablement as a reusable project capability.

## Context

The SMS vertical slice currently couples CPU advancement to PSG input-clock advancement in its normal machine path. Audio capture, DSP, and host output are composed in a separate session, but there is no project-wide policy that lets a machine runtime omit audio synthesis while preserving CPU, bus, video, and CHRONOS execution.

A host mute is not equivalent: it silences the endpoint while emulated synthesis, capture, DSP, and host resources may continue to run. A console-specific boolean would also force every future machine to invent its own semantics and lifecycle.

## Decision

1. Introduce the hardware-independent `sun-audio-policy` crate. Its `AudioProcessingMode` is the shared contract for every system runtime.
2. The default mode is `Enabled`, preserving existing behavior.
3. `Disabled` means no optional sound-generator clock advancement, digital audio capture, mixing, DSP/resampling/filtering, PCM submission, or audio endpoint/worker construction.
4. The policy is consumed by machine/runtime execution, not interpreted by the GUI. The GUI only selects and persists the policy.
5. CPU T-states, bus operations, mapper and I/O semantics, CHRONOS grants, video devices, frame assembly, snapshots, and replay remain governed by their existing contracts.
6. Device register writes and any sound-device behavior that is externally observable by the CPU must retain the existing bus and machine semantics. Disabling synthesis must not silently suppress unrelated I/O side effects.
7. The policy is immutable for a running session and is selected when a new session is constructed from persisted preferences. Changing the preference does not mutate an active machine or its partial frame; the new mode takes effect on the next session. This avoids switching execution modes halfway through a machine transaction or frame.
8. Each future system integration must consume this same policy; no per-console duplicate switch is accepted.

## Non-goals

- Host mute or master volume changes.
- Altering PSG/FM register semantics or hardware timing claims.
- Advancing CHRONOS from an audio endpoint, callback, GUI timer, or wall clock.
- Removing the audio implementation or its tests from the workspace.
- Claiming physical hardware behavior from this software execution policy.

## Acceptance properties

- Enabled preserves existing CPU/PSG execution and audio output.
- Disabled preserves CPU T-states, CHRONOS time, bus effects, video state, and framebuffer for identical inputs while omitting synthesis clocks and all downstream audio work.
- Disabled does not open an audio endpoint or create an audio worker.
- No audio capture, DSP, PCM, or endpoint buffers are allocated in the disabled session.
- A newly created session reads the persisted GUI preference and retains that mode through its lifetime and resets.
- Benchmarks compare Enabled and Disabled on the same deterministic workload and report subsystem costs separately.

## Implementation status

The implementation candidate now includes the shared policy crate, SMS machine/raster/runtime paths, an audio-session constructor that allocates no capture/DSP buffers, an inert sink that opens no endpoint, persisted desktop preference, and GUI control. Discriminating session tests verify CPU/raster progress with zero PSG input clocks and zero audio buffers, plus framebuffer, CHRONOS-time and Z80 T-state parity against Enabled. Exact-SHA workspace validation, Windows endpoint non-creation evidence and a representative A/B benchmark remain pending; the ADR is not considered fully delivered until those checks pass.
