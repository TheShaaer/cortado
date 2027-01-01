import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";

const PROJECT_DIR = process.cwd();
const SCREENSHOT_DIR = process.env.E2E_SCREENSHOT_DIR || "";
const PORT = 1425;
const BASE_URL = `http://127.0.0.1:${PORT}`;

// Real 32x32 sample PNG icon from src-tauri/icons/32x32.png to simulate extracted native Windows .exe icons
const SAMPLE_ICON_PNG = fs.readFileSync(
  path.join(PROJECT_DIR, "src-tauri", "icons", "32x32.png"),
);
const SAMPLE_ICON_DATA_URL = `data:image/png;base64,${SAMPLE_ICON_PNG.toString("base64")}`;

async function waitForServer(url, timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) return;
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error(`Timed out waiting for Vite dev server at ${url}`);
}

async function run() {
  const vite = spawn(
    process.execPath,
    [path.join(PROJECT_DIR, "node_modules", "vite", "bin", "vite.js"), "--port", String(PORT), "--host", "127.0.0.1", "--strictPort"],
    { cwd: PROJECT_DIR, stdio: "pipe" },
  );

  let browser;
  try {
    await waitForServer(BASE_URL);
    console.log("[E2E] Vite server ready:", BASE_URL);

    // Launch real Microsoft Edge (same Chromium/WebView2 engine as Tauri on Windows)
    browser = await chromium.launch({
      channel: "msedge",
      headless: true,
    });

    const context = await browser.newContext({
      viewport: { width: 880, height: 640 },
    });
    const page = await context.newPage();

    // Inject realistic Tauri v2 IPC mock implementing every backend command
    await page.addInitScript((iconUrl) => {
      const state = {
        config: {
          trigger_apps: [],
          idle_threshold_secs: 600,
          pre_trigger_buffer_secs: 45,
          random_jitter_secs: 15,
          action_mode: "auto_empty_space",
          safe_point: null,
          click_count: 2,
          return_cursor: true,
          keep_system_awake_when_armed: true,
          keep_display_awake_when_armed: false,
          pause_on_lock_screen: true,
          max_auto_session_mins: 120,
          start_with_windows: false,
          start_minimized_to_tray: false,
          work_schedule: {
            enabled: false,
            days: [true, true, true, true, false, false, true],
            start_hour: 9,
            start_minute: 0,
            end_hour: 17,
            end_minute: 0,
            breaks: [],
          },
          language: "ar",
          theme: "dark",
          pause_on_low_battery: true,
          low_battery_threshold_pct: 20,
          meeting_mode_guard: true,
          preferred_monitor_index: null,
          monochrome_tray_icon: false,
        },
        snapshot: {
          phase: "armed",
          active_triggers: ["Hubstaff"],
          active_trigger_items: [
            {
              name: "Hubstaff",
              process_name: "HubstaffClient.exe",
              icon_data_url: iconUrl,
            },
          ],
          active_profile_label: "Hubstaff",
          active_threshold_secs: 600,
          idle_secs: 195,
          next_action_at_secs: 555,
          remaining_secs: 360,
          manual_paused: false,
          os_keep_awake_active: true,
          os_eco_qos_disabled: true,
          auto_session_elapsed_mins: 12,
          pre_cap_warning_mins: null,
          presentation_remaining_secs: 0,
          meeting_detected: false,
          battery_percent: 84,
          on_battery: false,
          nudges_today: 4,
          weekly_stats: [
            { date: "2026-12-26", nudges: 2, armed_mins: 90 },
            { date: "2026-12-27", nudges: 5, armed_mins: 240 },
            { date: "2026-12-28", nudges: 3, armed_mins: 160 },
            { date: "2026-12-29", nudges: 6, armed_mins: 310 },
            { date: "2026-12-30", nudges: 4, armed_mins: 210 },
            { date: "2026-12-31", nudges: 7, armed_mins: 360 },
            { date: "2027-01-01", nudges: 4, armed_mins: 120 },
          ],
          last_action_summary: "Auto-safe click x2 on verified Pane at (1280, 1060).",
          activity_log: [
            { timestamp: "09:42:10", level: "success", message: "Auto-safe click x2 on verified Pane at (1280, 1060)." },
            { timestamp: "09:30:02", level: "info", message: "Armed [Hubstaff] — active: Hubstaff" },
          ],
        },
        monitors: [
          { index: 0, label: "Display 1 (Primary • 1920×1080)", is_primary: true, x: 0, y: 0, width: 1920, height: 1080 },
          { index: 1, label: "Display 2 (2560×1440)", is_primary: false, x: 1920, y: 0, width: 2560, height: 1440 },
        ],
        runningProcs: [
          { process_name: "Code.exe", display_name: "Visual Studio Code", exe_path: "C:\\Code.exe", icon_data_url: iconUrl, has_window: true, pid: 101 },
          { process_name: "chrome.exe", display_name: "Google Chrome", exe_path: "C:\\chrome.exe", icon_data_url: iconUrl, has_window: true, pid: 102 },
          { process_name: "ms-teams.exe", display_name: "Microsoft Teams", exe_path: "C:\\ms-teams.exe", icon_data_url: iconUrl, has_window: true, pid: 103 },
          { process_name: "bgworker.exe", display_name: "bgworker", exe_path: null, icon_data_url: null, has_window: false, pid: 104 },
        ],
      };

      const listeners = new Map();
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: () => {},
      };
      window.__TAURI_INTERNALS__ = {
        transformCallback: (fn) => {
          const id = Math.floor(Math.random() * 1e9);
          listeners.set(id, fn);
          return id;
        },
        invoke: async (cmd, args = {}) => {
          switch (cmd) {
            case "plugin:event|listen":
              return 1;
            case "plugin:event|unlisten":
              return null;
            case "get_config":
              return structuredClone(state.config);
            case "save_config":
              state.config = structuredClone(args.config);
              return structuredClone(state.config);
            case "export_config_json":
              return JSON.stringify(state.config, null, 2);
            case "import_config_json": {
              const parsed = JSON.parse(args.raw);
              state.config = { ...state.config, ...parsed };
              return structuredClone(state.config);
            }
            case "get_engine_snapshot":
              return structuredClone(state.snapshot);
            case "list_running_processes":
              return structuredClone(state.runningProcs);
            case "list_monitors":
              return structuredClone(state.monitors);
            case "dry_run_safe_action":
              return {
                mode: args.mode || state.config.action_mode,
                would_click: true,
                target_x: 1310,
                target_y: 1058,
                control_type: "Pane",
                window_class: "Shell_TrayWnd",
                summary: "Dry-run verified: (1310, 1058) on Pane (Shell_TrayWnd) — safe to click.",
              };
            case "set_presentation_timer":
              state.snapshot.presentation_remaining_secs = (args.minutes || 0) * 60;
              state.snapshot.phase = args.minutes > 0 ? "presentation_override" : "armed";
              return structuredClone(state.snapshot);
            case "toggle_pause":
              state.snapshot.manual_paused = !state.snapshot.manual_paused;
              state.snapshot.phase = state.snapshot.manual_paused ? "paused" : "armed";
              return structuredClone(state.snapshot);
            case "trigger_test_nudge":
              return null;
            case "clear_activity_log":
              state.snapshot.activity_log = [];
              return structuredClone(state.snapshot);
            default:
              return null;
          }
        },
      };
    }, SAMPLE_ICON_DATA_URL);

    const consoleErrors = [];
    page.on("pageerror", (err) => consoleErrors.push(err.message));

    await page.goto(BASE_URL, { waitUntil: "networkidle" });

    // 1. Verify Arabic RTL default + Status Overview + Weekly Chart + Active App Icon
    assert.equal(await page.evaluate(() => document.documentElement.dir), "rtl");
    assert.equal(await page.evaluate(() => document.documentElement.lang), "ar");
    await page.locator(".status-time").waitFor();
    const chartCols = await page.locator(".chart-col").count();
    assert.equal(chartCols, 7, "Weekly chart must show 7 days");
    const activeChipImgs = await page.locator(".app-chip img").count();
    assert.equal(activeChipImgs, 1, "Active app chip must display native icon");

    // Dry-Run Safe Check (Tier 2 #23)
    await page.getByRole("button", { name: "معاينة بدون ضغط" }).click();
    await page.getByText("(1310, 1058) • Pane").waitFor();

    // Screenshot 1: Arabic Dark Overview
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "01_overview_ar_dark.png") });
    }

    // Presentation Quick Timer (Tier 2 #28)
    await page.getByRole("button", { name: "30د" }).click();
    await page.locator(".mini-status").getByText("وضع العرض").waitFor();
    await page.locator(".seg-group").getByRole("button", { name: "إيقاف" }).click();
    await page.locator(".mini-status").getByText("نشط ويراقب").waitFor();

    // Pause / Resume
    await page.locator(".status-top").getByRole("button", { name: "إيقاف" }).click();
    await page.locator(".mini-status").getByText("متوقف مؤقتاً").waitFor();
    await page.locator(".status-top").getByRole("button", { name: "استئناف" }).click();

    console.log("[E2E] PASS 1/5: Overview, RTL, Dry-Run, Weekly Chart, Presentation Timer, Pause/Resume");

    // 2. Apps & Visual Icon Picker + Per-App Profiles + Presets
    await page.locator(".sidebar").getByRole("button", { name: /التطبيقات/ }).click();
    await page.getByRole("button", { name: "التطبيقات المفتوحة" }).click();
    await page.getByText("Visual Studio Code").waitFor();

    // Verify native app icons render in the 2-column grid (3 windowed apps, background hidden by default)
    const gridIcons = await page.locator(".app-grid .app-card img").count();
    assert.equal(gridIcons, 3, "Expected 3 real app icons in open apps grid");

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "02_apps_picker_icons.png") });
    }

    // Add Visual Studio Code from visual picker
    await page.locator(".app-card", { hasText: "Visual Studio Code" }).getByRole("button").click();

    // Add Hubstaff from Tracker Presets (Tier 2 #21)
    await page.getByRole("button", { name: "قوالب التراكرز" }).click();
    await page.locator(".app-card", { hasText: "Hubstaff" }).getByRole("button").click();

    // Switch to My Apps and customize per-app profile + frontmost-only toggle (Tier 2 #16)
    await page.getByRole("button", { name: /تطبيقاتي/ }).click();
    await page.locator(".app-card-name", { hasText: "Visual Studio Code" }).waitFor();
    await page.locator(".app-card-name", { hasText: "Hubstaff" }).waitFor();
    await page.locator(".row-item", { hasText: "Visual Studio Code" }).getByRole("button", { name: "تخصيص" }).click();
    const profileSwitches = page.locator(".profile-box input[type='checkbox']");
    await profileSwitches.nth(0).check(); // only_when_frontmost
    await profileSwitches.nth(1).check(); // use_custom
    await page.locator(".profile-box").getByRole("button", { name: "5 د", exact: true }).click();
    await page.locator(".profile-box select").selectOption("micro_scroll");

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "03_my_apps_profile.png") });
    }

    console.log("[E2E] PASS 2/5: Visual App Picker w/ Icons, Presets, Frontmost-Only, Per-App Profiles");

    // 3. Work Hours & Blackout Breaks (Tier 2 #17)
    await page.locator(".sidebar").getByRole("button", { name: /ساعات العمل/ }).click();
    await page.getByRole("button", { name: "الأحد – الخميس" }).click();
    await page.getByRole("button", { name: "إضافة استراحة" }).click();
    await page.locator("input[value='استراحة الغداء']").waitFor();

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "04_work_hours_breaks.png") });
    }

    console.log("[E2E] PASS 3/5: Work Hours Presets & Blackout Breaks");

    // 4. Preferences, Multi-Monitor, Guards, JSON Export/Import & Theme/Language Toggle
    await page.locator(".sidebar").getByRole("button", { name: /الإعدادات والأمان/ }).click();
    await page.getByText("تمرير خفيف ±1").click();
    await page.getByText("مكان فاضي تلقائي").click();
    const monitorOpts = await page.locator("select").first().locator("option").count();
    assert.equal(monitorOpts, 3, "Expected Auto + 2 monitors in multi-monitor selector");

    // Test JSON Import roundtrip (Tier 2 #24)
    await page.getByRole("button", { name: "استيراد JSON" }).click();
    await page.locator("textarea").fill(JSON.stringify({ monochrome_tray_icon: true, idle_threshold_secs: 900 }));
    await page.getByRole("button", { name: "تطبيق الإعدادات" }).click();

    // Switch to English + Light mode and verify LTR + Light theme
    await page.locator(".footer-tools").getByRole("button", { name: "EN" }).click();
    await page.locator(".footer-tools").getByRole("button", { name: "Light" }).click();
    assert.equal(await page.evaluate(() => document.documentElement.dir), "ltr");
    assert.equal(await page.evaluate(() => document.documentElement.getAttribute("data-theme")), "light");

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "05_prefs_en_light.png") });
    }

    console.log("[E2E] PASS 4/5: Safe Modes, Multi-Monitor, JSON Import, EN LTR & Light Theme");

    // 5. Local Activity Log
    await page.locator(".sidebar").getByRole("button", { name: /Log/ }).click();
    assert.equal(await page.locator(".log-item").count(), 2);
    await page.getByRole("button", { name: "Clear" }).click();
    await page.getByText("No activity logged yet.").waitFor();

    console.log("[E2E] PASS 5/5: Activity Log & Clear");

    assert.equal(consoleErrors.length, 0, `Unexpected page errors: ${consoleErrors.join("; ")}`);
    console.log("\n[E2E] ALL 5 LOCAL END-TO-END SUITES PASSED WITH ZERO ERRORS!");
  } finally {
    if (browser) await browser.close();
    vite.kill("SIGTERM");
  }
}

run().catch((err) => {
  console.error("[E2E] FAILED:", err);
  process.exit(1);
});
