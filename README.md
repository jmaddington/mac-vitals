# mac-vitals

A small daemon that records how hot, how fast and how held back an Apple Silicon Mac is. No admin rights needed.
Written 2026-12-23 after the laptop was slow for an evening and nothing had kept a record.

    mac-vitals now                 the latest sample
    mac-vitals history             the last hour, as a table
    mac-vitals history 1440        the last day

`./install.sh` builds it, installs it and starts it at login. `./install.sh remove` undoes that and keeps the data.

## What it records

One row every 5 seconds, kept for 30 days, in the `samples` table of
`~/Library/Application Support/mac-vitals/vitals.db` (SQLite). Temperatures are stored in Celsius and shown in Fahrenheit.

| Column | Meaning |
|---|---|
| `heat_level` | macOS's own thermal pressure: 0 normal, 1 moderate, 2 heavy |
| `cores_avg`, `cores_min`, `fast_cores_avg` | cores the scheduler is willing to use, polled 4 times a second |
| `top_mhz` | speed of the quickest fast core while it was working |
| `cpu_pct`, `gpu_pct` | share of the interval spent busy, all cores counted, parked ones as idle |
| `cpu_c`, `gpu_c`, `battery_c` | average CPU and GPU temperature, warmest battery sensor |
| `hottest_c`, `hottest_key` | the hottest sensor that moves; some keys are fixed limits and are ignored |
| `fan0_rpm`, `fan1_rpm` | left and right fan |
| `chip_w`, `cpu_w`, `gpu_w`, `system_w`, `adapter_w` | power in watts |

**Held back by heat** looks like: `cores_avg` under the full count, or a low `top_mhz`, while `cpu_pct` is high.

## Notes

- Log: `~/Library/Logs/mac-vitals.log`. Every line ends in a code, such as `[MV-START]`.
- Sensors come from the [macmon](https://github.com/vladkens/macmon) library. The allowed cores
  (`kern.sched_recommended_cores`) and heat level are read directly in `src/system.rs`.
- It does not record macOS's "Thermal Budget" in watts, which only appears in the live system log.
- `MAC_VITALS_DB=/tmp/x.db` points any command at another file. Tests: `cargo test`.
