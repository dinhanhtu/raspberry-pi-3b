// Display formatting and the two-way encoding the redirect flash needs.
// Every number the pages show passes through here so the units stay uniform.

#[cfg(any(feature = "server", test))]
use std::time::SystemTime;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flash {
    pub ok: Option<String>,
    pub err: Option<String>,
}

pub fn bytes(value: i64) -> String {
    let value = value.max(0) as f64;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    let mut size = value;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{size:.0} B")
    } else if size < 10.0 {
        format!("{size:.2} {}", UNITS[unit])
    } else if size < 100.0 {
        format!("{size:.1} {}", UNITS[unit])
    } else {
        format!("{size:.0} {}", UNITS[unit])
    }
}

/// `m:ss` under an hour, `h:mm:ss` above it.
pub fn duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (hours, minutes, secs) = (total / 3600, total % 3600 / 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// Compact uptime: `12d 3h`, `3h 41m`, `41m`, `59s`.
pub fn uptime(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let (days, hours, minutes) = (total / 86_400, total % 86_400 / 3600, total % 3600 / 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{}s", total % 60)
    }
}

pub fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    ((part as f64 / total as f64) * 1000.0).round() / 10.0
}

/// Bar tone for a "more is worse" reading (load, disk, memory).
pub fn pressure_tone(percent: f64) -> &'static str {
    if percent >= 90.0 {
        "bad"
    } else if percent >= 75.0 {
        "warn"
    } else {
        "good"
    }
}

#[cfg(any(feature = "server", test))]
pub fn ago(at: Option<SystemTime>) -> String {
    let Some(at) = at else { return "never".into() };
    let Ok(elapsed) = SystemTime::now().duration_since(at) else {
        return "just now".into();
    };
    let seconds = elapsed.as_secs();
    if seconds < 60 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} h ago", seconds / 3600)
    } else {
        format!("{} d ago", seconds / 86_400)
    }
}

pub fn state_label(state: &str) -> &'static str {
    match state {
        "play" => "Playing",
        "pause" => "Paused",
        _ => "Stopped",
    }
}

pub fn signal_word(signal: i64) -> &'static str {
    match signal {
        s if s >= 70 => "strong",
        s if s >= 45 => "ok",
        _ => "weak",
    }
}

/// NetworkManager reports SIGNAL as link quality, 0-100, not dBm.
pub fn signal_percent(quality: i64) -> f64 {
    quality.clamp(0, 100) as f64
}

/// Cache-buster for /art: one stable number per file path, so a track change
/// busts the image and a poll does not.
pub fn track_key(file: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in file.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

pub fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                    Some(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    None => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encode a query value (the flash message and the redirect target).
pub fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Read `?ok=`/`?err=` off the request query string.
pub fn flash(query: Option<&str>) -> Flash {
    let mut flash = Flash::default();
    let Some(query) = query else { return flash };
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let value = decode_component(value);
        if value.is_empty() {
            continue;
        }
        match key {
            "ok" => flash.ok = Some(value),
            "err" => flash.err = Some(value),
            _ => {}
        }
    }
    flash
}

/// One query parameter, percent-decoded.
pub fn query_value(query: Option<&str>, key: &str) -> Option<String> {
    let query = query?;
    for pair in query.split('&') {
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        if name == key {
            return Some(decode_component(value));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn bytes_scale_and_round() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1536), "1.50 KB");
        assert_eq!(bytes(5 * 1024 * 1024), "5.00 MB");
        assert_eq!(bytes(42 * 1024 * 1024 * 1024), "42.0 GB");
        assert_eq!(bytes(-5), "0 B");
    }

    #[test]
    fn durations_switch_to_hours_past_an_hour() {
        assert_eq!(duration(0.0), "0:00");
        assert_eq!(duration(61.6), "1:02");
        assert_eq!(duration(3599.0), "59:59");
        assert_eq!(duration(3661.0), "1:01:01");
        assert_eq!(duration(-1.0), "0:00");
    }

    #[test]
    fn uptime_is_compact() {
        assert_eq!(uptime(45.0), "45s");
        assert_eq!(uptime(600.0), "10m");
        assert_eq!(uptime(3660.0), "1h 01m");
        assert_eq!(uptime(90_000.0), "1d 1h");
    }

    #[test]
    fn percentages_survive_zero_totals() {
        assert_eq!(percent(0, 0), 0.0);
        assert_eq!(percent(1, 3), 33.3);
        assert_eq!(percent(3, 3), 100.0);
    }

    #[test]
    fn pressure_tones_widen_with_load() {
        assert_eq!(pressure_tone(10.0), "good");
        assert_eq!(pressure_tone(80.0), "warn");
        assert_eq!(pressure_tone(95.0), "bad");
    }

    #[test]
    fn duration_since_is_humanised() {
        let now = SystemTime::now();
        assert_eq!(ago(None), "never");
        assert_eq!(ago(Some(now - Duration::from_secs(5))), "just now");
        assert_eq!(ago(Some(now - Duration::from_secs(600))), "10 min ago");
        assert_eq!(ago(Some(now - Duration::from_secs(7200))), "2 h ago");
        assert_eq!(ago(Some(now - Duration::from_secs(172_800))), "2 d ago");
    }

    #[test]
    fn labels_map_mpd_states() {
        assert_eq!(state_label("play"), "Playing");
        assert_eq!(state_label("pause"), "Paused");
        assert_eq!(state_label("stop"), "Stopped");
        assert_eq!(state_label("nonsense"), "Stopped");
    }

    #[test]
    fn flash_round_trips_through_a_redirect() {
        let encoded = format!("ok={}&err=", encode_component("Saved: a+b & c=d"));
        let parsed = flash(Some(&encoded));
        assert_eq!(parsed.ok.as_deref(), Some("Saved: a+b & c=d"));
        assert_eq!(parsed.err, None);
        assert_eq!(flash(None), Flash::default());
        assert_eq!(flash(Some("path=Rock")).ok, None);
        assert_eq!(flash(Some("ok=")).ok, None);
    }

    #[test]
    fn encoding_is_query_safe() {
        assert_eq!(encode_component("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(decode_component("a%20b+c"), "a b c");
        assert_eq!(decode_component("bad%zz"), "bad%zz");
    }

    #[test]
    fn query_values_are_decoded() {
        assert_eq!(
            query_value(Some("path=Rock%2FOld&x=1"), "path").as_deref(),
            Some("Rock/Old")
        );
        assert_eq!(query_value(Some("path="), "path").as_deref(), Some(""));
        assert_eq!(query_value(Some("other=1"), "path"), None);
        assert_eq!(query_value(None, "path"), None);
    }

    #[test]
    fn track_keys_are_stable_per_path() {
        assert_eq!(track_key("a/b.flac"), track_key("a/b.flac"));
        assert_ne!(track_key("a/b.flac"), track_key("a/c.flac"));
    }

    #[test]
    fn signal_percent_is_bounded() {
        assert_eq!(signal_percent(100), 100.0);
        assert_eq!(signal_percent(0), 0.0);
        assert_eq!(signal_percent(240), 100.0);
        assert_eq!(signal_percent(50), 50.0);
    }

    #[test]
    fn signal_bands() {
        assert_eq!(signal_word(90), "strong");
        assert_eq!(signal_word(50), "ok");
        assert_eq!(signal_word(10), "weak");
    }
}
