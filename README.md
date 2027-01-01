# Cortado

> Lightweight, app-triggered anti-idle & safe mouse utility built with **Tauri v2 (Rust + React)**.
> Designed **Windows-first**, with a cross-platform `PlatformAdapter` trait ready for **macOS**.

## Features (v0.3.1)

### Core & Trigger Intelligence
- **Visual App Picker with Native Windows Icons:** Extracts real 32×32 `.exe` icons from running Windows apps via `SHGetFileInfoW`, plus 1-click **Tracker Presets** (Hubstaff, Time Doctor, Upwork, Microsoft Teams, Slack, Toggl Track, Clockify, Zoom).
- **Per-App Profiles & Frontmost-Only Option:** Customize independent idle timeout, pre-idle buffer, and safe action mode per trigger app (when multiple trigger apps run simultaneously, the strictest timeout wins).
- **Weekly Work Hours & Blackout Breaks:** Configure active workdays (Sun–Thu / Mon–Fri presets, overnight shifts supported) plus scheduled breaks (e.g., lunch) where Cortado rests automatically.
- **Smart Pre-Idle Buffer + Natural Jitter:** Measures real OS idle time (`GetLastInputInfo`) and intervenes just before your idle timeout.

### Local Reports & Analytics
- **90-Day Private Local Store:** Tracks daily armed minutes, pulses, safe clicks, instant yields, per-app armed time, action mode mix, and 24-hour activity distribution locally in `%APPDATA%\Cortado\stats.json` (zero telemetry).
- **Interactive SVG Charts & KPIs:** 7d / 14d / 30d range selector, 4 summary KPI cards (Armed Time, Pulses & Clicks, Instant Yields & Peak Hour, Active Streak & Top App), hoverable daily trend chart, and 24-hour activity bars.
- **1-Click Report Export:** Copy structured CSV or Markdown summary reports to clipboard, or reset local stats anytime.

### Safe Actions & Smart Guards
- **5 Safe Action Modes:**
  1. **Auto Empty Space (Default):** Verifies non-interactive surface via fail-closed Windows UI Automation (`IUIAutomation`) with dispatch-time revalidation before clicking; falls back cleanly to smooth movement if unsafe.
  2. **Pinned Safe Spot:** 3-second hover capture with instant UIA safety verification (rejects interactive buttons/inputs).
  3. **Safe Micro-Scroll (±1):** Subtle wheel pulse without moving the cursor.
  4. **Move Only:** Smooth curved Bezier cursor arc with zero clicks.
  5. **Power Only:** Keeps Windows awake via `SetThreadExecutionState` with zero cursor or input simulation.
- **Dry-Run Visual Verify:** Inspect the verified UIA coordinate & control type without clicking.
- **Instant User Yield:** Aborts the millisecond you physically move your mouse.
- **Meeting Guard (Camera/Mic):** Detects active webcam/microphone calls via Windows ConsentStore and suppresses clicks automatically.
- **Low-Battery Guard, Lock-Screen Guard & Anti-Forget Cap:** Auto-pauses on low battery, desktop lock/UAC, or extended unattended sessions (with a 5-minute pre-cap warning).
- **Quick Presentation Keep-Awake Timer:** 30m / 60m / 120m quick override from Status or System Tray.
- **Windows Background Reliability:** Dedicated native Rust OS thread (immune to WebView2 throttling), verified Windows 11 EcoQoS opt-out (`SetProcessInformation` + `GetProcessInformation` readback), dynamic `SetThreadExecutionState`, Single-Instance guard, Close-to-Tray, optional Monochrome Tray Icon, and Global Hotkey (`Ctrl+Alt+P`).
- **Zero-Scroll Native Desktop UI:** Borderless underline-tabbed Preferences (`Action & Timing`, `Smart Guards`, `System & Backup`), unified KPI strip + rounded daily bar chart + Donut ring chart in Reports, hidden native scrollbar chrome, Arabic (RTL) + English (LTR), Dark & Light themes, and JSON config export/import.

## Local Development & Verification

```bash
npm install
npm run tauri dev                                        # Run locally
npm run tauri build                                      # Build Windows .exe / .msi installers
npm run test:e2e                                         # Run full local Playwright E2E suite (Edge/Chromium)
cargo test --locked --manifest-path src-tauri/Cargo.toml # Run Rust backend unit & Windows API tests
cargo test --locked --manifest-path tests/native/Cargo.toml # Run portable & native QA tests
```

## License
[MIT License](LICENSE)
