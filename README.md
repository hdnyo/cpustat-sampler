# cpustat-sampler

`cpustat-sampler` reads Linux `/proc/stat` and prints CPU usage deltas between samples. It is a small Rust exercise in parsing counters with `BufReader`, keeping the previous sample, and reporting busy time without extra crates.

## Quick start

```sh
cargo run -- --interval 1 --count 3
```

This takes three snapshots one second apart and prints two intervals. The first line is aggregate `cpu`; numbered cores follow when present.

```text
reading /proc/stat every 1.00s for 3 samples
sample 2
  cpu     12.40% busy  (busy +124 / total +1000)
  cpu0     8.10% busy  (busy +81 / total +1000)
sample 3
  cpu     10.00% busy  (busy +100 / total +1000)
```

## Flags

| Flag | Default | Notes |
| --- | --- | --- |
| `--interval SECONDS` | `1` | Delay between snapshots. Must be greater than zero. |
| `--count N` | `3` | Number of snapshots. Must be at least `2` so a delta exists. |
| `--path PATH` | `/proc/stat` | Alternate stat file, useful for fixtures. |
| `-h`, `--help` | | Print usage and exit `0`. |

## Output and exit codes

Each sample prints one line per CPU entry:

```text
  cpu     12.40% busy  (busy +124 / total +1000)
```

`busy` is total time minus idle plus iowait. Counters that move backwards or produce no elapsed time are reported as errors.

| Code | Meaning |
| --- | --- |
| `0` | All requested samples completed. |
| `1` | Read or comparison error. |
| `2` | Invalid argument. |

## Development

```sh
cargo test
cargo check --all-targets
```

Tests cover parser defaults, malformed counters, reader input, and delta calculation.

## Notes

This sampler is intentionally read-only and std-only. It does not draw charts, keep history, or need root on a normal Linux host.
