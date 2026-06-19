use cpustat::{compute_deltas, read_snapshot_from_path};
use std::env;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
struct Config {
    interval: f64,
    count: usize,
    path: PathBuf,
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Some(config)) => {
            if let Err(message) = run(config) {
                eprintln!("error: {message}");
                std::process::exit(1);
            }
        }
        Ok(None) => print_help(),
        Err(message) => {
            eprintln!("error: {message}");
            print_help();
            std::process::exit(2);
        }
    }
}

fn parse_args(args: &[String]) -> Result<Option<Config>, String> {
    let mut interval = 1.0;
    let mut count = 3;
    let mut path = PathBuf::from("/proc/stat");
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(None),
            "--interval" => {
                let value = next_value(args, &mut index, "--interval")?;
                interval = value
                    .parse::<f64>()
                    .map_err(|_| format!("--interval expects seconds, got {value:?}"))?;
                if !interval.is_finite() || interval <= 0.0 {
                    return Err("--interval must be greater than zero".to_string());
                }
            }
            "--count" => {
                let value = next_value(args, &mut index, "--count")?;
                count = value
                    .parse::<usize>()
                    .map_err(|_| format!("--count expects a number, got {value:?}"))?;
            }
            "--path" => {
                let value = next_value(args, &mut index, "--path")?;
                path = PathBuf::from(value);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
        index += 1;
    }
    if count < 2 {
        return Err("--count must be at least 2".to_string());
    }
    Ok(Some(Config { interval, count, path }))
}

fn next_value<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, String> {
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .ok_or_else(|| format!("{flag} needs a value"))
}

fn run(config: Config) -> Result<(), String> {
    let mut previous = read_snapshot_from_path(&config.path)
        .map_err(|error| format!("could not read {}: {error}", config.path.display()))?;
    println!(
        "reading {} every {:.2}s for {} samples",
        config.path.display(),
        config.interval,
        config.count
    );
    for sample in 2..=config.count {
        thread::sleep(Duration::from_secs_f64(config.interval));
        let current = read_snapshot_from_path(&config.path)
            .map_err(|error| format!("could not read {}: {error}", config.path.display()))?;
        let deltas = compute_deltas(&previous, &current)
            .map_err(|error| format!("could not compare samples: {error}"))?;
        println!("sample {sample}");
        for delta in deltas {
            println!(
                "  {:<6} {:6.2}% busy  (busy +{} / total +{})",
                delta.name, delta.usage_percent, delta.busy, delta.total
            );
        }
        previous = current;
    }
    Ok(())
}

fn print_help() {
    println!(
        "cpustat samples /proc/stat and prints CPU usage deltas.\n\nUSAGE:\n    cpustat --interval 1 --count 3 [--path /proc/stat]\n\nOPTIONS:\n    --interval SECONDS   delay between samples (default: 1)\n    --count N            number of samples, at least 2 (default: 3)\n    --path PATH          stat file to read (default: /proc/stat)\n    -h, --help           print this help\n\nEXIT CODES:\n    0 success\n    1 read or comparison error\n    2 invalid arguments"
    );
}
