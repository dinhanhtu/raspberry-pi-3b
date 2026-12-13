// POST /act/calibrate/* — measure the speakers' own lateness with the phone.
//
// A page cannot do this alone: the chirp has to go out through the router (the
// page has no path to the card), and the recording has to be correlated against
// a known signal (the phone has neither the template nor the arithmetic to
// spare). So the page starts a run, asks for a chirp per speaker, posts back the
// samples it recorded, and finally applies or drops the run.
//
// Every route answers 200 with `ok`/`err` in the body rather than a status
// code: a failed measurement is the normal case here (a speaker out of range,
// a microphone muted) and the page shows the reason next to the button that
// caused it.

use serde::{Deserialize, Serialize};
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{
    Body,
    content::{Form, Json},
    response::Response,
    route,
};

use super::super::{cfg, respond};
use crate::host::{airplay, calib, shape, sinks};
use crate::mpd::{actions, client};

/// One answer for every route. Fields a route has nothing to say about are
/// left out of the JSON, so the page can tell "not measured yet" from "zero".
#[derive(Debug, Default, Serialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
    /// The wired output's delay, after `apply`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage_ms: Option<u32>,
    /// The speakers this run measures, and the ones still to do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listening: Option<Vec<String>>,
    /// Whether the player was playing, which is what `apply` resumes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playing: Option<bool>,
    /// How long the chirp takes to play, so the page knows how long to record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burst_ms: Option<u32>,
    /// How much of that is the speaker waking before the chirp, so the page can
    /// say why the silence is long.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wake_ms: Option<u32>,
    /// When a repeating stream's first chirp arrives, and how far apart the
    /// chirps are after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_chirp_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_ms: Option<u32>,
    /// When the first pair of copies arrived, and the gap between them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivals_ms: Option<[f32; 2]>,
    /// The gap itself, averaged over every chirp in the recording.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_ms: Option<f32>,
    /// How many chirps that average is over, or in one pass of the chirp file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chirps: Option<u32>,
    /// How long one pass of the chirp file plays for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_ms: Option<u32>,
    /// The knobs as written by `apply`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sinks: Option<Vec<Knob>>,
    /// How far apart the speakers really are; above the ceiling nothing can
    /// line them up and the page has to say so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread_ms: Option<f32>,
}

#[derive(Debug, Serialize)]
pub struct Knob {
    pub label: String,
    pub delay_ms: u32,
}

impl Reply {
    fn err(err: impl Into<String>) -> Json<Reply> {
        Json(Reply {
            ok: false,
            err: Some(err.into()),
            ..Reply::default()
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct Empty {}

/// Take the outputs over and remember the knobs this run may disturb: the
/// speakers' on/off, the wired delay, and whether the player was playing.
#[route(POST "./begin")]
async fn begin(cx: &Cx, Json(_): Json<Empty>) -> Result<Json<Reply>> {
    let cfg = cfg(cx);
    let playing = respond::blocking(move || client::player(&cfg))
        .await
        .map(|state| state.state == "play")
        .unwrap_or(false);
    let stage = shape::current();
    let stage_ms = stage.delay_ms;
    match calib::begin(stage, playing) {
        Ok(listening) => Ok(Json(Reply {
            ok: true,
            listening: Some(listening),
            playing: Some(playing),
            stage_ms: Some(stage_ms),
            ..Reply::default()
        })),
        Err(err) => Ok(Reply::err(err)),
    }
}

#[derive(Debug, Deserialize)]
pub struct SoloForm {
    pub label: String,
}

/// How long a speaker needs before it makes sound at all: a Bluetooth one has
/// to wake its amplifier, while a wired card is already playing. A speaker the
/// router has been feeding for that long is awake already, and waits for nothing.
fn wake_for(label: &str) -> u32 {
    if !airplay::status().bt.iter().any(|link| link.label == label) {
        return 0;
    }
    let warm = airplay::warm_for().map_or(0, |held| {
        u32::try_from(held.as_millis()).unwrap_or(u32::MAX)
    });
    calib::WAKE_MS.saturating_sub(warm)
}

/// Leave one speaker on for the next chirp: two speakers playing it are two
/// copies nobody can tell apart.
#[route(POST "./solo")]
async fn solo(cx: &Cx, Json(form): Json<SoloForm>) -> Result<Json<Reply>> {
    let _ = cx;
    match calib::solo(&form.label) {
        Ok(()) => Ok(Json(Reply {
            ok: true,
            listening: Some(vec![form.label]),
            ..Reply::default()
        })),
        Err(err) => Ok(Reply::err(err)),
    }
}

#[derive(Debug, Deserialize)]
pub struct PlayForm {
    pub label: String,
}

/// Play the chirp. The longest of the two delays sets the lead-in, because the
/// burst has to prime every delay line on its way to a speaker before the chirp
/// enters them - a delay longer than the signal would otherwise swallow it
/// whole.
#[route(POST "./play")]
async fn play(cx: &Cx, Json(form): Json<PlayForm>) -> Result<Json<Reply>> {
    let _ = cx;
    let hold = shape::current()
        .delay_ms
        .max(sinks::get(&form.label).delay_ms);
    let wake = wake_for(&form.label);
    let frames = calib::burst(hold, wake);
    let burst_ms = calib::burst_ms(hold, wake);
    // The chirp, then silence rather than the end of the stream: the next round
    // of the run would otherwise pay for the speaker waking up again.
    match airplay::stream(frames, calib::hold_frames()) {
        Ok(()) => Ok(Json(Reply {
            ok: true,
            burst_ms: Some(burst_ms),
            wake_ms: Some(wake),
            ..Reply::default()
        })),
        Err(err) => Ok(Reply::err(err)),
    }
}

#[derive(Debug, Deserialize)]
pub struct ChirpsForm {
    pub label: String,
}

/// GET /act/calibrate/chirps.wav - the file the stream plays: five chirps, a gap
/// between each, no speaker wake on the front. Downloadable so the count and the
/// sound can be checked without a phone, and playable by any player on the LAN.
#[route(GET "./chirps.wav")]
async fn chirps_wav(cx: &Cx) -> Result<Response> {
    let _ = cx;
    let body = calib::chirp_wav(0);
    let length = body.len();
    Ok(Response::builder()
        .status(200)
        .header("content-type", "audio/wav")
        .header("content-length", length)
        // The bytes are the same on every build that has not changed them, but
        // they carry no name here, so no reader may hold them forever.
        .header("cache-control", "no-cache")
        .body(Body::from(body))
        .expect("a wav response"))
}

/// Chirp over and over on one speaker until `stop`: the file, played on a loop.
/// One chirp is one reading, and a reading can miss a copy through a room
/// reflection or a dropped frame - a file of five gives the page five chances
/// per pass, and the delay that comes back is their median.
#[route(POST "./chirps/start")]
async fn chirps_start(cx: &Cx, Json(form): Json<ChirpsForm>) -> Result<Json<Reply>> {
    let _ = cx;
    let wake = wake_for(&form.label);
    let (head, body) = calib::loop_chirps(wake);
    match airplay::stream(head, body) {
        Ok(()) => Ok(Json(Reply {
            ok: true,
            wake_ms: Some(wake),
            first_chirp_ms: Some(calib::loop_first_ms(wake)),
            period_ms: Some(calib::loop_period_ms()),
            file_ms: Some(calib::chirp_file_ms()),
            chirps: Some(calib::CHIRPS_PER_FILE),
            ..Reply::default()
        })),
        Err(err) => Ok(Reply::err(err)),
    }
}

/// Stop chirping but keep the stream going, on silence. The measuring is over;
/// the speaker's link is not, and one that goes quiet closes it and has to wake
/// again for the next chirp - which is the twelve seconds this run exists to
/// avoid. The outputs go back to the receiver on `apply` or `cancel`.
#[route(POST "./chirps/stop")]
async fn chirps_stop(cx: &Cx) -> Result<Json<Reply>> {
    let _ = cx;
    match airplay::stream(Vec::new(), calib::hold_frames()) {
        Ok(()) => Ok(Json(Reply {
            ok: true,
            playing: Some(true),
            ..Reply::default()
        })),
        Err(err) => Ok(Reply::err(err)),
    }
}

#[derive(Debug, Deserialize)]
pub struct MeasureForm {
    /// The speaker whose on/off is soloed while this recording was made.
    pub label: String,
    /// The recording's rate: one of `calib::RATES`.
    pub rate: u32,
    /// Mono samples, whole i16 values.
    pub samples: Vec<i16>,
}

/// Correlate the recording against the chirp and keep the gap.
#[route(POST "./measure")]
async fn measure(cx: &Cx, Json(form): Json<MeasureForm>) -> Result<Json<Reply>> {
    let _ = cx;
    let label = form.label;
    let samples = form.samples;
    let rate = form.rate;
    let found = respond::blocking(move || calib::pairs(&samples, rate)).await;
    match found {
        Ok(pairs) => {
            let mut deltas: Vec<f32> = pairs.iter().map(|pair| pair[1] - pair[0]).collect();
            deltas.sort_by(f32::total_cmp);
            // The median of every chirp in the take: one missed copy or one
            // reflection cannot drag the delay with it.
            let delta = deltas[deltas.len() / 2];
            calib::record(&label, delta);
            Ok(Json(Reply {
                ok: true,
                arrivals_ms: Some(pairs[0]),
                delta_ms: Some(delta),
                chirps: Some(pairs.len() as u32),
                ..Reply::default()
            }))
        }
        Err(err) => Ok(Reply::err(err)),
    }
}

/// Write the delays the run found, put every speaker's on/off back, restart the
/// stage and let the player carry on if it was playing.
#[route(POST "./apply")]
async fn apply(cx: &Cx) -> Result<Json<Reply>> {
    let cfg = cfg(cx);
    let applied = match calib::apply() {
        Ok(applied) => applied,
        Err(err) => return Ok(Reply::err(err)),
    };
    // The run is over: the receiver, and the player behind it, get the outputs
    // back before the stage restarts around a new delay.
    airplay::stop();
    shape::restart();
    if applied.playing {
        let _ = respond::blocking(move || actions::simple(&cfg, "play")).await;
    }
    Ok(Json(Reply {
        ok: true,
        stage_ms: Some(applied.stage_ms),
        spread_ms: Some(applied.spread_ms),
        sinks: Some(
            applied
                .sinks
                .into_iter()
                .map(|(label, delay_ms)| Knob { label, delay_ms })
                .collect(),
        ),
        ..Reply::default()
    }))
}

#[derive(Debug, Deserialize)]
pub struct CancelForm {
    #[serde(default)]
    pub next: Option<String>,
}

/// Drop the run: the knobs stay as they were and the speakers come back. A form
/// post like the panel's other actions, so "Start over" really starts over
/// instead of only redrawing the page around a run that is still open.
#[route(POST "./cancel")]
async fn cancel(cx: &Cx, Form(form): Form<CancelForm>) -> Result<Response> {
    let cfg = cfg(cx);
    let target = respond::target(&form.next, "/calibrate");
    airplay::stop();
    let playing = calib::cancel();
    if playing {
        let _ = respond::blocking(move || actions::simple(&cfg, "play")).await;
    }
    Ok(respond::redirect(&target))
}
