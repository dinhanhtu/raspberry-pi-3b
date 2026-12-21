// POST /act/audio/* - the card, the wired stage and the Bluetooth mix.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use super::rules::audio as rules;
use crate::config::Config;
use crate::host::{audio, shape, sinks, tone};
use crate::mpd::actions;

pub async fn volume(Form(form): Form<forms::LevelForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(level) = rules::volume(form.level) else {
        return reply::flash(&target, "/", Err("volume outside 0-100".into()));
    };
    let outcome = audio::set_level(level).await.map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn mute(Form(form): Form<forms::MuteForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let muted = form.muted.as_deref() == Some("1");
    let outcome = audio::set_muted(muted).await.map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn level(Form(form): Form<forms::StageForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let level = match rules::stage_level(form.level) {
        Ok(level) => level,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let next = shape::Shape {
        level,
        ..shape::current()
    };
    let outcome = shape::set(next).map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn delay(Form(form): Form<forms::StageForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let delay_ms = match rules::stage_delay(form.delay_ms) {
        Ok(delay_ms) => delay_ms,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let next = shape::Shape {
        delay_ms,
        ..shape::current()
    };
    let outcome = shape::set(next).map(|_| ());
    reply::flash(&target, "/", outcome)
}

/// A Bluetooth speaker is switched in or out of the AirPlay mix, and given its
/// own delay, without being unpaired: the router closes its sink when it is off,
/// leaving the link free for the player.
pub async fn sink(Form(form): Form<forms::SinkForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let (label, enabled, delay_ms) = match rules::sink(
        form.label.as_deref(),
        form.enabled.as_deref(),
        form.delay_ms,
    ) {
        Ok(change) => change,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let outcome = sinks::set(label, enabled, delay_ms).map(|_| ());
    reply::flash(&target, "/", outcome)
}

/// MPD opens every enabled output, so this is how a speaker that is connected
/// but unwanted is kept quiet - and how one is brought back for the next track.
pub async fn output(Form(form): Form<forms::OutputForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let (name, enabled) = match rules::output(form.name.as_deref(), form.on.as_deref()) {
        Ok(switch) => switch,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::set_output(&cfg, &name, enabled))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

/// One sound profile for every output.
pub async fn profile(Form(form): Form<forms::ProfileForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let profile = match rules::profile(form.profile.as_deref()) {
        Ok(profile) => profile,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let outcome = reply::blocking(move || tone::set_profile(profile)).await;
    reply::flash(&target, "/", outcome)
}

/// One effect setting (reverb, enhance, spatial) for every output.
pub async fn fx(Form(form): Form<forms::FxForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let (effect, choice) = match rules::fx(form.effect.as_deref(), form.choice.as_deref()) {
        Ok(pick) => pick,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let outcome = reply::blocking(move || crate::host::fx::set(&effect, &choice)).await;
    reply::flash(&target, "/", outcome)
}

/// The gain AirPlay gets on top of the sender's volume.
pub async fn boost(Form(form): Form<forms::BoostForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let choice = match rules::boost(form.choice.as_deref()) {
        Ok(choice) => choice,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let outcome = crate::host::boost::set(&choice);
    reply::flash(&target, "/", outcome)
}

/// One output's bass, mid and treble, on top of the profile.
pub async fn trim(Form(form): Form<forms::ToneForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let change = tone::TrimChange {
        bass: form.bass,
        mid: form.mid,
        treble: form.treble,
    };
    let (output, change) = match rules::tone(form.output.as_deref(), change) {
        Ok(checked) => checked,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let output = output.to_string();
    let outcome = reply::blocking(move || tone::set_trim(&output, change)).await;
    reply::flash(&target, "/", outcome)
}

pub async fn card(Form(form): Form<forms::CardForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let index = match rules::card(form.card) {
        Ok(index) => index,
        Err(err) => return reply::flash(&target, "/", Err(err)),
    };
    let outcome = audio::set_output_card(index).await.map(|_| ());
    reply::flash(&target, "/", outcome)
}
