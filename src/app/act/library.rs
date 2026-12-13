// POST /act/library/rescan — ask minidlna to rebuild its index.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::{cfg, respond};
use crate::host::library;

#[derive(Debug, Deserialize)]
pub struct NextForm {
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./rescan")]
async fn rescan(cx: &Cx, Form(form): Form<NextForm>) -> Result<Response> {
    let target = respond::target(&form.next, "/library");
    let cfg = cfg(cx);
    let outcome = library::rescan(&cfg).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
