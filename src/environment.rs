use std::{fs, thread::available_parallelism};

/// Where a comparison was made.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Environment {
    /// For example `linux x86_64`.
    pub system: String,
    /// The model of the processor, where the system tells it (Linux).
    pub processor: Option<String>,
    /// How many threads can run at the same time.
    pub threads: usize,
    /// Whether the code was compiled without optimisations.
    pub debug_build: bool,
}

/// What is compared before and after measuring.
#[derive(Debug)]
pub struct Watch {
    throttled: Option<u64>,
}

fn read(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

impl Environment {
    pub(crate) fn current() -> Self {
        let processor = read("/proc/cpuinfo").and_then(|text| {
            let line = text.lines().find(|l| l.starts_with("model name"))?;
            Some(line.split_once(':')?.1.trim().to_owned())
        });
        Self {
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            processor,
            threads: available_parallelism().map_or(1, usize::from),
            debug_build: cfg!(debug_assertions),
        }
    }

    /// What may distort the results.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.debug_build {
            warnings.push("compiled without optimisations; use --release".into());
        }
        let load = read("/proc/loadavg")
            .and_then(|text| text.split(' ').next()?.parse::<f64>().ok())
            .unwrap_or(0.0);
        if load > self.threads as f64 / 2.0 {
            let threads = self.threads;
            warnings.push(format!(
                "the machine was busy: a load of {load:.1} with {threads} threads"
            ));
        }
        let governor = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor");
        if let Some(governor) = governor.map(|g| g.trim().to_owned())
            && governor == "powersave"
            && read("/sys/devices/system/cpu/intel_pstate/status").is_none()
        {
            warnings.push("the processor is saving energy (powersave governor)".into());
        }
        warnings
    }
}

impl Watch {
    pub fn start() -> Self {
        Self {
            throttled: throttled(),
        }
    }

    pub fn finish(&self) -> Option<String> {
        let times = throttled()?.checked_sub(self.throttled?)?;
        (times > 0).then(|| format!("the container ran out of processor time {times} times"))
    }
}

fn throttled() -> Option<u64> {
    let text = read("/sys/fs/cgroup/cpu.stat")?;
    let line = text.lines().find_map(|l| l.strip_prefix("nr_throttled "))?;
    line.parse().ok()
}
