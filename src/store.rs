//! The SQLite file: one row per sample.

use rusqlite::{Connection, OptionalExtension, Result, Row, named_params};
use std::path::Path;

pub const KEEP_DAYS: i64 = 30;

/// One sample, averaged over its interval. None means the Mac did not report it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    /// Unix seconds at the end of the interval.
    pub ts: i64,
    pub heat_level: Option<i64>,
    pub cores_avg: Option<f64>,
    pub cores_min: Option<i64>,
    pub fast_cores_avg: Option<f64>,
    /// Speed of the quickest fast core while it was working.
    pub top_mhz: Option<i64>,
    pub cpu_pct: f64,
    pub gpu_pct: f64,
    pub cpu_c: Option<f64>,
    pub gpu_c: Option<f64>,
    pub hottest_c: Option<f64>,
    pub hottest_key: Option<String>,
    pub battery_c: Option<f64>,
    pub fan0_rpm: Option<i64>,
    pub fan1_rpm: Option<i64>,
    pub chip_w: f64,
    pub cpu_w: f64,
    pub gpu_w: f64,
    pub system_w: f64,
    pub adapter_w: Option<f64>,
}

const COLUMNS: &str = "ts, heat_level, cores_avg, cores_min, fast_cores_avg, top_mhz, cpu_pct, gpu_pct, cpu_c, gpu_c, \
     hottest_c, hottest_key, battery_c, fan0_rpm, fan1_rpm, chip_w, cpu_w, gpu_w, system_w, adapter_w";

/// One line of the history table: averages, with the worst heat level and fewest cores.
#[derive(Debug, PartialEq)]
pub struct Bucket {
    pub time: String,
    pub heat_level: Option<i64>,
    pub cores_avg: Option<f64>,
    pub cores_min: Option<i64>,
    pub top_mhz: Option<f64>,
    pub cpu_pct: f64,
    pub gpu_pct: f64,
    pub cpu_c: Option<f64>,
    pub hottest_c: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub chip_w: f64,
    pub system_w: f64,
}

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS samples (
                 ts INTEGER PRIMARY KEY,
                 heat_level INTEGER, cores_avg REAL, cores_min INTEGER, fast_cores_avg REAL, top_mhz INTEGER,
                 cpu_pct REAL NOT NULL, gpu_pct REAL NOT NULL,
                 cpu_c REAL, gpu_c REAL, hottest_c REAL, hottest_key TEXT, battery_c REAL,
                 fan0_rpm INTEGER, fan1_rpm INTEGER,
                 chip_w REAL NOT NULL, cpu_w REAL NOT NULL, gpu_w REAL NOT NULL, system_w REAL NOT NULL, adapter_w REAL
             );",
        )?;
        Ok(Self(db))
    }

    pub fn add(&self, s: &Sample) -> Result<()> {
        self.0
            .prepare_cached(&format!(
                "INSERT OR REPLACE INTO samples ({COLUMNS}) VALUES (:ts, :heat, :cores, :cmin, :fast, :mhz, :cpu, :gpu, \
                 :cpu_c, :gpu_c, :hot, :hot_key, :batt, :fan0, :fan1, :chip_w, :cpu_w, :gpu_w, :sys_w, :adapter)"
            ))?
            .execute(named_params! {
                ":ts": s.ts, ":heat": s.heat_level, ":cores": s.cores_avg, ":cmin": s.cores_min,
                ":fast": s.fast_cores_avg, ":mhz": s.top_mhz, ":cpu": s.cpu_pct, ":gpu": s.gpu_pct,
                ":cpu_c": s.cpu_c, ":gpu_c": s.gpu_c, ":hot": s.hottest_c, ":hot_key": s.hottest_key,
                ":batt": s.battery_c, ":fan0": s.fan0_rpm, ":fan1": s.fan1_rpm, ":chip_w": s.chip_w,
                ":cpu_w": s.cpu_w, ":gpu_w": s.gpu_w, ":sys_w": s.system_w, ":adapter": s.adapter_w,
            })?;
        Ok(())
    }

    /// Deletes samples older than KEEP_DAYS. Returns how many.
    pub fn prune(&self, now: i64) -> Result<usize> {
        self.0.execute("DELETE FROM samples WHERE ts < ?1", [now - KEEP_DAYS * 86_400])
    }

    pub fn latest(&self) -> Result<Option<Sample>> {
        self.0
            .query_row(&format!("SELECT {COLUMNS} FROM samples ORDER BY ts DESC LIMIT 1"), [], sample)
            .optional()
    }

    /// Samples since `from`, grouped into `width` second steps, oldest first.
    pub fn history(&self, from: i64, width: i64) -> Result<Vec<Bucket>> {
        self.0
            .prepare(
                "SELECT strftime('%m-%d %H:%M', ts / ?2 * ?2, 'unixepoch', 'localtime'),
                        max(heat_level), avg(cores_avg), min(cores_min), avg(top_mhz), avg(cpu_pct), avg(gpu_pct),
                        avg(cpu_c), max(hottest_c), avg((fan0_rpm + coalesce(fan1_rpm, fan0_rpm)) / 2.0),
                        avg(chip_w), avg(system_w)
                 FROM samples WHERE ts >= ?1 GROUP BY ts / ?2 ORDER BY ts / ?2",
            )?
            .query_map([from, width], |r| {
                Ok(Bucket {
                    time: r.get(0)?,
                    heat_level: r.get(1)?,
                    cores_avg: r.get(2)?,
                    cores_min: r.get(3)?,
                    top_mhz: r.get(4)?,
                    cpu_pct: r.get(5)?,
                    gpu_pct: r.get(6)?,
                    cpu_c: r.get(7)?,
                    hottest_c: r.get(8)?,
                    fan_rpm: r.get(9)?,
                    chip_w: r.get(10)?,
                    system_w: r.get(11)?,
                })
            })?
            .collect()
    }
}

// Reads by position, in COLUMNS order.
fn sample(r: &Row) -> Result<Sample> {
    Ok(Sample {
        ts: r.get(0)?,
        heat_level: r.get(1)?,
        cores_avg: r.get(2)?,
        cores_min: r.get(3)?,
        fast_cores_avg: r.get(4)?,
        top_mhz: r.get(5)?,
        cpu_pct: r.get(6)?,
        gpu_pct: r.get(7)?,
        cpu_c: r.get(8)?,
        gpu_c: r.get(9)?,
        hottest_c: r.get(10)?,
        hottest_key: r.get(11)?,
        battery_c: r.get(12)?,
        fan0_rpm: r.get(13)?,
        fan1_rpm: r.get(14)?,
        chip_w: r.get(15)?,
        cpu_w: r.get(16)?,
        gpu_w: r.get(17)?,
        system_w: r.get(18)?,
        adapter_w: r.get(19)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::prepare(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn full(ts: i64) -> Sample {
        // Every value differs, so a swapped column shows up.
        Sample {
            ts,
            heat_level: Some(1),
            cores_avg: Some(7.9),
            cores_min: Some(6),
            fast_cores_avg: Some(3.9),
            top_mhz: Some(1800),
            cpu_pct: 32.0,
            gpu_pct: 50.0,
            cpu_c: Some(70.0),
            gpu_c: Some(69.0),
            hottest_c: Some(79.6),
            hottest_key: Some("TVXX".into()),
            battery_c: Some(36.6),
            fan0_rpm: Some(4949),
            fan1_rpm: Some(5320),
            chip_w: 23.6,
            cpu_w: 4.2,
            gpu_w: 8.5,
            system_w: 34.1,
            adapter_w: Some(37.4),
        }
    }

    #[test]
    fn a_sample_comes_back_as_it_went_in() {
        let db = store();
        assert_eq!(db.latest().unwrap(), None);
        db.add(&full(1000)).unwrap();
        assert_eq!(db.latest().unwrap(), Some(full(1000)));
        let empty = Sample { ts: 1005, ..Default::default() };
        db.add(&empty).unwrap();
        assert_eq!(db.latest().unwrap(), Some(empty));
    }

    #[test]
    fn history_averages_and_keeps_the_worst() {
        let db = store();
        db.add(&full(600)).unwrap();
        db.add(&Sample { heat_level: Some(2), cores_avg: Some(16.0), cores_min: Some(4), chip_w: 33.6, ..full(630) }).unwrap();
        db.add(&full(660)).unwrap();
        db.add(&full(10)).unwrap(); // before the window
        let h = db.history(600, 60).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].heat_level, h[0].cores_min), (Some(2), Some(4)));
        assert!((h[0].cores_avg.unwrap() - 11.95).abs() < 1e-9 && (h[0].chip_w - 28.6).abs() < 1e-9);
        assert_eq!(h[0].fan_rpm, Some(5134.5));
    }

    #[test]
    fn prune_drops_only_old_rows() {
        let db = store();
        let now = 100 * 86_400;
        db.add(&full(now - KEEP_DAYS * 86_400 - 1)).unwrap();
        db.add(&full(now - KEEP_DAYS * 86_400)).unwrap();
        assert_eq!(db.prune(now).unwrap(), 1);
        assert_eq!(db.latest().unwrap().unwrap().ts, now - KEEP_DAYS * 86_400);
    }
}
