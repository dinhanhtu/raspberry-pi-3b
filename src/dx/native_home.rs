// JSON reads for the native remote's sleep timer and Wi-Fi switches, in the
// same `Read<T>` envelope as `native`. They are not panels of the web page, so
// they read the host directly instead of going through a server function.

use axum::Json;
use axum::Router;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Serialize;

use super::read::Read;
use crate::config::Config;
use crate::host::{cozy, sleep_state, switches};

pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/native/sleep", get(sleep))
        .route("/native/switches", get(list))
}

fn answer<T: Serialize>(value: T) -> Response {
    let mut response = Json(Read::ok(value)).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn sleep() -> Response {
    answer(sleep_state::status())
}

#[derive(Debug, PartialEq, Serialize)]
struct Row {
    ip: String,
    name: String,
    /// None when the switch did not answer: unplugged, or not on this network.
    on: Option<bool>,
}

/// Every saved switch with its state, asked at once so one dead switch costs one timeout, not two.
fn rows(saved: Vec<switches::Saved>) -> Vec<Row> {
    std::thread::scope(|scope| {
        let asking: Vec<_> = saved
            .iter()
            .map(|one| scope.spawn(|| cozy::power(cozy::at(one.ip)).ok()))
            .collect();
        saved
            .iter()
            .zip(asking)
            .map(|(one, asked)| Row {
                ip: one.ip.to_string(),
                name: one.name.clone(),
                on: asked.join().ok().flatten(),
            })
            .collect()
    })
}

async fn list() -> Response {
    let path = Config::from_env().state_dir.join("switches.conf");
    let rows = tokio::task::spawn_blocking(move || rows(switches::load(&path)))
        .await
        .unwrap_or_default();
    answer(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn a_switch_that_does_not_answer_is_listed_with_no_state() {
        // Nothing listens on port 5555 of loopback; connection is refused at once.
        let saved = vec![switches::Saved {
            ip: Ipv4Addr::LOCALHOST,
            name: "Lamp".into(),
        }];
        assert_eq!(
            rows(saved),
            vec![Row {
                ip: "127.0.0.1".into(),
                name: "Lamp".into(),
                on: None
            }]
        );
    }
}
