# Cortado QA suite

Run from the repository root with Node.js, Rust and the project’s locked dependencies.

## Browser and portable Rust

```sh
npm ci
npm run build
E2E_BROWSER_PATH=/usr/bin/chromium npm run test:e2e
cargo test --locked --manifest-path tests/native/Cargo.toml
```

Browser checks use real React and Chromium rendering with a mock Tauri IPC boundary. Omit `E2E_BROWSER_PATH` to use the upstream Microsoft Edge default. Set `E2E_SCREENSHOT_DIR` to retain screenshots. A layout regression causes a nonzero exit and prints measurements for each viewport. The portable crate imports production configuration directly and covers one-minute schedule boundaries, overnight rollover, overlapping break windows, disabled schedules, legacy JSON and idle target arithmetic.

## Windows adapter and application

Use Windows 11 with an unlocked interactive session, Explorer, WebView2, and Rust MSVC build tools. Keep a disposable test account, scratch files and a blank disposable desktop available. Start with Cortado closed when running adapter tests. Use fixture processes only. Preserve the original power plan, time zone and display setup, then restore them after testing.

```powershell
npm ci
npm run build
npm run test:e2e
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path tests/native/Cargo.toml
cargo test --locked --manifest-path tests/native/Cargo.toml desktop_idle_ticks_without_user_input -- --ignored
cargo test --locked --manifest-path tests/native/Cargo.toml nonclick_modes_and_missing_pin_preview_without_input -- --ignored
$env:CORTADO_QA_MONITORS = '2'
cargo test --locked --manifest-path tests/native/Cargo.toml explorer_icon_decodes_and_monitor_geometry_is_consistent -- --ignored
Remove-Item Env:CORTADO_QA_MONITORS
```

To test the interactive UIA rejection path, open a Windows dialog with a standard button and place it next to the terminal. Run the command below, move the pointer to the center of the button within five seconds, then leave the pointer still. The command samples screen coordinates and starts the read-only test. Use a button on a disposable window and keep it visible.

```powershell
Add-Type -AssemblyName System.Windows.Forms
Start-Sleep -Seconds 5
$point = [System.Windows.Forms.Cursor]::Position
$env:CORTADO_QA_BUTTON_X = [string]$point.X
$env:CORTADO_QA_BUTTON_Y = [string]$point.Y
cargo test --locked --manifest-path tests/native/Cargo.toml pinned_dry_run_rejects_interactive_button -- --ignored
```

The pinned test is an acceptance check for an identified source defect. It only observes cursor state and calls the read-only preview API. Its passing condition is `would_click=false` on a UIA Button.

## Windows desktop test matrix

Start Cortado with `npm run tauri dev`. Use the shipped v0.2.0 configuration schema. For timing tests set a 30-second idle threshold, five-second buffer and zero jitter via full config export/import. Set unrelated guards independently for each row. Start with Move Only or dry-run. Any positive-click exercise requires an isolated fixture whose input events and click counter can be observed.

| ID | Exercise | Acceptance and evidence |
| --- | --- | --- |
| W01 | Launch and exit two harmless trigger processes, switch foreground, disable one rule, then combine two profiles. | Dormant → armed → dormant. Process-set changes within two scan intervals under normal load. The frontmost rule only matches its fixture and the earliest computed target supplies the active profile. Capture status and event log. |
| W02 | Observe physical keyboard and mouse resets, hands-off ticks and exact 24/25/26-second boundaries. Repeat while viewing a document without input. | Countdown follows Win32 idle state, resets on input and acts at most once for a completed idle interval. Record timestamped input, snapshot and action events. |
| W03 | Compare focused, minimized, close-to-tray, and under CPU load. Inspect EcoQoS before and after enabling Task Manager Efficiency mode on the fixture instance. | Record process policy and sustainable engine tick intervals independently. Compare the app badge after each policy change. Preserve UI responsiveness and establish whether the opt-out survives a later OS policy change. |
| W04 | Measure armed system-only, system+display, presentation, pause, blackout, quit, crash, lock/UAC and resume. Use `powercfg /requests` and a short test idle power policy. | Power requests correspond to the effective phase and release after expiry/quit. Compare execution state with display and system behavior, and validate no input across lock/UAC. Repeat with AC and low battery. |
| W05 | Dry-run all four modes, with missing pin, known blank surface, Button, Edit, link, taskbar icon, elevated window and unreadable UIA. | Zero fixture clicks, wheel events or cursor movement in preview. Interactive and unknown targets yield a safe fallback. Record target coordinates, UIA type, HWND/class and whether `would_click` agrees with the result. |
| W06 | Change the window under a verified coordinate between preview and action. Repeat with pointer movement, keyboard input and mouse button during the action. | In the disposable fixture, any target change or user activity causes a yield before input dispatch. Capture the fixture event stream and the last-action log. |
| W07 | Start and end Teams/Zoom/browser test calls. Exercise webcam-only, mic-only, muted call, non-meeting recording, media-off call, abrupt process exit and rapid transitions. | Measure detection and clearing latency, classify camera/mic use separately from actual calls, and verify zero clicks in guarded states. Include clicks at the detection boundary as a separate result. |
| W08 | Cross work start/end and break start/end with trigger active and idle already due. Test Sunday→Monday, overlapping breaks, all-disabled days, sleep spanning a boundary, zone change and both DST transitions. | Compare phase and action/power logs to local clock and configured precedence. Treat equal endpoints according to the documented policy. Compare automated and explicit manual test behavior separately. |
| W09 | Combine pause, presentation, low battery, lock, blackout, active call and session cap in pairs. Exercise cap reset after physical input and immediately after a synthetic action. | Record which state wins and whether it permits power or input. Review every precedence result against an explicit decision table before release. |
| W10 | Use dual displays right/left/above primary, negative coordinates, 100%/150% DPI, primary swap, mirror/extend, dock disconnect and reattach. | Display labels, saved selection and preview target correspond to the intended physical monitor. After topology change, stale target stops or clearly falls back according to the chosen policy. Capture Windows display settings and coordinates. |
| W11 | Process picker with a known Win32 icon, a legacy alpha-mask icon, packaged app, inaccessible process, missing icon and repeated refresh. | Compare icon pixels with known fixture assets, test initials for unavailable images, measure picker latency and check resource use during a refresh soak. |
| W12 | Test native WebView2 at 880×640 and 760×540 in RTL/LTR and light/dark. Exercise keyboard focus, chart, app grid, scroll areas, and host scaling. | Controls remain visible and operable, settings persist after restart, and real engine events agree with status/tray. Save screenshots and any console or IPC errors. |
| W13 | Update/import config while engine is armed, make rapid edits, restart, import malformed/old JSON and clear logs. | Persisted config matches the last accepted update, invalid input is rejected visibly, phase transitions use one coherent config and clearing logs does not change run state. |

For release sign-off, require zero unintended fixture input during dry-run, blackout and lock tests, and zero wrong-monitor dispatches. Record OS build, display topology/DPI, power profile, WebView2 version and Git SHA alongside event timestamps. Repeat the interactive native suite on a real dual-display Windows machine and repeat the single-display smoke on a clean Windows VM.
