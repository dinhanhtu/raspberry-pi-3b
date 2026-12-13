// The reads a panel asks for. Each one is a `#[server]` function: the browser
// calls it over the same fullstack channel dioxus uses for everything else, the
// Pi runs it against the host layer, and the panel never learns which happened.
//
// Writes are not here: a `POST /act/<panel>/<action>` stays a form post with a
// 303 answer (CT-002), so a page that has not finished hydrating is still
// usable and a Set never navigates the reader away.

#[cfg(feature = "server")]
use crate::config::Config;
#[cfg(feature = "server")]
use crate::host::system;
use crate::model::Snapshot;
use dioxus::prelude::*;

/// Host vitals and the Pi's own clock, in one answer: uptime, load, memory, the
/// data partition, temperature and the throttle word.
#[server]
pub async fn system() -> Result<Snapshot, ServerFnError> {
    let cfg = Config::from_env();
    Ok(system::snapshot(&cfg).await)
}
