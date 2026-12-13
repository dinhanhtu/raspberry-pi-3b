// POST /act/bluetooth/* — power, scan and the per-device actions.

use serde::Deserialize;
use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::{content::Form, response::Response, route};

use super::super::respond;
use crate::host::audio;
use crate::host::bluetooth;

#[derive(Debug, Deserialize)]
pub struct PowerForm {
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ScanForm {
    #[serde(default)]
    pub seconds: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VolumeForm {
    #[serde(default)]
    pub control: Option<String>,
    #[serde(default)]
    pub level: Option<i64>,
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./volume")]
async fn volume(cx: &Cx, Form(form): Form<VolumeForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/bluetooth");
    let (Some(control), Some(level)) = (form.control.as_deref(), form.level) else {
        return Ok(respond::flash_redirect(
            &target,
            Err("no speaker or level sent".into()),
        ));
    };
    let outcome = audio::set_bt_level(control, level).await;
    Ok(respond::flash_redirect(&target, outcome))
}

#[derive(Debug, Deserialize)]
pub struct ActionForm {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[route(POST "./power")]
async fn power(cx: &Cx, Form(form): Form<PowerForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/bluetooth");
    let on = form.on.as_deref() == Some("1");
    let outcome = bluetooth::power(on).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}

#[route(POST "./scan")]
async fn scan(cx: &Cx, Form(form): Form<ScanForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/bluetooth");
    // BlueZ keeps what it found, so the page that follows reads the devices
    // back through `status`; nothing needs to be carried between requests.
    let seconds = form.seconds.unwrap_or(10).clamp(3, 30);
    bluetooth::scan(seconds).await;
    Ok(respond::flash_redirect(&target, Ok(())))
}

#[route(POST "./action")]
async fn action(cx: &Cx, Form(form): Form<ActionForm>) -> Result<Response> {
    let _ = cx;
    let target = respond::target(&form.next, "/bluetooth");
    let Some(name) = form
        .action
        .clone()
        .filter(|name| bluetooth::ACTIONS.contains(&name.as_str()))
    else {
        return Ok(respond::flash_redirect(
            &target,
            Err("unknown bluetooth action".into()),
        ));
    };
    let mac = match bluetooth::check_mac(form.mac.as_deref().unwrap_or_default()) {
        Ok(mac) => mac,
        Err(err) => return Ok(respond::flash_redirect(&target, Err(err))),
    };
    let outcome = bluetooth::action(&name, &mac).await.map(|_| ());
    Ok(respond::flash_redirect(&target, outcome))
}
