# SUN V2 — WGPU frame transport

**Status:** shared-device Slint texture presentation adapter added; end-to-end VDP frame production and physical GPU validation remain pending.
**Crate:** `sun-host-wgpu`
**Dependency:** WGPU 30.0.2

## Contract

- Input is a complete, tightly packed RGBA8 frame with exact dimensions and byte count.
- The host transport owns the WGPU instance/device/queue, an RGBA8 texture, and a reusable staging buffer.
- A size change recreates the texture. The readback allocation grows when needed and is reused for subsequent frames that fit.
- Readback strips WGPU's 256-byte row padding and returns tightly packed RGBA8 bytes.
- No VDP, machine, CHRONOS, Z80, or emulated I/O dependency is permitted in this crate.
- No WGPU callback advances emulated time.

## Threading and integration boundary

Upload and synchronous readback are host/render-thread operations. They must not run in CHRONOS or an audio callback. The readback bridge exists for CPU-backed UI image consumers and diagnostics. It is not zero-copy and does not claim native-surface presentation. A future Slint-native surface-sharing path requires a separate ownership/lifecycle design and measurements.

## Evidence classification

- **FACT:** WGPU texture-to-buffer copies require row layout alignment; this crate pads readback rows and strips padding before returning pixels.
- **FACT:** the public API accepts RGBA8 bytes and does not perform VDP palette conversion or emulation.
- **OBSERVATION:** the staging buffer is reused while its capacity is sufficient; texture storage is recreated only when the frame extent changes.
- **UNKNOWN:** direct sharing of Slint's renderer device/surface, zero-copy presentation, frame pacing policy, and runtime VDP frame production.


## Slint WGPU 30 texture presentation

The desktop integration now selects Slint 1.19.1's WGPU 30 renderer with Vulkan as the requested backend and retains OpenGL as an explicit fallback. The unstable Slint feature is pinned to the exact Slint release already used by the application.

- The desktop obtains the renderer's device and queue through `Window::set_rendering_notifier` and `GraphicsAPI::WGPU30`.
- `WgpuVideoOutput::from_shared_device` reuses those exact handles; it does not create a second adapter/device.
- The output texture includes `TEXTURE_BINDING` and `RENDER_ATTACHMENT`, required by Slint's `Image::try_from(wgpu::Texture)` import contract, plus `COPY_DST` for frame uploads and `COPY_SRC` for diagnostics.
- `WgpuFramePresenter::present_rgba8` uploads a complete frame and publishes the imported texture as the Slint `frame-image`. It is a UI-thread presentation operation and does not perform GPU-to-CPU readback.
- Texture resize recreates the underlying WGPU texture; the presenter re-imports the current texture on every publication so the Slint image never retains a stale resource.

The presenter is initialized from the renderer callback, but the SMS runtime/VDP frame producer is not yet connected to it. No synthetic or fabricated emulator frames are generated. The existing CPU readback method remains a diagnostic/compatibility API and is not used by this direct presentation path.

## Evidence classification — Slint integration

- **FACT:** Slint 1.19.1 exposes WGPU 30 through the `unstable-wgpu-30` feature, `require_wgpu_30`, `GraphicsAPI::WGPU30`, and `Image::try_from<Texture>`. Imported textures must use RGBA8 and include `TEXTURE_BINDING | RENDER_ATTACHMENT`.
- **FACT:** the presenter shares Slint's device/queue and uses an imported WGPU texture; it does not allocate a second device or perform readback for presentation.
- **OBSERVATION:** frame upload and Slint property publication are exposed as a single host-side method that must be called on the UI thread.
- **UNKNOWN:** runtime VDP-to-presenter ownership, frame pacing, measured frame latency, resize behavior under a live session, and physical Vulkan driver compatibility.
