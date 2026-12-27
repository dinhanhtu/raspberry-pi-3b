// POST /act/queue/* - clear, remove, the play modes and saved queues.

use axum::extract::Form;
use axum::response::Response;
use serde::Deserialize;

use super::forms;
use super::reply;
use super::rules::player;
use crate::config::Config;
use crate::mpd::{MpdError, queue};

#[derive(Debug, Deserialize)]
pub struct ModeForm {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NameForm {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

/// Run one MPD call off the async threads and answer with its outcome.
async fn run<F>(next: Option<&str>, call: F) -> Response
where
    F: FnOnce(&Config) -> Result<(), MpdError> + Send + 'static,
{
    let target = reply::target(next, "/");
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || call(&cfg)).await;
    reply::flash(&target, "/", outcome)
}

pub async fn clear(Form(form): Form<forms::NextForm>) -> Response {
    run(form.next.as_deref(), queue::clear).await
}

pub async fn remove(Form(form): Form<forms::PosForm>) -> Response {
    let Some(pos) = player::position(form.pos) else {
        let target = reply::target(form.next.as_deref(), "/");
        return reply::flash(&target, "/", Err("bad queue position".into()));
    };
    run(form.next.as_deref(), move |cfg| queue::remove(cfg, pos)).await
}

pub async fn mode(Form(form): Form<ModeForm>) -> Response {
    let on = match form.on.as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => {
            let target = reply::target(form.next.as_deref(), "/");
            return reply::flash(
                &target,
                "/",
                Err("a play mode is switched on or off".into()),
            );
        }
    };
    let mode = form.mode.unwrap_or_default();
    run(form.next.as_deref(), move |cfg| {
        queue::set_mode(cfg, &mode, on)
    })
    .await
}

pub async fn save(Form(form): Form<NameForm>) -> Response {
    let name = form.name.unwrap_or_default();
    run(form.next.as_deref(), move |cfg| queue::save(cfg, &name)).await
}

pub async fn restore(Form(form): Form<NameForm>) -> Response {
    let name = form.name.unwrap_or_default();
    run(form.next.as_deref(), move |cfg| queue::restore(cfg, &name)).await
}

pub async fn forget(Form(form): Form<NameForm>) -> Response {
    let name = form.name.unwrap_or_default();
    run(form.next.as_deref(), move |cfg| queue::forget(cfg, &name)).await
}
