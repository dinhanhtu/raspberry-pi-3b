// Bluetooth control through bluetoothctl.
//
// Device addresses arrive over HTTP, so every one is checked against a strict
// MAC pattern before it reaches a subprocess, and action names come from a
// fixed set.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::exec;

pub const ACTIONS: [&str; 6] = [
    "connect",
    "disconnect",
    "pair",
    "trust",
    "untrust",
    "remove",
];
const SLOW: [&str; 2] = ["connect", "pair"];

#[derive(Debug, Clone, Default)]
pub struct Controller {
    pub available: bool,
    pub name: String,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Device {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct BtStatus {
    pub controller: Controller,
    pub devices: Vec<Device>,
}

pub fn valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
}

pub fn check_mac(mac: &str) -> Result<String, String> {
    if valid_mac(mac) {
        Ok(mac.to_uppercase())
    } else {
        Err(format!("invalid device address: {mac:?}"))
    }
}

/// `[MAC] -> name` from `bluetoothctl devices` style output.
pub fn parse_devices(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Device ") else {
            continue;
        };
        let mut parts = rest.splitn(2, char::is_whitespace);
        let mac = parts.next().unwrap_or("").trim();
        if !valid_mac(mac) {
            continue;
        }
        let name = parts.next().unwrap_or("").trim();
        let name = if name.is_empty() {
            mac.to_uppercase()
        } else {
            name.to_string()
        };
        found.insert(mac.to_uppercase(), name);
    }
    found
}

/// `Key: value` fields from `bluetoothctl show`.
pub fn parse_show(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once(':') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || !key.chars().next().unwrap_or(' ').is_alphanumeric() {
            continue;
        }
        fields.insert(key.to_string(), value.trim().to_string());
    }
    fields
}

pub fn controller_from(text: &str, ok: bool) -> Controller {
    if !ok {
        return Controller::default();
    }
    let fields = parse_show(text);
    Controller {
        available: !fields.is_empty(),
        name: fields
            .get("Name")
            .or_else(|| fields.get("Alias"))
            .cloned()
            .unwrap_or_default(),
        powered: fields.get("Powered").map(String::as_str) == Some("yes"),
        discoverable: fields.get("Discoverable").map(String::as_str) == Some("yes"),
        discovering: fields.get("Discovering").map(String::as_str) == Some("yes"),
    }
}

pub fn sort_devices(devices: &mut [Device]) {
    devices.sort_by(|a, b| {
        (!a.connected, !a.paired, a.name.to_lowercase()).cmp(&(
            !b.connected,
            !b.paired,
            b.name.to_lowercase(),
        ))
    });
}

async fn device_list(args: &[&str]) -> BTreeMap<String, String> {
    let mut argv = vec!["bluetoothctl", "devices"];
    argv.extend_from_slice(args);
    let out = exec::run(&argv, Duration::from_secs(6)).await;
    if !out.ok() {
        BTreeMap::new()
    } else {
        parse_devices(&out.text)
    }
}

pub async fn status() -> BtStatus {
    let (show, known, paired, connected, trusted) = tokio::join!(
        exec::run(&["bluetoothctl", "show"], Duration::from_secs(6)),
        device_list(&[]),
        device_list(&["Paired"]),
        device_list(&["Connected"]),
        device_list(&["Trusted"]),
    );
    let mut paired = paired;
    if paired.is_empty() {
        // bluez < 5.65 has no `devices Paired` filter.
        let out = exec::run(&["bluetoothctl", "paired-devices"], Duration::from_secs(6)).await;
        if out.ok() {
            paired = parse_devices(&out.text);
        }
    }
    let mut all = known;
    all.extend(paired.clone());
    all.extend(connected.clone());
    let mut devices: Vec<Device> = all
        .into_iter()
        .map(|(mac, name)| Device {
            paired: paired.contains_key(&mac),
            connected: connected.contains_key(&mac),
            trusted: trusted.contains_key(&mac),
            mac,
            name,
        })
        .collect();
    sort_devices(&mut devices);
    BtStatus {
        controller: controller_from(&show.text, show.ok()),
        devices,
    }
}

pub async fn action(name: &str, mac: &str) -> Result<BtStatus, String> {
    if !ACTIONS.contains(&name) {
        return Err(format!("unsupported action: {name}"));
    }
    let mac = check_mac(mac)?;
    let seconds = if SLOW.contains(&name) { 25 } else { 8 };
    let out = exec::run(&["bluetoothctl", name, &mac], Duration::from_secs(seconds)).await;
    let text = out.text.trim();
    // bluetoothctl exits 0 even when the controller refuses; the reply text is
    // the real result signal.
    if !out.ok() || text.contains("Failed") || text.contains("not available") {
        let last = text.lines().last().map(str::trim).unwrap_or("");
        return Err(if last.is_empty() {
            format!("{name} failed")
        } else {
            last.to_string()
        });
    }
    Ok(status().await)
}

pub async fn power(on: bool) -> Result<BtStatus, String> {
    let out = exec::run(
        &["bluetoothctl", "power", if on { "on" } else { "off" }],
        Duration::from_secs(8),
    )
    .await;
    if !out.ok() {
        return Err(match out.text.trim() {
            "" => "power change failed".to_string(),
            text => text.to_string(),
        });
    }
    Ok(status().await)
}

/// Blocking discovery window; returns the list it produced.
pub async fn scan(seconds: i64) -> BtStatus {
    let seconds = seconds.clamp(1, 30);
    let argv = [
        "bluetoothctl",
        "--timeout",
        &seconds.to_string(),
        "scan",
        "on",
    ];
    let _ = exec::run(&argv, Duration::from_secs(seconds as u64 + 8)).await;
    status().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_validation_is_strict() {
        assert!(valid_mac("AA:BB:CC:DD:EE:FF"));
        assert!(valid_mac("aa:bb:cc:dd:ee:ff"));
        assert!(!valid_mac("AA:BB:CC:DD:EE"));
        assert!(!valid_mac("AA:BB:CC:DD:EE:FF; rm -rf /"));
        assert!(!valid_mac(""));
        assert_eq!(check_mac("aa:bb:cc:dd:ee:01").unwrap(), "AA:BB:CC:DD:EE:01");
        assert!(check_mac("nope").is_err());
    }

    #[test]
    fn device_lines_keep_names_with_spaces() {
        let found = parse_devices(
            "Device AA:BB:CC:DD:EE:01 My Speaker\nDevice AA:BB:CC:DD:EE:02\nDevice garbage\n",
        );
        assert_eq!(
            found.get("AA:BB:CC:DD:EE:01").map(String::as_str),
            Some("My Speaker")
        );
        assert_eq!(
            found.get("AA:BB:CC:DD:EE:02").map(String::as_str),
            Some("AA:BB:CC:DD:EE:02")
        );
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn show_fields_and_controller_flags() {
        let text = "Controller AA:BB:CC:DD:EE:FF (public)\n\tName: pi\n\tAlias: RaspberryPi\n\tPowered: yes\n\tDiscoverable: no\n\tDiscovering: yes\n";
        let controller = controller_from(text, true);
        assert!(controller.available);
        assert_eq!(controller.name, "pi");
        assert!(controller.powered);
        assert!(!controller.discoverable);
        assert!(controller.discovering);
        assert!(!controller_from(text, false).available);
    }

    #[test]
    fn sorting_puts_actionable_devices_first() {
        let mut devices = vec![
            Device {
                mac: "1".into(),
                name: "zed".into(),
                ..Default::default()
            },
            Device {
                mac: "2".into(),
                name: "paired".into(),
                paired: true,
                ..Default::default()
            },
            Device {
                mac: "3".into(),
                name: "live".into(),
                paired: true,
                connected: true,
                ..Default::default()
            },
            Device {
                mac: "4".into(),
                name: "alpha".into(),
                ..Default::default()
            },
        ];
        sort_devices(&mut devices);
        let order: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(order, vec!["live", "paired", "alpha", "zed"]);
    }
}
