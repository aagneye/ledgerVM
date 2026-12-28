//! What the proving machine is, and how much memory proving took. It reads
//! Linux's /proc and asks nvidia-smi; anything missing is reported as zero or none.

use std::{
    fs,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

/// The value after `name` in a /proc file made of `name: value` lines.
fn proc_value(file: &str, name: &str) -> Option<String> {
    let text = fs::read_to_string(file).ok()?;
    let line = text.lines().find(|line| line.starts_with(name))?;
    Some(line.split_once(':')?.1.trim().to_string())
}

fn meminfo_mib(name: &str) -> u64 {
    proc_value("/proc/meminfo", name)
        .and_then(|value| value.trim_end_matches(" kB").parse::<u64>().ok())
        .map_or(0, |kib| kib / 1024)
}

/// One answer per GPU.
fn nvidia_smi(field: &str) -> Vec<String> {
    let query = format!("--query-gpu={field}");
    Command::new("nvidia-smi")
        .args([query.as_str(), "--format=csv,noheader,nounits"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().to_string())
        .collect()
}

pub fn cpu() -> String {
    proc_value("/proc/cpuinfo", "model name").unwrap_or_default()
}

pub fn gpus() -> Vec<String> {
    nvidia_smi("name")
}

pub fn memory_mib() -> u64 {
    meminfo_mib("MemTotal")
}

/// The most memory seen in use: on the whole machine, and on any one GPU.
#[derive(Clone, Copy, Default)]
pub struct Peak {
    pub memory_mib: u64,
    pub gpu_mib: Option<u64>,
}

/// Samples memory twice a second until stopped.
pub struct MemoryWatch {
    stop: Arc<AtomicBool>,
    samples: JoinHandle<Peak>,
}

impl MemoryWatch {
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let samples = thread::spawn(move || {
            let mut peak = Peak::default();
            while !stopped.load(Ordering::Relaxed) {
                let used = memory_mib().saturating_sub(meminfo_mib("MemAvailable"));
                peak.memory_mib = peak.memory_mib.max(used);
                let gpu = nvidia_smi("memory.used")
                    .iter()
                    .flat_map(|mib| mib.parse())
                    .max();
                peak.gpu_mib = peak.gpu_mib.max(gpu);
                thread::sleep(Duration::from_millis(500));
            }
            peak
        });
        Self { stop, samples }
    }

    pub fn stop(self) -> Peak {
        self.stop.store(true, Ordering::Relaxed);
        self.samples.join().unwrap_or_default()
    }
}
