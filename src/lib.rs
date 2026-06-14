use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuSample {
    pub user: u64,
    pub nice: u64,
    pub system: u64,
    pub idle: u64,
    pub iowait: u64,
    pub irq: u64,
    pub softirq: u64,
    pub steal: u64,
}

impl CpuSample {
    pub fn total(&self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle)
            .saturating_add(self.iowait)
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    pub fn idle_total(&self) -> u64 {
        self.idle.saturating_add(self.iowait)
    }

    pub fn busy_total(&self) -> u64 {
        self.total().saturating_sub(self.idle_total())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuSnapshot {
    pub cpus: BTreeMap<String, CpuSample>,
}

impl CpuSnapshot {
    pub fn overall(&self) -> Option<&CpuSample> {
        self.cpus.get("cpu")
    }
}

#[derive(Debug)]
pub enum ParseError {
    MissingCpuLine,
    BadLine { line: usize, reason: String },
    MissingValue { line: usize, field: &'static str },
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingCpuLine => write!(formatter, "no cpu lines found"),
            ParseError::BadLine { line, reason } => {
                write!(formatter, "line {line}: {reason}")
            }
            ParseError::MissingValue { line, field } => {
                write!(formatter, "line {line}: missing {field}")
            }
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug)]
pub enum SampleError {
    Io(io::Error),
    Parse(ParseError),
}

impl fmt::Display for SampleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SampleError::Io(error) => write!(formatter, "io error: {error}"),
            SampleError::Parse(error) => write!(formatter, "parse error: {error}"),
        }
    }
}

impl std::error::Error for SampleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SampleError::Io(error) => Some(error),
            SampleError::Parse(error) => Some(error),
        }
    }
}

impl From<io::Error> for SampleError {
    fn from(error: io::Error) -> Self {
        SampleError::Io(error)
    }
}

impl From<ParseError> for SampleError {
    fn from(error: ParseError) -> Self {
        SampleError::Parse(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuDelta {
    pub name: String,
    pub total: u64,
    pub busy: u64,
    pub usage_percent: f64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeltaError {
    MissingPrevious(String),
    CounterWentBackwards(String),
    NoElapsedTime,
}

impl fmt::Display for DeltaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeltaError::MissingPrevious(name) => {
                write!(formatter, "no previous sample for {name}")
            }
            DeltaError::CounterWentBackwards(name) => {
                write!(formatter, "counter went backwards for {name}")
            }
            DeltaError::NoElapsedTime => write!(formatter, "no elapsed time between samples"),
        }
    }
}

impl std::error::Error for DeltaError {}

pub fn parse_snapshot(text: &str) -> Result<CpuSnapshot, ParseError> {
    let mut cpus = BTreeMap::new();
    for (index, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if !line.starts_with("cpu") {
            continue;
        }
        let mut fields = line.split_whitespace();
        let name = match fields.next() {
            Some(value) => value,
            None => continue,
        };
        let suffix = &name[3..];
        if !suffix.is_empty() && !suffix.chars().all(|character| character.is_ascii_digit()) {
            continue;
        }
        let mut values = [0_u64; 8];
        let mut seen = 0_usize;
        for (position, token) in fields.enumerate() {
            if position >= values.len() {
                break;
            }
            values[position] = token.parse::<u64>().map_err(|_| ParseError::BadLine {
                line: index + 1,
                reason: format!("{token:?} is not an unsigned integer"),
            })?;
            seen += 1;
        }
        if seen < 4 {
            return Err(ParseError::MissingValue {
                line: index + 1,
                field: "user, nice, system, idle",
            });
        }
        cpus.insert(
            name.to_string(),
            CpuSample {
                user: values[0],
                nice: values[1],
                system: values[2],
                idle: values[3],
                iowait: values[4],
                irq: values[5],
                softirq: values[6],
                steal: values[7],
            },
        );
    }
    if cpus.is_empty() {
        Err(ParseError::MissingCpuLine)
    } else {
        Ok(CpuSnapshot { cpus })
    }
}

pub fn read_snapshot_from_reader<R: BufRead>(mut reader: R) -> Result<CpuSnapshot, SampleError> {
    let mut text = String::new();
    reader.read_to_string(&mut text)?;
    Ok(parse_snapshot(&text)?)
}

pub fn read_snapshot_from_path(path: &Path) -> Result<CpuSnapshot, SampleError> {
    let file = File::open(path)?;
    read_snapshot_from_reader(BufReader::new(file))
}

pub fn compute_deltas(
    previous: &CpuSnapshot,
    current: &CpuSnapshot,
) -> Result<Vec<CpuDelta>, DeltaError> {
    let mut deltas = Vec::new();
    for (name, current_sample) in &current.cpus {
        let previous_sample = previous
            .cpus
            .get(name)
            .ok_or_else(|| DeltaError::MissingPrevious(name.clone()))?;
        let total_delta = current_sample
            .total()
            .checked_sub(previous_sample.total())
            .ok_or_else(|| DeltaError::CounterWentBackwards(name.clone()))?;
        let busy_delta = current_sample
            .busy_total()
            .checked_sub(previous_sample.busy_total())
            .ok_or_else(|| DeltaError::CounterWentBackwards(name.clone()))?;
        if total_delta == 0 {
            continue;
        }
        let usage_percent = busy_delta as f64 * 100.0 / total_delta as f64;
        deltas.push(CpuDelta {
            name: name.clone(),
            total: total_delta,
            busy: busy_delta,
            usage_percent,
        });
    }
    if deltas.is_empty() {
        Err(DeltaError::NoElapsedTime)
    } else {
        Ok(deltas)
    }
}
