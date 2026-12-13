// POST /act/audio/* — the ALSA hardware level behind the card.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::{cfg, respond};
use crate::host::{audio, shape, sinks};
use crate::mpd::actions;

#[derive(Debug, Deserialize)]
pub struct LevelForm {
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MuteForm {
    #[serde(default)]
    pub muted: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./volume")]
async fn volume(cx: &Cx, Form(form): Form<LevelForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let Some(level) = form.level.filter(|level| (0..=100).contains(level)) else {
        return Ok(respond::flash_redirect(
            &target,
            Err("volume outside 0-100".into()),
        ));
    };
    let outcome = audio::set_level(level).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./mute")]
async fn mute(cx: &Cx, Form(form): Form<MuteForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let muted = form.muted.as_deref() == Some("1");
    let outcome = audio::set_muted(muted).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[derive(Debug, Deserialize)]
pub struct StageForm {
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub delay_ms: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

/// Level and delay share one form shape but stay two routes: a slider that
/// posts the half it owns keeps the other value untouched.
#[route(POST "./level")]
async fn stage_level(cx: &Cx, Form(form): Form<StageForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let Some(level) = form.level else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no level sent".into()),
        ));
    };
    let next = shape::Shape {
        level,
        ..shape::current()
    };
    let outcome = shape::set(next).map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./delay")]
async fn stage_delay(cx: &Cx, Form(form): Form<StageForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let Some(delay_ms) = form.delay_ms else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no delay sent".into()),
        ));
    };
    if delay_ms > shape::MAX_DELAY_MS {
        return Ok(respond::flash_redirect(
            &target,
            Err(format!("delay above {} ms", shape::MAX_DELAY_MS)),
        ));
    }
    let next = shape::Shape {
        delay_ms,
        ..shape::current()
    };
    let outcome = shape::set(next).map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[derive(Debug, Deserialize)]
pub struct SinkForm {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub enabled: Option<String>,
    #[serde(default)]
    pub delay_ms: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

/// A Bluetooth speaker is switched in or out of the AirPlay mix, and given its
/// own delay, without being unpaired: the router closes its sink when it is
/// off, leaving the link free for the player.
#[route(POST "./sink")]
async fn sink(cx: &Cx, Form(form): Form<SinkForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let Some(label) = form.label.as_deref() else {
        return Ok(respond::flash_redirect(&target, Err("no sink sent".into())));
    };
    let enabled = form.enabled.map(|value| value == "1");
    if let Some(delay_ms) = form.delay_ms {
        if delay_ms > sinks::MAX_DELAY_MS {
            return Ok(respond::flash_redirect(
                &target,
                Err(format!("delay above {} ms", sinks::MAX_DELAY_MS)),
            ));
        }
    }
    if enabled.is_none() && form.delay_ms.is_none() {
        return Ok(respond::flash_redirect(
            &target,
            Err("nothing to change".into()),
        ));
    }
    let outcome = sinks::set(label, enabled, form.delay_ms).map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[derive(Debug, Deserialize)]
pub struct OutputForm {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

/// MPD opens every enabled output, so this is how a speaker that is connected
/// but unwanted is kept quiet - and how one is brought back for the next track.
#[route(POST "./output")]
async fn output(cx: &Cx, Form(form): Form<OutputForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let (Some(name), Some(on)) = (form.name, form.on) else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no output sent".into()),
        ));
    };
    let enabled = on == "1";
    let cfg = cfg(cx);
    let outcome = respond::blocking(move || actions::set_output(&cfg, &name, enabled))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[derive(Debug, Deserialize)]
pub struct CardForm {
    #[serde(default)]
    pub card: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./card")]
async fn card(cx: &Cx, Form(form): Form<CardForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/");
    let Some(index) = form.card else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no card chosen".into()),
        ));
    };
    let outcome = audio::set_output_card(index).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
