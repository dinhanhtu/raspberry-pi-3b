// POST /act/system/reboot - restart the Pi.
//
// A reboot drops the dashboard and the music for about a minute, so the route
// acts only on `confirm=yes`. The page sends that on its second tap; a form
// that has not hydrated cannot, and so cannot reboot the Pi by one stray tap.

use axum::extract::Form;
use axum::response::Response;
use serde::Deserialize;

use super::reply;
use crate::format::encode_component;
use crate::host::power;

#[derive(Debug, Default, Deserialize)]
pub struct RebootForm {
    #[serde(default)]
    pub confirm: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
}

fn confirmed(value: Option<&str>) -> Result<(), String> {
    if value == Some("yes") {
        Ok(())
    } else {
        Err("Not rebooted: tap Reboot twice once the page has loaded".into())
    }
}

/// `next` with the message appended the way `?ok=` is read back.
fn said(next: &str, message: &str) -> String {
    let separator = if next.contains('?') { '&' } else { '?' };
    format!("{next}{separator}ok={}", encode_component(message))
}

pub async fn reboot(Form(form): Form<RebootForm>) -> Response {
    let target = reply::target(form.next.as_deref(), "/system");
    let outcome = match confirmed(form.confirm.as_deref()) {
        Ok(()) => power::reboot().await,
        Err(err) => Err(err),
    };
    match outcome {
        Ok(()) => reply::redirect(&said(
            &target,
            "Rebooting: the dashboard is back in about a minute",
        )),
        Err(err) => reply::flash(&target, "/system", Err(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_explicit_yes_confirms() {
        assert!(confirmed(Some("yes")).is_ok());
        for value in [None, Some(""), Some("no"), Some("1"), Some("YES")] {
            assert!(confirmed(value).is_err(), "{value:?}");
        }
    }

    #[test]
    fn the_message_rides_the_destination_query() {
        assert_eq!(said("/system", "a b"), "/system?ok=a%20b");
        assert_eq!(said("/system?x=1", "a"), "/system?x=1&ok=a");
    }
}
