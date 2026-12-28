# SKY DASH NEO

Fast, responsive 2D arcade sky-runner built in **Rust + Vulkan** for **Desktop (Linux)** and **Android (ARM64)**.

## Features
- **8 Stages across 4 Difficulties + Endless Mode:** Skyline Run, Cloud Canyon, Sunset Metro, Turbulence, Neon Night, Stratosphere, Hyper Neo, and Endless Overdrive.
- **High-Refresh Vulkan Renderer:** Universal Vulkan 1.0/1.1 multi-layer renderer (`world.frag` fast path + SDF frosted-glass `sprite.frag`), supporting up to 240 FPS on desktop and 120Hz (`ANativeWindow_setFrameRate`) on modern Android devices.
- **Modern Frosted-Glass UI & Mobile Controls:** Responsive high-DPI scaling for any screen resolution/aspect ratio, circular frosted-glass touch pads with independent multi-touch, radial Dash cooldown ring, and an interactive drag-and-drop **Touch Layout Editor** with presets.
- **Real-Time Stereo Audio Engine:** Ambient stereo electric-piano & sky-pad menu soundtrack (automatically muted during gameplay) + layered filtered Foley sound effects, powered by `rodio` on desktop and direct native **`libaaudio.so`** on Android.

## Controls
- **Climb / Dive:** `W` / `S`, `Up` / `Down`, or left circular touch pads
- **Thrust:** `Shift` / `D` / `Right` or **Thrust** touch pad
- **Sky Dash:** `Space` or **Dash** touch pad
- **Pause:** `Esc` / `P` or top-right circular Pause button

## Building

### Desktop (Linux)
```bash
cargo run --release --bin sky-dash-neo
```

### Android (ARM64 APK)
Requires Android SDK, NDK r27, `aapt2`, `zipalign`, `apksigner`, and the `aarch64-linux-android` Rust target:
```bash
./android/build_apk.sh
```
This compiles, strips, 16KB page-aligns, signs, and verifies `SkyDashNEO_v1.3.0_arm64.apk`.
