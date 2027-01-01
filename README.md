# Cortado

> Lightweight, app-triggered anti-idle & safe mouse utility built with **Tauri v2 (Rust + React)**.
> Designed **Windows-first**, with a clean OS abstraction layer (`PlatformAdapter`) ready for **macOS**.

## Why Cortado?

When reading physical documents or taking notes beside your desk while a work time-tracker is running, existing mouse jigglers either stay active 24/7 or blindly wiggle/click over open windows.

Cortado solves this with four core principles:

1. **Dormant by Default (Multi-App Triggers):** Sits silently in the System Tray until one or more user-selected trigger apps open — then disarms automatically the moment they close.
2. **Pre-Idle Smart Trigger:** Monitors real OS idle time (`GetLastInputInfo`) and intervenes *just before* your tracker's idle threshold (e.g., around 9m00s–9m15s for a 10-minute timeout) with subtle natural jitter.
3. **Safe Empty-Space Clicking & Smooth Movement:**
   - **Auto Empty Space (Default):** Inspects screen candidates via **Windows UI Automation (`IUIAutomation`)** to verify a non-interactive empty surface (taskbar/desktop pane) before clicking; automatically falls back to smooth movement-only if no safe space is verified.
   - **Pinned Safe Spot:** 3-second visual hover capture with instant UIA safety check.
   - **Move Only:** Natural curved Bezier mouse movement with zero click risk.
   - **Instant Yield:** Aborts immediately the moment you physically touch your mouse.
4. **Built for Windows Background Reliability:**
   - Runs the monitoring engine on a **dedicated native Rust OS thread** (immune to WebView2 background tab throttling).
   - Disables Windows 11 **EcoQoS / Efficiency Mode throttling** (`SetProcessInformation` / `ProcessPowerThrottling`).
   - Uses **`SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED)`** only while Armed so Windows never suspends the watcher, releasing it cleanly when Dormant/Paused.
   - **Single-Instance Guard**, **Close-to-Tray protection**, **Lock-Screen / UAC Guard**, **Global Emergency Hotkey (`Ctrl+Alt+P`)**, and an **Anti-Forget Max Auto-Session Cap**.

## Architecture

```
src/                        # React + TypeScript lightweight dashboard UI
src-tauri/src/
  ├── config.rs             # Sanitized settings & %APPDATA%\Cortado\config.json persistence
  ├── state.rs              # EnginePhase state machine & local-only activity ring buffer
  ├── engine.rs             # Dedicated OS monitoring thread (real idle vs synthetic tracking)
  ├── lib.rs                # Tauri v2 tray lifecycle, single-instance, autostart, global hotkey, IPC
  └── platform/
      ├── mod.rs            # Cross-platform PlatformAdapter trait
      ├── windows.rs        # Win32 + Windows UI Automation implementation (v0.1)
      └── macos.rs          # macOS adapter scaffold (v0.2: NSWorkspace + CGEvent + IOKit)
```

## Development

### Prerequisites
- [Node.js](https://nodejs.org/) (v20+)
- [Rust](https://rustup.rs/) (stable MSVC toolchain on Windows)

### Run Locally
```bash
npm install
npm run tauri dev
```

### Build Windows Release Installer
```bash
npm run tauri build
```

### Run Rust Unit Tests
```bash
cd src-tauri
cargo test
```

## Privacy & License
- **100% Local:** Zero telemetry, zero network requests, all settings and logs stay strictly on your machine.
- Licensed under the [MIT License](LICENSE).
