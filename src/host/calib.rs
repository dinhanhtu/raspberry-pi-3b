// Auto-alignment: the phone is the microphone.
//
// Every speaker's link is late by an amount this process cannot see - the
// Bluetooth codec, the link's queue, the speaker's own DSP - so the delays in
// the panel have always been dialled in by ear. This module makes them
// measurable: a chirp goes out through the router to the wired output and to
// one speaker, the phone records both copies in one take, and the gap between
// them is what that speaker's knob still has to give.
//
// The reader's assumption is the one that makes a single recording enough: the
// wired output is the early copy, because a device can only ever be held back,
// never pushed ahead. The wired output is therefore the one that ends up
// waiting for the slowest speaker.

use std::sync::Mutex;

use crate::host::{shape, sinks};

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
/// Silence on either side of the chirp. Every delay line has to be primed
/// before the chirp enters it and drained after, or the copy never leaves it:
/// a delay shorter than the signal swallows the whole signal.
pub const MARGIN_MS: u32 = 700;
/// Peak of the chirp in the burst, well below clipping so two speakers plus
/// room gain still fit.
const AMPLITUDE: f32 = 0.5;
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
fn sweep(rate: u32, ms: u32) -> Vec<f32> {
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

/// Frames of silence in one build: stereo S16_LE at the card's rate.
fn silence(ms: u32, out: &mut Vec<u8>) {
    let frames = (u64::from(shape::RATE) * u64::from(ms) / 1_000) as usize;
    out.resize(out.len() + frames * shape::FRAME, 0);
}

fn push_frame(out: &mut Vec<u8>, value: f32) {
    let sample = (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
    let bytes = sample.to_le_bytes();
    out.extend_from_slice(&bytes);
    out.extend_from_slice(&bytes);
}

/// The burst the router plays for one measurement: lead-in, chirp, tail as
/// stereo S16_LE at the card's rate. `hold_ms` is the longest delay the burst
/// passes on its way to a speaker, so the lead primes every delay line and the
/// tail drains it.
pub fn burst(hold_ms: u32) -> Vec<u8> {
    let hold = hold_ms.min(shape::MAX_DELAY_MS) + MARGIN_MS;
    let frames = u64::from(shape::RATE) * u64::from(2 * hold + CHIRP_MS) / 1_000;
    let mut out = Vec::with_capacity((frames as usize + 2) * shape::FRAME);
    silence(hold, &mut out);
    for value in sweep(shape::RATE, CHIRP_MS) {
        push_frame(&mut out, value * AMPLITUDE);
    }
    silence(hold, &mut out);
    out
}

/// How long [`burst`] plays for, which is how long the phone has to keep
/// recording.
pub fn burst_ms(hold_ms: u32) -> u32 {
    2 * (hold_ms.min(shape::MAX_DELAY_MS) + MARGIN_MS) + CHIRP_MS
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

fn argmax(score: &[f32]) -> usize {
    let mut best = 0;
    for (index, value) in score.iter().enumerate() {
        if *value > score[best] {
            best = index;
        }
    }
    best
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

/// Where the two copies of the chirp arrived, in milliseconds from the start of
/// the recording. The wired copy is first.
pub fn arrivals(samples: &[i16], rate: u32) -> Result<[f32; 2], String> {
    if !RATES.contains(&rate) {
        return Err(format!("unsupported recording rate {rate}"));
    }
    let signal = resample(samples, rate);
    let template = template();
    if signal.len() < template.len() * 2 {
        return Err("the recording is shorter than the chirp".into());
    }
    let span = template.len();
    let windows = signal.len() - span + 1;
    // Projection magnitude over the signal's own energy under the window: loud
    // music cannot outvote the chirp by being loud, only by matching it.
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
    let first = argmax(&score);
    if score[first] < FLOOR * norm as f32 {
        return Err("no chirp in the recording: is the phone's microphone open?".into());
    }
    let gap = (RATE * GAP_MS / 1_000) as usize;
    let second = (0..windows)
        .filter(|lag| lag.abs_diff(first) >= gap)
        .max_by(|left, right| score[*left].total_cmp(&score[*right]));
    let Some(second) = second else {
        return Err("only one copy of the chirp was heard: is the speaker on?".into());
    };
    if score[second] < score[first] * TWIN {
        return Err("only one copy of the chirp was heard: is the speaker on?".into());
    }
    let a = refine(&score, first) * 1_000.0 / RATE as f32;
    let b = refine(&score, second) * 1_000.0 / RATE as f32;
    Ok(if a <= b { [a, b] } else { [b, a] })
}

/// What a run found: the delay the wired output needs and the delay each
/// measured speaker needs, so that everything arrives together.
#[derive(Clone, Debug, PartialEq)]
pub struct Aligned {
    pub stage_ms: u32,
    /// Only the speakers that were measured; the rest keep their knob.
    pub sinks: Vec<(String, u32)>,
    /// How far apart the speakers really are, in ms. Above the stage's ceiling
    /// the knobs cannot line them up and the caller has to say so.
    pub spread_ms: f32,
}

/// `measurements` are `(label, delta)` where delta is the speaker's arrival
/// minus the wired one's during the run, and `delays` are the knobs that were
/// in force then. The slowest speaker sets the wired output's delay; every
/// other device takes the difference, because only a later device can be
/// brought forward to meet it.
pub fn align(stage_ms: u32, delays: &[(String, u32)], measurements: &[(String, f32)]) -> Aligned {
    let mut relative: Vec<(String, f32)> = Vec::with_capacity(measurements.len());
    for (label, delta) in measurements {
        let applied = delays
            .iter()
            .find(|(known, _)| known == label)
            .map(|(_, delay)| *delay)
            .unwrap_or(0);
        relative.push((label.clone(), delta + stage_ms as f32 - applied as f32));
    }
    let spread_ms = relative
        .iter()
        .map(|(_, offset)| *offset)
        .fold(f32::NEG_INFINITY, f32::max);
    // A device is never ahead of the wired output by its own doing: a negative
    // spread means the stage was already holding more than the speaker needs.
    let target = spread_ms.max(0.0);
    let sinks = relative
        .iter()
        .map(|(label, offset)| {
            let want = (target - offset).round().max(0.0) as u32;
            (label.clone(), want.min(sinks::MAX_DELAY_MS))
        })
        .collect();
    Aligned {
        stage_ms: (target.round() as u32).min(shape::MAX_DELAY_MS),
        sinks,
        spread_ms,
    }
}

/// One run: the knobs as they were before it, and what the phone heard during
/// it. Kept here rather than in the page so a reload cannot lose the values the
/// run has to put back.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub stage: shape::Shape,
    pub knobs: Vec<sinks::SinkShape>,
    pub playing: bool,
    pub heard: Vec<(String, f32)>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Put every speaker's on/off back the way the run found it. A run that is
/// abandoned mid-way leaves one speaker soloed, which reads as "the other
/// speaker broke", so a new run first undoes whatever the last one left.
fn unsolo(knobs: &[sinks::SinkShape]) {
    for knob in knobs {
        let _ = sinks::set(&knob.label, Some(knob.enabled), None);
    }
}

/// Start a run. Returns the speakers it will measure, which are the ones the
/// panel has switched on: a speaker that is off has no copy in the recording.
///
/// The knobs are read here, after the last run's speakers are back on, so a run
/// abandoned mid-way cannot make this one think a speaker was off.
pub fn begin(stage: shape::Shape, playing: bool) -> Result<Vec<String>, String> {
    let mut slot = session();
    if let Some(stale) = slot.take() {
        unsolo(&stale.knobs);
    }
    let knobs = sinks::all();
    let enabled: Vec<String> = knobs
        .iter()
        .filter(|knob| knob.enabled)
        .map(|knob| knob.label.clone())
        .collect();
    if enabled.is_empty() {
        return Err("no speaker is switched on: switch one on first".into());
    }
    *slot = Some(Session {
        stage,
        knobs,
        playing,
        heard: Vec::new(),
    });
    Ok(enabled)
}

/// Switch every speaker off but `label`: two speakers playing the same chirp
/// are two unlabelled copies in the recording.
pub fn solo(label: &str) -> Result<(), String> {
    let knobs = session()
        .as_ref()
        .map(|run| run.knobs.clone())
        .ok_or("no alignment run in progress")?;
    if !knobs.iter().any(|knob| knob.label == label) {
        return Err(format!("no sink named {label:?}"));
    }
    for knob in &knobs {
        sinks::set(&knob.label, Some(knob.label == label), None)?;
    }
    Ok(())
}

/// The speakers the run promised to measure that no take has covered yet. A
/// speaker switched off after `begin` is not owed one: it holds nothing.
fn unmeasured(knobs: &[sinks::SinkShape], heard: &[(String, f32)]) -> Vec<String> {
    knobs
        .iter()
        .filter(|knob| knob.enabled)
        .filter(|knob| !heard.iter().any(|(known, _)| known == &knob.label))
        .map(|knob| knob.label.clone())
        .collect()
}

/// Keep what the phone heard for one speaker.
pub fn record(label: &str, delta_ms: f32) {
    let mut slot = session();
    let Some(run) = slot.as_mut() else {
        return;
    };
    run.heard.retain(|(known, _)| known != label);
    run.heard.push((label.to_string(), delta_ms));
}

pub struct Applied {
    pub stage_ms: u32,
    pub sinks: Vec<(String, u32)>,
    pub spread_ms: f32,
    pub playing: bool,
}

/// Write the delays the run found and give every speaker its on/off back.
pub fn apply() -> Result<Applied, String> {
    let mut slot = session();
    let Some(run) = slot.as_ref() else {
        return Err("no alignment run in progress".into());
    };
    // An unmeasured speaker keeps the delay it has, but the wired output moves
    // under it: applying half a run would leave that speaker ahead of the rest
    // by the whole new stage. The run stays open, so the missing take can still
    // be measured.
    let missing = unmeasured(&run.knobs, &run.heard);
    if !missing.is_empty() {
        return Err(format!(
            "measure {} first: applying now would leave it out of line with the wired output",
            missing.join(", ")
        ));
    }
    let Some(run) = slot.take() else {
        return Err("no alignment run in progress".into());
    };
    if run.heard.is_empty() {
        unsolo(&run.knobs);
        return Err("nothing was measured".into());
    }
    let delays: Vec<(String, u32)> = run
        .knobs
        .iter()
        .map(|knob| (knob.label.clone(), knob.delay_ms))
        .collect();
    let plan = align(run.stage.delay_ms, &delays, &run.heard);
    unsolo(&run.knobs);
    for (label, delay) in &plan.sinks {
        sinks::set(label, None, Some(*delay))?;
    }
    shape::set(shape::Shape {
        delay_ms: plan.stage_ms,
        ..run.stage
    })?;
    Ok(Applied {
        stage_ms: plan.stage_ms,
        sinks: plan.sinks,
        spread_ms: plan.spread_ms,
        playing: run.playing,
    })
}

/// Throw the run away: every speaker back on or off as it was, every delay
/// untouched.
pub fn cancel() -> bool {
    let Some(run) = session().take() else {
        return false;
    };
    unsolo(&run.knobs);
    run.playing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knob(label: &str, enabled: bool) -> sinks::SinkShape {
        sinks::SinkShape {
            label: label.to_string(),
            enabled,
            delay_ms: 0,
        }
    }

    #[test]
    fn a_half_measured_run_names_the_speaker_it_owes() {
        let knobs = vec![knob("HOCO", true), knob("FOSI", true)];
        let heard = vec![("HOCO".to_string(), 950.0)];
        assert_eq!(unmeasured(&knobs, &heard), vec!["FOSI".to_string()]);
    }

    #[test]
    fn a_speaker_switched_off_mid_run_is_not_owed_a_take() {
        let knobs = vec![knob("HOCO", true), knob("FOSI", false)];
        let heard = vec![("HOCO".to_string(), 950.0)];
        assert!(unmeasured(&knobs, &heard).is_empty());
    }

    fn silent(ms: u32, rate: u32) -> Vec<i16> {
        vec![0; (u64::from(rate) * u64::from(ms) / 1_000) as usize]
    }

    /// A recording of the chirp arriving at `at_ms` and again at `at_ms + gap_ms`,
    /// with a little noise so the peak picking is not solving a trivial problem.
    fn recording(at_ms: u32, gap_ms: u32, rate: u32) -> Vec<i16> {
        let mut out = silent(4_000, rate);
        let chirp = sweep(rate, CHIRP_MS);
        let mut seed = 12_345u32;
        for value in &mut out {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            *value = ((seed >> 16) as i32 % 401 - 200) as i16;
        }
        let at = (u64::from(rate) * u64::from(at_ms) / 1_000) as usize;
        let gap = (u64::from(rate) * u64::from(gap_ms) / 1_000) as usize;
        for copy in 0..2 {
            let start = at + copy * gap;
            for (offset, value) in chirp.iter().enumerate() {
                let index = start + offset;
                if index < out.len() {
                    let added = (value * 12_000.0 * if copy == 0 { 1.0 } else { 0.7 }) as i16;
                    out[index] = out[index].saturating_add(added);
                }
            }
        }
        out
    }

    #[test]
    fn the_chirp_is_whole_and_centred() {
        let chirp = template();
        assert_eq!(chirp.len(), (RATE * CHIRP_MS / 1_000) as usize);
        // Hann: silent at both ends, and it does carry signal in between.
        assert!(chirp[0].abs() < 1e-3);
        assert!(chirp[chirp.len() - 1].abs() < 1e-3);
        let peak = chirp
            .iter()
            .fold(0.0f32, |most, value| most.max(value.abs()));
        assert!(peak > 0.9, "{peak}");
    }

    #[test]
    fn the_burst_is_lead_chirp_tail() {
        let chirp = (u64::from(shape::RATE) * u64::from(CHIRP_MS) / 1_000) as usize;
        for hold in [0, 300, 1_300, 3_000] {
            let frames = burst(hold);
            assert_eq!(frames.len() % shape::FRAME, 0);
            assert_eq!(
                frames.len() / shape::FRAME,
                (u64::from(shape::RATE) * u64::from(burst_ms(hold)) / 1_000) as usize
            );
            // Lead and tail are silence; the chirp sits in the middle.
            let lead = (u64::from(shape::RATE) * u64::from(hold + MARGIN_MS) / 1_000) as usize;
            assert!(frames[..lead * shape::FRAME].iter().all(|byte| *byte == 0));
            let middle = &frames[lead * shape::FRAME..(lead + chirp) * shape::FRAME];
            assert!(middle.iter().any(|byte| *byte != 0));
            let tail = &frames[(lead + chirp) * shape::FRAME..];
            assert!(tail.iter().all(|byte| *byte == 0));
        }
    }

    #[test]
    fn two_copies_are_measured_at_the_working_rate() {
        for (at, gap) in [
            (100, 15),
            (200, 120),
            (300, 420),
            (150, 1_100),
            (100, 2_400),
        ] {
            let samples = recording(at, gap, RATE);
            let found = arrivals(&samples, RATE).expect("two copies");
            let measured = found[1] - found[0];
            assert!(
                (measured - gap as f32).abs() <= 3.0,
                "gap {gap} measured {measured} ({found:?})"
            );
            assert!((found[0] - at as f32).abs() <= 3.0, "{found:?}");
        }
    }

    #[test]
    fn a_faster_recording_measures_the_same_gap() {
        let baseline = arrivals(&recording(200, 420, RATE), RATE).expect("at the working rate");
        for rate in [8_000, 16_000, 48_000] {
            let found = arrivals(&recording(200, 420, rate), rate)
                .unwrap_or_else(|err| panic!("{rate}: {err}"));
            let measured = found[1] - found[0];
            let expected = baseline[1] - baseline[0];
            assert!(
                (measured - expected).abs() <= 4.0,
                "{rate}: {measured} vs {expected}"
            );
        }
    }

    #[test]
    fn one_copy_is_an_error_the_reader_can_act_on() {
        let at = (RATE * 200 / 1_000) as usize;
        let mut single = silent(2_000, RATE);
        for (offset, value) in sweep(RATE, CHIRP_MS).iter().enumerate() {
            single[at + offset] = (value * 12_000.0) as i16;
        }
        let err = arrivals(&single, RATE).expect_err("one copy");
        assert!(err.contains("only one copy"), "{err}");
    }

    #[test]
    fn noise_alone_is_rejected() {
        let mut noise = silent(2_000, RATE);
        let mut seed = 7u32;
        for value in &mut noise {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            *value = ((seed >> 16) as i32 % 3_001 - 1_500) as i16;
        }
        let err = arrivals(&noise, RATE).expect_err("noise");
        assert!(err.contains("no chirp"), "{err}");
    }

    #[test]
    fn an_odd_rate_is_refused() {
        assert!(arrivals(&silent(1_000, 44_100), 44_100).is_err());
    }

    fn delays(pairs: &[(&str, u32)]) -> Vec<(String, u32)> {
        pairs
            .iter()
            .map(|(label, delay)| (label.to_string(), *delay))
            .collect()
    }

    fn heard(pairs: &[(&str, f32)]) -> Vec<(String, f32)> {
        pairs
            .iter()
            .map(|(label, delta)| (label.to_string(), *delta))
            .collect()
    }

    #[test]
    fn one_speaker_a_second_late_moves_the_wired_output() {
        let plan = align(300, &delays(&[("HOCO", 0)]), &heard(&[("HOCO", 1_000.0)]));
        assert_eq!(plan.stage_ms, 1_300);
        assert_eq!(plan.sinks, vec![("HOCO".to_string(), 0)]);
    }

    #[test]
    fn the_slowest_speaker_sets_the_stage_and_the_rest_take_the_difference() {
        let plan = align(
            0,
            &delays(&[("HOCO", 0), ("FOSI", 0)]),
            &heard(&[("HOCO", 900.0), ("FOSI", 600.0)]),
        );
        assert_eq!(plan.stage_ms, 900);
        assert_eq!(
            plan.sinks,
            vec![("HOCO".to_string(), 0), ("FOSI".to_string(), 300)]
        );
    }

    #[test]
    fn a_second_run_moves_nothing() {
        // Nothing heard apart under the knobs the first run wrote.
        let plan = align(
            1_300,
            &delays(&[("HOCO", 0), ("FOSI", 300)]),
            &heard(&[("HOCO", 0.0), ("FOSI", 0.0)]),
        );
        assert_eq!(plan.stage_ms, 1_300);
        assert_eq!(
            plan.sinks,
            vec![("HOCO".to_string(), 0), ("FOSI".to_string(), 300)]
        );
    }

    #[test]
    fn an_over_held_wired_output_gives_time_back() {
        // The speaker arrives before the wired copy: the stage was too long.
        let plan = align(300, &delays(&[("HOCO", 0)]), &heard(&[("HOCO", -200.0)]));
        assert_eq!(plan.stage_ms, 100);
        assert_eq!(plan.sinks, vec![("HOCO".to_string(), 0)]);
    }

    #[test]
    fn a_gap_beyond_the_ceiling_is_reported_not_hidden() {
        let plan = align(0, &delays(&[("HOCO", 0)]), &heard(&[("HOCO", 5_000.0)]));
        assert_eq!(plan.stage_ms, shape::MAX_DELAY_MS);
        assert!(plan.spread_ms > 4_900.0);
    }
}
