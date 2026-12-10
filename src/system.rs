//! System information gathering.
//!
//! Linux is the primary target; on other platforms everything simply degrades
//! to "unknown" instead of failing.

use std::fs;

pub struct SystemInfo {
    pub user: Option<String>,
    pub hostname: Option<String>,
    pub os: String,
    pub kernel: Option<String>,
    pub distro: Option<String>,
    pub cpu: Option<String>,
    pub cores: Option<usize>,
    pub cpu_mhz: Option<f64>,
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub uptime_secs: Option<f64>,
}

pub fn collect() -> SystemInfo {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let (mem_total_kb, mem_available_kb) =
        parse_meminfo(&fs::read_to_string("/proc/meminfo").unwrap_or_default());

    SystemInfo {
        user: username(),
        hostname: hostname(),
        os: os_name(),
        kernel: read_trimmed("/proc/sys/kernel/osrelease"),
        distro: distro_name(),
        cpu: parse_cpuinfo(&cpuinfo),
        cores: cpu_cores(&cpuinfo),
        cpu_mhz: cpu_mhz(&cpuinfo),
        mem_total_kb,
        mem_available_kb,
        uptime_secs: parse_uptime(&fs::read_to_string("/proc/uptime").unwrap_or_default()),
    }
}

fn os_name() -> String {
    if cfg!(target_os = "linux") {
        "Linux".to_string()
    } else if cfg!(target_os = "macos") {
        "Darwin".to_string()
    } else if cfg!(target_os = "windows") {
        "Windows".to_string()
    } else {
        std::env::consts::OS.to_string()
    }
}

fn username() -> Option<String> {
    ["USER", "LOGNAME"]
        .iter()
        .find_map(|key| std::env::var(key).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn hostname() -> Option<String> {
    read_trimmed("/proc/sys/kernel/hostname")
        .or_else(|| std::env::var("HOSTNAME").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn distro_name() -> Option<String> {
    ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
        .and_then(|text| parse_os_release(&text))
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Extract the human readable CPU name from `/proc/cpuinfo`.
pub fn parse_cpuinfo(text: &str) -> Option<String> {
    const KEYS: [&str; 5] = ["model name", "cpu model", "Hardware", "Processor", "cpu"];

    for key in KEYS {
        for line in text.lines() {
            let Some((k, v)) = line.split_once(':') else {
                continue;
            };
            if k.trim().eq_ignore_ascii_case(key) {
                let value = v.trim();
                // `processor : 0` is a core index, not a CPU name.
                if !value.is_empty() && !value.chars().all(|c| c.is_ascii_digit()) {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn parse_cpu_mhz(text: &str) -> Option<f64> {
    text.lines()
        .filter_map(|line| {
            let (k, v) = line.split_once(':')?;
            if !k.trim().eq_ignore_ascii_case("cpu MHz") {
                return None;
            }
            v.trim().parse::<f64>().ok()
        })
        .reduce(f64::max)
}

fn cpu_mhz(cpuinfo: &str) -> Option<f64> {
    let from_cpuinfo = parse_cpu_mhz(cpuinfo);
    let from_sysfs = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .and_then(|s| s.parse::<f64>().ok())
        .map(|khz| khz / 1000.0);

    match (from_cpuinfo, from_sysfs) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

fn cpu_cores(cpuinfo: &str) -> Option<usize> {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get())
        .or_else(|| {
            let count = cpuinfo
                .lines()
                .filter(|line| {
                    line.split_once(':')
                        .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("processor"))
                })
                .count();
            (count > 0).then_some(count)
        })
}

/// Parse `MemTotal` and `MemAvailable` (in KiB) from `/proc/meminfo`.
pub fn parse_meminfo(text: &str) -> (Option<u64>, Option<u64>) {
    let mut total = None;
    let mut available = None;

    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let value = rest
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<u64>().ok());

        match key.trim() {
            "MemTotal" => total = value,
            "MemAvailable" => available = value,
            _ => {}
        }
    }

    (total, available)
}

/// Parse the first field of `/proc/uptime` (seconds since boot).
pub fn parse_uptime(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse::<f64>().ok()
}

/// Parse `PRETTY_NAME` (or `NAME`) from an os-release file.
pub fn parse_os_release(text: &str) -> Option<String> {
    let mut name = None;

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "PRETTY_NAME" => name = Some(unquote(value)),
            "NAME" if name.is_none() => name = Some(unquote(value)),
            _ => {}
        }
    }

    name.filter(|s| !s.is_empty())
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_string()
}

pub fn format_memory(total_kb: Option<u64>, available_kb: Option<u64>) -> Option<String> {
    let total = total_kb?;
    match available_kb {
        Some(available) => Some(format!(
            "{} / {}",
            format_size(total.saturating_sub(available)),
            format_size(total)
        )),
        None => Some(format_size(total)),
    }
}

fn format_size(kb: u64) -> String {
    let gib = kb as f64 / 1024.0 / 1024.0;
    if gib >= 1.0 {
        format!("{gib:.1} GiB")
    } else {
        format!("{:.0} MiB", kb as f64 / 1024.0)
    }
}

pub fn format_uptime(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let minutes = (total % 3_600) / 60;

    if days > 0 {
        format!("up {days}d {hours}h")
    } else if hours > 0 {
        format!("up {hours}h {minutes}m")
    } else if minutes > 0 {
        format!("up {minutes}m")
    } else {
        format!("up {total}s")
    }
}

pub fn format_clock(mhz: f64) -> String {
    if mhz >= 1000.0 {
        format!("{:.1} GHz", mhz / 1000.0)
    } else {
        format!("{mhz:.0} MHz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPUINFO: &str = "\
processor\t: 0
vendor_id\t: AuthenticAMD
model name\t: AMD Ryzen 7 5800X 8-Core Processor
cpu MHz\t\t: 3800.000

processor\t: 1
model name\t: AMD Ryzen 7 5800X 8-Core Processor
cpu MHz\t\t: 4200.500
";

    #[test]
    fn parses_cpu_model() {
        assert_eq!(
            parse_cpuinfo(CPUINFO).as_deref(),
            Some("AMD Ryzen 7 5800X 8-Core Processor")
        );
    }

    #[test]
    fn parses_arm_cpu_model() {
        let text = "processor\t: 0\nHardware\t: BCM2835\n";
        assert_eq!(parse_cpuinfo(text).as_deref(), Some("BCM2835"));
    }

    #[test]
    fn missing_cpu_model_is_none() {
        assert_eq!(parse_cpuinfo("processor\t: 0\n"), None);
    }

    #[test]
    fn takes_max_frequency() {
        assert_eq!(parse_cpu_mhz(CPUINFO), Some(4200.5));
    }

    #[test]
    fn parses_meminfo() {
        let text = "MemTotal:       32768000 kB\nMemFree:         1234567 kB\nMemAvailable:   12345678 kB\n";
        assert_eq!(parse_meminfo(text), (Some(32_768_000), Some(12_345_678)));
    }

    #[test]
    fn parses_uptime() {
        assert_eq!(parse_uptime("12345.67 98765.43\n"), Some(12345.67));
        assert_eq!(parse_uptime(""), None);
    }

    #[test]
    fn parses_os_release() {
        let text = "NAME=\"CachyOS Linux\"\nPRETTY_NAME=\"CachyOS\"\nID=cachyos\n";
        assert_eq!(parse_os_release(text).as_deref(), Some("CachyOS"));
        assert_eq!(parse_os_release("NAME=Arch\n").as_deref(), Some("Arch"));
        assert_eq!(parse_os_release("ID=arch\n"), None);
    }

    #[test]
    fn formats_memory() {
        assert_eq!(
            format_memory(Some(32 * 1024 * 1024), Some(12 * 1024 * 1024)).as_deref(),
            Some("20.0 GiB / 32.0 GiB")
        );
        assert_eq!(
            format_memory(Some(512 * 1024), None).as_deref(),
            Some("512 MiB")
        );
        assert_eq!(format_memory(None, None), None);
    }

    #[test]
    fn formats_uptime() {
        assert_eq!(format_uptime(30.0), "up 30s");
        assert_eq!(format_uptime(125.0), "up 2m");
        assert_eq!(format_uptime(3.0 * 3600.0 + 12.0 * 60.0), "up 3h 12m");
        assert_eq!(format_uptime(2.0 * 86400.0 + 5.0 * 3600.0), "up 2d 5h");
    }

    #[test]
    fn formats_clock() {
        assert_eq!(format_clock(3800.0), "3.8 GHz");
        assert_eq!(format_clock(800.0), "800 MHz");
    }
}
