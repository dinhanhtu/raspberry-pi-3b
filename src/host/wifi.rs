// WiFi management through nmcli.
//
// SSID and password values from HTTP requests reach nmcli only as argv entries,
// never interpolated into a shell string, so they cannot become syntax.

use std::time::Duration;

use crate::exec;

const SSID_MAX: usize = 64;
const WIFI_FIELDS: &str = "ACTIVE,SSID,SIGNAL,SECURITY";

#[derive(Debug, Clone, Default)]
pub struct WifiStatus {
    pub ssid: Option<String>,
    pub signal: Option<i64>,
    pub state: String,
    pub ip: Option<String>,
    pub device: String,
}

#[derive(Debug, Clone, Default)]
pub struct Network {
    pub ssid: String,
    pub signal: i64,
    pub security: String,
    pub active: bool,
    pub saved: bool,
}

/// Split on unescaped colons; nmcli -t escapes embedded ones as `\:`.
pub fn split_escaped(line: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            ':' => {
                parts.push(std::mem::take(&mut current));
            }
            other => current.push(other),
        }
    }
    parts.push(current);
    parts
}

pub fn parse_list(out: &str, saved: &[String]) -> Vec<Network> {
    let mut entries: Vec<Network> = Vec::new();
    for line in out.lines() {
        let parts = split_escaped(line);
        if parts.len() < 4 {
            continue;
        }
        let ssid = parts[1].trim().to_string();
        if ssid.is_empty() {
            continue; // hidden network
        }
        let security = match parts[3].trim() {
            "--" => String::new(),
            other => other.to_string(),
        };
        entries.push(Network {
            saved: saved.iter().any(|known| known == &ssid),
            ssid,
            signal: parts[2].trim().parse().unwrap_or(0),
            security,
            active: parts[0] == "yes",
        });
    }
    entries
}

/// Deduplicate by SSID keeping the strongest signal, active networks first.
pub fn rank(networks: Vec<Network>) -> Vec<Network> {
    let mut best: Vec<Network> = Vec::new();
    for network in networks {
        match best.iter_mut().find(|kept| kept.ssid == network.ssid) {
            Some(kept) => {
                if network.signal > kept.signal {
                    *kept = network;
                }
            }
            None => best.push(network),
        }
    }
    best.sort_by(|a, b| {
        (!a.active, -a.signal, a.ssid.to_lowercase()).cmp(&(
            !b.active,
            -b.signal,
            b.ssid.to_lowercase(),
        ))
    });
    best
}

async fn device_name() -> String {
    let out = exec::run(
        &["nmcli", "-t", "-f", "DEVICE,TYPE", "device"],
        Duration::from_secs(5),
    )
    .await;
    for line in out.text.lines() {
        if let Some((name, kind)) = line.split_once(':') {
            if kind.trim() == "wifi" {
                return name.trim().to_string();
            }
        }
    }
    "wlan0".into()
}

async fn saved_ssids() -> Vec<String> {
    let out = exec::run(
        &["nmcli", "-g", "802-11-wireless.ssid", "connection", "show"],
        Duration::from_secs(5),
    )
    .await;
    out.text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

pub async fn status() -> WifiStatus {
    let device = device_name().await;
    let (list, states) = tokio::join!(
        exec::run(
            &["nmcli", "-t", "-f", WIFI_FIELDS, "device", "wifi", "list"],
            Duration::from_secs(6)
        ),
        exec::run(
            &["nmcli", "-t", "-f", "DEVICE,STATE", "device", "status"],
            Duration::from_secs(5)
        ),
    );
    let mut status = WifiStatus {
        state: "unknown".into(),
        device: device.clone(),
        ..Default::default()
    };
    for network in parse_list(&list.text, &[]) {
        if network.active {
            status.ssid = Some(network.ssid);
            status.signal = Some(network.signal);
            break;
        }
    }
    for line in states.text.lines() {
        if let Some((name, state)) = line.split_once(':') {
            if name.trim() == device {
                status.state = state.trim().to_string();
                break;
            }
        }
    }
    if status.ssid.is_some() {
        let out = exec::run(
            &[
                "nmcli",
                "-t",
                "-f",
                "IP4.ADDRESS",
                "device",
                "show",
                &device,
            ],
            Duration::from_secs(5),
        )
        .await;
        for line in out.text.lines() {
            if line.contains("IP4.ADDRESS") {
                let addr = split_escaped(line).pop().unwrap_or_default();
                status.ip = addr
                    .split('/')
                    .next()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_string);
                break;
            }
        }
    }
    status
}

/// Fresh scan: rescan=yes asks NetworkManager for a new sweep.
pub async fn scan() -> Vec<Network> {
    let (list, saved) = tokio::join!(
        exec::run(
            &[
                "nmcli",
                "-t",
                "-f",
                WIFI_FIELDS,
                "device",
                "wifi",
                "list",
                "--rescan",
                "yes"
            ],
            Duration::from_secs(15)
        ),
        saved_ssids(),
    );
    rank(parse_list(&list.text, &saved))
}

pub async fn connect(ssid: &str, password: Option<&str>) -> Result<WifiStatus, String> {
    if ssid.trim().is_empty() || ssid.len() > SSID_MAX {
        return Err("invalid SSID".into());
    }
    let mut argv: Vec<&str> = vec!["nmcli", "device", "wifi", "connect", ssid];
    if let Some(password) = password.filter(|value| !value.is_empty()) {
        argv.push("password");
        argv.push(password);
    }
    // A real association can take 20-30 s on a Pi 3B.
    let out = exec::run(&argv, Duration::from_secs(35)).await;
    let text = out.text.trim();
    if !out.ok() || text.contains("Error") || text.contains("Timeout") {
        let last = text.lines().last().map(str::trim).unwrap_or("");
        return Err(if last.is_empty() {
            "connect failed".into()
        } else {
            last.to_string()
        });
    }
    Ok(status().await)
}

pub async fn disconnect() -> Result<WifiStatus, String> {
    let device = device_name().await;
    let out = exec::run(
        &["nmcli", "device", "disconnect", &device],
        Duration::from_secs(10),
    )
    .await;
    if !out.ok() {
        return Err(match out.text.trim() {
            "" => "disconnect failed".to_string(),
            text => text.to_string(),
        });
    }
    Ok(status().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_colons_stay_inside_the_ssid() {
        assert_eq!(
            split_escaped("no:Cafe\\: Free:80:WPA2"),
            vec!["no", "Cafe: Free", "80", "WPA2"]
        );
        assert_eq!(split_escaped("plain"), vec!["plain"]);
    }

    #[test]
    fn list_parsing_keeps_active_ssid_and_saved_flag() {
        let out = "yes:Cafe\\: Free:80:WPA2\nno:Neighbour:42:\nno::99:WPA2\nbroken\n";
        let saved = vec!["Cafe: Free".to_string()];
        let networks = parse_list(out, &saved);
        assert_eq!(networks.len(), 2, "hidden ssid is skipped: {networks:?}");
        assert!(networks[0].active);
        assert_eq!(networks[0].ssid, "Cafe: Free");
        assert_eq!(networks[0].signal, 80);
        assert!(networks[0].saved);
        assert_eq!(networks[1].security, "");
        assert!(!networks[1].saved);
    }

    #[test]
    fn ranking_dedupes_by_signal_and_active_first() {
        let networks = vec![
            Network {
                ssid: "B".into(),
                signal: 10,
                ..Default::default()
            },
            Network {
                ssid: "A".into(),
                signal: 40,
                ..Default::default()
            },
            Network {
                ssid: "A".into(),
                signal: 70,
                active: true,
                ..Default::default()
            },
            Network {
                ssid: "C".into(),
                signal: 99,
                ..Default::default()
            },
        ];
        let ranked = rank(networks);
        let order: Vec<&str> = ranked.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(order, vec!["A", "C", "B"]);
        assert_eq!(ranked[0].signal, 70);
        assert!(ranked[0].active);
    }
}
