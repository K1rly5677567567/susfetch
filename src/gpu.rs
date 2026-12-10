//! GPU detection.
//!
//! Two sources are combined:
//! * `nvidia-smi` — exact NVIDIA model names and VRAM.
//! * `lspci -D -mm` — every GPU in the system, with VRAM read from sysfs for
//!   drivers that expose it (amdgpu, xe, ...).
//!
//! If neither tool is available an empty list is returned and the caller prints
//! "Not detected", just like the original Python version did.

use std::fs;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub vram_mb: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
struct NvGpu {
    name: String,
    vram_mb: Option<u64>,
    bus_id: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct PciGpu {
    slot: String,
    vendor: String,
    device: String,
}

pub fn detect() -> Vec<Gpu> {
    let nvidia = nvidia_smi();
    let pci = lspci();

    if pci.is_empty() {
        return nvidia
            .into_iter()
            .map(|gpu| Gpu {
                name: gpu.name,
                vram_mb: gpu.vram_mb,
            })
            .collect();
    }

    merge(nvidia, pci)
}

fn merge(nvidia: Vec<NvGpu>, pci: Vec<PciGpu>) -> Vec<Gpu> {
    let mut used = vec![false; nvidia.len()];
    let mut gpus = Vec::with_capacity(pci.len().max(nvidia.len()));

    for card in pci {
        let vendor = card.vendor.to_ascii_lowercase();
        let mut name = join_name(&card.vendor, &card.device);
        let mut vram_mb = sysfs_vram_mb(&card.slot).or_else(|| nvidia_proc_vram(&card.slot));

        if vendor.contains("nvidia") {
            let by_bus = (0..nvidia.len()).find(|&i| {
                !used[i]
                    && nvidia[i]
                        .bus_id
                        .as_deref()
                        .is_some_and(|id| bus_ids_equal(id, &card.slot))
            });
            let index = by_bus.or_else(|| (0..nvidia.len()).find(|&i| !used[i]));

            if let Some(i) = index {
                used[i] = true;
                name = nvidia[i].name.clone();
                if nvidia[i].vram_mb.is_some() {
                    vram_mb = nvidia[i].vram_mb;
                }
            }
        }

        gpus.push(Gpu { name, vram_mb });
    }

    // GPUs reported by nvidia-smi but not matched to an lspci entry (unusual,
    // but keep them instead of silently dropping information).
    for (i, gpu) in nvidia.into_iter().enumerate() {
        if !used[i] {
            gpus.push(Gpu {
                name: gpu.name,
                vram_mb: gpu.vram_mb,
            });
        }
    }

    gpus
}

fn join_name(vendor: &str, device: &str) -> String {
    let vendor = short_vendor(vendor);
    match (vendor.trim(), device.trim()) {
        ("", "") => "Unknown GPU".to_string(),
        ("", device) => device.to_string(),
        (vendor, "") => vendor.to_string(),
        (vendor, device) => format!("{vendor} {device}"),
    }
}

/// Shorten the vendor names that lspci reports in full.
fn short_vendor(vendor: &str) -> String {
    let lower = vendor.to_ascii_lowercase();
    let short = if lower.contains("nvidia") {
        "NVIDIA"
    } else if lower.contains("advanced micro devices") || lower.contains("amd/ati") {
        "AMD"
    } else if lower.contains("intel") {
        "Intel"
    } else if lower.contains("apple") {
        "Apple"
    } else if lower.contains("broadcom") {
        "Broadcom"
    } else if lower.contains("vmware") {
        "VMware"
    } else if lower.contains("microsoft") {
        "Microsoft"
    } else {
        return vendor.trim().to_string();
    };

    short.to_string()
}

fn nvidia_smi() -> Vec<NvGpu> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,pci.bus_id",
            "--format=csv,noheader,nounits",
        ])
        .output();

    match output {
        Ok(out) if out.status.success() => parse_nvidia_smi(&String::from_utf8_lossy(&out.stdout)),
        _ => Vec::new(),
    }
}

fn lspci() -> Vec<PciGpu> {
    let output = Command::new("lspci").args(["-D", "-mm"]).output();

    match output {
        Ok(out) if out.status.success() => parse_lspci(&String::from_utf8_lossy(&out.stdout)),
        _ => Vec::new(),
    }
}

fn parse_nvidia_smi(text: &str) -> Vec<NvGpu> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.eq_ignore_ascii_case("no devices were found") {
                return None;
            }

            // From the right, so commas inside the GPU name are harmless.
            let mut fields = line.rsplitn(3, ',');
            let bus_id = fields.next()?.trim();
            let vram_mb = fields.next()?.trim();
            let name = fields.next()?.trim();

            if name.is_empty() {
                return None;
            }

            Some(NvGpu {
                name: name.to_string(),
                vram_mb: vram_mb.parse::<f64>().ok().map(|m| m.round() as u64),
                bus_id: (!bus_id.is_empty() && bus_id != "N/A").then(|| bus_id.to_string()),
            })
        })
        .collect()
}

fn parse_lspci(text: &str) -> Vec<PciGpu> {
    text.lines()
        .filter_map(|line| {
            let fields = split_quoted(line);
            if fields.len() < 4 {
                return None;
            }
            let class = &fields[1];
            let is_gpu = class.contains("VGA")
                || class.contains("3D controller")
                || class.contains("Display controller");
            if !is_gpu {
                return None;
            }

            Some(PciGpu {
                slot: fields[0].trim().to_string(),
                vendor: fields[2].clone(),
                device: fields[3].clone(),
            })
        })
        .collect()
}

/// Split an `lspci -mm` line into fields; quoted fields may contain spaces.
fn split_quoted(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;

    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    fields.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        fields.push(current);
    }

    fields
}

fn sysfs_vram_mb(slot: &str) -> Option<u64> {
    let bytes = fs::read_to_string(format!("/sys/bus/pci/devices/{slot}/mem_info_vram_total"))
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    (bytes > 0).then_some(bytes / 1024 / 1024)
}

fn nvidia_proc_vram(slot: &str) -> Option<u64> {
    let info = fs::read_to_string(format!("/proc/driver/nvidia/gpus/{slot}/information")).ok()?;
    for line in info.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim() == "Video Memory" {
            return value.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn bus_ids_equal(a: &str, b: &str) -> bool {
    normalize_bus_id(a) == normalize_bus_id(b)
}

/// `00000000:01:00.0` (nvidia-smi) and `0000:01:00.0` (lspci) are the same bus.
fn normalize_bus_id(id: &str) -> String {
    let id = id.trim().to_ascii_lowercase();
    match id.split_once(':') {
        Some((domain, rest)) => {
            let domain = domain.trim_start_matches('0');
            format!("{domain:0>4}:{rest}")
        }
        None => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_smi_output() {
        let text = "\
NVIDIA GeForce RTX 3060, 12288, 00000000:01:00.0
NVIDIA GeForce GTX 1050 Ti, 4096, 00000000:02:00.0
";
        let gpus = parse_nvidia_smi(text);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 3060");
        assert_eq!(gpus[0].vram_mb, Some(12288));
        assert_eq!(gpus[0].bus_id.as_deref(), Some("00000000:01:00.0"));
    }

    #[test]
    fn handles_commas_in_gpu_name() {
        let text = "NVIDIA A100, Special Edition, 81920, 00000000:01:00.0\n";
        let gpus = parse_nvidia_smi(text);
        assert_eq!(gpus[0].name, "NVIDIA A100, Special Edition");
        assert_eq!(gpus[0].vram_mb, Some(81920));
    }

    #[test]
    fn handles_unknown_nvidia_memory() {
        let gpus = parse_nvidia_smi("NVIDIA GPU, N/A, N/A\n");
        assert_eq!(gpus[0].vram_mb, None);
        assert_eq!(gpus[0].bus_id, None);
    }

    #[test]
    fn parses_lspci_gpus_only() {
        let text = "\
0000:00:00.0 \"Host bridge\" \"Advanced Micro Devices, Inc.\" \"Starship/Matisse Root Complex\"
0000:01:00.0 \"VGA compatible controller\" \"NVIDIA Corporation\" \"GA106 [GeForce RTX 3060 Lite Hash Rate]\" -r01 \"ASUSTeK Computer Inc.\" \"Device 87c1\"
0000:0a:00.0 \"3D controller\" \"NVIDIA Corporation\" \"GA107M [GeForce RTX 3050 Mobile]\" -ra1 \"Lenovo\" \"Device 3b7d\"
0000:0b:00.0 \"Audio device\" \"NVIDIA Corporation\" \"GA106 High Definition Audio Controller\"
";
        let gpus = parse_lspci(text);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].slot, "0000:01:00.0");
        assert_eq!(gpus[0].vendor, "NVIDIA Corporation");
        assert_eq!(gpus[0].device, "GA106 [GeForce RTX 3060 Lite Hash Rate]");
        assert_eq!(gpus[1].slot, "0000:0a:00.0");
    }

    #[test]
    fn normalizes_bus_ids() {
        assert!(bus_ids_equal("00000000:01:00.0", "0000:01:00.0"));
        assert!(bus_ids_equal("0000:0A:00.0", "00000000:0a:00.0"));
        assert!(!bus_ids_equal("0000:01:00.0", "0000:02:00.0"));
    }

    #[test]
    fn merges_nvidia_names_with_pci_entries() {
        let nvidia = vec![NvGpu {
            name: "NVIDIA GeForce RTX 3060".to_string(),
            vram_mb: Some(12288),
            bus_id: Some("00000000:01:00.0".to_string()),
        }];
        let pci = vec![
            PciGpu {
                slot: "0000:01:00.0".to_string(),
                vendor: "NVIDIA Corporation".to_string(),
                device: "GA106 [GeForce RTX 3060]".to_string(),
            },
            PciGpu {
                slot: "0000:0a:00.0".to_string(),
                vendor: "Intel Corporation".to_string(),
                device: "Raptor Lake Integrated Graphics".to_string(),
            },
        ];

        let gpus = merge(nvidia, pci);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 3060");
        assert_eq!(gpus[0].vram_mb, Some(12288));
        assert_eq!(gpus[1].name, "Intel Raptor Lake Integrated Graphics");
        assert_eq!(gpus[1].vram_mb, None);
    }

    #[test]
    fn shortens_long_vendor_names() {
        assert_eq!(short_vendor("NVIDIA Corporation"), "NVIDIA");
        assert_eq!(
            short_vendor("Advanced Micro Devices, Inc. [AMD/ATI]"),
            "AMD"
        );
        assert_eq!(short_vendor("Intel Corporation"), "Intel");
        assert_eq!(short_vendor("Some Tiny Vendor"), "Some Tiny Vendor");
    }

    #[test]
    fn keeps_nvidia_gpus_missing_from_lspci() {
        let nvidia = vec![NvGpu {
            name: "NVIDIA GeForce RTX 4090".to_string(),
            vram_mb: Some(24564),
            bus_id: None,
        }];
        let gpus = merge(nvidia, Vec::new());
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4090");
    }

    #[test]
    fn splits_quoted_lspci_fields() {
        let fields = split_quoted(
            "0000:01:00.0 \"VGA compatible controller\" \"NVIDIA Corporation\" \"GA106 [RTX 3060]\" -r01",
        );
        assert_eq!(fields.len(), 5);
        assert_eq!(fields[2], "NVIDIA Corporation");
        assert_eq!(fields[3], "GA106 [RTX 3060]");
    }
}
