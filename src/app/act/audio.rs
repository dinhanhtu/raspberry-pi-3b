// POST /act/audio/* — the ALSA hardware level behind the card.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::respond;
use crate::host::audio;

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
