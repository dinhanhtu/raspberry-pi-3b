// The chirp and the correlator that finds it in a recording.
//
// One definition for both ends of the measurement: the Pi plays the chirp
// (`host::calib` builds the burst from `sweep`), and the phone, which is the
// microphone, finds the copies in its own take with `pairs` and posts only the
// arrival times. It is outside `host` because the wasm client compiles it too.

/// Rates the phone may send. The chirp lives below 2 kHz, so 4 kHz is the
/// working rate and a faster recording is only averaged down to it.
pub const RATES: [u32; 4] = [4_000, 8_000, 16_000, 48_000];
/// Working rate of the correlator: half the chirp's top, so a copy lands inside
/// 250 us and the search stays cheap on a Pi 3B (a release build optimises for
/// size here, not for speed).
pub const RATE: u32 = 4_000;
/// The test signal: short enough that the two copies rarely overlap and wide
/// enough that its peak is a millisecond wide.
pub const CHIRP_MS: u32 = 120;
const LOW_HZ: f64 = 400.0;
const HIGH_HZ: f64 = 1_600.0;
/// A copy scoring below this fraction of the template's own norm is noise that
/// looks like a chirp: a perfect match scores the template's norm, a broadband
/// room tops out near a fifth of it even without the chirp.
const FLOOR: f32 = 0.4;
/// The second copy has to be at least this loud relative to the first, or it is
/// the same copy's reverb rather than another device.
const TWIN: f32 = 0.30;
/// Two matches closer together than this are one copy, not two.
const GAP_MS: u32 = 8;

/// The chirp as mono `f32` at [`RATE`]: the shape the recording is searched for.
pub fn template() -> Vec<f32> {
    sweep(RATE, CHIRP_MS)
}

/// A linear sweep under a Hann window, so both ends start and stop at zero and
/// no speaker is asked to reproduce a step.
pub(crate) fn sweep(rate: u32, ms: u32) -> Vec<f32> {
    let count = (u64::from(rate) * u64::from(ms) / 1_000) as usize;
    let seconds = f64::from(ms) / 1_000.0;
    (0..count)
        .map(|index| {
            let time = index as f64 / f64::from(rate);
            let through = (time / seconds).clamp(0.0, 1.0);
            // Phase is the integral of the sweep, not the sweep's own value.
            let phase =
                std::f64::consts::TAU * (LOW_HZ * time + (HIGH_HZ - LOW_HZ) * time * through / 2.0);
            let window = 0.5 - 0.5 * (std::f64::consts::TAU * through).cos();
            (phase.sin() * window) as f32
        })
        .collect()
}

/// Average the recording down to [`RATE`]. The chirp has nothing above 2 kHz,
/// so a plain box average is filter enough and no resampler is needed.
fn resample(samples: &[i16], rate: u32) -> Vec<f32> {
    let step = f64::from(rate) / f64::from(RATE);
    if step <= 1.0 {
        return samples
            .iter()
            .map(|value| f32::from(*value) / 32_768.0)
            .collect();
    }
    let count = (samples.len() as f64 / step).floor() as usize;
    (0..count)
        .map(|index| {
            let start = (index as f64 * step) as usize;
            let end = (((index + 1) as f64 * step) as usize)
                .max(start + 1)
                .min(samples.len());
            let sum: f64 = samples[start..end]
                .iter()
                .map(|value| f64::from(*value))
                .sum();
            (sum / (end - start) as f64 / 32_768.0) as f32
        })
        .collect()
}

/// Where a peak really sits between two samples. Without this a copy lands on
/// the nearest 250 us step, which is still fine, but the difference of two
/// rounded copies is coarser than the measurement deserves.
fn refine(score: &[f32], index: usize) -> f32 {
    if index == 0 || index + 1 >= score.len() {
        return index as f32;
    }
    let left = score[index - 1];
    let middle = score[index];
    let right = score[index + 1];
    let curve = left - 2.0 * middle + right;
    if curve.abs() < f32::EPSILON {
        return index as f32;
    }
    index as f32 + 0.5 * (left - right) / curve
}

/// The chirp's projection under every window of the signal, and the norm a
/// perfect copy scores. Projection magnitude over the signal's own energy under
/// the window: loud music cannot outvote the chirp by being loud, only by
/// matching it - which is also why a quiet speaker scores like a loud one.
fn scores(signal: &[f32], template: &[f32]) -> (Vec<f32>, f64) {
    let span = template.len();
    let windows = signal.len() - span + 1;
    let norm: f64 = template
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum::<f64>()
        .sqrt();
    let mut energy: f64 = signal[..span]
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum();
    let mut score = vec![0.0f32; windows];
    for lag in 0..windows {
        if lag > 0 {
            let gone = f64::from(signal[lag - 1]);
            let fresh = f64::from(signal[lag + span - 1]);
            energy += fresh * fresh - gone * gone;
        }
        let sum: f64 = template
            .iter()
            .enumerate()
            .map(|(offset, value)| f64::from(signal[lag + offset]) * f64::from(*value))
            .sum();
        score[lag] = (sum.abs() / energy.sqrt().max(1e-9)) as f32;
    }
    (score, norm)
}

/// Every pair of copies in the recording, as arrival times in milliseconds from
/// its start, the wired copy of a pair first. A stream of chirps gives one pair
/// per chirp, which is what makes a run an average instead of one reading.
pub fn pairs(samples: &[i16], rate: u32, max_delay_ms: u32) -> Result<Vec<[f32; 2]>, String> {
    if !RATES.contains(&rate) {
        return Err(format!("unsupported recording rate {rate}"));
    }
    let signal = resample(samples, rate);
    let template = template();
    if signal.len() < template.len() * 2 {
        return Err("the recording is shorter than the chirp".into());
    }
    let (score, norm) = scores(&signal, &template);
    let floor = FLOOR * norm as f32;
    // One copy is one peak: the loudest window over a gap-wide radius, above the
    // floor, and the first window of a plateau of equal ones.
    let radius = (RATE * GAP_MS / 1_000).max(1) as usize;
    let mut found: Vec<usize> = Vec::new();
    for lag in 0..score.len().saturating_sub(1) {
        if score[lag] < floor {
            continue;
        }
        let from = lag.saturating_sub(radius);
        let to = (lag + radius + 1).min(score.len());
        if score[from..to].iter().any(|value| *value > score[lag]) {
            continue;
        }
        if score[from..lag].iter().any(|value| *value == score[lag]) {
            continue;
        }
        found.push(lag);
    }
    if found.is_empty() {
        return Err("no chirp in the recording: is the phone's microphone open?".into());
    }
    let times: Vec<f32> = found
        .iter()
        .map(|lag| refine(&score, *lag) * 1_000.0 / RATE as f32)
        .collect();
    // A pair is a copy and the one after it, as long as a speaker could have put
    // it there. The repeats are spaced wider than that, so pairs never
    // interleave and pairing adjacent peaks is what pairs them.
    let limit = (max_delay_ms + CHIRP_MS) as f32;
    let mut pairs: Vec<[f32; 2]> = Vec::new();
    let mut index = 0;
    while index + 1 < found.len() {
        let late = times[index + 1] - times[index];
        let ratio = score[found[index + 1]] / score[found[index]].max(1e-9);
        if late >= GAP_MS as f32 && late <= limit && ratio >= TWIN {
            pairs.push([times[index], times[index + 1]]);
            index += 2;
        } else {
            index += 1;
        }
    }
    if pairs.is_empty() {
        return Err(
            "only one copy of the chirp was heard: is the speaker on, and is its volume up?".into(),
        );
    }
    Ok(pairs)
}

/// The gap each pair found, taken over the whole recording: the middle one of
/// the sorted gaps (the upper one for an even count), so a missed copy or a
/// reflection moves it by one rank instead of dragging a mean.
#[cfg(feature = "dioxus")]
pub fn median_gap(pairs: &[[f32; 2]]) -> Option<f32> {
    let mut gaps: Vec<f32> = pairs.iter().map(|pair| pair[1] - pair[0]).collect();
    gaps.sort_by(f32::total_cmp);
    gaps.get(gaps.len() / 2).copied()
}

#[cfg(all(test, feature = "dioxus"))]
mod tests {
    use super::*;

    /// Plant a copy of the chirp at `at_ms` into a 4 kHz recording, summing into
    /// what is there so a wired copy and a speaker's can overlap the way a room
    /// makes them. `amp` is the copy's level, 1.0 being full scale.
    fn plant(signal: &mut Vec<i16>, at_ms: f32, amp: f32) {
        let chirp = sweep(RATE, CHIRP_MS);
        let start = (at_ms / 1_000.0 * RATE as f32).round() as usize;
        if signal.len() < start + chirp.len() {
            signal.resize(start + chirp.len(), 0);
        }
        for (offset, value) in chirp.iter().enumerate() {
            let sample = (*value * amp * 32_767.0) as i32 + i32::from(signal[start + offset]);
            signal[start + offset] = sample.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        }
    }

    /// A recording at the working rate carrying `starts.len()` chirps, each
    /// heard twice: the wired copy, then the speaker `delay` ms later and a
    /// touch quieter. A tail of silence keeps the last copy off the buffer edge,
    /// where the correlator's last window would clip it.
    fn take(starts: &[f32], delay: f32) -> Vec<i16> {
        let mut rec = Vec::new();
        for &at in starts {
            plant(&mut rec, at, 0.9);
            plant(&mut rec, at + delay, 0.6);
        }
        rec.extend(std::iter::repeat_n(0i16, sweep(RATE, CHIRP_MS).len()));
        rec
    }

    #[test]
    fn pairs_recovers_the_delay_from_a_stream_of_chirps() {
        // Three chirps, each the wired copy then the speaker 40 ms later. The
        // pairs sit wider apart than a pair's own gap, so none interleaves.
        let rec = take(&[100.0, 500.0, 900.0], 40.0);
        let found = pairs(&rec, RATE, 600).expect("a stream of pairs");
        assert_eq!(found.len(), 3, "one pair per chirp: {found:?}");
        for pair in &found {
            assert!(pair[1] > pair[0], "the wired copy comes first: {pair:?}");
        }
        let gap = median_gap(&found).expect("a median");
        assert!((gap - 40.0).abs() < 2.0, "the median gap is {gap}, not ~40");
    }

    #[test]
    fn a_silent_recording_has_no_chirp_to_pair() {
        let silence = vec![0i16; RATE as usize];
        let err = pairs(&silence, RATE, 600).unwrap_err();
        assert!(err.contains("no chirp"), "wrong refusal: {err}");
    }

    #[test]
    fn one_lone_copy_is_not_a_pair() {
        let mut rec = vec![0i16; RATE as usize];
        plant(&mut rec, 100.0, 0.9);
        let err = pairs(&rec, RATE, 600).unwrap_err();
        assert!(err.contains("only one copy"), "wrong refusal: {err}");
    }

    #[test]
    fn a_rate_the_phone_may_not_send_is_refused() {
        let err = pairs(&[0i16; 4_000], 44_100, 600).unwrap_err();
        assert!(
            err.contains("unsupported recording rate"),
            "wrong refusal: {err}"
        );
    }

    #[test]
    fn a_recording_shorter_than_the_chirp_is_refused() {
        let err = pairs(&[0i16; 100], RATE, 600).unwrap_err();
        assert!(
            err.contains("shorter than the chirp"),
            "wrong refusal: {err}"
        );
    }

    #[test]
    fn the_median_is_the_upper_middle_gap_whatever_order_the_pairs_came_in() {
        let pairs = [[0.0, 90.0], [100.0, 140.0], [200.0, 240.0], [300.0, 345.0]];
        // gaps 90, 40, 40, 45: sorted 40, 40, 45, 90 - the third of four.
        assert_eq!(median_gap(&pairs), Some(45.0));
        assert_eq!(median_gap(&pairs[..3]), Some(40.0));
    }

    #[test]
    fn a_take_with_no_pair_has_no_median() {
        assert_eq!(median_gap(&[]), None);
    }
}
