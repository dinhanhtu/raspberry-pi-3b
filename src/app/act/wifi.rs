// POST /act/wifi/* — scan, connect, disconnect.
//
// A scan blanks the link the browser is using, so the result is cached and the
// redirect target reads it from `scans::WIFI` instead of scanning again.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::respond;
use crate::host::wifi;
use crate::scans;

#[derive(Debug, Deserialize)]
pub struct NextForm {
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConnectForm {
    #[serde(default)]
    pub ssid: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./scan")]
async fn scan(cx: &Cx, Form(form): Form<NextForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/wifi");
    let networks = wifi::scan().await;
    let found = networks.len();
    scans::WIFI.put(networks);
    Ok(respond::flash_redirect(
        &target,
        if found == 0 {
            Err("no networks found".into())
        } else {
            Ok(())
        },
    ))
}

#[route(POST "./connect")]
async fn connect(cx: &Cx, Form(form): Form<ConnectForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/wifi");
    let ssid = form.ssid.clone().unwrap_or_default().trim().to_string();
    if ssid.is_empty() || ssid.len() > 64 {
        return Ok(respond::flash_redirect(&target, Err("bad SSID".into())));
    }
    let password = form
        .password
        .clone()
        .filter(|password| !password.is_empty());
    let outcome = wifi::connect(&ssid, password.as_deref()).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./disconnect")]
async fn disconnect(cx: &Cx, Form(form): Form<NextForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/wifi");
    let outcome = wifi::disconnect().await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
