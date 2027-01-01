use chrono::{Duration, Local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyStat {
    pub date: String,
    pub nudges: u32,
    pub armed_mins: u32,
    #[serde(default)]
    pub clicks_sent: u32,
    #[serde(default)]
    pub yields: u32,
    #[serde(default)]
    pub per_app_mins: BTreeMap<String, u32>,
    #[serde(default)]
    pub per_mode_counts: BTreeMap<String, u32>,
    #[serde(default = "default_hourly")]
    pub hourly_nudges: Vec<u32>,
}

fn default_hourly() -> Vec<u32> {
    vec![0; 24]
}

impl DailyStat {
    pub fn empty(date: String) -> Self {
        Self {
            date,
            nudges: 0,
            armed_mins: 0,
            clicks_sent: 0,
            yields: 0,
            per_app_mins: BTreeMap::new(),
            per_mode_counts: BTreeMap::new(),
            hourly_nudges: default_hourly(),
        }
    }

    fn ensure_hourly(&mut self) {
        if self.hourly_nudges.len() != 24 {
            self.hourly_nudges.resize(24, 0);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBreakdownItem {
    pub name: String,
    pub armed_mins: u32,
    pub share_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeBreakdownItem {
    pub mode: String,
    pub count: u32,
    pub share_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsReport {
    pub range_days: u32,
    pub total_armed_mins: u32,
    pub total_nudges: u32,
    pub total_clicks: u32,
    pub total_yields: u32,
    pub active_days: u32,
    pub current_streak_days: u32,
    pub avg_daily_armed_mins: u32,
    pub peak_hour: Option<u8>,
    pub top_app: Option<String>,
    pub daily: Vec<DailyStat>,
    pub app_breakdown: Vec<AppBreakdownItem>,
    pub mode_breakdown: Vec<ModeBreakdownItem>,
    pub hourly_totals: Vec<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatsStore {
    pub days: BTreeMap<String, DailyStat>,
}

impl StatsStore {
    pub fn stats_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("Cortado").join("stats.json")
    }

    pub fn load() -> Self {
        let path = Self::stats_path();
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(mut store) = serde_json::from_str::<StatsStore>(&raw) {
                for stat in store.days.values_mut() {
                    stat.ensure_hourly();
                }
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::stats_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn clear(&mut self) {
        self.days.clear();
        self.save();
    }

    fn today_key() -> String {
        Local::now().format("%Y-%m-%d").to_string()
    }

    pub fn record_action(&mut self, mode: &str, clicks_sent: u8, yielded_to_user: bool) {
        let now = Local::now();
        let key = now.format("%Y-%m-%d").to_string();
        let hour = (now.format("%H").to_string().parse::<usize>().unwrap_or(0)).min(23);
        let entry = self
            .days
            .entry(key.clone())
            .or_insert_with(|| DailyStat::empty(key));
        entry.ensure_hourly();

        if yielded_to_user {
            entry.yields = entry.yields.saturating_add(1);
        }
        entry.nudges = entry.nudges.saturating_add(1);
        entry.clicks_sent = entry.clicks_sent.saturating_add(clicks_sent as u32);
        entry.hourly_nudges[hour] = entry.hourly_nudges[hour].saturating_add(1);
        *entry.per_mode_counts.entry(mode.to_string()).or_insert(0) += 1;

        self.prune_old();
        self.save();
    }

    pub fn record_yield_only(&mut self) {
        let key = Self::today_key();
        let entry = self
            .days
            .entry(key.clone())
            .or_insert_with(|| DailyStat::empty(key));
        entry.yields = entry.yields.saturating_add(1);
        self.prune_old();
        self.save();
    }

    pub fn record_armed_minute(&mut self, active_apps: &[String]) {
        let key = Self::today_key();
        let entry = self
            .days
            .entry(key.clone())
            .or_insert_with(|| DailyStat::empty(key));
        entry.armed_mins = entry.armed_mins.saturating_add(1);
        for app in active_apps {
            *entry.per_app_mins.entry(app.clone()).or_insert(0) += 1;
        }
        self.prune_old();
        self.save();
    }

    pub fn today_nudges(&self) -> u32 {
        self.days
            .get(&Self::today_key())
            .map(|d| d.nudges)
            .unwrap_or(0)
    }

    pub fn last_n_days(&self, n: u32) -> Vec<DailyStat> {
        let count = n.clamp(1, 90) as i64;
        let today = Local::now().date_naive();
        (0..count)
            .rev()
            .map(|offset| {
                let d = (today - Duration::days(offset))
                    .format("%Y-%m-%d")
                    .to_string();
                let mut stat = self
                    .days
                    .get(&d)
                    .cloned()
                    .unwrap_or_else(|| DailyStat::empty(d));
                stat.ensure_hourly();
                stat
            })
            .collect()
    }

    pub fn last_7_days(&self) -> Vec<DailyStat> {
        self.last_n_days(7)
    }

    pub fn build_report(&self, range_days: u32) -> AnalyticsReport {
        let clamped = range_days.clamp(1, 90);
        let daily = self.last_n_days(clamped);

        let mut total_armed_mins = 0u32;
        let mut total_nudges = 0u32;
        let mut total_clicks = 0u32;
        let mut total_yields = 0u32;
        let mut active_days = 0u32;
        let mut app_totals: BTreeMap<String, u32> = BTreeMap::new();
        let mut mode_totals: BTreeMap<String, u32> = BTreeMap::new();
        let mut hourly_totals = vec![0u32; 24];

        for day in &daily {
            total_armed_mins = total_armed_mins.saturating_add(day.armed_mins);
            total_nudges = total_nudges.saturating_add(day.nudges);
            total_clicks = total_clicks.saturating_add(day.clicks_sent);
            total_yields = total_yields.saturating_add(day.yields);
            if day.armed_mins > 0 || day.nudges > 0 {
                active_days += 1;
            }
            for (app, mins) in &day.per_app_mins {
                *app_totals.entry(app.clone()).or_insert(0) += *mins;
            }
            for (mode, cnt) in &day.per_mode_counts {
                *mode_totals.entry(mode.clone()).or_insert(0) += *cnt;
            }
            for (h, cnt) in day.hourly_nudges.iter().take(24).enumerate() {
                hourly_totals[h] = hourly_totals[h].saturating_add(*cnt);
            }
        }

        // Compute current consecutive active-day streak ending today (or yesterday if today just started)
        let mut current_streak_days = 0u32;
        let today = Local::now().date_naive();
        for offset in 0..90 {
            let key = (today - Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            let active = self
                .days
                .get(&key)
                .map(|d| d.armed_mins > 0 || d.nudges > 0)
                .unwrap_or(false);
            if active {
                current_streak_days += 1;
            } else if offset == 0 {
                // Allow streak to continue from yesterday if user hasn't armed yet today
                continue;
            } else {
                break;
            }
        }

        let avg_daily_armed_mins = if active_days > 0 {
            total_armed_mins / active_days
        } else {
            0
        };

        let peak_hour = hourly_totals
            .iter()
            .enumerate()
            .filter(|(_, &c)| c > 0)
            .max_by_key(|(_, &c)| c)
            .map(|(h, _)| h as u8);

        let app_sum: u32 = app_totals.values().copied().sum::<u32>().max(1);
        let mut app_breakdown: Vec<AppBreakdownItem> = app_totals
            .into_iter()
            .map(|(name, armed_mins)| AppBreakdownItem {
                name,
                armed_mins,
                share_pct: ((armed_mins as f64 / app_sum as f64) * 100.0).round() as u8,
            })
            .collect();
        app_breakdown.sort_by(|a, b| b.armed_mins.cmp(&a.armed_mins));

        let top_app = app_breakdown.first().map(|a| a.name.clone());

        let mode_sum: u32 = mode_totals.values().copied().sum::<u32>().max(1);
        let mut mode_breakdown: Vec<ModeBreakdownItem> = mode_totals
            .into_iter()
            .map(|(mode, count)| ModeBreakdownItem {
                mode,
                count,
                share_pct: ((count as f64 / mode_sum as f64) * 100.0).round() as u8,
            })
            .collect();
        mode_breakdown.sort_by(|a, b| b.count.cmp(&a.count));

        AnalyticsReport {
            range_days: clamped,
            total_armed_mins,
            total_nudges,
            total_clicks,
            total_yields,
            active_days,
            current_streak_days,
            avg_daily_armed_mins,
            peak_hour,
            top_app,
            daily,
            app_breakdown,
            mode_breakdown,
            hourly_totals,
        }
    }

    pub fn export_csv(&self, range_days: u32) -> String {
        let report = self.build_report(range_days);
        let mut out = String::from("date,armed_mins,pulses,safe_clicks,instant_yields\n");
        for d in &report.daily {
            out.push_str(&format!(
                "{},{},{},{},{}\n",
                d.date, d.armed_mins, d.nudges, d.clicks_sent, d.yields
            ));
        }
        out
    }

    pub fn export_markdown(&self, range_days: u32) -> String {
        let r = self.build_report(range_days);
        let hrs = r.total_armed_mins / 60;
        let mins = r.total_armed_mins % 60;
        let mut out = format!(
            "# Cortado Activity Report (Last {} Days)\n\n\
            - **Total Armed Time:** {}h {:02}m ({} active days)\n\
            - **Safe Pulses:** {} ({} safe clicks)\n\
            - **Instant User Yields:** {}\n\
            - **Current Streak:** {} days\n",
            r.range_days,
            hrs,
            mins,
            r.active_days,
            r.total_nudges,
            r.total_clicks,
            r.total_yields,
            r.current_streak_days
        );
        if let Some(top) = &r.top_app {
            out.push_str(&format!("- **Top Trigger App:** {}\n", top));
        }
        if let Some(peak) = r.peak_hour {
            out.push_str(&format!("- **Peak Activity Hour:** {:02}:00\n", peak));
        }
        out.push_str("\n## Daily Breakdown\n\n| Date | Armed (min) | Pulses | Safe Clicks | Yields |\n| --- | ---: | ---: | ---: | ---: |\n");
        for d in &r.daily {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                d.date, d.armed_mins, d.nudges, d.clicks_sent, d.yields
            ));
        }
        out
    }

    fn prune_old(&mut self) {
        let cutoff = (Local::now().date_naive() - Duration::days(90))
            .format("%Y-%m-%d")
            .to_string();
        self.days.retain(|k, _| *k >= cutoff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_7_days_always_returns_seven_dense_entries() {
        let mut store = StatsStore::default();
        let today = StatsStore::today_key();
        let mut stat = DailyStat::empty(today.clone());
        stat.nudges = 4;
        stat.armed_mins = 42;
        stat.clicks_sent = 6;
        stat.yields = 1;
        stat.per_app_mins.insert("Hubstaff".into(), 30);
        stat.per_app_mins.insert("Teams".into(), 12);
        stat.per_mode_counts.insert("auto_empty_space".into(), 4);
        stat.hourly_nudges[14] = 3;
        store.days.insert(today, stat);

        let series = store.last_7_days();
        assert_eq!(series.len(), 7);
        assert_eq!(series.last().unwrap().nudges, 4);
        assert_eq!(series.last().unwrap().armed_mins, 42);

        let report = store.build_report(7);
        assert_eq!(report.total_armed_mins, 42);
        assert_eq!(report.total_clicks, 6);
        assert_eq!(report.total_yields, 1);
        assert_eq!(report.peak_hour, Some(14));
        assert_eq!(report.top_app.as_deref(), Some("Hubstaff"));
        assert!(store.export_csv(7).contains(",42,4,6,1"));
        assert!(store.export_markdown(7).contains("Hubstaff"));
    }
}
