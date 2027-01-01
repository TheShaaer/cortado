<div align="center">
  <img src="./assets/logo.svg" alt="Cortado Logo" width="88" height="88" />
  <h1>Cortado</h1>
  <p><strong>Lightweight, app-triggered anti-idle &amp; safe mouse utility for Windows, macOS, and Linux.</strong></p>
  <p>Built with <strong>Tauri v2 (Rust + React/TypeScript)</strong> — 100% local, zero telemetry, MIT licensed.</p>

  <p>
    <a href="https://github.com/TheShaaer/cortado/releases/latest"><img src="https://img.shields.io/github/v/release/TheShaaer/cortado?style=flat-square&color=22C55E" alt="Latest Release" /></a>
    <a href="./LICENSE"><img src="https://img.shields.io/github/license/TheShaaer/cortado?style=flat-square&color=C96428" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-141312?style=flat-square" alt="Platforms" />
    <img src="https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust-F4EFE6?style=flat-square&labelColor=141312" alt="Tauri v2 + Rust" />
  </p>
</div>

---

## Why Cortado?

Most keep-awake utilities run blindly 24/7 or blindly jiggle your cursor on top of buttons and dialogs. **Cortado** stays completely dormant until one of your selected trigger apps is running, measures real OS idle time, intervenes right before your idle timeout using verified safe actions, and yields the millisecond you touch your mouse.

## Platform Support

| Platform | Installers | Native OS Integration |
| --- | --- | --- |
| **Windows 10 / 11 (x64)** | `.exe` (NSIS), `.msi` | Win32 `GetLastInputInfo`, fail-closed `IUIAutomation` empty-space verification, `SetThreadExecutionState`, verified EcoQoS opt-out (`SetProcessInformation`), ConsentStore webcam/mic guard, native 32×32 `.exe` icon extraction |
| **macOS 12+ (Apple Silicon & Intel)** | `.dmg`, `.app` | CoreGraphics `CGEventSourceSecondsSinceLastEventType`, `CGEvent` smooth cursor & scroll, `CGDisplayBounds`, `caffeinate -i -d -w`, `pmset` battery & media checks, `ioreg` lock-screen detection |
| **Linux (x64 — X11 & Wayland)** | `.AppImage`, `.deb`, `.rpm` | Pure Rust `/proc` & `/sys` process/battery/ALSA capture detection, `systemd-inhibit` keep-awake (X11 + Wayland), `loginctl` lock detection, `xprintidle` / GNOME Mutter D-Bus idle timing, `xrandr` & `xdotool` (X11) |

> **macOS note:** Grant **Accessibility** permission (*System Settings → Privacy & Security → Accessibility*) for cursor movement and safe clicks. Power-Only mode works without Accessibility permissions.
>
> **Linux note:** **Power-Only** (`systemd-inhibit`) works on both **Wayland** and **X11**. For cursor movement or micro-scroll on X11, install `xdotool` and `xprintidle` (plus optional `wmctrl`).

## Key Features

### App-Triggered & Schedule-Aware
- **Visual App Picker & Tracker Presets:** Pick running apps (with extracted native icons on Windows) or add 1-click presets (Hubstaff, Time Doctor, Upwork, Microsoft Teams, Slack, Toggl Track, Clockify, Zoom).
- **Per-App Profiles & Frontmost-Only Mode:** Set independent idle timeout, pre-idle safety buffer, and safe action mode per app. When multiple trigger apps run simultaneously, the strictest active timeout wins.
- **Weekly Work Hours & Blackout Breaks:** Configure active workdays (Sun–Thu / Mon–Fri presets, overnight shifts supported) and scheduled breaks (e.g., lunch) where Cortado rests automatically.

### Fail-Closed Safe Actions & Smart Guards
- **5 Safe Action Modes:**
  1. **Auto Empty Space:** Verifies a non-interactive surface via Windows UI Automation (`IUIAutomation`) with dispatch-time revalidation before clicking; falls back cleanly to smooth movement if unsafe.
  2. **Pinned Safe Spot:** 3-second hover capture with safety verification (rejects interactive controls).
  3. **Micro-Scroll (±1):** Subtle wheel pulse without moving the cursor.
  4. **Move Only:** Smooth curved Bezier cursor motion with zero clicks.
  5. **Power Only:** OS keep-awake assertion only — leaves mouse and keyboard untouched.
- **Dry-Run Preview & Instant User Yield:** Inspect target coordinates without clicking, and abort mid-motion the instant you physically move the cursor.
- **Smart Guards:** Meeting Guard (suppresses clicks when camera/mic are active), Low-Battery Guard, Lock-Screen Guard, Anti-Forget Session Cap (with 5-minute pre-cap warning), Quick Presentation Timer (`30m / 60m / 120m`), and Global Hotkey (`Ctrl+Alt+P`).

### Zero-Scroll Desktop UI & Local Reports
- **Native Desktop Craft:** Zero-scroll tabbed Preferences (`Action & Timing`, `Smart Guards`, `System & Backup`), hidden scrollbar chrome, Dark & Light themes, and full **English (LTR)** + **Arabic (RTL)** support.
- **Private 90-Day Local Reports:** Tracks armed hours, pulses, safe clicks, instant yields, per-app breakdown, action mode mix, and 24-hour distribution locally (zero telemetry) with 1-click **CSV** and **Markdown** export.

## Privacy & Transparency

- **100% Local:** No accounts, no analytics, no outbound network requests. All settings and 90-day stats stay in your local OS config directory (`%APPDATA%\Cortado` on Windows, `~/Library/Application Support/Cortado` on macOS, `~/.config/Cortado` on Linux).
- **Transparent OS Behavior:** Cortado uses standard, documented user-mode OS APIs (`SendInput`, `CGEvent`, `xdotool`, `SetThreadExecutionState`, `caffeinate`, `systemd-inhibit`). It is **not** a stealth tool and does not attempt to hide from process lists or bypass enterprise monitoring/endpoint controls.

## Development & Local Verification

### Prerequisites
- [Node.js 20+](https://nodejs.org/)
- [Rust (stable)](https://rustup.rs/)
- [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/)

### Commands

```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Build native installers for your OS (.exe/.msi, .dmg/.app, .AppImage/.deb/.rpm)
npm run tauri build

# Run frontend production build & local Playwright E2E suite
npm run build
npm run test:e2e

# Run Rust backend & QA unit tests
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path tests/native/Cargo.toml
```

See [tests/README.md](./tests/README.md) for the complete QA verification matrix and [CONTRIBUTING.md](./CONTRIBUTING.md) to contribute.

## License

[MIT License](./LICENSE)
