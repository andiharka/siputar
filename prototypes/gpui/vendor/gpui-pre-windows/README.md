# Patched GPUI Windows backend

Source from `gpui-pre-windows` 0.3.14, a crates.io snapshot of Zed at `f126950f9d3b62666f97437ae5d4ccac2272c4db`. The original archive SHA-256 is `8badbaa4129a88e4d2fdaa1615fc61b2a59d4ebb2ac36e5de51f75598f0dd992`. See `LICENSE-APACHE`.

- `src/direct_write.rs` uses system fonts through `IDWriteFactory4` if `IDWriteFactory5` is unavailable. The custom font loader remains available through `IDWriteFactory5`.
- `src/destination_list.rs` finds the end of the UTF-16 description within the existing buffer. This removes the dependency on `icuuc.dll`.
- `src/directx_devices.rs` and `src/directx_renderer.rs` use `IDXGIFactory2` for adapter enumeration and swap-chain creation. That interface is available on Windows 10 version 1607.

The experiment CI sets `SIPUTAR_TEST_DIRECTWRITE4=1` to exercise startup and text measurement with the system-font fallback. This also runs on a newer Windows host.
