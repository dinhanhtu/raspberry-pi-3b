// POST /act/library/rescan - ask minidlna to rebuild its index.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use crate::config::Config;
use crate::host::library;

pub async fn rescan(Form(form): Form<forms::NextForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/library");
    let cfg = Config::from_env();
    let outcome = library::rescan(&cfg).await.map(|_| ());
    reply::flash(&target, "/library", outcome)
}
