# SUN V2 — Host I/O foundation
**Status:** first implementation slice; not yet a production emulation adapter.
**Target:** Windows x64.
**Scope:** WGPU video transport, CPAL audio output, SDL3 gamepad input.
## Responsibilities and boundaries
- sun-host-io is host infrastructure. It does not depend on CHRONOS, Z80, SmsMachine, or emulated I/O ports.
- WGPU owns a GPU device and an RGBA8 frame texture. The initial Windows backend is explicitly Vulkan. The first bridge reads the texture back to host memory so the current Slint image surface can display frames. This is a correctness/integration baseline, not a zero-copy presentation claim.
- CPAL owns the host output stream. Its callback drains a bounded SPSC queue, emits silence on underrun, and records counters. The stream is opened paused and started explicitly by the host. No PSG/FM mixer is implied by this adapter.
- SDL3 polls host gamepads and normalizes them to two generic controller snapshots. The host may combine these with keyboard state. These snapshots are not SMS I/O reads.
- Slint remains the application shell. It does not own emulated time, schedule hardware, or write emulated ports.
## First-slice constraints
1. No host callback may advance CHRONOS or any device clock.
2. No audio callback may allocate, lock, log, or wait.
3. Host queue overflow and audio underrun are counted.
4. Frame input is validated as tightly packed RGBA8. Palette conversion remains the VDP/output adapter's responsibility.
5. SDL3 controller normalization is host policy only; it does not define controller-port electrical behavior.
6. SMS-IO-001 remains unresolved. Production IoRead/IoWrite remain BlockUnresolved.
7. The first WGPU readback bridge is synchronous and must stay outside the emulation and audio real-time paths. A later native-surface/zero-copy integration requires a separate design and measurement.
8. No ROM, BIOS, or firmware assets are included.
## Evidence classification
- **FACT:** the current desktop UI has a Slint image surface but no integrated WGPU frame producer; CPAL audio output is not part of the active desktop manifest; production SMS I/O is blocked.
- **FACT:** WGPU 30.0.2 is already present transitively in the lockfile; this crate pins the same version for direct use. The host adapter currently selects Vulkan only, consistent with the initial Windows backend decision.
- **OBSERVATION:** CPAL 0.18.2 exposes output streams whose callbacks run on a dedicated high-priority audio thread and whose streams are initially paused.
- **OBSERVATION:** SDL3 Rust bindings 0.23.0 expose gamepad enumeration/open/state APIs; the binding project documents ongoing migration work.
- **UNKNOWN:** exact PCM source/mixer integration, sample-rate conversion policy, host latency target, WGPU zero-copy sharing with Slint, controller electrical mapping and port read semantics.
## Acceptance sequence
1. Compile and test the new crate on the pinned Windows toolchain.
2. Validate WGPU frame upload/readback with deterministic RGBA8 patterns and row-padding edge cases. The CPU-side row-layout and padding-removal tests are present; GPU-device execution/readback remains a separate hardware smoke-test requirement.
3. Validate CPAL device enumeration, paused/open/play/pause lifecycle, queue underrun/overrun counters and callback stability on Windows.
4. Validate SDL3 hotplug, two-device assignment, D-pad/buttons and analog deadzone on Windows.
5. Wire frame and audio producers only after the SMS runtime exposes explicit output contracts.
6. Keep all emulated I/O blocked until SMS-IO-001 is accepted.

## WGPU readback reuse update

- The host video adapter now retains a staging buffer and grows it only when a larger padded frame layout is requested.
- RGB8-to-opaque-RGBA8 packing is available as a caller-buffer helper, so an SMS RGB scanline/frame producer can prepare the exact upload format without an intermediate per-pixel allocation.
- `readback_rgba8_into` writes into caller-owned `Vec<u8>`, preserving its allocation when capacity is sufficient. The convenience `readback_rgba8` still allocates a new result for callers that choose the owned-return API.
- This reduces repeated allocation but does not remove the GPU-to-CPU copy, synchronous wait, or Slint-side image upload. It is not zero-copy and is not a final presentation architecture.
- The retained staging buffer is mapped for each readback and unmapped before reuse. GPU execution and resize behavior still require a physical-device smoke test.

- An opt-in physical-device smoke test now exercises Vulkan adapter creation, a 65×2 RGBA8 upload/readback (including padded rows), resize to 1×1, and reuse of both staging and destination allocations. It is ignored by ordinary CI because hosted runners do not guarantee a physical Vulkan GPU.
- On a Windows machine with a Vulkan-capable GPU/driver, run:
  `cargo test -p sun-host-io --lib wgpu_vulkan_upload_readback_round_trip_and_resize_smoke -- --ignored`
- A successful result from the ordinary hosted workflow is not a substitute for this opt-in hardware test.

## Slint WGPU 30 direct texture integration (next production slice)

The current off-screen readback path is retained as a diagnostic bridge, not the intended desktop presentation path. Slint 1.19.1 documents a direct WGPU 30 integration surface behind `unstable-wgpu-30`:

- `BackendSelector::require_wgpu_30` selects the WGPU 30 renderer.
- `GraphicsAPI::WGPU30` exposes the renderer's WGPU instance, device and queue through the rendering notifier.
- `Image::try_from(wgpu::Texture)` imports an externally produced texture into the Slint scene, and `Image::to_wgpu_30_texture` can retrieve the wrapped WGPU texture for subsequent updates.
- Slint requires the same device and queue used by its renderer for texture creation and command submission.

References: [Slint WGPU 30 integration](https://docs.slint.dev/latest/docs/rust/slint/wgpu_30/), [Slint Image WGPU 30 methods](https://docs.slint.dev/latest/docs/rust/slint/struct.Image), [Slint GraphicsAPI](https://docs.slint.dev/latest/docs/rust/slint/enum.GraphicsAPI).

This supports a direct GPU texture presentation path without GPU-to-CPU readback. It still requires CPU-to-GPU upload of the VDP-produced frame unless the VDP renderer itself writes into the shared texture. The next implementation slice should:
1. Enable Slint's `unstable-wgpu-30` feature in the desktop crate.
2. Select Slint's WGPU 30 renderer with Vulkan settings, retaining the explicit OpenGL compatibility fallback.
3. Create a persistent RGBA8 texture from the Slint rendering notifier's shared device and queue; import it as `slint::Image`.
4. Upload validated RGB8/RGBA8 frames to that texture on the UI/render thread, with no synchronous readback.
5. Connect the runtime frame assembler only after its frame ownership/threading contract is defined. The GUI remains a presentation consumer and never advances CHRONOS.

The feature is explicitly unstable in Slint 1.19.1 and must be version-pinned and tested on the supported Windows target before becoming the default presentation route.


## Dependency/version review — 2026-12-23

- CPAL 0.18.2, SDL3 Rust crate 0.23.0, pollster 1.0.3 and ringbuf 0.6.0 match the current published versions checked for this change.
- This crate pins wgpu 30.0.2 to match the existing `sun-host-wgpu` workspace crate. wgpu 31.0.1 is now published; do not upgrade only this crate. A shared wgpu upgrade requires a separate compatibility/migration PR across both crates.
- SDL3 Rust bindings document ongoing migration/missing coverage; keep the adapter isolated and test on Windows. The SDL3 provider reports host input state only; it does not schedule or advance emulation.
- CPAL callback consumes already-produced samples from a bounded ring buffer; it does not clock PSG/DSP or CHRONOS.
- WGPU path is presentation/readback only. It does not render VDP state or control frame/cycle timing.
- GUI remains a consumer of host frames/input/audio interfaces; it does not own emulation.
