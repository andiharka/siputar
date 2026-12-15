# Patched GPUI Windows backend

Source from `gpui-pre-windows` 0.3.14, a crates.io snapshot of Zed at `f126950f9d3b62666f97437ae5d4ccac2272c4db`. The original archive SHA-256 is `8badbaa4129a88e4d2fdaa1615fc61b2a59d4ebb2ac36e5de51f75598f0dd992`. See `LICENSE-APACHE`.

- `src/direct_write.rs` uses system fonts through `IDWriteFactory4` if `IDWriteFactory5` is unavailable. The custom font loader remains available through `IDWriteFactory5`.
- `src/destination_list.rs` finds the end of the UTF-16 description within the existing buffer. This removes the dependency on `icuuc.dll`.
- `src/directx_devices.rs` prefers `IDXGIFactory6` and falls back to `IDXGIFactory2` on `E_NOINTERFACE`. The renderer uses the shared Factory2 methods, which are available on Windows 10 version 1607. `src/platform.rs` reports an initialization error and exits with status 1 if graphics cannot start.

The experiment CI sets `SIPUTAR_TEST_DIRECTWRITE4=1` and `SIPUTAR_TEST_DXGI2=1` to exercise the legacy graphics startup and system-font measurement on a newer Windows host.
