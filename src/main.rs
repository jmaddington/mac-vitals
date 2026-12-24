//! mac-vitals: records how hot, how fast and how held back this Mac is.
//!
//!   mac-vitals run               sample until stopped (launchd runs this)
//!   mac-vitals now               the latest sample
//!   mac-vitals history [MINUTES] a table of the last MINUTES (default 60)

mod hottest;
mod store;
mod system;

use macmon::Sampler;
use std::error::Error;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use store::{Sample, Store};

const INTERVAL: Duration = Duration::from_secs(5);
/// The allowed cores change several times a second, so they are polled inside each interval.
const CORE_POLL: Duration = Duration::from_millis(250);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run"] => run(),
        ["now"] => now(),
        ["--version"] => {
            println!("mac-vitals {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["history"] => history(60),
        ["history", minutes] => match minutes.parse() {
            Ok(m @ 1..=43_200) => history(m),
            _ => Err("MINUTES must be a whole number from 1 to 43200".into()),
        },
        _ => Err("usage: mac-vitals run | now | history [MINUTES]".into()),
    };
    if let Err(e) = result {
        eprintln!("{} error: {e} [MV-FATAL]", stamp());
        std::process::exit(1);
    }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Local time for the log, e.g. 2026-12-23 22:10:05.
fn stamp() -> String {
    let t: libc::time_t = unix_now();
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec
    )
}

fn db_path() -> Result<PathBuf, Box<dyn Error>> {
    if let Some(path) = std::env::var_os("MAC_VITALS_DB") {
        return Ok(path.into());
    }
    let dir = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?)
        .join("Library/Application Support/mac-vitals");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("vitals.db"))
}

fn run() -> Result<(), Box<dyn Error>> {
    let path = db_path()?;
    let db = Store::open(&path)?;
    let cores = system::Cores::detect().ok_or("cannot read the core counts")?;
    let heat = system::HeatLevel::new();
    let mut sampler = Sampler::new()?;
    let mut sensors = hottest::Sensors::new()?;
    println!(
        "{} started: {} cores, {} temperature sensors, writing {} [MV-START]",
        stamp(), cores.total, sensors.count(), path.display()
    );

    let mut next_prune = 0;
    loop {
        let (started, wall) = (Instant::now(), SystemTime::now());
        let mut allowed = Vec::new();
        while started.elapsed() < INTERVAL {
            allowed.extend(system::allowed_core_mask().map(|m| cores.count(m)));
            sleep(CORE_POLL);
        }
        let m = sampler.get_metrics_now()?;
        // The wall clock runs during sleep. An interval spent mostly asleep would average to nonsense.
        if wall.elapsed().unwrap_or_default() > INTERVAL * 4 {
            println!("{} skipped a sample that spanned sleep or a long stall [MV-GAP]", stamp());
            continue;
        }

        let mean = |pick: fn(&(u32, u32)) -> u32| {
            (!allowed.is_empty()).then(|| allowed.iter().map(|c| pick(c) as f64).sum::<f64>() / allowed.len() as f64)
        };
        let hottest = sensors.hottest();
        let ts = unix_now();
        let sample = Sample {
            ts,
            heat_level: heat.as_ref().and_then(|h| h.read()).map(|l| l as i64),
            cores_avg: mean(|c| c.0),
            cores_min: allowed.iter().map(|c| c.0 as i64).min(),
            fast_cores_avg: mean(|c| c.1),
            top_mhz: m.cpu_tiers.last().and_then(|t| t.cores.iter().map(|c| c.freq_mhz as i64).max()),
            cpu_pct: m.cpu_active_ratio as f64 * 100.0,
            gpu_pct: m.gpu_active_ratio as f64 * 100.0,
            cpu_c: m.temp.cpu_temp_avg.map(f64::from),
            gpu_c: m.temp.gpu_temp_avg.map(f64::from),
            hottest_c: hottest.as_ref().map(|h| h.1 as f64),
            hottest_key: hottest.map(|h| h.0),
            battery_c: sensors.battery().map(f64::from),
            fan0_rpm: m.fans.first().map(|f| f.rpm as i64),
            fan1_rpm: m.fans.get(1).map(|f| f.rpm as i64),
            chip_w: m.chip_power as f64,
            cpu_w: m.cpu_power as f64,
            gpu_w: m.gpu_power as f64,
            system_w: m.sys_power as f64,
            adapter_w: m.dc_in_power.map(f64::from),
        };
        if let Err(e) = db.add(&sample) {
            eprintln!("{} could not save a sample: {e} [MV-WRITE]", stamp());
        }
        if ts >= next_prune {
            next_prune = ts + 3600;
            match db.prune(ts) {
                Ok(0) => {}
                Ok(n) => println!("{} removed {n} samples over {} days old [MV-PRUNE]", stamp(), store::KEEP_DAYS),
                Err(e) => eprintln!("{} could not remove old samples: {e} [MV-PRUNE-FAIL]", stamp()),
            }
        }
    }
}

/// Formats a value that may be missing.
fn show(v: Option<f64>, digits: usize) -> String {
    v.map_or("-".into(), |v| format!("{v:.digits$}"))
}

fn fahrenheit(c: Option<f64>) -> Option<f64> {
    c.map(|c| c * 1.8 + 32.0)
}

fn now() -> Result<(), Box<dyn Error>> {
    let s = Store::open(&db_path()?)?.latest()?.ok_or("no samples yet; is the daemon running?")?;
    let age = unix_now() - s.ts;
    if age > 30 {
        println!("WARNING: this sample is {age} seconds old. The daemon may not be running.");
    }
    let total = system::Cores::detect().map_or(0, |c| c.total);
    let int = |v: Option<i64>| show(v.map(|v| v as f64), 0);
    println!("Heat level     {} ({})", int(s.heat_level), system::heat_name(s.heat_level.map(|l| l as u64)));
    println!("Cores allowed  {} of {total} (lowest {}, fast cores {})", show(s.cores_avg, 1), int(s.cores_min), show(s.fast_cores_avg, 1));
    println!("Top speed      {} GHz", show(s.top_mhz.map(|m| m as f64 / 1000.0), 2));
    println!("CPU / GPU use  {:.0}% / {:.0}%", s.cpu_pct, s.gpu_pct);
    println!(
        "Temperature    CPU {}F, GPU {}F, battery {}F, hottest {}F ({})",
        show(fahrenheit(s.cpu_c), 0), show(fahrenheit(s.gpu_c), 0), show(fahrenheit(s.battery_c), 0),
        show(fahrenheit(s.hottest_c), 0), s.hottest_key.as_deref().unwrap_or("-")
    );
    println!("Fans           {} / {} rpm", int(s.fan0_rpm), int(s.fan1_rpm));
    println!("Power          chip {:.1}W (CPU {:.1}, GPU {:.1}), whole Mac {:.1}W, from adapter {}W", s.chip_w, s.cpu_w, s.gpu_w, s.system_w, show(s.adapter_w, 1));
    Ok(())
}

fn history(minutes: i64) -> Result<(), Box<dyn Error>> {
    // About 20 lines, never finer than a minute.
    let width = (minutes / 20).max(1) * 60;
    let rows = Store::open(&db_path()?)?.history(unix_now() - minutes * 60, width)?;
    if rows.is_empty() {
        return Err(format!("no samples in the last {minutes} minutes").into());
    }
    println!("{:<12}{:>5}{:>7}{:>5}{:>7}{:>6}{:>6}{:>7}{:>9}{:>7}{:>8}{:>8}", "time", "heat", "cores", "min", "GHz", "CPU%", "GPU%", "CPU F", "hottest", "fans", "chip W", "Mac W");
    for b in rows {
        println!(
            "{:<12}{:>5}{:>7}{:>5}{:>7}{:>6.0}{:>6.0}{:>7}{:>9}{:>7}{:>8.1}{:>8.1}",
            b.time, show(b.heat_level.map(|h| h as f64), 0), show(b.cores_avg, 1), show(b.cores_min.map(|c| c as f64), 0),
            show(b.top_mhz.map(|m| m / 1000.0), 2), b.cpu_pct, b.gpu_pct, show(fahrenheit(b.cpu_c), 0),
            show(fahrenheit(b.hottest_c), 0), show(b.fan_rpm, 0), b.chip_w, b.system_w
        );
    }
    Ok(())
}
