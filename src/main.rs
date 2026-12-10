//! SUSfetch — very SUS fetch for your system.

mod color;
mod gpu;
mod system;

use std::io::Write;
use std::process::ExitCode;

use color::Style;
use gpu::Gpu;
use system::SystemInfo;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
susfetch — very SUS fetch for your system

USAGE:
    susfetch [OPTIONS]

OPTIONS:
        --json       Print system information as JSON
        --logo       Show the SUSfetch ASCII logo
        --no-color   Disable ANSI colors (NO_COLOR is also honored)
    -h, --help       Print this help
    -V, --version    Print version

EXAMPLES:
    susfetch
    susfetch --logo
    susfetch --json | jq
";

// Original SUSfetch logo, kept from the Python version.
const LOGO: &str = r#"  /$$$$$$                                                    /$$$$$$   /$$           /$$                           /$$                 /$$
 /$$__  $$                                                  /$$__  $$ | $$          | $$                          | $$                | $$
| $$  \__/ /$$   /$$  /$$$$$$$  /$$$$$$$  /$$$$$$  /$$$$$$ | $$  \__//$$$$$$        | $$       /$$   /$$  /$$$$$$$| $$$$$$$   /$$$$$$ | $$
|  $$$$$$ | $$  | $$ /$$_____/ /$$_____/ /$$__  $$|____  $$| $$$$   |_  $$_/        | $$      | $$  | $$ /$$_____/| $$__  $$ /$$__  $$| $$
 \____  $$| $$  | $$|  $$$$$$ | $$      | $$  \__/ /$$$$$$$| $$_/     | $$          | $$      | $$  | $$| $$      | $$  \ $$| $$$$$$$$|__/
 /$$  \ $$| $$  | $$ \____  $$| $$      | $$      /$$__  $$| $$       | $$ /$$      | $$      | $$  | $$| $$      | $$  | $$| $$_____/
|  $$$$$$/|  $$$$$$/ /$$$$$$$/|  $$$$$$$| $$     |  $$$$$$$| $$       |  $$$$/      | $$$$$$$$|  $$$$$$/|  $$$$$$$| $$  | $$|  $$$$$$$ /$$
 \______/  \______/ |_______/  \_______/|__/      \_______/|__/        \___/        |________/ \______/  \_______/|__/  |__/ \_______/|__/"#;

#[derive(Default)]
struct Args {
    json: bool,
    logo: bool,
    no_color: bool,
    help: bool,
    version: bool,
}

impl Args {
    fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, String> {
        let mut parsed = Self::default();

        for arg in args {
            match arg.as_str() {
                "-h" | "--help" => parsed.help = true,
                "-V" | "--version" => parsed.version = true,
                "--json" => parsed.json = true,
                "--logo" => parsed.logo = true,
                "--no-color" => parsed.no_color = true,
                other if other.starts_with('-') => {
                    return Err(format!("unknown option: {other}"));
                }
                other => return Err(format!("unexpected argument: {other}")),
            }
        }

        Ok(parsed)
    }
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("susfetch: {err}\n");
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };

    if args.help {
        let _ = write_stdout(HELP);
        return ExitCode::SUCCESS;
    }
    if args.version {
        let _ = write_stdout(&format!("susfetch {VERSION}\n"));
        return ExitCode::SUCCESS;
    }

    let style = Style::new(args.no_color);
    let info = system::collect();
    let gpus = gpu::detect();

    let output = if args.json {
        json_report(&info, &gpus)
    } else {
        text_report(&info, &gpus, &style, args.logo)
    };

    match write_stdout(&output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("susfetch: failed to write output: {err}");
            ExitCode::FAILURE
        }
    }
}

fn write_stdout(text: &str) -> std::io::Result<()> {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}

fn text_report(info: &SystemInfo, gpus: &[Gpu], style: &Style, logo: bool) -> String {
    let mut out = String::new();

    if logo {
        out.push_str(&render_logo(style));
        out.push('\n');
    }

    out.push_str(&format!(
        "{} {} {}\n",
        style.bold("ඞ"),
        style.label("SUSfetch"),
        style.bold("ඞ")
    ));

    let mut rows: Vec<(&str, String)> = Vec::new();

    match (&info.user, &info.hostname) {
        (Some(user), Some(host)) => rows.push(("SUSer", format!("{user}@{host}"))),
        (Some(user), None) => rows.push(("SUSer", user.clone())),
        (None, Some(host)) => rows.push(("SUSost", host.clone())),
        (None, None) => {}
    }

    let mut stem = info.os.clone();
    if let Some(kernel) = &info.kernel {
        stem.push(' ');
        stem.push_str(kernel);
    }
    rows.push(("SUStem", stem));

    if let Some(distro) = &info.distro {
        if distro != &info.os {
            rows.push(("SUSistro", distro.clone()));
        }
    }

    if let Some(cpu) = &info.cpu {
        let mut value = cpu.clone();
        if let Some(cores) = info.cores {
            value.push_str(&format!(" ({cores})"));
        }
        if let Some(mhz) = info.cpu_mhz {
            value.push_str(&format!(" @ {}", system::format_clock(mhz)));
        }
        rows.push(("SUScessor", value));
    } else if let Some(cores) = info.cores {
        rows.push(("SUScessor", format!("{cores} cores")));
    }

    if gpus.is_empty() {
        rows.push(("SUSpu", "Not detected".to_string()));
    } else {
        for card in gpus {
            let value = match card.vram_mb {
                Some(vram) => format!("{} with {vram}MB SUSory", card.name),
                None => format!("{} with unknown SUSory", card.name),
            };
            rows.push(("SUSpu", value));
        }
    }

    if let Some(memory) = system::format_memory(info.mem_total_kb, info.mem_available_kb) {
        rows.push(("SUSmory", memory));
    }

    if let Some(uptime) = info.uptime_secs {
        rows.push(("SUSme", system::format_uptime(uptime)));
    }

    let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
    for (label, value) in rows {
        out.push_str(&style.label(label));
        out.push_str(&" ".repeat(width - label.len()));
        out.push_str(": ");
        out.push_str(&value);
        out.push('\n');
    }

    out
}

fn render_logo(style: &Style) -> String {
    let lines: Vec<&str> = LOGO.lines().map(str::trim_end).collect();
    let last = lines.len().saturating_sub(1) as f64;
    let mut out = String::new();

    for (i, line) in lines.iter().enumerate() {
        let t = if last == 0.0 { 0.0 } else { i as f64 / last };
        out.push_str(&style.gradient(line, t));
        out.push('\n');
    }

    out
}

fn json_report(info: &SystemInfo, gpus: &[Gpu]) -> String {
    let gpus_json = if gpus.is_empty() {
        "[]".to_string()
    } else {
        let items: Vec<String> = gpus
            .iter()
            .map(|card| {
                format!(
                    "    {{\"name\": {}, \"vram_mb\": {}}}",
                    json_string(&card.name),
                    json_opt_u64(card.vram_mb)
                )
            })
            .collect();
        format!("[\n{}\n  ]", items.join(",\n"))
    };

    format!(
        concat!(
            "{{\n",
            "  \"user\": {},\n",
            "  \"hostname\": {},\n",
            "  \"os\": {},\n",
            "  \"kernel\": {},\n",
            "  \"distro\": {},\n",
            "  \"cpu\": {},\n",
            "  \"cpu_cores\": {},\n",
            "  \"cpu_mhz\": {},\n",
            "  \"memory_kb\": {{\"total\": {}, \"available\": {}}},\n",
            "  \"uptime_seconds\": {},\n",
            "  \"gpus\": {}\n",
            "}}\n"
        ),
        json_opt_str(info.user.as_deref()),
        json_opt_str(info.hostname.as_deref()),
        json_string(&info.os),
        json_opt_str(info.kernel.as_deref()),
        json_opt_str(info.distro.as_deref()),
        json_opt_str(info.cpu.as_deref()),
        json_opt_usize(info.cores),
        json_opt_f64(info.cpu_mhz),
        json_opt_u64(info.mem_total_kb),
        json_opt_u64(info.mem_available_kb),
        json_opt_f64(info.uptime_secs),
        gpus_json
    )
}

fn json_opt_str(value: Option<&str>) -> String {
    value.map(json_string).unwrap_or_else(|| "null".to_string())
}

fn json_string(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn json_opt_u64(value: Option<u64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn json_opt_usize(value: Option<usize>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn json_opt_f64(value: Option<f64>) -> String {
    value
        .filter(|value| value.is_finite())
        .map(|value| format!("{value}"))
        .unwrap_or_else(|| "null".to_string())
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_info() -> SystemInfo {
        SystemInfo {
            user: Some("k1rly".to_string()),
            hostname: Some("archbox".to_string()),
            os: "Linux".to_string(),
            kernel: Some("6.16.4-arch1-1".to_string()),
            distro: Some("CachyOS".to_string()),
            cpu: Some("AMD Ryzen 7 5800X 8-Core Processor".to_string()),
            cores: Some(16),
            cpu_mhz: Some(3800.0),
            mem_total_kb: Some(32 * 1024 * 1024),
            mem_available_kb: Some(12 * 1024 * 1024),
            uptime_secs: Some(11_520.0),
        }
    }

    #[test]
    fn parses_flags() {
        let args = Args::parse(["--json", "--logo", "--no-color"].map(String::from)).unwrap();
        assert!(args.json);
        assert!(args.logo);
        assert!(args.no_color);
        assert!(!args.help);
    }

    #[test]
    fn rejects_unknown_flags() {
        assert!(Args::parse(["--wat".to_string()]).is_err());
        assert!(Args::parse(["linux".to_string()]).is_err());
    }

    #[test]
    fn text_report_contains_sus_lines() {
        let style = Style::new(true);
        let gpus = vec![Gpu {
            name: "NVIDIA GeForce RTX 3060".to_string(),
            vram_mb: Some(12288),
        }];
        let report = text_report(&sample_info(), &gpus, &style, false);

        assert!(report.contains("ඞ SUSfetch ඞ"));
        assert!(report.contains("SUSer"));
        assert!(report.contains("k1rly@archbox"));
        assert!(report.contains("SUStem"));
        assert!(report.contains("Linux 6.16.4-arch1-1"));
        assert!(report.contains("SUSistro"));
        assert!(report.contains("SUScessor"));
        assert!(report.contains("(16) @ 3.8 GHz"));
        assert!(report.contains("NVIDIA GeForce RTX 3060 with 12288MB SUSory"));
        assert!(report.contains("SUSmory"));
        assert!(report.contains("20.0 GiB / 32.0 GiB"));
        assert!(report.contains("up 3h 12m"));
    }

    #[test]
    fn text_report_handles_missing_gpu() {
        let style = Style::new(true);
        let report = text_report(&sample_info(), &[], &style, false);
        assert!(report.contains("SUSpu"));
        assert!(report.contains("Not detected"));
    }

    #[test]
    fn json_report_is_valid_json() {
        let report = json_report(&sample_info(), &[]);
        assert!(report.starts_with('{'));
        assert!(report.trim_end().ends_with('}'));
        assert!(report.contains("\"cpu\": \"AMD Ryzen 7 5800X 8-Core Processor\""));
        assert!(report.contains("\"gpus\": []"));
    }

    #[test]
    fn escapes_json_strings() {
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
        assert_eq!(json_escape("tab\there"), "tab\\there");
        assert_eq!(json_escape("bell\u{7}"), "bell\\u0007");
    }
}
