//! Reads the text NUT's tools print.

use lar_domain::ups::UpsReading;

/// `upsc <ups>` prints `key: value` lines.
pub(super) fn reading(text: &str) -> (UpsReading, Option<String>) {
    let get = |key: &str| {
        text.lines()
            .filter_map(|l| l.split_once(": "))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim().to_owned())
    };
    let percent = |key: &str| {
        get(key)
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v.clamp(0.0, 100.0).round() as u8)
    };
    // `ups.status` is a list of flags: `OL`, `OB DISCHRG`, `OB LB`, `OL CHRG`…
    let status = get("ups.status").unwrap_or_default();
    let flags: Vec<&str> = status.split_whitespace().collect();
    let reading = UpsReading {
        on_battery: flags.contains(&"OB"),
        low_battery: flags.contains(&"LB"),
        charging: flags.contains(&"CHRG"),
        charge: percent("battery.charge"),
        runtime_seconds: get("battery.runtime")
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v.max(0.0) as u32),
        load: percent("ups.load"),
    };
    let model = match (
        get("device.mfr").or_else(|| get("ups.mfr")),
        get("device.model").or_else(|| get("ups.model")),
    ) {
        (Some(mfr), Some(model)) if !model.starts_with(&mfr) => Some(format!("{mfr} {model}")),
        (_, Some(model)) => Some(model),
        (mfr, None) => mfr,
    };
    (reading, model)
}

/// One UPS `nut-scanner` found: the lines that go into `ups.conf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub driver: String,
    pub port: String,
    pub vendorid: Option<String>,
    pub productid: Option<String>,
}

/// A value safe to write into `ups.conf`: letters, digits and a few separators.
fn safe(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:".contains(c))
}

/// The first USB UPS in `nut-scanner -U -q` output (`[nutdev1]` then `key = "value"` lines).
pub(super) fn first_found(text: &str) -> Option<Found> {
    let mut section: Vec<(String, String)> = Vec::new();
    let mut sections = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            if !section.is_empty() {
                sections.push(std::mem::take(&mut section));
            }
        } else if let Some((k, v)) = line.split_once('=') {
            section.push((k.trim().to_owned(), v.trim().trim_matches('"').to_owned()));
        }
    }
    sections.push(section);
    sections.into_iter().find_map(|s| {
        let get = |key: &str| {
            s.iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .filter(|v| safe(v))
        };
        Some(Found {
            driver: get("driver")?,
            port: get("port")?,
            vendorid: get("vendorid"),
            productid: get("productid"),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_upsc() {
        let text = "battery.charge: 87\nbattery.runtime: 1520\ndevice.mfr: American Power Conversion\ndevice.model: Back-UPS ES 700G\nups.load: 12\nups.status: OB DISCHRG\n";
        let (r, model) = reading(text);
        assert!(r.on_battery && !r.low_battery && !r.charging);
        assert_eq!(
            (r.charge, r.runtime_seconds, r.load),
            (Some(87), Some(1520), Some(12))
        );
        assert_eq!(
            model.as_deref(),
            Some("American Power Conversion Back-UPS ES 700G")
        );
        let (r, _) = reading("ups.status: OL CHRG LB\n");
        assert!(!r.on_battery && r.charging && r.low_battery && r.charge.is_none());
    }

    #[test]
    fn finds_the_first_usb_ups_and_refuses_odd_values() {
        let text = "[nutdev1]\n\tdriver = \"usbhid-ups\"\n\tport = \"auto\"\n\tvendorid = \"051D\"\n\tproductid = \"0002\"\n\tproduct = \"Back-UPS ES 700G FW:871.O4 .I USB FW:O4\"\n";
        let found = first_found(text).unwrap();
        assert_eq!(
            found,
            Found {
                driver: "usbhid-ups".into(),
                port: "auto".into(),
                vendorid: Some("051D".into()),
                productid: Some("0002".into())
            }
        );
        assert_eq!(
            first_found("[nutdev1]\n\tdriver = \"usb hid;rm\"\n\tport = \"auto\"\n"),
            None
        );
        assert_eq!(first_found(""), None);
    }
}
