// Keeping AirPlay video in step with the delayed outputs.
//
// The wired output is held back (`shape` delay) so it lines up with a
// Bluetooth speaker, which is ~0.6 s late. That is right for sound against
// sound, but the sender times its video against when it believes the receiver
// plays, so everything behind the receiver — the delay included — shows up as
// sound arriving late against the picture. The delay cannot be dropped (the
// speakers would no longer agree), so the receiver is told to hand the audio
// over earlier by the same amount: shairport-sync's
// `audio_backend_latency_offset_in_seconds`, negative, which is read at start.
// This module keeps that line equal to minus the wired delay and restarts the
// receiver when it changes, only while nothing is playing.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The receiver's config (`--sysconfdir=/etc`, see scripts/pi-airplay2.sh).
pub const CONF: &str = "/etc/shairport-sync.conf";
const KEY: &str = "audio_backend_latency_offset_in_seconds";
const TAG: &str =
    "// pi-dash: the audio is advanced by the wired output's delay so video stays in step";
/// The sender's default latency is ~2 s; advancing more than this leaves the
/// receiver no time to buffer.
const MAX_ADVANCE_MS: u32 = 1_500;
/// The knob must hold still this long before the receiver is restarted:
/// dragging a delay slider would otherwise restart it at every step.
const SETTLE: Duration = Duration::from_secs(3);

/// The offset that cancels a wired delay of `delay_ms`.
pub fn offset_for(delay_ms: u32) -> f64 {
    -f64::from(delay_ms.min(MAX_ADVANCE_MS)) / 1000.0
}

fn commented(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//")
        || line.starts_with('#')
        || line.starts_with("/*")
        || line.starts_with('*')
}

fn is_key(line: &str) -> bool {
    !commented(line)
        && line
            .trim_start()
            .strip_prefix(KEY)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
}

/// The offset the config sets, or `None` when it leaves the default.
pub fn read_offset(text: &str) -> Option<f64> {
    let line = text.lines().find(|line| is_key(line))?;
    let value = line.split_once('=')?.1.split(';').next()?;
    value.trim().parse().ok()
}

fn setting(seconds: f64) -> String {
    format!("{KEY} = {seconds:.3}; {TAG}")
}

/// `text` with the offset set to `seconds`: the existing line is rewritten in
/// place, else a line is added to the `general` group (made if missing).
pub fn with_offset(text: &str, seconds: f64) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if let Some(at) = lines.iter().position(|line| is_key(line)) {
        let indent: String = lines[at]
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect();
        lines[at] = format!("{indent}{}", setting(seconds));
    } else if let Some(general) = lines.iter().position(|line| {
        !commented(line)
            && line
                .trim_start()
                .strip_prefix("general")
                .is_some_and(|rest| rest.trim_start().starts_with('='))
    }) {
        // The brace may sit on the `general =` line or the one after it.
        let open = (general..lines.len())
            .find(|&i| lines[i].contains('{'))
            .unwrap_or(general);
        lines.insert(open + 1, format!("\t{}", setting(seconds)));
    } else {
        lines.push(String::new());
        lines.push("general = {".into());
        lines.push(format!("\t{}", setting(seconds)));
        lines.push("};".into());
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Decides when the receiver has to be restarted for a new delay.
pub struct Follower {
    /// What the config says now; `None` when there is no receiver config, which
    /// turns the whole thing off.
    applied: Option<f64>,
    want: f64,
    since: Instant,
}

impl Follower {
    pub fn new(now: Instant) -> Follower {
        let applied = std::fs::read_to_string(CONF)
            .ok()
            .map(|text| read_offset(&text).unwrap_or(0.0));
        Follower {
            applied,
            want: applied.unwrap_or(0.0),
            since: now,
        }
    }

    /// The offset to write once the wired delay has held at `delay_ms` for
    /// `SETTLE` and differs from the config, else `None`.
    pub fn due(&mut self, delay_ms: u32, now: Instant) -> Option<f64> {
        let applied = self.applied?;
        let want = offset_for(delay_ms);
        if (want - self.want).abs() > 1e-9 {
            self.want = want;
            self.since = now;
        }
        if (want - applied).abs() < 5e-4 || now.duration_since(self.since) < SETTLE {
            return None;
        }
        Some(want)
    }

    pub fn applied(&mut self, seconds: f64) {
        self.applied = Some(seconds);
    }
}

/// Write the offset and restart the receiver so it takes it.
pub fn apply(seconds: f64) -> Result<(), String> {
    let text = std::fs::read_to_string(CONF).map_err(|err| format!("{CONF}: {err}"))?;
    let next = with_offset(&text, seconds);
    if next != text {
        std::fs::write(CONF, next).map_err(|err| format!("{CONF}: {err}"))?;
    }
    // Several offsets in a row (a dial being worked) are several restarts in a
    // few seconds, and systemd gives up on a unit that starts that often, which
    // leaves AirPlay unadvertised until someone resets it. Resetting first
    // clears the failed state and the start counter; it fails harmlessly on a
    // healthy unit.
    let _ = Command::new("systemctl")
        .args(["reset-failed", "shairport-sync"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let status = Command::new("systemctl")
        .args(["restart", "shairport-sync"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| format!("systemctl: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("systemctl restart shairport-sync: {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOCK: &str = "// Sample\ngeneral =\n{\n//\tname = \"%H\";\n//\taudio_backend_latency_offset_in_seconds = 0.0; // template\n\toutput_backend = \"alsa\";\n};\n\nalsa =\n{\n\toutput_device = \"hw:Loopback,0,0\";\n};\n";

    #[test]
    fn the_offset_cancels_the_delay_and_stays_inside_the_senders_buffer() {
        assert_eq!(offset_for(0), 0.0);
        assert_eq!(offset_for(600), -0.6);
        assert_eq!(offset_for(3_000), -1.5);
    }

    #[test]
    fn a_stock_config_gets_the_line_inside_general_not_in_the_template_comment() {
        let out = with_offset(STOCK, -0.6);
        assert_eq!(read_offset(&out), Some(-0.6));
        let at = out.lines().position(|l| l.contains("= -0.600")).unwrap();
        let brace = out.lines().position(|l| l == "{").unwrap();
        assert_eq!(at, brace + 1);
        // the template comment and the rest are untouched
        assert!(out.contains("//\taudio_backend_latency_offset_in_seconds = 0.0; // template"));
        assert!(out.contains("output_device = \"hw:Loopback,0,0\";"));
    }

    #[test]
    fn a_second_write_rewrites_its_own_line_instead_of_adding_another() {
        let once = with_offset(STOCK, -0.6);
        let twice = with_offset(&once, -0.25);
        assert_eq!(read_offset(&twice), Some(-0.25));
        assert_eq!(twice.matches("= -").count(), 1);
        assert_eq!(with_offset(&twice, -0.25), twice);
    }

    #[test]
    fn a_brace_on_the_general_line_and_a_missing_group_both_work() {
        let inline = with_offset("general = {\n\tname = \"x\";\n};\n", -0.5);
        assert_eq!(
            inline
                .lines()
                .nth(1)
                .map(str::trim_start)
                .map(|l| l.starts_with(KEY)),
            Some(true)
        );
        let none = with_offset("alsa = { output_device = \"default\"; };\n", -0.5);
        assert_eq!(read_offset(&none), Some(-0.5));
        assert!(none.contains("general = {"));
    }

    #[test]
    fn a_restart_waits_for_the_delay_to_hold_still() {
        let t0 = Instant::now();
        let mut f = Follower {
            applied: Some(0.0),
            want: 0.0,
            since: t0,
        };
        assert_eq!(f.due(600, t0), None, "just moved");
        assert_eq!(
            f.due(700, t0 + Duration::from_secs(2)),
            None,
            "moved again, clock restarts"
        );
        assert_eq!(
            f.due(700, t0 + Duration::from_secs(4)),
            None,
            "held only 2 s"
        );
        assert_eq!(f.due(700, t0 + Duration::from_secs(5)), Some(-0.7));
        f.applied(-0.7);
        assert_eq!(
            f.due(700, t0 + Duration::from_secs(60)),
            None,
            "already in the config"
        );
    }

    #[test]
    fn without_a_receiver_config_nothing_is_ever_due() {
        let t0 = Instant::now();
        let mut f = Follower {
            applied: None,
            want: 0.0,
            since: t0,
        };
        assert_eq!(f.due(600, t0 + Duration::from_secs(60)), None);
    }
}
