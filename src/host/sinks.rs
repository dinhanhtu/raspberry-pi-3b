// Per-speaker knobs for the AirPlay fan-out.
//
// One AirPlay stream reaches several devices and no two of them are equally
// late: a Bluetooth speaker arrives a few hundred milliseconds after the card,
// and every speaker's own link adds its own offset on top. The stage in front
// of the card can only line up one of them, so each Bluetooth sink carries its
// own delay - and its own on/off, so a speaker that is not wanted for this
// session stays out of the mix without being unpaired.
//
// The router reads these on every pass, so a change in the panel applies while
// the sender is still playing.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::host::shape;

/// The ceiling a saved delay is clamped to, the same one the stage uses.
pub const MAX_DELAY_MS: u32 = shape::MAX_DELAY_MS;

/// One speaker's knobs, keyed by the label the panel shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SinkShape {
    pub label: String,
    pub enabled: bool,
    pub delay_ms: u32,
}

impl SinkShape {
    /// Frames the router has to hold for this sink.
    pub fn frames(&self) -> usize {
        (u64::from(self.delay_ms.min(shape::MAX_DELAY_MS)) * u64::from(shape::RATE) / 1_000)
            as usize
    }
}

fn default_for(label: &str) -> SinkShape {
    SinkShape {
        label: label.to_string(),
        enabled: true,
        delay_ms: 0,
    }
}

struct Inner {
    shapes: Mutex<Vec<SinkShape>>,
    file: Mutex<PathBuf>,
}

static INNER: OnceLock<Inner> = OnceLock::new();

/// One line per sink: `label<TAB>enabled<TAB>delay_ms`. The label is the name
/// the panel shows, which the config fixed, so it never needs escaping here.
pub fn render(shapes: &[SinkShape]) -> String {
    let mut text = String::new();
    for shape in shapes {
        text.push_str(&format!(
            "{}\t{}\t{}\n",
            shape.label,
            u8::from(shape.enabled),
            shape.delay_ms.min(shape::MAX_DELAY_MS)
        ));
    }
    text
}

/// Unknown or malformed lines are dropped: a hand-edited or older file still
/// loads, and the panel shows defaults rather than refusing to start.
pub fn parse(text: &str) -> Vec<SinkShape> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let label = parts.next()?.trim();
            if label.is_empty() {
                return None;
            }
            let enabled = parts.next().is_none_or(|value| value.trim() != "0");
            let delay_ms = parts
                .next()
                .and_then(|value| value.trim().parse::<u32>().ok())
                .unwrap_or(0)
                .min(shape::MAX_DELAY_MS);
            Some(SinkShape {
                label: label.to_string(),
                enabled,
                delay_ms,
            })
        })
        .collect()
}

/// Load the saved knobs for these sinks. A sink with no saved line starts
/// enabled and undelayed, and a saved line for a speaker the router no longer
/// has is dropped, so removing a sink from the config needs no cleanup.
pub fn start(labels: Vec<String>, file: &Path) -> Vec<SinkShape> {
    let saved = std::fs::read_to_string(file)
        .map(|text| parse(&text))
        .unwrap_or_default();
    let shapes: Vec<SinkShape> = labels
        .iter()
        .map(|label| {
            saved
                .iter()
                .find(|shape| &shape.label == label)
                .cloned()
                .unwrap_or_else(|| default_for(label))
        })
        .collect();
    let _ = INNER.set(Inner {
        shapes: Mutex::new(shapes.clone()),
        file: Mutex::new(file.to_path_buf()),
    });
    shapes
}

/// The knobs for one sink. An unknown label behaves like an enabled, undelayed
/// speaker rather than vanishing, which is what a page rendered just before a
/// config change expects.
pub fn get(label: &str) -> SinkShape {
    INNER
        .get()
        .and_then(|inner| {
            inner
                .shapes
                .lock()
                .expect("sink lock")
                .iter()
                .find(|shape| shape.label == label)
                .cloned()
        })
        .unwrap_or_else(|| default_for(label))
}

/// Every sink's knobs, in the order the config lists them.
pub fn all() -> Vec<SinkShape> {
    INNER
        .get()
        .map(|inner| inner.shapes.lock().expect("sink lock").clone())
        .unwrap_or_default()
}
/// Change one sink's knobs and save them. `None` leaves that knob alone, so the
/// toggle and the delay form never overwrite each other.
pub fn set(label: &str, enabled: Option<bool>, delay_ms: Option<u32>) -> Result<SinkShape, String> {
    let Some(inner) = INNER.get() else {
        return Err("the AirPlay router has not started".into());
    };
    let (shape, rendered, path) = {
        let mut shapes = inner.shapes.lock().expect("sink lock");
        let Some(shape) = shapes.iter_mut().find(|shape| shape.label == label) else {
            return Err(format!("no sink named {label:?}"));
        };
        if let Some(enabled) = enabled {
            shape.enabled = enabled;
        }
        if let Some(delay_ms) = delay_ms {
            shape.delay_ms = delay_ms.min(shape::MAX_DELAY_MS);
        }
        let shape = shape.clone();
        (
            shape,
            render(&shapes),
            inner.file.lock().expect("file lock").clone(),
        )
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, rendered).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(shape)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(label: &str, enabled: bool, delay_ms: u32) -> SinkShape {
        SinkShape {
            label: label.to_string(),
            enabled,
            delay_ms,
        }
    }

    #[test]
    fn state_roundtrips_and_clamps() {
        let shapes = vec![shape("HOCO", false, 200), shape("Fosi Audio", true, 99_999)];
        let text = render(&shapes);
        assert_eq!(
            parse(&text),
            vec![
                shape("HOCO", false, 200),
                shape("Fosi Audio", true, shape::MAX_DELAY_MS)
            ]
        );
    }

    #[test]
    fn junk_lines_fall_back_to_a_usable_sink() {
        assert!(parse("").is_empty());
        assert_eq!(parse("HOCO\n"), vec![shape("HOCO", true, 0)]);
        assert_eq!(parse("\t1\t5\n"), Vec::new());
        assert_eq!(parse("HOCO\t0\tsoon\n"), vec![shape("HOCO", false, 0)]);
    }

    #[test]
    fn a_delay_is_whole_frames() {
        assert_eq!(shape("HOCO", true, 0).frames(), 0);
        assert_eq!(shape("HOCO", true, 1_000).frames(), 44_100);
        assert_eq!(
            shape("HOCO", true, shape::MAX_DELAY_MS + 500).frames(),
            (shape::MAX_DELAY_MS * shape::RATE / 1_000) as usize
        );
    }
}
