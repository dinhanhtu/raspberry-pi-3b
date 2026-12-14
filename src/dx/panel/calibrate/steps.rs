// The measurement run, driven from the phone.
//
// The Pi cannot hear its own speakers, so the phone is both the microphone and
// the clock: it records from before the chirp until after both copies have
// arrived, finds them itself (`chirp::pairs`) and posts only the arrival times.
// This is the measurement's client script; the phone runs it, not the Pi.
//
// Every route answers `ok`/`err`; a failed round is reported next to the speaker
// that caused it. A step that fails leaves the Pi's run open, so a retry does not
// re-snapshot the knobs. A step that wakes up under a newer epoch belongs to a
// run Start over has since dropped and says nothing.

use dioxus::prelude::*;
use serde::Serialize;

use super::bench::{Bench, Phase, Stream};
use super::mic;
use crate::chirp::{self, RATE};
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::recorder::Take;
use crate::dx::timer;
use crate::model::Reply;

/// Two rounds per speaker: the first one wakes a Bluetooth link up.
const ROUNDS: u32 = 2;
/// The recorder starts before the chirp is asked for, so the take has a lead-in.
const LEAD_MS: u32 = 250;
/// And runs on after the burst so the slowest copy is in.
const TAIL_MS: u32 = 900;

/// What `/act/calibrate/measure` takes: where the copies were found, not the
/// samples, so a take costs a few hundred bytes instead of a megabyte.
#[derive(Serialize)]
struct Sent<'a> {
    label: &'a str,
    rate: u32,
    pairs: &'a [[f32; 2]],
    delta_ms: f32,
}

fn ms(value: f32) -> i64 {
    value.round() as i64
}

/// A route that answers a `Reply`; a refusal becomes the text next to the button.
async fn ask(path: &str, label: Option<&str>, fallback: &str) -> Result<Reply, String> {
    let fields: Vec<(&str, String)> = label
        .map(|label| ("label", label.to_string()))
        .into_iter()
        .collect();
    let reply = post::reply(path, &fields).await?;
    if reply.ok {
        Ok(reply)
    } else {
        Err(reply.err.unwrap_or_else(|| fallback.to_string()))
    }
}

/// Every entry point opens the run if it is not open, then applies or drops it.
async fn ensure_run(bench: Bench) -> Result<Option<Reply>, String> {
    if *bench.open.peek() {
        return Ok(None);
    }
    let begin = ask("/act/calibrate/begin", None, "the run could not start").await?;
    if begin.listening.as_ref().is_none_or(Vec::is_empty) {
        return Err("no speaker is switched on".to_string());
    }
    let mut open = bench.open;
    open.set(true);
    Ok(Some(begin))
}

/// Find the copies in a take, tell the Pi, and write the answer on the page.
async fn measure(
    bench: Bench,
    epoch: u32,
    label: &str,
    take: &Take,
    max_delay_ms: u32,
) -> Result<Reply, String> {
    let pairs = chirp::pairs(&take.samples, take.rate, max_delay_ms)?;
    let delta_ms = chirp::median_gap(&pairs).ok_or("the take found no chirp pair")?;
    let sent = Sent {
        label,
        rate: take.rate,
        pairs: &pairs,
        delta_ms,
    };
    let reply = post::reply_json("/act/calibrate/measure", &sent).await?;
    if !reply.ok {
        return Err(reply
            .err
            .unwrap_or_else(|| "the recording was not readable".to_string()));
    }
    // Start over may have landed while the post was in flight: its page is
    // empty and must stay so.
    if bench.current(epoch) {
        bench.heard(label, reply.delta_ms.unwrap_or(delta_ms));
    }
    Ok(reply)
}

fn arrivals(reply: &Reply) -> (i64, i64) {
    let [first, second] = reply.arrivals_ms.unwrap_or_default();
    (ms(first), ms(second))
}

/// One take around one chirp: open the microphone, ask for the chirp, and keep
/// recording until both copies are in.
async fn record_burst(label: &str) -> Result<Take, String> {
    let recording = mic::open().await.map_err(|fault| fault.to_string())?;
    timer::millis(LEAD_MS).await;
    let burst = ask(
        "/act/calibrate/play",
        Some(label),
        "the chirp was not played",
    )
    .await?;
    timer::millis(burst.burst_ms.unwrap_or_default() + TAIL_MS).await;
    recording.stop().await.map_err(|fault| fault.to_string())
}

/// Measure: every speaker the run listens to, two rounds each.
pub async fn measure_all(bench: Bench, max_delay_ms: u32) {
    let epoch = bench.epoch();
    let mut can_apply = bench.can_apply;
    can_apply.set(false);
    let mut open = bench.open;
    open.set(false);
    match run_all(bench, epoch, max_delay_ms).await {
        Ok(Some(count)) => {
            bench.place(format!("measured {count} speaker(s); press Apply"));
            can_apply.set(true);
        }
        Ok(None) => {}
        Err(why) => {
            if bench.current(epoch) {
                bench.place("");
                bench.say(why);
            }
        }
    }
    if bench.current(epoch) {
        bench.set_phase(Phase::Idle);
    }
}

async fn run_all(bench: Bench, epoch: u32, max_delay_ms: u32) -> Result<Option<usize>, String> {
    let begin = ask("/act/calibrate/begin", None, "the run could not start").await?;
    let names = begin.listening.clone().unwrap_or_default();
    if names.is_empty() {
        return Err("no speaker is switched on".to_string());
    }
    let mut open = bench.open;
    open.set(true);
    if begin.playing == Some(true) {
        bench.say("the player is stopped for the run and resumed on Apply.");
    }
    // Plain http on a LAN address has no microphone API at all: the run is
    // open, so the file pickers are the whole measurement.
    if !mic::has_microphone() {
        bench.place("run open - pick a recording for each speaker below");
        bench.say(
            "no microphone on this address: upload a recording per speaker, then press Apply.",
        );
        return Ok(None);
    }
    bench.place("starting");
    for (index, label) in names.iter().enumerate() {
        for round in 1..=ROUNDS {
            if !bench.current(epoch) {
                return Ok(None);
            }
            bench.state(label, format!("round {round}"));
            bench.place(format!(
                "measuring {label} ({} of {}), round {round}",
                index + 1,
                names.len()
            ));
            ask(
                "/act/calibrate/solo",
                Some(label),
                "the speaker could not be soloed",
            )
            .await?;
            let take = record_burst(label).await?;
            if !bench.current(epoch) {
                return Ok(None);
            }
            let reply = measure(bench, epoch, label, &take, max_delay_ms).await?;
            let (first, second) = arrivals(&reply);
            bench.say(format!(
                "{label}: the speaker arrives {} ms after the wired output ({first} and {second} ms into the take).",
                ms(reply.delta_ms.unwrap_or_default()),
            ));
        }
    }
    Ok(Some(names.len()))
}

/// Apply: write the delays the run found and hand the outputs back.
pub async fn apply(bench: Bench, labels: Vec<String>, max_delay_ms: u32, nudge: Nudge) {
    let epoch = bench.epoch();
    let mut can_apply = bench.can_apply;
    can_apply.set(false);
    let result = ask("/act/calibrate/apply", None, "the delays were not written").await;
    if bench.current(epoch) {
        match result {
            Ok(reply) => {
                let mut open = bench.open;
                open.set(false);
                publish(bench, &reply, &labels);
                let mut line = format!(
                    "the wired output now waits {} ms; every speaker took the difference.",
                    reply.stage_ms.unwrap_or_default()
                );
                let spread = reply.spread_ms.unwrap_or_default();
                if spread > max_delay_ms as f32 {
                    line.push_str(&format!(
                        " The speakers are {} ms apart, more than the wired output can hold: measure again.",
                        ms(spread)
                    ));
                }
                bench.say(line);
                bench.place("applied");
                nudge.bump();
            }
            Err(why) => {
                bench.say(why);
                can_apply.set(true);
            }
        }
        bench.set_phase(Phase::Idle);
    }
}

/// The table after Apply: what each speaker was heard at and what it now holds.
fn publish(bench: Bench, reply: &Reply, labels: &[String]) {
    let mut rows = bench.rows;
    rows.write().clear();
    for label in labels {
        let heard = match bench.deltas.peek().get(label) {
            Some(delta) => format!("{} ms late", ms(*delta)),
            None => "—".to_string(),
        };
        let written = reply
            .sinks
            .iter()
            .flatten()
            .find(|knob| &knob.label == label)
            .map_or_else(
                || "unchanged".to_string(),
                |knob| format!("{} ms", knob.delay_ms),
            );
        bench.row(label, heard, written);
    }
}

/// A chirp button while idle: open the run, solo the speaker, record, and start
/// the stream that plays until the next tap.
pub async fn chirp(bench: Bench, label: String) {
    let epoch = bench.epoch();
    match start_chirps(bench, &label).await {
        Ok(()) if bench.current(epoch) => bench.set_phase(Phase::Chirping(label)),
        Ok(()) => {}
        Err(why) => {
            if bench.current(epoch) {
                bench.say(why);
                bench.set_phase(Phase::Idle);
            }
        }
    }
}

async fn start_chirps(bench: Bench, label: &str) -> Result<(), String> {
    if let Some(begin) = ensure_run(bench).await? {
        if begin.playing == Some(true) {
            bench.say("the player is stopped for the run and resumed on Apply.");
        }
    }
    ask(
        "/act/calibrate/solo",
        Some(label),
        "the speaker could not be soloed",
    )
    .await?;
    // No microphone is not a failure here: the chirps still play, and a
    // recorder app can record them.
    let mut mic_error = bench.mic_error;
    let recording = match mic::open().await {
        Ok(recording) => {
            mic_error.set(None);
            Some(recording)
        }
        Err(fault) => {
            bench.say(fault.to_string());
            mic_error.set(Some(fault.to_string()));
            None
        }
    };
    let reply = ask(
        "/act/calibrate/chirps/start",
        Some(label),
        "the chirps did not start",
    )
    .await?;
    let mut held = bench.mic;
    held.set(recording);
    bench.state(label, "chirping");
    let wake = (reply.wake_ms.unwrap_or_default() as f32 / 1_000.0).round() as i64;
    let file = (reply.file_ms.unwrap_or_default() as f32 / 1_000.0).round() as i64;
    let period = (reply.period_ms.unwrap_or_default() as f32 / 100.0).round() / 10.0;
    let waking = if wake > 0 {
        format!("{label} is waking: the first chirp comes after {wake} s. ")
    } else {
        String::new()
    };
    bench.say(format!(
        "{waking}Playing the chirp file: {} chirps {period} s apart, {file} s a pass, on a loop until you press Stop. {label} keeps playing silence after that, so it stays awake.",
        reply.chirps.unwrap_or(5),
    ));
    Ok(())
}

/// Any tap while chirping: stop the stream, and measure the take the phone made.
/// The stream's own speaker keeps playing silence so its link stays awake.
pub async fn stop_chirps(bench: Bench, stream: Stream, max_delay_ms: u32) {
    let Stream {
        label,
        epoch,
        recording,
        mic_error,
    } = stream;
    let outcome = finish_chirps(bench, epoch, &label, recording, mic_error, max_delay_ms).await;
    if !bench.current(epoch) {
        return;
    }
    if let Err(why) = outcome {
        bench.say(why);
    }
    bench.set_phase(Phase::Idle);
}

async fn finish_chirps(
    bench: Bench,
    epoch: u32,
    label: &str,
    recording: Option<mic::Recording>,
    mic_error: Option<String>,
    max_delay_ms: u32,
) -> Result<(), String> {
    ask(
        "/act/calibrate/chirps/stop",
        None,
        "the chirps did not stop",
    )
    .await?;
    // Dropping the recording releases the microphone; a run Start over has
    // since dropped has nothing left to measure or report.
    if !bench.current(epoch) {
        return Ok(());
    }
    let Some(recording) = recording else {
        bench.state(label, "—");
        // The reason the microphone failed is the one thing the person cannot
        // otherwise learn, so it outlives the stream's own log lines.
        let reason = mic_error.map(|why| format!("{why} - ")).unwrap_or_default();
        bench.say(format!(
            "{reason}chirps stopped. Pick the recording below to measure it."
        ));
        return Ok(());
    };
    let take = recording.stop().await.map_err(|fault| fault.to_string())?;
    if take.samples.len() < RATE as usize {
        return Err("the take is too short to hold a chirp: chirp for a little longer".to_string());
    }
    if !bench.current(epoch) {
        return Ok(());
    }
    let reply = measure(bench, epoch, label, &take, max_delay_ms).await?;
    let (first, second) = arrivals(&reply);
    let count = reply.chirps.unwrap_or_default();
    bench.say(format!(
        "{label} arrives {} ms after the wired output, the median of {count} {} ({first} and {second} ms into the take). The longer you chirp, the tighter the number.",
        ms(reply.delta_ms.unwrap_or_default()),
        if count == 1 { "chirp" } else { "chirps" },
    ));
    allow_apply(bench);
    Ok(())
}

fn allow_apply(bench: Bench) {
    let mut flag = bench.can_apply;
    flag.set(true);
}

/// A recording picked for one speaker, for a phone with no microphone to use.
pub async fn from_file(bench: Bench, label: String, data: Vec<u8>, max_delay_ms: u32) {
    let epoch = bench.epoch();
    bench.state(&label, "reading");
    let outcome = measure_file(bench, epoch, &label, &data, max_delay_ms).await;
    if !bench.current(epoch) {
        return;
    }
    match outcome {
        Ok(delta) => {
            let heard = format!("{} ms late", ms(delta));
            bench.row(&label, heard.clone(), "apply to write it".to_string());
            bench.say(format!("{label}: {heard}, from the file."));
            allow_apply(bench);
        }
        Err(why) => {
            bench.state(&label, "failed");
            bench.row(&label, "failed".to_string(), why.clone());
            bench.say(why);
        }
    }
    let mut picks = bench.picks;
    picks += 1;
    bench.set_phase(Phase::Idle);
}

async fn measure_file(
    bench: Bench,
    epoch: u32,
    label: &str,
    data: &[u8],
    max_delay_ms: u32,
) -> Result<f32, String> {
    ensure_run(bench).await?;
    ask(
        "/act/calibrate/solo",
        Some(label),
        "the speaker could not be soloed",
    )
    .await?;
    let take = mic::file(data).await.map_err(|fault| fault.to_string())?;
    let reply = measure(bench, epoch, label, &take, max_delay_ms).await?;
    Ok(reply.delta_ms.unwrap_or_default())
}
