// POST /act/player/* - transport, volume, seek and queue edits.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use super::rules::player;
use crate::config::Config;
use crate::mpd::actions;

pub async fn command(Form(form): Form<forms::CommandForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(call) = player::command(form.command.as_deref()) else {
        return reply::flash(&target, "/", Err("unknown player command".into()));
    };
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::simple(&cfg, call))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn volume(Form(form): Form<forms::LevelForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(level) = player::volume(form.level) else {
        return reply::flash(&target, "/", Err("volume outside 0-100".into()));
    };
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::set_volume(&cfg, level))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn seek(Form(form): Form<forms::SeekForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(seconds) = player::seek(form.seconds) else {
        return reply::flash(&target, "/", Err("seek target out of range".into()));
    };
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::seek(&cfg, seconds))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn play(Form(form): Form<forms::PosForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(pos) = player::position(form.pos) else {
        return reply::flash(&target, "/", Err("bad queue position".into()));
    };
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::play_pos(&cfg, pos))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn add(Form(form): Form<forms::AddForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let Some(path) = player::library_path(form.path.as_deref()) else {
        return reply::flash(&target, "/", Err("no path given".into()));
    };
    let replace = form.replace.as_deref() == Some("1");
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::add(&cfg, &path, replace))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}

pub async fn load(Form(form): Form<forms::NextForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/");
    let cfg = Config::from_env();
    let outcome = reply::blocking(move || actions::load_library(&cfg))
        .await
        .map(|_| ());
    reply::flash(&target, "/", outcome)
}
