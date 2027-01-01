# Contributing to Cortado

Thank you for your interest in contributing to **Cortado**!

## Development Setup

1. Install **Node.js 20+**, **Rust (stable)**, and the [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.
2. Fork and clone the repository:
   ```bash
   git clone https://github.com/TheShaaer/cortado.git
   cd cortado
   npm install
   ```
3. Run Cortado locally:
   ```bash
   npm run tauri dev
   ```

## Architecture Overview

- `src/` — React 18 + TypeScript desktop UI (bilingual English LTR + Arabic RTL, Dark & Light themes).
- `src-tauri/src/engine.rs` — Dedicated native OS background thread managing guard precedence, idle timers, and safe actions.
- `src-tauri/src/platform/` — Cross-platform `PlatformAdapter` trait with native implementations:
  - `windows.rs` (Win32 + UI Automation + EcoQoS + ConsentStore)
  - `macos.rs` (CoreGraphics + `caffeinate` + `pmset` + `lsappinfo`)
  - `linux.rs` (`/proc` + `/sys` + `systemd-inhibit` + X11/Wayland)
- `src-tauri/src/stats.rs` — Local-only 90-day analytics store and CSV/Markdown exporters.
- `tests/` — Local Playwright E2E suite (`tests/e2e.mjs`) and portable/native Rust QA tests (`tests/native/`).

## Before Opening a Pull Request

Please verify all checks pass locally:

```bash
npm run build
npm run test:e2e
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path tests/native/Cargo.toml
```

### Guidelines
- Keep all code, comments, commit messages, documentation, and PR descriptions in **English**.
- Respect **fail-closed safety**: never click an unverified or interactive UI control.
- Keep Cortado **100% local and transparent**: no telemetry, no remote tracking, and no stealth/evasion or kernel-driver workarounds.
