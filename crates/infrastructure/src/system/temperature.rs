//! CPU temperature from sysfs thermal zones and hardware monitors.

use std::fs;
use std::path::Path;

/// Reads the hottest CPU temperature, in Celsius with one decimal.
pub(super) fn cpu_temperature(sys_root: &Path) -> Option<f32> {
    thermal_temperature(&sys_root.join("class/thermal"))
        .or_else(|| hwmon_temperature(&sys_root.join("class/hwmon")))
        .map(|milli| ((milli as f64 / 100.0).round() / 10.0) as f32)
}

fn thermal_temperature(root: &Path) -> Option<i64> {
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|entry| {
            let zone = entry.path();
            let kind = fs::read_to_string(zone.join("type")).unwrap_or_default();
            let kind = kind.trim();
            // Keep unlabeled thermal zones for systems that only expose a temperature.
            (kind.is_empty() || kind.starts_with("cpu") || kind == "x86_pkg_temp")
                .then(|| millidegrees(&zone.join("temp")))
                .flatten()
        })
        .max()
}

fn hwmon_temperature(root: &Path) -> Option<i64> {
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("hwmon"))
        .filter_map(|entry| chip_temperature(&entry.path()))
        .max()
}

fn chip_temperature(chip: &Path) -> Option<i64> {
    let name = fs::read_to_string(chip.join("name")).ok()?;
    let driver = name.trim();
    if !matches!(driver, "coretemp" | "k10temp") {
        return None;
    }
    fs::read_dir(chip)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let index = name.to_str()?.strip_prefix("temp")?.strip_suffix("_input")?;
            if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let label = fs::read_to_string(chip.join(format!("temp{index}_label"))).unwrap_or_default();
            let priority = match (driver, label.trim()) {
                ("coretemp", "Package id 0") | ("k10temp", "Tdie") => 2,
                ("coretemp", label) if label.starts_with("Package id ") => 1,
                ("k10temp", "Tctl") => 1,
                ("coretemp", _) => 0,
                ("k10temp", "") if index == "1" => 0,
                _ => return None,
            };
            Some((priority, millidegrees(&entry.path())?))
        })
        .max()
        .map(|(_, milli)| milli)
}

fn millidegrees(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_sensor(root: &Path, dir: &str, files: &[(&str, &str)]) {
        let dir = root.join(dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, value) in files {
            fs::write(dir.join(name), value).unwrap();
        }
    }

    #[test]
    fn uses_the_intel_package_when_no_cpu_thermal_zone_is_readable() {
        let root = tempfile::tempdir().unwrap();
        create_sensor(
            root.path(),
            "class/thermal/thermal_zone0",
            &[("type", "acpitz"), ("temp", "79500")],
        );
        create_sensor(
            root.path(),
            "class/hwmon/hwmon0",
            &[
                ("name", "coretemp\n"),
                ("temp1_label", "Package id 0\n"),
                ("temp1_input", "48349\n"),
                ("temp2_label", "Core 0"),
                ("temp2_input", "56000"),
            ],
        );
        create_sensor(
            root.path(),
            "class/hwmon/hwmon1",
            &[("name", "nvme"), ("temp1_input", "90000")],
        );
        assert_eq!(cpu_temperature(root.path()), Some(48.3));

        create_sensor(
            root.path(),
            "class/thermal/thermal_zone1",
            &[("type", "x86_pkg_temp"), ("temp", "37000")],
        );
        assert_eq!(cpu_temperature(root.path()), Some(37.0));
    }

    #[test]
    fn prefers_the_amd_die_and_uses_tctl_when_it_cannot_read_the_die() {
        let root = tempfile::tempdir().unwrap();
        let chip = "class/hwmon/hwmon0";
        create_sensor(
            root.path(),
            chip,
            &[
                ("name", "k10temp"),
                ("temp1_label", "Tctl"),
                ("temp1_input", "63000"),
                ("temp2_label", "Tdie"),
                ("temp2_input", "53000"),
                ("temp3_label", "Tccd1"),
                ("temp3_input", "82750"),
            ],
        );
        assert_eq!(cpu_temperature(root.path()), Some(53.0));
        fs::write(root.path().join(chip).join("temp2_input"), "invalid").unwrap();
        assert_eq!(cpu_temperature(root.path()), Some(63.0));
    }
}
