// POST /act/player/* — transport, volume, seek and queue edits.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::{cfg, respond};
use crate::mpd::actions;

#[derive(Debug, Deserialize)]
pub struct CommandForm {
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LevelForm {
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SeekForm {
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PosForm {
    #[serde(default)]
    pub pos: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddForm {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub replace: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NextForm {
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./command")]
async fn command(cx: &Cx, Form(form): Form<CommandForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let Some(name) = form
        .command
        .clone()
        .filter(|name| actions::TRANSPORT.contains(&name.as_str()))
    else {
        return Ok(respond::flash_redirect(
            &target,
            Err("unknown player command".into()),
        ));
    };
    let cfg = cfg(cx);
    let call = name.clone();
    let outcome = respond::blocking(move || actions::simple(&cfg, &call))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./volume")]
async fn volume(cx: &Cx, Form(form): Form<LevelForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let Some(level) = form.level.filter(|level| (0..=100).contains(level)) else {
        return Ok(respond::flash_redirect(
            &target,
            Err("volume outside 0-100".into()),
        ));
    };
    let cfg = cfg(cx);
    let outcome = respond::blocking(move || actions::set_volume(&cfg, level))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./seek")]
async fn seek(cx: &Cx, Form(form): Form<SeekForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let Some(seconds) = form
        .seconds
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0 && *seconds < 86_400.0)
    else {
        return Ok(respond::flash_redirect(
            &target,
            Err("seek target out of range".into()),
        ));
    };
    let cfg = cfg(cx);
    let outcome = respond::blocking(move || actions::seek(&cfg, seconds))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./play")]
async fn play(cx: &Cx, Form(form): Form<PosForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let Some(pos) = form.pos.filter(|pos| *pos >= 0) else {
        return Ok(respond::flash_redirect(
            &target,
            Err("bad queue position".into()),
        ));
    };
    let cfg = cfg(cx);
    let outcome = respond::blocking(move || actions::play_pos(&cfg, pos))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./add")]
async fn add(cx: &Cx, Form(form): Form<AddForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let Some(path) = form
        .path
        .clone()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
    else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no path given".into()),
        ));
    };
    let replace = form.replace.as_deref() == Some("1");
    let cfg = cfg(cx);
    let call = path.clone();
    let outcome = respond::blocking(move || actions::add(&cfg, &call, replace))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./load")]
async fn load(cx: &Cx, Form(form): Form<NextForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/");
    let cfg = cfg(cx);
    let outcome = respond::blocking(move || actions::load_library(&cfg))
        .await
        .map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
