// The Wi-Fi networks this host has saved, and forgetting one: deleting its
// NetworkManager profiles. `connection show` cannot print the SSID inside a
// profile for all of them at once, so each profile is asked on its own.
//
// Like the rest of wifi.rs, the name only ever reaches nmcli as an argv entry.

use std::time::Duration;

use crate::exec;
use crate::host::wifi;

/// The UUIDs of the Wi-Fi profiles in `nmcli -t -f UUID,TYPE connection show`.
fn wifi_uuids(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(_, kind)| kind.trim() == "802-11-wireless")
        .map(|(uuid, _)| uuid.trim().to_string())
        .collect()
}

/// Profiles are named by whoever made them, so the SSID inside decides which
/// ones are this network.
fn matching(profiles: &[(String, String)], ssid: &str) -> Vec<String> {
    let ssid = ssid.trim();
    profiles
        .iter()
        .filter(|(_, own)| own.trim() == ssid)
        .map(|(uuid, _)| uuid.clone())
        .collect()
}

/// Every Wi-Fi profile as (uuid, the SSID it joins).
async fn profiles() -> Vec<(String, String)> {
    let listed = exec::run(
        &["nmcli", "-t", "-f", "UUID,TYPE", "connection", "show"],
        Duration::from_secs(5),
    )
    .await;
    let mut profiles = Vec::new();
    for uuid in wifi_uuids(&listed.text) {
        let own = exec::run(
            &[
                "nmcli",
                "-g",
                "802-11-wireless.ssid",
                "connection",
                "show",
                "uuid",
                &uuid,
            ],
            Duration::from_secs(5),
        )
        .await;
        profiles.push((uuid, own.text.trim().to_string()));
    }
    profiles
}

pub async fn saved_ssids() -> Vec<String> {
    profiles()
        .await
        .into_iter()
        .map(|(_, ssid)| ssid)
        .filter(|ssid| !ssid.is_empty())
        .collect()
}

/// The link in use is refused: forgetting it cuts the Pi off a network it may
/// only be reachable through, and nothing here could join it back.
pub async fn forget(ssid: &str) -> Result<(), String> {
    if wifi::status().await.ssid.as_deref() == Some(ssid.trim()) {
        return Err("connected now; join another network first".into());
    }
    let profiles = profiles().await;
    let found = matching(&profiles, ssid);
    if found.is_empty() {
        return Err("no saved network with that name".into());
    }
    for uuid in found {
        let out = exec::run(
            &["nmcli", "connection", "delete", "uuid", &uuid],
            Duration::from_secs(10),
        )
        .await;
        if !out.ok() {
            return Err(match out.text.trim() {
                "" => "forget failed".to_string(),
                text => text.to_string(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wifi_profiles_are_looked_at() {
        let out = "aaa:802-11-wireless\nbbb:802-3-ethernet\nccc:loopback\nddd:802-11-wireless\n";
        assert_eq!(wifi_uuids(out), vec!["aaa", "ddd"]);
    }

    #[test]
    fn a_name_matches_by_ssid_and_every_profile_of_it() {
        let profiles = vec![
            ("u1".to_string(), "Home\n".to_string()),
            ("u2".to_string(), "Home 5G".to_string()),
            ("u3".to_string(), "Home".to_string()),
        ];
        assert_eq!(matching(&profiles, " Home "), vec!["u1", "u3"]);
        assert!(matching(&profiles, "Cafe").is_empty());
    }
}
