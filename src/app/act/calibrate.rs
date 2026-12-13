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
    /// When the two copies arrived, and the gap between them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivals_ms: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_ms: Option<f32>,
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
    let frames = calib::burst(hold);
    let burst_ms = calib::burst_ms(hold);
    match airplay::inject(frames) {
        Ok(()) => Ok(Json(Reply {
            ok: true,
            burst_ms: Some(burst_ms),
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
    let found = respond::blocking(move || calib::arrivals(&samples, rate)).await;
    match found {
        Ok(arrivals) => {
            let delta = arrivals[1] - arrivals[0];
            calib::record(&label, delta);
            Ok(Json(Reply {
                ok: true,
                arrivals_ms: Some(arrivals),
                delta_ms: Some(delta),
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
    let playing = calib::cancel();
    if playing {
        let _ = respond::blocking(move || actions::simple(&cfg, "play")).await;
    }
    Ok(respond::redirect(&target))
}
