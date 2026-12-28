// POST /act/wifi/* - scan, connect, disconnect, forget.
//
// A scan blanks the link the browser is using, so the result is cached and the
// page that follows reads it from `scans::WIFI` instead of scanning again.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use super::rules::wifi as rules;
use crate::host::{wifi, wifi_forget};
use crate::scans;

pub async fn scan(Form(form): Form<forms::NextForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/wifi");
    let networks = wifi::scan().await;
    let found = networks.len();
    scans::WIFI.put(networks);
    let outcome = if found == 0 {
        Err("no networks found".into())
    } else {
        Ok(())
    };
    reply::flash(&target, "/wifi", outcome)
}

pub async fn connect(Form(form): Form<forms::ConnectForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/wifi");
    let (ssid, password) = match rules::connect(form.ssid.as_deref(), form.password.as_deref()) {
        Ok(pair) => pair,
        Err(err) => return reply::flash(&target, "/wifi", Err(err)),
    };
    let outcome = wifi::connect(&ssid, password.as_deref()).await.map(|_| ());
    reply::flash(&target, "/wifi", outcome)
}

pub async fn disconnect(Form(form): Form<forms::NextForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/wifi");
    let outcome = wifi::disconnect().await.map(|_| ());
    reply::flash(&target, "/wifi", outcome)
}

pub async fn forget(Form(form): Form<forms::ConnectForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/wifi");
    let ssid = match rules::connect(form.ssid.as_deref(), None) {
        Ok((ssid, _)) => ssid,
        Err(err) => return reply::flash(&target, "/wifi", Err(err)),
    };
    let outcome = wifi_forget::forget(&ssid).await;
    if outcome.is_ok() {
        // The scan on screen keeps its age but stops calling it saved.
        scans::WIFI.edit(|list| {
            list.iter_mut()
                .filter(|network| network.ssid == ssid)
                .for_each(|network| network.saved = false);
        });
    }
    reply::flash(&target, "/wifi", outcome)
}
