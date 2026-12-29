// POST /act/sleep/* and /act/switch/* - the sleep timer and the Wi-Fi switches.
//
// A refusal rides back on the same 303 as every other action, so the app shows
// it in the strip it already has.

use axum::extract::Form;
use axum::response::Response;
use serde::Deserialize;

use super::reply;
use crate::config::Config;
use crate::host::{cozy, sleep_state, switches};

#[derive(Debug, Default, Deserialize)]
pub struct SleepForm {
    #[serde(default)]
    pub minutes: Option<String>,
    /// "1" to switch the Wi-Fi switches off when the timer ends.
    #[serde(default)]
    pub off: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SwitchForm {
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

fn answer(next: Option<&str>, outcome: Result<(), String>) -> Response {
    let target = reply::target(next, "/");
    reply::flash(&target, "/", outcome)
}

pub async fn start(Form(form): Form<SleepForm>) -> Response {
    let minutes = form.minutes.as_deref().unwrap_or("").trim().parse::<u32>();
    let outcome = match minutes {
        Ok(minutes) => sleep_state::start(
            Config::from_env(),
            minutes,
            form.off.as_deref() == Some("1"),
        ),
        Err(_) => Err("a sleep timer is a whole number of minutes".into()),
    };
    answer(form.next.as_deref(), outcome)
}

pub async fn cancel(Form(form): Form<SleepForm>) -> Response {
    sleep_state::cancel();
    answer(form.next.as_deref(), Ok(()))
}

fn list_path() -> std::path::PathBuf {
    Config::from_env().state_dir.join("switches.conf")
}

pub async fn set(Form(form): Form<SwitchForm>) -> Response {
    let outcome = match (
        switches::parse_ip(form.ip.as_deref().unwrap_or("")),
        form.on.as_deref(),
    ) {
        (Ok(ip), Some("1" | "0")) => {
            let on = form.on.as_deref() == Some("1");
            reply::blocking(move || cozy::set_power(cozy::at(ip), on)).await
        }
        (Err(err), _) => Err(err),
        _ => Err("a switch is turned on or off".into()),
    };
    answer(form.next.as_deref(), outcome)
}

pub async fn add(Form(form): Form<SwitchForm>) -> Response {
    let outcome = switches::parse_ip(form.ip.as_deref().unwrap_or(""))
        .and_then(|ip| switches::add(&list_path(), ip, form.name.as_deref().unwrap_or("")));
    answer(form.next.as_deref(), outcome)
}

pub async fn remove(Form(form): Form<SwitchForm>) -> Response {
    let outcome = switches::parse_ip(form.ip.as_deref().unwrap_or(""))
        .and_then(|ip| switches::remove(&list_path(), ip));
    answer(form.next.as_deref(), outcome)
}

/// Finds switches on the Pi's own network and saves the new ones.
pub async fn scan(Form(form): Form<SwitchForm>) -> Response {
    let outcome = reply::blocking(|| -> Result<(), String> {
        let found = cozy::discover();
        if found.is_empty() {
            return Err(
                "no switch answered; the Pi has to be on the same Wi-Fi as the switches".into(),
            );
        }
        let path = list_path();
        let known = switches::load(&path);
        for (ip, _) in found
            .into_iter()
            .filter(|(ip, _)| known.iter().all(|saved| saved.ip != *ip))
        {
            switches::add(&path, ip, &format!("Switch {}", ip.octets()[3]))?;
        }
        Ok(())
    })
    .await;
    answer(form.next.as_deref(), outcome)
}
