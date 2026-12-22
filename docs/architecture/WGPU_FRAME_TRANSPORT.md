# SUN V2 — WGPU frame transport

**Status:** host-side upload/readback transport; not a native window-surface presenter.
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
