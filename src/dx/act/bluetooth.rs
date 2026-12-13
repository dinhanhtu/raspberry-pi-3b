// POST /act/bluetooth/* - power, scan and the per-device actions.

use axum::extract::Form;
use axum::response::Response;

use super::forms;
use super::reply;
use super::rules::bluetooth as rules;
use crate::host::{audio, bluetooth};

pub async fn volume(Form(form): Form<forms::SpeakerForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/bluetooth");
    let (control, level) = match rules::speaker(form.control.as_deref(), form.level) {
        Ok(pair) => pair,
        Err(err) => return reply::flash(&target, "/bluetooth", Err(err)),
    };
    let outcome = audio::set_bt_level(control, level).await;
    reply::flash(&target, "/bluetooth", outcome)
}

pub async fn power(Form(form): Form<forms::PowerForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/bluetooth");
    let on = form.on.as_deref() == Some("1");
    let outcome = bluetooth::power(on).await.map(|_| ());
    reply::flash(&target, "/bluetooth", outcome)
}

pub async fn scan(Form(form): Form<forms::ScanForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/bluetooth");
    bluetooth::scan(rules::scan(form.seconds)).await;
    reply::flash(&target, "/bluetooth", Ok(()))
}

pub async fn action(Form(form): Form<forms::BtActionForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/bluetooth");
    let (name, mac) = match rules::action(form.action.as_deref(), form.mac.as_deref()) {
        Ok(pair) => pair,
        Err(err) => return reply::flash(&target, "/bluetooth", Err(err)),
    };
    let outcome = bluetooth::action(name, &mac).await.map(|_| ());
    reply::flash(&target, "/bluetooth", outcome)
}
