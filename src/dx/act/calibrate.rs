// POST /act/calibrate/* - measure the speakers' own lateness with the phone.
//
// The run is a conversation the page drives: start it, solo a speaker, play or
// loop the chirp, post a recording back, then apply or drop it. The measurement
// routes answer with `crate::model::Reply` as JSON because the answer is data
// the page draws (a failed take is the normal case); `cancel` is a plain form
// post like the panel's other actions.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use super::rules::calibrate as rules;
use crate::config::Config;
use crate::host::{airplay, calib, shape, sinks};
use crate::model::{Knob, Reply};
use crate::mpd::{actions, client};

pub async fn begin() -> Response {
    let cfg = Config::from_env();
    let playing = reply::blocking(move || client::player(&cfg))
        .await
        .map(|state| state.state == "play")
        .unwrap_or(false);
    let stage = shape::current();
    let stage_ms = stage.delay_ms;
    match calib::begin(stage, playing) {
        Ok(listening) => reply::json(Reply {
            ok: true,
            listening: Some(listening),
            playing: Some(playing),
            stage_ms: Some(stage_ms),
            ..Reply::default()
        }),
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Leave one speaker on for the next chirp: two speakers playing it are two
/// copies nobody can tell apart.
pub async fn solo(Form(form): Form<forms::LabelForm>) -> Response {
    let label = match rules::label(form.label.as_deref()) {
        Ok(label) => label,
        Err(err) => return reply::json(Reply::failure(err)),
    };
    match calib::solo(&label) {
        Ok(()) => reply::json(Reply {
            ok: true,
            listening: Some(vec![label]),
            ..Reply::default()
        }),
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Play the chirp. The longest of the two delays sets the lead-in, because the
/// burst has to prime every delay line on its way to a speaker before the chirp
/// enters them - a delay longer than the signal would otherwise swallow it
/// whole.
pub async fn play(Form(form): Form<forms::LabelForm>) -> Response {
    let label = match rules::label(form.label.as_deref()) {
        Ok(label) => label,
        Err(err) => return reply::json(Reply::failure(err)),
    };
    let hold = shape::current().delay_ms.max(sinks::get(&label).delay_ms);
    let wake = calib::wake_for(&label);
    let frames = calib::burst(hold, wake);
    let burst_ms = calib::burst_ms(hold, wake);
    // The chirp, then silence rather than the end of the stream: the next round
    // of the run would otherwise pay for the speaker waking up again.
    match airplay::stream(frames, calib::hold_frames()) {
        Ok(()) => reply::json(Reply {
            ok: true,
            burst_ms: Some(burst_ms),
            wake_ms: Some(wake),
            ..Reply::default()
        }),
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Chirp over and over on one speaker until `stop`: the file, played on a loop.
/// One chirp is one reading, and a reading can miss a copy through a room
/// reflection or a dropped frame - a file of five gives the page five chances
/// per pass, and the delay that comes back is their median.
pub async fn chirps_start(Form(form): Form<forms::LabelForm>) -> Response {
    let label = match rules::label(form.label.as_deref()) {
        Ok(label) => label,
        Err(err) => return reply::json(Reply::failure(err)),
    };
    let wake = calib::wake_for(&label);
    let (head, body) = calib::loop_chirps(wake);
    match airplay::stream(head, body) {
        Ok(()) => reply::json(Reply {
            ok: true,
            wake_ms: Some(wake),
            first_chirp_ms: Some(calib::loop_first_ms(wake)),
            period_ms: Some(calib::loop_period_ms()),
            file_ms: Some(calib::chirp_file_ms()),
            chirps: Some(calib::CHIRPS_PER_FILE),
            ..Reply::default()
        }),
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Stop chirping but keep the stream going, on silence. The measuring is over;
/// the speaker's link is not, and one that goes quiet closes it and has to wake
/// again for the next chirp - which is the twelve seconds this run exists to
/// avoid. The outputs go back to the receiver on `apply` or `cancel`.
pub async fn chirps_stop() -> Response {
    match airplay::hold(calib::hold_frames()) {
        Ok(()) => reply::json(Reply {
            ok: true,
            playing: Some(true),
            ..Reply::default()
        }),
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Correlate the recording against the chirp and keep the gap.
pub async fn measure(axum::Json(form): axum::Json<forms::MeasureForm>) -> Response {
    let label = form.label;
    let rate = form.rate;
    let samples = form.samples;
    match reply::blocking(move || calib::pairs(&samples, rate)).await {
        Ok(pairs) => {
            let mut deltas: Vec<f32> = pairs.iter().map(|pair| pair[1] - pair[0]).collect();
            deltas.sort_by(f32::total_cmp);
            // The median of every chirp in the take: one missed copy or one
            // reflection cannot drag the delay with it.
            let delta = deltas[deltas.len() / 2];
            calib::record(&label, delta);
            reply::json(Reply {
                ok: true,
                arrivals_ms: Some(pairs[0]),
                delta_ms: Some(delta),
                chirps: Some(pairs.len() as u32),
                ..Reply::default()
            })
        }
        Err(err) => reply::json(Reply::failure(err)),
    }
}

/// Write the delays the run found, put every speaker's on/off back, restart the
/// stage and let the player carry on if it was playing.
pub async fn apply() -> Response {
    let cfg = Config::from_env();
    let applied = match calib::apply() {
        Ok(applied) => applied,
        Err(err) => return reply::json(Reply::failure(err)),
    };
    // The run is over: the receiver, and the player behind it, get the outputs
    // back before the stage restarts around a new delay.
    airplay::stop();
    shape::restart();
    if applied.playing {
        let _ = reply::blocking(move || actions::simple(&cfg, "play")).await;
    }
    reply::json(Reply {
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
    })
}

/// Drop the run: the knobs stay as they were and the speakers come back. A form
/// post like the panel's other actions, so "Start over" really starts over
/// instead of only redrawing the page around a run that is still open.
pub async fn cancel(Form(form): Form<forms::NextForm>) -> Response {
    let cfg = Config::from_env();
    let target = reply::target(form.next.as_deref(), "/calibrate");
    airplay::stop();
    let playing = calib::cancel();
    if playing {
        let _ = reply::blocking(move || actions::simple(&cfg, "play")).await;
    }
    reply::redirect(&target)
}
