// Connects the configured Bluetooth speakers after a boot.
//
// The speakers never dial the Pi: they only answer when it connects to them,
// so after a reboot both sit idle until someone presses a button. The wait
// is bounded on purpose. A page scan that never ends for a speaker that is
// switched off costs the dongle airtime, which makes the ones that are playing stutter.

use std::time::Duration;

use crate::exec;

/// Rounds of the whole list, and the pause between them. The controller and
/// BlueALSA come up a little after this process, and a speaker may be woken late.
pub const ROUNDS: u32 = 12;
pub const GAP: Duration = Duration::from_secs(15);

/// The distinct speaker addresses the sink entries name, in order.
pub fn macs(sinks: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for mac in sinks.iter().filter_map(|entry| super::airplay::mac(entry)) {
        if !seen.iter().any(|known| known.eq_ignore_ascii_case(&mac)) {
            seen.push(mac);
        }
    }
    seen
}

/// Calls `try_one` on every address that is not connected yet, once per round,
/// and stops as soon as all of them are. Returns the ones still unconnected.
pub async fn reconnect<F>(macs: &[String], rounds: u32, gap: Duration, try_one: F) -> Vec<String>
where
    F: AsyncFn(&str) -> bool,
{
    let mut pending: Vec<String> = macs.to_vec();
    for round in 0..rounds {
        let mut still = Vec::new();
        for mac in pending {
            if !try_one(&mac).await {
                still.push(mac);
            }
        }
        pending = still;
        if pending.is_empty() || round + 1 == rounds {
            break;
        }
        tokio::time::sleep(gap).await;
    }
    pending
}

/// One speaker: already connected counts as done, else ask bluetoothctl to connect.
pub async fn connect_one(mac: &str) -> bool {
    let info = exec::run(&["bluetoothctl", "info", mac], Duration::from_secs(6)).await;
    if info.text.contains("Connected: yes") {
        return true;
    }
    let out = exec::run(&["bluetoothctl", "connect", mac], Duration::from_secs(25)).await;
    out.text.contains("Connection successful")
}

pub async fn connect_sinks(sinks: &[String]) {
    let wanted = macs(sinks);
    for mac in reconnect(&wanted, ROUNDS, GAP, connect_one).await {
        eprintln!("bluetooth: {mac} did not connect after boot");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn sinks() -> Vec<String> {
        vec![
            "HOCO@bluealsa:DEV=F6:40:D0:A0:46:10,PROFILE=a2dp".to_string(),
            "Fosi@bluealsa:DEV=F4:4E:FD:C8:51:0F,PROFILE=a2dp".to_string(),
            "again@bluealsa:DEV=f6:40:d0:a0:46:10,PROFILE=a2dp".to_string(),
            "plain-alsa-device".to_string(),
        ]
    }

    #[test]
    fn each_speaker_is_named_once_and_non_bluetooth_entries_are_skipped() {
        assert_eq!(macs(&sinks()), ["F6:40:D0:A0:46:10", "F4:4E:FD:C8:51:0F"]);
    }

    /// A speaker that wakes on the third round must not make the connected one
    /// be asked again, or the stream already playing on it would be disturbed.
    #[tokio::test]
    async fn a_late_speaker_is_retried_and_a_connected_one_is_left_alone() {
        let asked = RefCell::new(Vec::<String>::new());
        let left = reconnect(&macs(&sinks()), 5, Duration::ZERO, async |mac: &str| {
            asked.borrow_mut().push(mac.to_string());
            let late = mac.starts_with("F4");
            !late
                || asked
                    .borrow()
                    .iter()
                    .filter(|m| m.starts_with("F4"))
                    .count()
                    >= 3
        })
        .await;
        assert!(left.is_empty());
        let asked = asked.into_inner();
        assert_eq!(asked.iter().filter(|m| m.starts_with("F6")).count(), 1);
        assert_eq!(asked.iter().filter(|m| m.starts_with("F4")).count(), 3);
    }

    #[tokio::test]
    async fn a_speaker_that_never_answers_is_given_up_on_after_the_rounds() {
        let asked = RefCell::new(0u32);
        let left = reconnect(&macs(&sinks()), 4, Duration::ZERO, async |mac: &str| {
            if mac.starts_with("F4") {
                *asked.borrow_mut() += 1;
            }
            !mac.starts_with("F4")
        })
        .await;
        assert_eq!(left, ["F4:4E:FD:C8:51:0F"]);
        assert_eq!(asked.into_inner(), 4);
    }
}
