// The arithmetic of a take, apart from the browser objects it is read from.
//
// Everything here is plain numbers, so the rules that shape what the Pi is
// sent - which container to ask the phone for, how a stereo take folds to one
// channel, how many frames survive the thinning - are checked on the host and
// are the same in the bundle.

/// The rate a take is sent at. The chirp lives below 2 kHz, so 4 kHz is the
/// correlator's working rate and nothing finer is worth the upload.
pub const RATE: u32 = 4_000;

/// A take longer than this is cut: the chirps of a stream are spread over the
/// whole of it, and the phone has to hold the lot before it correlates them.
const MAX_SECONDS: f64 = 30.0;

/// Containers in the order a phone is asked for them: opus first because every
/// browser that records opus decodes it back, mp4 last for Safari.
const MIME_CHOICES: [&str; 4] = [
    "audio/webm;codecs=opus",
    "audio/webm",
    "audio/ogg;codecs=opus",
    "audio/mp4",
];

/// The first container the browser can record, or `None` when it names none and
/// the recorder's own default is the only choice left.
pub fn pick_mime(supported: impl Fn(&str) -> bool) -> Option<&'static str> {
    MIME_CHOICES.into_iter().find(|choice| supported(choice))
}

/// How many frames of a decoded take are kept.
pub fn kept_frames(length: usize, sample_rate: f32) -> usize {
    length.min((f64::from(sample_rate) * MAX_SECONDS).ceil() as usize)
}

/// How many frames the kept part has once it is thinned to [`RATE`]: never none,
/// because an offline context of zero frames is an error, not an empty take.
pub fn thinned_frames(kept: usize, sample_rate: f32) -> u32 {
    ((kept as f64 * f64::from(RATE) / f64::from(sample_rate)).floor() as u32).max(1)
}

/// The channels folded to one, each weighing the same, over the first `kept`
/// frames. A channel shorter than that contributes silence for the rest.
pub fn mono(channels: &[Vec<f32>], kept: usize) -> Vec<f32> {
    let weight = 1.0 / channels.len().max(1) as f32;
    let mut mixed = vec![0.0f32; kept];
    for channel in channels {
        for (slot, value) in mixed.iter_mut().zip(channel) {
            *slot += value * weight;
        }
    }
    mixed
}

/// Samples as the signed 16-bit PCM the correlator reads, clipped to full scale.
pub fn pcm(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|value| (value.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_container_the_phone_can_record_wins() {
        let only = |wanted: &'static str| move |choice: &str| choice == wanted;
        assert_eq!(pick_mime(only("audio/mp4")), Some("audio/mp4"));
        assert_eq!(pick_mime(only("audio/webm")), Some("audio/webm"));
        // Both are supported: the earlier one in the list is the one asked for.
        assert_eq!(
            pick_mime(|choice| choice.starts_with("audio/webm")),
            Some("audio/webm;codecs=opus")
        );
    }

    #[test]
    fn a_phone_that_names_no_container_gets_the_recorders_default() {
        assert_eq!(pick_mime(|_| false), None);
    }

    #[test]
    fn a_take_is_cut_at_thirty_seconds_of_the_phones_own_rate() {
        assert_eq!(kept_frames(48_000 * 10, 48_000.0), 48_000 * 10);
        assert_eq!(kept_frames(48_000 * 90, 48_000.0), 48_000 * 30);
        assert_eq!(kept_frames(44_100 * 31, 44_100.0), 44_100 * 30);
    }

    #[test]
    fn thinning_keeps_the_duration_not_the_frame_count() {
        assert_eq!(thinned_frames(48_000, 48_000.0), 4_000);
        assert_eq!(thinned_frames(44_100 * 2, 44_100.0), 8_000);
        // A fraction of a frame is dropped, never rounded up past the take.
        assert_eq!(thinned_frames(1_001, 48_000.0), 83);
    }

    #[test]
    fn a_take_too_short_for_one_frame_still_renders_one() {
        assert_eq!(thinned_frames(0, 48_000.0), 1);
        assert_eq!(thinned_frames(3, 48_000.0), 1);
    }

    #[test]
    fn stereo_folds_to_the_mean_of_its_channels() {
        let left = vec![0.5, -0.5, 1.0];
        let right = vec![0.1, 0.5, -1.0];
        let mixed = mono(&[left, right], 3);
        assert!((mixed[0] - 0.3).abs() < 1e-6);
        assert!(mixed[1].abs() < 1e-6);
        assert!(mixed[2].abs() < 1e-6);
    }

    #[test]
    fn only_the_kept_frames_are_mixed_and_a_short_channel_is_silent_after_its_end() {
        let mixed = mono(&[vec![1.0, 1.0, 1.0, 1.0], vec![1.0]], 3);
        assert_eq!(mixed.len(), 3);
        assert!((mixed[0] - 1.0).abs() < 1e-6);
        assert!((mixed[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn pcm_clips_at_full_scale_instead_of_wrapping() {
        assert_eq!(
            pcm(&[0.0, 1.0, -1.0, 2.5, -9.0]),
            [0, 32_767, -32_767, 32_767, -32_767]
        );
        assert_eq!(pcm(&[0.5]), [16_384]);
    }
}
