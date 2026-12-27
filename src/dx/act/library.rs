// POST /act/library/rescan - rebuild both indexes: minidlna's, for the TVs and
// phones that stream from it, and MPD's, which Browse and Search read.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use crate::config::Config;
use crate::host::library;
use crate::mpd::queue;

pub async fn rescan(Form(form): Form<forms::NextForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/library");
    let cfg = Config::from_env();
    let for_mpd = cfg.clone();
    let mpd = reply::blocking(move || queue::update_database(&for_mpd)).await;
    let dlna = library::rescan(&cfg).await.map(|_| ());
    reply::flash(&target, "/library", dlna.and(mpd))
}
