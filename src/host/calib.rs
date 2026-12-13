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

use crate::host::{airplay, shape, sinks};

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
/// A Bluetooth speaker whose link has only just been opened takes seconds
/// before it reproduces anything: its amplifier wakes and the codec starts
/// while the first frames are dropped without a sound. The chirp therefore sits
/// this far behind the head of the burst, so the speaker is already playing when
/// it arrives instead of the chirp being what wakes it. Measured on an HOCO
/// HC35: five to ten seconds after the transport opens, so this leaves the
/// speaker a couple of seconds to spare.
pub const WAKE_MS: u32 = 12_000;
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

/// What a stream plays when it has nothing to say. Zeroes are not enough: a
/// Bluetooth speaker drops its amplifier after a few seconds of digital
/// silence, then clicks back on under the chirp's copy - the noise heard between
/// the wired chirp and the speaker's, and the reason a chirp can arrive at an
/// amplifier that is still waking. A subsonic tone is not enough either: it is
/// real bytes in the stream but nothing the driver moves, so the speaker hears
/// silence anyway. Quiet noise is in band, moves the cone, and sits about 26 dB
/// under the chirp - the measurement's own floor is far below that.
const KEEPALIVE_LEVEL: f32 = 0.01;

fn keepalive(ms: u32, out: &mut Vec<u8>) {
    let frames = (u64::from(shape::RATE) * u64::from(ms) / 1_000) as usize;
    // A 32-bit LCG: the same bytes on every build, no dependency, and flat
    // enough that no one pitch sits in the recording.
    let mut seed = 0x2545_f491u32;
    for _ in 0..frames {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;
        push_frame(out, noise * KEEPALIVE_LEVEL);
    }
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
pub fn burst(hold_ms: u32, wake_ms: u32) -> Vec<u8> {
    let hold = hold_of(hold_ms);
    // The time in front of the chirp clears the longest wait it has: the delay
    // lines it must fill, or the speaker's wake, whichever is longer - spent on
    // both at once is time on a speaker already awake.
    let lead = hold.max(wake_ms);
    let frames = u64::from(shape::RATE) * u64::from(lead + CHIRP_MS + hold) / 1_000;
    let mut out = Vec::with_capacity((frames as usize + 2) * shape::FRAME);
    keepalive(lead, &mut out);
    for value in sweep(shape::RATE, CHIRP_MS) {
        push_frame(&mut out, value * AMPLITUDE);
    }
    silence(hold, &mut out);
    out
}

/// Silence one delay line needs on either side of the chirp, capped at the
/// longest delay the router can set.
fn hold_of(hold_ms: u32) -> u32 {
    hold_ms.min(shape::MAX_DELAY_MS) + MARGIN_MS
}

/// How long [`burst`] plays for, which is how long the phone has to keep
/// recording.
pub fn burst_ms(hold_ms: u32, wake_ms: u32) -> u32 {
    let hold = hold_of(hold_ms);
    hold.max(wake_ms) + CHIRP_MS + hold
}

/// Gap between chirps in a repeating stream. Longer than the longest delay the
/// router can be asked for, so a speaker's copy of one chirp always arrives
/// before the next chirp starts and every pair of copies stays adjacent.
pub fn loop_gap_ms() -> u32 {
    shape::MAX_DELAY_MS + MARGIN_MS + 200
}

/// Chirps in one file. Five copies survive a reflection or a dropped frame and
/// still leave a median, and the file stays a file: a few hundred kilobytes.
pub const CHIRPS_PER_FILE: u32 = 5;

/// The file's frames: five copies of a gap and a chirp, as stereo S16_LE at the
/// card's rate. Played on a loop it is one continuous stream, which is what a
/// speaker wants - a burst that ends makes it go quiet and drop its link.
pub fn chirp_file() -> Vec<u8> {
    let gap = loop_gap_ms();
    let mut out = Vec::new();
    for _ in 0..CHIRPS_PER_FILE {
        keepalive(gap, &mut out);
        for value in sweep(shape::RATE, CHIRP_MS) {
            push_frame(&mut out, value * AMPLITUDE);
        }
    }
    out
}

/// How long one pass of the file plays for: the phone's take hears this many
/// chances to measure the speaker.
pub fn chirp_file_ms() -> u32 {
    CHIRPS_PER_FILE * loop_period_ms()
}

/// The same five chirps as a WAV file a player opens: it is the file the router
/// streams, with the header a player needs to take it for one.
pub fn chirp_wav(wake_ms: u32) -> Vec<u8> {
    let mut frames = Vec::new();
    // The speaker's wake, once, before the file proper - the lead of the stream,
    // on the same keepalive tone so the file sounds like what the router plays.
    keepalive(wake_ms.saturating_sub(loop_gap_ms()), &mut frames);
    frames.extend_from_slice(&chirp_file());
    let data = u32::try_from(frames.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(44 + frames.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&((shape::FRAME / 2) as u16).to_le_bytes()); // channels
    out.extend_from_slice(&shape::RATE.to_le_bytes()); // samples per second
    out.extend_from_slice(&(shape::RATE * (shape::FRAME / 2) as u32).to_le_bytes()); // bytes
    out.extend_from_slice(&(shape::FRAME as u16).to_le_bytes()); // bytes a frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits a sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend_from_slice(&frames);
    out
}

/// A stream that chirps until it is stopped: `head` is the silence before the
/// first chirp - the speaker's wake, or the plain gap when that is longer - and
/// `body` is the file, played over and over.
pub fn loop_chirps(wake_ms: u32) -> (Vec<u8>, Vec<u8>) {
    let mut head = Vec::new();
    keepalive(wake_ms.saturating_sub(loop_gap_ms()), &mut head);
    (head, chirp_file())
}

/// When the first chirp of a repeating stream arrives, and how far apart the
/// chirps are after that.
pub fn loop_first_ms(wake_ms: u32) -> u32 {
    loop_gap_ms().max(wake_ms)
}

pub fn loop_period_ms() -> u32 {
    loop_gap_ms() + CHIRP_MS
}

/// One second of the keepalive tone as the router's own frames. A stream plays
/// this between chirps instead of ending, so a Bluetooth speaker is never quiet
/// long enough to drop its link, and never hears zeros long enough to drop its
/// amplifier and click back on for the next chirp.
pub fn hold_frames() -> Vec<u8> {
    let mut out = Vec::new();
    keepalive(1_000, &mut out);
    out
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
pub fn pairs(samples: &[i16], rate: u32) -> Result<Vec<[f32; 2]>, String> {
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
    let limit = (shape::MAX_DELAY_MS + CHIRP_MS) as f32;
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

/// The run as the measure page reads it: what it started from and what the
/// phone has heard so far. A copy, so a reader cannot hold the lock.
pub fn state() -> Option<Session> {
    session().clone()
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

/// How long a speaker needs before it makes sound at all: a Bluetooth one has to
/// wake its amplifier, while a wired card is already playing. A speaker the
/// router has been feeding for that long is awake already, and waits for nothing.
pub fn wake_for(label: &str) -> u32 {
    if !airplay::status().bt.iter().any(|link| link.label == label) {
        return 0;
    }
    let warm = airplay::warm_for().map_or(0, |held| {
        u32::try_from(held.as_millis()).unwrap_or(u32::MAX)
    });
    WAKE_MS.saturating_sub(warm)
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

    /// Every frame under the keepalive's own level: audible as nothing, and to
    /// the measurement nothing either.
    fn quiet(frames: &[u8]) -> bool {
        frames
            .chunks_exact(2)
            .all(|sample| i16::from_le_bytes([sample[0], sample[1]]).unsigned_abs() < 1_500)
    }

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
        for (hold, wake) in [(0, 0), (300, 0), (1_300, 0), (3_000, 0), (650, WAKE_MS)] {
            let frames = burst(hold, wake);
            assert_eq!(frames.len() % shape::FRAME, 0);
            assert_eq!(
                frames.len() / shape::FRAME,
                (u64::from(shape::RATE) * u64::from(burst_ms(hold, wake)) / 1_000) as usize
            );
            // Lead and tail are quiet; the chirp sits in the middle, and a
            // woken speaker gets its extra quiet in front of it. The lead is the
            // keepalive tone rather than zeros, so the speaker's amplifier does
            // not sleep and click back on under the chirp.
            let lead =
                (u64::from(shape::RATE) * u64::from((hold + MARGIN_MS).max(wake)) / 1_000) as usize;
            assert!(
                quiet(&frames[..lead * shape::FRAME]),
                "the lead is not quiet"
            );
            if lead > 0 {
                assert!(
                    frames[..lead * shape::FRAME].iter().any(|byte| *byte != 0),
                    "the lead is zeros, and a speaker reads zeros as silence"
                );
            }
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
            let found = pairs(&samples, RATE).expect("two copies")[0];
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
        let baseline = pairs(&recording(200, 420, RATE), RATE).expect("at the working rate")[0];
        for rate in [8_000, 16_000, 48_000] {
            let found = pairs(&recording(200, 420, rate), rate)
                .unwrap_or_else(|err| panic!("{rate}: {err}"))[0];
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
        let err = pairs(&single, RATE).expect_err("one copy");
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
        let err = pairs(&noise, RATE).expect_err("noise");
        assert!(err.contains("no chirp"), "{err}");
    }

    #[test]
    fn an_odd_rate_is_refused() {
        assert!(pairs(&silent(1_000, 44_100), 44_100).is_err());
    }

    #[test]
    fn a_stream_of_chirps_gives_a_pair_for_each() {
        let first = 500;
        let period = loop_period_ms();
        let mut take = silent(first + period * 3, RATE);
        let chirp = sweep(RATE, CHIRP_MS);
        let mut seed = 99u32;
        for value in &mut take {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            *value = ((seed >> 16) as i32 % 401 - 200) as i16;
        }
        for index in 0..3 {
            let at = first + index * period;
            for copy in 0..2 {
                let start = (u64::from(RATE) * u64::from(at + copy * 420) / 1_000) as usize;
                for (offset, value) in chirp.iter().enumerate() {
                    let loudness = if copy == 0 { 1.0 } else { 0.7 };
                    take[start + offset] =
                        take[start + offset].saturating_add((value * 12_000.0 * loudness) as i16);
                }
            }
        }
        let found = pairs(&take, RATE).expect("three chirps");
        assert_eq!(found.len(), 3, "{found:?}");
        for pair in &found {
            let measured = pair[1] - pair[0];
            assert!((measured - 420.0).abs() <= 3.0, "{pair:?}");
        }
        // And the pairs are a chirp period apart, which is what makes them
        // separate readings instead of one long gap.
        for window in found.windows(2) {
            let apart = window[1][0] - window[0][0];
            assert!((apart - period as f32).abs() <= 3.0, "{window:?}");
        }
    }

    /// The point of five chirps in the file: one press gives five readings, so a
    /// take that catches all of them gets a median instead of one lucky copy.
    #[test]
    fn the_file_measures_one_pair_per_chirp() {
        let file = chirp_file();
        let mono: Vec<i16> = file
            .chunks_exact(shape::FRAME)
            .map(|frame| i16::from_le_bytes([frame[0], frame[1]]))
            .collect();
        // A phone records at 48 kHz, and the take holds the wired copy and a
        // speaker's copy 420 ms behind it, quieter the way a Bluetooth link is.
        let rate = 48_000u32;
        let step = f64::from(shape::RATE) / f64::from(rate);
        let late = (u64::from(rate) * 420 / 1_000) as usize;
        let mut take = silent(chirp_file_ms() + 1_000, rate);
        let samples = (mono.len() as f64 / step) as usize;
        for index in 0..samples {
            let at = index as f64 * step;
            let left = at.floor() as usize;
            let a = f32::from(mono[left]);
            let b = f32::from(*mono.get(left + 1).unwrap_or(&mono[left]));
            let value = (a + (b - a) * (at - left as f64) as f32) as i16;
            // Both copies land in the same take, so they add: assigning the
            // wired one would wipe the speaker's copy where it falls in a gap.
            take[index] = take[index].saturating_add(value);
            take[index + late] = take[index + late].saturating_add(value / 2);
        }
        let found = pairs(&take, rate).expect("five chirps");
        assert_eq!(found.len(), CHIRPS_PER_FILE as usize, "{found:?}");
        for pair in &found {
            let measured = pair[1] - pair[0];
            assert!((measured - 420.0).abs() <= 3.0, "{pair:?}");
        }
    }
    #[test]
    fn the_stream_is_a_file_of_five_chirps() {
        let (head, body) = loop_chirps(WAKE_MS);
        let frames = |ms: u32| (u64::from(shape::RATE) * u64::from(ms) / 1_000) as usize;
        assert_eq!(head.len(), frames(WAKE_MS - loop_gap_ms()) * shape::FRAME);
        // The wake lead is the keepalive tone: quiet, but never zeros.
        assert!(quiet(&head));
        assert!(head.iter().any(|byte| *byte != 0));
        // Five periods, five chirps: the body is one file, played over and over.
        assert_eq!(body.len(), frames(chirp_file_ms()) * shape::FRAME);
        assert_eq!(chirp_file_ms(), CHIRPS_PER_FILE * loop_period_ms());
        let period = frames(loop_period_ms()) * shape::FRAME;
        let gap = frames(loop_gap_ms()) * shape::FRAME;
        for copy in 0..CHIRPS_PER_FILE as usize {
            let start = copy * period;
            assert!(quiet(&body[start..start + gap]));
            assert!(body[start..start + gap].iter().any(|byte| *byte != 0));
            assert!(
                body[start + gap..start + period]
                    .iter()
                    .any(|byte| *byte != 0),
                "copy {copy} of the chirp is missing"
            );
        }
        // The WAV is the same frames behind a header a player can read.
        let wav = chirp_wav(0);
        let data = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(data, body.len());
        assert_eq!(&wav[44..], &body[..]);
        assert_eq!(wav.len(), 44 + body.len());
        assert_eq!(
            u16::from_le_bytes(wav[22..24].try_into().unwrap()),
            (shape::FRAME / 2) as u16,
            "stereo, to match the frames"
        );
        assert_eq!(
            u32::from_le_bytes(wav[24..28].try_into().unwrap()),
            shape::RATE,
            "the card's rate, as the router writes it"
        );
        assert_eq!(
            u32::from_le_bytes(wav[28..32].try_into().unwrap()),
            shape::RATE * (shape::FRAME / 2) as u32
        );
        assert_eq!(
            u16::from_le_bytes(wav[32..34].try_into().unwrap()),
            shape::FRAME as u16
        );
        assert_eq!(&wav[36..40], b"data");
        // A wired output needs no waking: its head is empty and the first chirp
        // is one gap in.
        assert!(loop_chirps(0).0.is_empty());
        assert_eq!(loop_first_ms(0), loop_gap_ms());
        assert_eq!(loop_first_ms(WAKE_MS), WAKE_MS);
        // The gap outlasts the longest delay a speaker can be given, so a copy
        // always lands before the next chirp starts.
        assert!(loop_gap_ms() > shape::MAX_DELAY_MS);
        // What the stream plays between chirps: the keepalive tone, long enough
        // that the router is not asked for a chunk every few milliseconds.
        let hold = hold_frames();
        assert_eq!(hold.len(), frames(1_000) * shape::FRAME);
        assert!(quiet(&hold));
        assert!(hold.iter().any(|byte| *byte != 0));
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
