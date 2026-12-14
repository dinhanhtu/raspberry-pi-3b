// The WiFi panel's wire shapes: the link the Pi is on, and what the last scan
// found. A scan drops the link it would be reported over, so its result is
// posted once, cached on the Pi, and read from there.

use super::WifiRead;

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WifiStatus {
    pub ssid: Option<String>,
    pub signal: Option<i64>,
    pub state: String,
    pub ip: Option<String>,
    pub device: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Network {
    pub ssid: String,
    pub signal: i64,
    pub security: String,
    pub active: bool,
    pub saved: bool,
}

impl WifiRead {
    #[cfg(feature = "server")]
    pub fn new(
        status: crate::host::wifi::WifiStatus,
        scanned: Vec<crate::host::wifi::Network>,
    ) -> WifiRead {
        WifiRead {
            status: WifiStatus::from(status),
            scanned: scanned.into_iter().map(Network::from).collect(),
        }
    }
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;

    impl From<crate::host::wifi::WifiStatus> for WifiStatus {
        fn from(status: crate::host::wifi::WifiStatus) -> WifiStatus {
            WifiStatus {
                ssid: status.ssid,
                signal: status.signal,
                state: status.state,
                ip: status.ip,
                device: status.device,
            }
        }
    }

    impl From<crate::host::wifi::Network> for Network {
        fn from(network: crate::host::wifi::Network) -> Network {
            Network {
                ssid: network.ssid,
                signal: network.signal,
                security: network.security,
                active: network.active,
                saved: network.saved,
            }
        }
    }
}
