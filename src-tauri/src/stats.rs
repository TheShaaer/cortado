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
            if let Ok(store) = serde_json::from_str::<StatsStore>(&raw) {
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

    fn today_key() -> String {
        Local::now().format("%Y-%m-%d").to_string()
    }

    pub fn record_nudge(&mut self) {
        let key = Self::today_key();
        let entry = self.days.entry(key.clone()).or_insert_with(|| DailyStat {
            date: key,
            nudges: 0,
            armed_mins: 0,
        });
        entry.nudges = entry.nudges.saturating_add(1);
        self.prune_old();
        self.save();
    }

    pub fn record_armed_minute(&mut self) {
        let key = Self::today_key();
        let entry = self.days.entry(key.clone()).or_insert_with(|| DailyStat {
            date: key,
            nudges: 0,
            armed_mins: 0,
        });
        entry.armed_mins = entry.armed_mins.saturating_add(1);
        self.prune_old();
        self.save();
    }

    pub fn today_nudges(&self) -> u32 {
        self.days
            .get(&Self::today_key())
            .map(|d| d.nudges)
            .unwrap_or(0)
    }

    /// Returns a dense 7-day window (oldest -> today) for clean chart rendering.
    pub fn last_7_days(&self) -> Vec<DailyStat> {
        let today = Local::now().date_naive();
        (0..7)
            .rev()
            .map(|offset| {
                let d = (today - Duration::days(offset)).format("%Y-%m-%d").to_string();
                self.days.get(&d).cloned().unwrap_or(DailyStat {
                    date: d,
                    nudges: 0,
                    armed_mins: 0,
                })
            })
            .collect()
    }

    fn prune_old(&mut self) {
        let cutoff = (Local::now().date_naive() - Duration::days(30))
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
        store.days.insert(
            StatsStore::today_key(),
            DailyStat {
                date: StatsStore::today_key(),
                nudges: 4,
                armed_mins: 42,
            },
        );
        let series = store.last_7_days();
        assert_eq!(series.len(), 7);
        assert_eq!(series.last().unwrap().nudges, 4);
        assert_eq!(series.last().unwrap().armed_mins, 42);
    }
}
