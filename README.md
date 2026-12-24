# mac-vitals

A small daemon that records how hot, how fast and how held back an Apple Silicon Mac is, so that when it feels slow you can
look back and see why. It needs no admin rights and uses about 1% of one core.

```
$ mac-vitals now
Heat level     0 (normal)
Cores allowed  16.0 of 16 (lowest 16, fast cores 12.0)
Top speed      4.42 GHz
CPU / GPU use  30% / 97%
Temperature    CPU 163F, GPU 162F, battery 94F, hottest 196F (TCMz)
Fans           7853 / 7806 rpm
Power          chip 34.3W (CPU 3.8, GPU 14.4), whole Mac 51.4W, from adapter 57.6W
```

`mac-vitals history` shows the last hour as a table, `mac-vitals history 1440` the last day.

## Install

Download the signed release:

    curl -fsSLO https://github.com/jmaddington/mac-vitals/releases/latest/download/mac-vitals-macos-arm64.zip
    unzip mac-vitals-macos-arm64.zip
    ./mac-vitals/install.sh

Or build it, which needs [Rust](https://rustup.rs) and Apple's command line tools: clone this repo and run `./install.sh`.

Either way it goes to `~/.local/bin/mac-vitals` and starts at login. `./install.sh remove` undoes that and keeps the data.

## What it records

One row every 5 seconds, kept for 30 days, in the `samples` table of
`~/Library/Application Support/mac-vitals/vitals.db` (SQLite). Nothing leaves your Mac. Temperatures are stored in Celsius
and shown in Fahrenheit.

| Column | Meaning |
|---|---|
| `heat_level` | macOS's own thermal pressure: 0 normal, 1 moderate, 2 heavy |
| `cores_avg`, `cores_min`, `fast_cores_avg` | cores the scheduler is willing to use, polled 4 times a second |
| `top_mhz` | speed of the quickest fast core while it was working |
| `cpu_pct`, `gpu_pct` | share of the interval spent busy, all cores counted, parked ones as idle |
| `cpu_c`, `gpu_c`, `battery_c` | average CPU and GPU temperature, warmest battery sensor |
| `hottest_c`, `hottest_key` | the hottest sensor that moves; some keys are fixed limits and are ignored |
| `fan0_rpm`, `fan1_rpm` | fan speeds, empty on a Mac without them |
| `chip_w`, `cpu_w`, `gpu_w`, `system_w`, `adapter_w` | power in watts |

A Mac that is being held back shows `cores_avg` under the full count, or a low `top_mhz`, while there is plenty of work.

## Limits

- Only tested on one Mac: an M4 Max on macOS 27.2. It relies on readings Apple does not document, which can change.
- It does not record macOS's "Thermal Budget" in watts, which only appears in the live system log.

## For developers

- Log: `~/Library/Logs/mac-vitals.log`. Every line ends in a code, such as `[MV-START]`.
- `MAC_VITALS_DB=/tmp/x.db` points any command at another file. Tests: `cargo test`.
- After changing a dependency, run `scripts/third-party.py` to refresh the license list.
- To release: raise `version` in `Cargo.toml`, merge to `main`, then `git tag v0.2.0 && git push origin v0.2.0`. GitHub builds,
  signs, notarizes and publishes it, and refuses to publish anything that is not fully signed. The signing secrets are set
  once with `scripts/ci/set-release-secrets.sh`.

## License

[MIT](LICENSE). Most sensors come from [macmon](https://github.com/vladkens/macmon). The licenses of everything built in are in
[THIRD-PARTY.txt](THIRD-PARTY.txt).
