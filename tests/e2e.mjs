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
  if (SCREENSHOT_DIR) fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
  try {
    await waitForServer(BASE_URL);
    console.log("[E2E] Vite server ready:", BASE_URL);

    // Edge remains the default. This exercises the web UI with mocked IPC.
    const executablePath = process.env.E2E_BROWSER_PATH;
    browser = await chromium.launch({
      ...(executablePath ? { executablePath } : { channel: "msedge" }),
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
          { index: 1, label: "Display 2 (2560×1440)", is_primary: false, x: -2560, y: -120, width: 2560, height: 1440 },
        ],
        runningProcs: [
          { process_name: "Code.exe", display_name: "Visual Studio Code", exe_path: "C:\\Code.exe", icon_data_url: iconUrl, has_window: true, pid: 101 },
          { process_name: "chrome.exe", display_name: "Google Chrome", exe_path: "C:\\chrome.exe", icon_data_url: iconUrl, has_window: true, pid: 102 },
          { process_name: "ms-teams.exe", display_name: "Microsoft Teams", exe_path: "C:\\ms-teams.exe", icon_data_url: iconUrl, has_window: true, pid: 103 },
          { process_name: "bgworker.exe", display_name: "bgworker", exe_path: null, icon_data_url: null, has_window: false, pid: 104 },
        ],
      };

      const callbacks = new Map();
      const subscriptions = new Map();
      const calls = [];
      let nextId = 0;
      let dryRunOverride = null;
      window.testBackend = {
        state,
        calls,
        setDryRun: (result) => { dryRunOverride = result; },
        emitSnapshot: (patch) => {
          Object.assign(state.snapshot, patch);
          for (const [id, subscription] of subscriptions) {
            if (subscription.event === "engine-state") {
              callbacks.get(subscription.handler)?.({
                id, event: subscription.event, payload: structuredClone(state.snapshot),
              });
            }
          }
        },
      };
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: (_event, id) => subscriptions.delete(id),
      };
      window.__TAURI_INTERNALS__ = {
        transformCallback: (fn) => {
          const id = ++nextId;
          callbacks.set(id, fn);
          return id;
        },
        invoke: async (cmd, args = {}) => {
          calls.push({ cmd, args: structuredClone(args) });
          switch (cmd) {
            case "plugin:event|listen": {
              const id = ++nextId;
              subscriptions.set(id, args);
              return id;
            }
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
            case "get_analytics_report": {
              const days = args.days || 7;
              return {
                range_days: days,
                total_armed_mins: 510,
                total_nudges: 31,
                total_clicks: 44,
                total_yields: 5,
                active_days: 6,
                current_streak_days: 5,
                avg_daily_armed_mins: 85,
                peak_hour: 14,
                top_app: "Hubstaff",
                daily: state.snapshot.weekly_stats.map((d) => ({
                  ...d,
                  clicks_sent: d.nudges * 2,
                  yields: 1,
                })),
                app_breakdown: [
                  { name: "Hubstaff", armed_mins: 320, share_pct: 63 },
                  { name: "Visual Studio Code", armed_mins: 130, share_pct: 25 },
                  { name: "Microsoft Teams", armed_mins: 60, share_pct: 12 },
                ],
                mode_breakdown: [
                  { mode: "auto_empty_space", count: 20, share_pct: 65 },
                  { mode: "move_only", count: 7, share_pct: 22 },
                  { mode: "micro_scroll", count: 4, share_pct: 13 },
                ],
                hourly_totals: [0,0,0,0,0,0,0,0,1,4,5,3,2,1,7,4,3,1,0,0,0,0,0,0],
              };
            }
            case "export_report_csv":
              return "date,armed_mins,pulses,safe_clicks,instant_yields\n2027-01-01,120,4,8,1\n";
            case "export_report_markdown":
              return "# Cortado Activity Report\n";
            case "reset_analytics":
              state.snapshot.nudges_today = 0;
              return structuredClone(state.snapshot);
            case "list_running_processes":
              return structuredClone(state.runningProcs);
            case "list_monitors":
              return structuredClone(state.monitors);
            case "dry_run_safe_action":
              return dryRunOverride ?? {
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
              throw new Error(`Unexpected mock IPC command: ${cmd}`);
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

    console.log("[E2E] PASS 1/8: Overview, RTL, Dry-Run, Weekly Chart, Presentation Timer, Pause/Resume");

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

    console.log("[E2E] PASS 2/8: Visual App Picker w/ Icons, Presets, Frontmost-Only, Per-App Profiles");

    // 3. Work Hours & Blackout Breaks (Tier 2 #17)
    await page.locator(".sidebar").getByRole("button", { name: /ساعات العمل/ }).click();
    await page.getByRole("button", { name: "الأحد – الخميس" }).click();
    await page.getByRole("button", { name: "إضافة استراحة" }).click();
    await page.locator("input[value='استراحة الغداء']").waitFor();
    const schedule = await page.evaluate(() => window.testBackend.state.config.work_schedule);
    assert.deepEqual(schedule.days, [true, true, true, true, false, false, true]);
    assert.equal(schedule.breaks.length, 1);
    assert.equal(schedule.breaks[0].label, "استراحة الغداء");

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "04_work_hours_breaks.png") });
    }

    console.log("[E2E] PASS 3/8: Work Hours Presets & Blackout Breaks");

    // 4. Preferences (3 Zero-Scroll Sub-Tabs), Multi-Monitor, Guards, JSON Export/Import & Theme/Language Toggle
    await page.locator(".sidebar").getByRole("button", { name: /الإعدادات والأمان/ }).click();
    await page.getByText("تمرير خفيف ±1").click();
    await page.getByText("مكان فاضي تلقائي").click();
    const monitorOpts = await page.locator("select").first().locator("option").count();
    assert.equal(monitorOpts, 3, "Expected Auto + 2 monitors in multi-monitor selector");
    await page.locator("select").first().selectOption("1");
    assert.equal(await page.evaluate(() => window.testBackend.state.config.preferred_monitor_index), 1);

    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "05a_prefs_action_ar_dark.png") });
    }

    // Switch to System & Backup sub-tab for JSON Import roundtrip
    await page.getByRole("tab", { name: "النظام والنسخ" }).click();
    await page.getByRole("button", { name: "استيراد JSON" }).click();
    await page.locator("textarea").fill(JSON.stringify({ monochrome_tray_icon: true, idle_threshold_secs: 900 }));
    await page.getByRole("button", { name: "تطبيق الإعدادات" }).click();

    // Verify Reports in Arabic Dark mode before toggling EN Light
    await page.locator(".sidebar").getByRole("button", { name: /التقارير/ }).click();
    await page.locator(".kpi-cell").first().waitFor();
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "07a_reports_summary_ar_dark.png") });
    }
    await page.getByRole("tab", { name: "التفاصيل والساعات" }).click();
    assert.equal(await page.locator(".hourly-col").count(), 24, "Expected 24 hourly bars");
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "07b_reports_breakdown_ar_dark.png") });
    }

    // Switch to English + Light mode and verify LTR + Light theme
    await page.locator(".footer-tools").getByRole("button", { name: "EN" }).click();
    await page.locator(".footer-tools").getByRole("button", { name: "Light" }).click();
    assert.equal(await page.evaluate(() => document.documentElement.dir), "ltr");
    assert.equal(await page.evaluate(() => document.documentElement.getAttribute("data-theme")), "light");
    await page.waitForTimeout(180);

    // 5. Reports & Analytics Charts (EN Light)
    await page.getByRole("tab", { name: "Summary" }).click();
    assert.equal(await page.locator(".kpi-cell").count(), 4, "Expected 4 KPI cells");
    await page.getByRole("button", { name: "30d" }).click();
    await page.getByRole("button", { name: "CSV" }).click();
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "07_reports_analytics.png") });
    }

    // Capture Preferences (Smart Guards) in EN Light
    await page.locator(".sidebar").getByRole("button", { name: /Preferences/ }).click();
    await page.getByRole("tab", { name: "Smart Guards" }).click();
    await page.waitForTimeout(120);
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "05_prefs_en_light.png") });
    }
    console.log("[E2E] PASS 4/8: Safe Modes, Multi-Monitor, JSON Import, EN LTR & Light Theme");
    console.log("[E2E] PASS 5/9: Reports, Unified KPI Strip, Bar+Donut Bento, 24h Distribution & CSV Export");

    // 6. Local Activity Log
    await page.locator(".sidebar").getByRole("button", { name: /Log/ }).click();
    assert.equal(await page.locator(".log-item").count(), 2);
    await page.getByRole("button", { name: "Clear" }).click();
    await page.getByText("No activity logged yet.").waitFor();

    console.log("[E2E] PASS 6/9: Activity Log & Clear");

    // Verify live engine-state events and the negative dry-run result through the UI.
    await page.locator(".sidebar").getByRole("button", { name: /Status/ }).click();
    await page.evaluate(() => window.testBackend.emitSnapshot({
      phase: "armed", idle_secs: 20, remaining_secs: 25, meeting_detected: true,
    }));
    await page.getByText("Camera/mic active — clicks suppressed automatically").waitFor();
    assert.equal(await page.locator(".status-time").textContent(), "00:25");
    await page.evaluate(() => window.testBackend.emitSnapshot({
      phase: "in_break", idle_secs: 21, meeting_detected: false,
    }));
    await page.locator(".notice.blue").waitFor({ state: "detached" });
    await page.locator(".mini-status").getByText("On Break", { exact: true }).waitFor();
    assert.equal(await page.locator(".status-time").textContent(), "00:21");
    await page.evaluate(() => window.testBackend.setDryRun({
      mode: "auto_empty_space", would_click: false, target_x: null, target_y: null,
      control_type: "FallbackMoveOnly", window_class: "None",
      summary: "No empty space verified — would fall back to move-only.",
    }));
    const beforePreview = await page.evaluate(() => window.testBackend.calls.length);
    await page.locator(".status-top .btn").nth(1).click();
    await page.getByText("No empty space verified — would fall back to move-only.").waitFor();
    assert.equal(await page.locator(".notice .badge").count(), 0);
    assert.deepEqual(await page.evaluate((offset) => window.testBackend.calls.slice(offset), beforePreview),
      [{ cmd: "dry_run_safe_action", args: { mode: "auto_empty_space" } }]);
    console.log("[E2E] PASS 6/8: Engine events, meeting and blackout rendering, read-only dry-run IPC");

    // Verify actual PNG decode, the null-icon fallback, and responsive grid layout.
    await page.locator(".sidebar").getByRole("button", { name: /^Apps/ }).click();
    await page.getByRole("button", { name: "Running Apps", exact: true }).click();
    await page.getByText("Google Chrome").waitFor();
    await page.waitForFunction(() => [...document.querySelectorAll(".app-grid img")]
      .every((img) => img.complete && img.naturalWidth === 32 && img.naturalHeight === 32));
    await page.getByText("Show background processes").click();
    await page.locator(".app-card", { hasText: "bgworker" }).locator(".app-icon-fallback").waitFor();
    const overflowingWidths = [];
    const regressions = [];
    for (const [width, height, columns] of [[880, 640, 2], [760, 540, 2], [640, 540, 1]]) {
      await page.setViewportSize({ width, height });
      const layout = await page.locator(".app-grid").evaluate((grid) => ({
        columns: getComputedStyle(grid).gridTemplateColumns.split(" ").length,
        right: grid.getBoundingClientRect().right,
        left: grid.getBoundingClientRect().left,
        scrollWidth: grid.scrollWidth,
        clientWidth: grid.clientWidth,
      }));
      assert.equal(layout.columns, columns, `Unexpected grid at ${width}px`);
      if (layout.left < 0 || layout.right > width + 1 || layout.scrollWidth > layout.clientWidth + 1) {
        overflowingWidths.push(width);
        if (SCREENSHOT_DIR) {
          await page.screenshot({ path: path.join(SCREENSHOT_DIR, `06_apps_overflow_${width}.png`) });
        }
      }
      console.log(`[E2E] Grid at ${width}×${height}: ${JSON.stringify(layout)}`);
    }
    if (overflowingWidths.length > 0) {
      regressions.push(`Running Apps grid overflows at widths: ${overflowingWidths.join(", ")}`);
    } else {
      console.log("[E2E] PASS 7/8: PNG decode/fallback and responsive layout");
    }

    // Visible activity alone cannot justify a claim that an opted-out guard is suppressing clicks.
    await page.locator(".sidebar").getByRole("button", { name: /Preferences/ }).click();
    await page.getByRole("tab", { name: "Smart Guards" }).click();
    const guardRow = page.locator(".flat-row", { hasText: "Meeting Guard (Camera / Mic)" });
    await guardRow.getByRole("checkbox").uncheck();
    assert.equal(await page.evaluate(() => window.testBackend.state.config.meeting_mode_guard), false);
    await page.locator(".sidebar").getByRole("button", { name: /Status/ }).click();
    await page.evaluate(() => window.testBackend.emitSnapshot({
      phase: "armed", meeting_detected: true, remaining_secs: 15,
    }));
    await page.getByText("00:15", { exact: true }).waitFor();
    const unsupportedClaim = await page.getByText("Camera/mic active — clicks suppressed automatically").count();
    if (unsupportedClaim > 0) {
      regressions.push("Meeting banner claims clicks are suppressed with the Meeting Guard disabled");
    } else {
      console.log("[E2E] PASS 8/8: Disabled meeting guard never claims to suppress clicks");
    }

    assert.equal(consoleErrors.length, 0, `Unexpected page errors: ${consoleErrors.join("; ")}`);
    assert.deepEqual(regressions, [], "Browser acceptance regressions");
    console.log("\n[E2E] ALL 8 MOCKED BROWSER SCENARIOS PASSED");
  } finally {
    if (browser) await browser.close();
    vite.kill("SIGTERM");
  }
}

run().catch((err) => {
  console.error("[E2E] FAILED:", err);
  process.exit(1);
});
