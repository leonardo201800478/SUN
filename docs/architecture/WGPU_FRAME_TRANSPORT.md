> **Atualização de estado — 30/12/2026 (PR #2243):** o desktop recebeu opções de apresentação e integração de vídeo no backend/UI. Esta alteração não deve ser confundida com prova de frame pacing sustentado em GPU física ou com fechamento de todos os caminhos de sessão/renderer. A afirmação abaixo sobre entrega end-to-end deve ser revalidada contra o código atual antes de ser usada como status; a saída visual e o desempenho real ainda requerem validação no ambiente alvo.

---

# SUN V2 — WGPU frame transport

**Status:** host-side WGPU 30 upload and Slint shared-texture presenter implemented; end-to-end SMS session delivery and physical GPU validation remain pending.
**Crate:** `sun-host-wgpu`
**Dependency:** WGPU 30.0.2; Slint 1.19.1 with `unstable-wgpu-30`.

## Contract

- Input is a complete, tightly packed RGBA8 frame with non-zero dimensions and exact byte count.
- The standalone diagnostic constructor can request an adapter/device. The desktop presenter instead borrows the exact `Device` and `Queue` owned by Slint's WGPU 30 renderer.
- The output texture uses `RGBA8Unorm` and the usages required for upload, Slint import, and diagnostic readback.
- Upload uses `Queue::write_texture`; no GPU-to-CPU readback is performed on the direct Slint presentation path.
- The diagnostic readback path pads rows to WGPU's 256-byte copy alignment, strips padding, and reuses its allocation while capacity is sufficient.
- Texture storage is recreated when the frame extent changes. The imported Slint image is refreshed when a new texture is created.
- No VDP, machine, CHRONOS, Z80, or emulated I/O dependency is permitted in this crate.
- No WGPU callback advances emulated time.

## Desktop lifecycle and threading

- Slint must select WGPU 30 with Vulkan. OpenGL is not a valid renderer for SMS frame presentation and is neither offered nor selected as an automatic fallback. Legacy preferences containing `graphics_mode=opengl` are normalized to `vulkan`; if Vulkan initialization fails, startup shows the native error dialog and aborts before exposing a non-functional session.
- Desktop startup requires WGPU 30/Vulkan and fails before exposing the window if that backend cannot be selected. The SMS start command checks the presenter's actual device attachment (`WgpuFramePresenter::is_initialized`) rather than a cached renderer-preference flag; it never starts with an OpenGL compatibility renderer or reports OpenGL as an SMS runtime-integration failure.
- `RenderingSetup` attaches the presenter to Slint's shared device and queue.
- `RenderingTeardown` drops the presenter's texture/image handles and staging state; teardown also clears the visible frame when the window is still available.
- Frame conversion, upload, and Slint property publication are UI-thread operations. A future runtime worker must publish complete immutable frames to the UI event loop; it must not call Slint or WGPU presentation from CHRONOS, an audio callback, or a real-time thread.
- The runtime owns frame production and timing. The presenter accepts a completed `SmsRuntimeFrame` and does not run the VDP or advance CHRONOS.
- The SMS `Crop Left Column` preference is a host presentation transform: it uploads pixels 8..255 from each 256-pixel line as a 248×192 texture. It does not modify the immutable runtime frame, VDP state, collision, overflow, or emulated timing.
- The desktop currently has no admitted/executable SMS session connected to this presenter. Therefore no gameplay frame is fabricated and the end-to-end runtime-to-window path remains pending session admission and coordinator integration.

## Evidence classification

- **FACT:** the desktop presenter uses the device and queue supplied by Slint's WGPU 30 renderer; it does not request a second device.
- **FACT:** the direct presentation path uploads RGBA8 and imports the GPU texture into Slint; it does not read pixels back to the CPU.
- **FACT:** renderer teardown releases presenter-owned GPU/image handles.
- **OBSERVATION:** the RGBA conversion buffer and diagnostic readback allocation are reused; the imported image is retained until texture extent/resource changes.
- **FACT:** crop selection changes only the host upload slice and texture extent; source runtime scanlines remain 256 pixels wide.
- **UNKNOWN:** runtime worker-to-UI frame delivery, frame pacing, measured latency, resize behavior during active gameplay, and compatibility on physical GPU/driver combinations.
- **UNKNOWN:** actual 60 FPS gameplay presentation; CI compilation and unit tests do not establish this performance target.

## Validation

The dedicated Windows x64 workflow runs workspace formatting, patch whitespace validation, WGPU crate check/test/Clippy, and desktop check/test/Clippy. The workspace lockfile must be committed from Cargo's resolved output before locked global gates can be considered valid. Hosted CI is not a substitute for a physical Vulkan smoke test.
