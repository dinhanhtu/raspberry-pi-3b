// POST /act/audio/* — the ALSA hardware level behind the card.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::respond;
use crate::host::audio;
use crate::host::shape;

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
        return Ok(respond::flash_redirect(&target, Err("no level sent".into())));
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
        return Ok(respond::flash_redirect(&target, Err("no delay sent".into())));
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
        return Ok(respond::flash_redirect(&target, Err("no card chosen".into())));
    };
    let outcome = audio::set_output_card(index).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
