// The parity gate for the port, driven in process: the router the Pi serves,
// asked the questions a browser asks, with no socket, no browser and no Pi.
//
// What it checks is what the fixtures under `specs/003-dioxus-port/parity/`
// recorded from the topcoat build: the page each path is, the headings that page
// owes, the action paths and the answer an action gives. The fixtures are read,
// never restated, so a test can only claim a heading the fixture already says
// that page has.
//
// Every action path is checked as a route (registered, post-only). The answer
// itself is driven only for the routes whose rule refuses an empty body before
// the host layer is reached: a route that acts on a missing field - a mute that
// defaults to unmuted, a rescan, a capture - would otherwise do it on the
// machine running `cargo test`.

use std::collections::BTreeSet;
use std::sync::Once;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use dioxus::server::{DioxusRouterExt, ServeConfig};
use http_body_util::BodyExt;
use tower::ServiceExt;

use crate::config::Config;
use crate::dx::{App, assets, bundle, plumbing};

/// One fixture, read at the path a developer's checkout has it.
fn fixture(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/specs/003-dioxus-port/parity/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"));
    serde_json::from_str(&text).unwrap_or_else(|err| panic!("{path}: {err}"))
}

fn strings(value: &serde_json::Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The Pi as the LAN sees it: nothing published, so nothing asks for
/// credentials.
fn lan() -> Config {
    Config {
        auth: None,
        public_host: None,
        ..Config::from_env()
    }
}

/// The Pi as the tunnel sees it: one hostname, one password.
fn published() -> Config {
    Config {
        auth: Some("travis:secret".to_string()),
        public_host: Some("pi.example.sg".to_string()),
        ..Config::from_env()
    }
}

/// The router `entry::serve` serves, minus the listener. The document dioxus
/// wraps the tree in is embedded, so it is written out once and pointed at -
/// the same step the binary does before its runtime exists.
fn app(cfg: &Config) -> Router {
    static INDEX: Once = Once::new();
    INDEX.call_once(|| {
        let public = assets::install_index();
        unsafe {
            std::env::set_var("DIOXUS_PUBLIC_PATH", public);
        }
    });
    let app = plumbing::routes().serve_dioxus_application(ServeConfig::new(), App);
    plumbing::guard(app, cfg)
}

/// What one request came back with.
struct Answer {
    status: StatusCode,
    content_type: String,
    location: Option<String>,
    body: String,
}

impl Answer {
    /// A body that is a document, not an action's answer.
    fn is_a_page(&self) -> bool {
        let head = self.body.get(..64).unwrap_or(&self.body).to_lowercase();
        head.contains("<!doctype") || head.contains("<html")
    }
}

async fn send(request: Request<Body>) -> Answer {
    let app = app(&lan());
    let response = app.oneshot(request).await.expect("the router answered");
    let status = response.status();
    let head = |name: header::HeaderName| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string()
    };
    let content_type = head(header::CONTENT_TYPE);
    let location = response
        .headers()
        .get(header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = response
        .into_body()
        .collect()
        .await
        .expect("the body")
        .to_bytes();
    Answer {
        status,
        content_type,
        location,
        body: String::from_utf8_lossy(&body).to_string(),
    }
}

async fn get(path: &str) -> Answer {
    send(
        Request::builder()
            .uri(path)
            .body(Body::empty())
            .expect("request"),
    )
    .await
}

async fn post(path: &str, body: &str, content_type: &str) -> Answer {
    send(
        Request::builder()
            .method("POST")
            .uri(path)
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body.to_string()))
            .expect("request"),
    )
    .await
}

/// A request the gate sees, on the host it names.
async fn gated(cfg: &Config, path: &str, host: &str, auth: Option<&str>) -> Answer {
    let app = app(cfg);
    let mut request = Request::builder().uri(path).header(header::HOST, host);
    if let Some(auth) = auth {
        request = request.header(header::AUTHORIZATION, auth);
    }
    let request = request.body(Body::empty()).expect("request");
    let response = app.oneshot(request).await.expect("the router answered");
    let status = response.status();
    let www_authenticate = response
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("the body")
        .to_bytes();
    Answer {
        status,
        content_type: www_authenticate,
        location: None,
        body: String::from_utf8_lossy(&body).to_string(),
    }
}

const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

/// The headings each page answers today: one entry per panel that has landed on
/// that page. Every heading named here must be one the fixture says the page
/// owes, and must be in the page a reader gets - so a panel that silently
/// disappears from a page fails here, and a page cannot claim a heading the
/// topcoat build never had.
const HAS: [(&str, &[&str]); 7] = [
    (
        "/",
        &[
            "Now playing",
            "Queue",
            "Card output",
            "Queue from the library",
        ],
    ),
    ("/system", &["System", "Card output"]),
    ("/library", &["Library"]),
    ("/browse", &["Browse"]),
    ("/bluetooth", &["Bluetooth"]),
    ("/wifi", &["Wi-Fi"]),
    ("/calibrate", &["Align the delays"]),
];

/// The action routes whose body is data the page draws rather than a place to
/// go, and the two that were added after the fixture was captured.
const JSON_ANSWERS: [&str; 7] = [
    "/act/calibrate/apply",
    "/act/calibrate/begin",
    "/act/calibrate/chirps/start",
    "/act/calibrate/chirps/stop",
    "/act/calibrate/measure",
    "/act/calibrate/play",
    "/act/calibrate/solo",
];

/// The restart card, which the topcoat build never had: one form, answered by a
/// route that reboots only on a confirmed post.
const RESTART_FORM: &str = "/act/system/reboot";

/// The queue tools, which the topcoat build never had: clear, remove one song,
/// the play modes and the saved queues. Only the player page posts them.
const QUEUE_FORMS: [&str; 6] = [
    "/act/queue/clear",
    "/act/queue/forget",
    "/act/queue/mode",
    "/act/queue/remove",
    "/act/queue/restore",
    "/act/queue/save",
];

/// The routes whose rule refuses a body with nothing in it, so posting one is
/// an answer and no action: every field they read is required.
const REFUSES_EMPTY: [&str; 23] = [
    "/act/audio/boost",
    "/act/audio/card",
    "/act/audio/delay",
    "/act/audio/level",
    "/act/audio/output",
    "/act/audio/profile",
    "/act/audio/fx",
    "/act/audio/sink",
    "/act/audio/trim",
    "/act/audio/volume",
    "/act/bluetooth/action",
    "/act/bluetooth/volume",
    "/act/player/add",
    "/act/player/command",
    "/act/player/play",
    "/act/player/seek",
    "/act/player/volume",
    "/act/queue/forget",
    "/act/queue/mode",
    "/act/queue/remove",
    "/act/queue/restore",
    "/act/queue/save",
    RESTART_FORM,
];

/// The text of every `h1` and `h2` on a rendered page, comments removed.
///
/// A page's own title has to be a heading on the page: the nav says every
/// page's name on every page, so searching the body for the word would pass a
/// page that never rendered its own title.
fn headings(body: &str) -> Vec<String> {
    let mut rest = body.to_string();
    while let Some(start) = rest.find("<!--") {
        let Some(end) = rest[start..].find("-->") else {
            break;
        };
        rest.replace_range(start..start + end + 3, "");
    }
    let mut found = Vec::new();
    for (open, close) in [("<h1", "</h1>"), ("<h2", "</h2>")] {
        let mut from = 0;
        while let Some(at) = rest[from..].find(open) {
            let at = from + at;
            let Some(head) = rest[at..].find('>') else {
                break;
            };
            let text_start = at + head + 1;
            let Some(end) = rest[text_start..].find(close) else {
                break;
            };
            let text: String = rest[text_start..text_start + end]
                .split('<')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            found.push(text);
            from = text_start + end;
        }
    }
    found
}

/// The path a fixture was captured from.
fn page_of(name: &str) -> (String, Vec<String>) {
    let value = fixture(name);
    let page = value["page"].as_str().expect("the page").to_string();
    (page, strings(&value, "headings"))
}

#[tokio::test(flavor = "multi_thread")]
async fn every_page_answers_its_own_headings() {
    for (page, wanted) in HAS {
        let name = match page {
            "/" => "root",
            other => &other[1..],
        };
        let (recorded, owes) = page_of(name);
        assert_eq!(recorded, page, "{name}.json records a different path");
        for heading in wanted {
            assert!(
                owes.iter().any(|owed| owed == heading),
                "{page} claims '{heading}', which the fixture does not owe it: {owes:?}"
            );
        }
        let answer = get(page).await;
        assert_eq!(answer.status, StatusCode::OK, "{page} did not render");
        assert!(
            answer.content_type.contains("text/html"),
            "{page} answered {}",
            answer.content_type
        );
        assert!(answer.is_a_page(), "{page} is not a document");
        let found = headings(&answer.body);
        for heading in wanted {
            assert!(
                found.iter().any(|one| one == heading),
                "{page} heads with {found:?}, not '{heading}'"
            );
        }
    }
}

/// The player's forms and fields, as the fixture for `/` records them. The
/// audio panel's forms are not listed here: its rows are the host's (a machine
/// with no Bluetooth speaker has none), so it is gated by
/// `the_audio_panel_posts_the_forms_the_capture_recorded`, which renders the
/// panel against a read that has one of every row.
const PLAYER_FORMS: [&str; 5] = [
    "/act/player/add",
    "/act/player/command",
    "/act/player/load",
    "/act/player/seek",
    "/act/player/volume",
];
const PLAYER_FIELDS: [&str; 6] = ["command", "level", "next", "path", "replace", "seconds"];
const SHELL_LINKS: [&str; 6] = ["/", "/library", "/browse", "/bluetooth", "/wifi", "/system"];

/// The Bluetooth page's own forms, as its fixture records them. The per-speaker
/// level and the per-device actions are not listed: both are rows the host
/// decides on (a machine with no bluez has neither), and the render gate below
/// holds those to the same capture against a read that has one of every row.
const BLUETOOTH_FORMS: [&str; 2] = ["/act/bluetooth/power", "/act/bluetooth/scan"];
const BLUETOOTH_FIELDS: [&str; 3] = ["next", "on", "seconds"];

/// What the capture's Bluetooth page posted that now lives in the audio panel:
/// a speaker's level sits beside that speaker's delay, and the Bluetooth page
/// only manages connections. The capture's two gates below honour the move in
/// both directions, so the form is neither lost nor left in two places.
const SPEAKER_LEVEL_FORM: &str = "/act/bluetooth/volume";
const SPEAKER_LEVEL_FIELDS: [&str; 2] = ["control", "level"];

/// What the audio panel gained after the capture: the sound profile and each
/// output's bass, mid and treble. The capture cannot hold them, so the gate lists
/// them and the panel is held to posting exactly these beyond the capture.
const TONE_FORMS: [&str; 4] = [
    "/act/audio/profile",
    "/act/audio/fx",
    "/act/audio/trim",
    "/act/audio/boost",
];
const TONE_FIELDS: [&str; 7] = [
    "profile", "effect", "choice", "output", "bass", "mid", "treble",
];

/// The Wi-Fi page's own controls. Only the scan is listed: the disconnect form
/// is drawn when the host is connected, and the join form when a scan has
/// listed a network, so both are gated by the render test below instead.
const WIFI_FORMS: [&str; 1] = ["/act/wifi/scan"];
const WIFI_FIELDS: [&str; 2] = ["next", "scan"];

/// The per-network form, which the capture's page never drew: the Pi it was
/// taken from had scanned nothing yet, so its networks card is the empty state.
/// The action is held to the panel that draws it, not to the capture.
const WIFI_ROW_FORMS: [&str; 2] = ["/act/wifi/connect", "/act/wifi/forget"];
const WIFI_ROW_FIELDS: [&str; 2] = ["ssid", "password"];

#[tokio::test(flavor = "multi_thread")]
async fn the_player_page_is_the_page_the_fixture_recorded() {
    let value = fixture("root");
    assert_eq!(value["page"], "/", "root.json records a different path");

    let forms: Vec<String> = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fields: Vec<String> = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();

    let answer = get("/").await;
    assert_eq!(answer.status, StatusCode::OK);
    let body = &answer.body;

    assert!(
        body.contains("<title>pi-dash</title>"),
        "/ is not titled the way the fixture recorded it"
    );
    assert_eq!(
        value["manifest"],
        serde_json::json!(true),
        "the capture was an installable page"
    );
    assert!(
        body.contains(r#"rel="manifest""#),
        "/ stopped advertising the manifest"
    );
    assert_eq!(
        value["has_insecure_warning"],
        serde_json::json!(false),
        "the capture carried no insecure-origin warning"
    );
    assert!(
        !body.contains("insecure"),
        "/ warns the reader about its origin, which the capture never did"
    );

    // Every control posts where the capture says it posts, carrying the field
    // names it carried - and the list can only name what the capture has.
    for action in PLAYER_FORMS {
        assert!(
            forms.iter().any(|recorded| recorded == action),
            "the port posts {action}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "/ has no form posting to {action}"
        );
    }
    for field in PLAYER_FIELDS {
        assert!(
            fields.iter().any(|recorded| recorded == field),
            "the port reads {field}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "/ sends no {field} field"
        );
    }
    for id in strings(&value, "ids") {
        assert!(body.contains(&format!(r#"id="{id}""#)), "/ has no #{id}");
    }
    // The shell's own links, then the audio panel's: the capture's seventh link
    // is the "measure these delays with the phone" anchor, and it is on the page
    // because that panel is.
    let recorded_links = strings(&value, "nav_links");
    for href in SHELL_LINKS {
        assert!(
            recorded_links.iter().any(|recorded| recorded == href),
            "the shell links {href}, which the capture did not have"
        );
        assert!(
            body.contains(&format!(r#"href="{href}""#)),
            "the nav lost {href}"
        );
    }
    assert!(
        recorded_links
            .iter()
            .any(|recorded| recorded == "/calibrate"),
        "the capture never carried the measure link"
    );
    assert!(
        body.contains(r#"href="/calibrate""#),
        "/ lost the audio panel's measure link"
    );

    // The fragments the topcoat pages polled are not pages. The port reads live
    // data through server functions, and a stale tab asking for a fragment has
    // to be told it is gone rather than be handed the notice in place of the
    // panel it expected.
    let fragments = value["live_fragments"].as_object().expect("the fragments");
    assert!(!fragments.is_empty(), "the capture polled no fragments");
    for path in fragments.keys() {
        let answer = get(path).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "GET {path}");
        assert!(!answer.is_a_page(), "GET {path} rendered a page");
    }
}

/// The five pages of the second phase, each held to its own capture: the page
/// answers, and every fragment the topcoat build polled for it is gone. The
/// root test above covers the player's fragments; these are the others, and a
/// fixture that records none for a page that polled one would hide a missing
/// 404, so the set of fragments is pinned to the paths the topcoat panels used.
#[tokio::test(flavor = "multi_thread")]
async fn the_fragments_the_phase_two_pages_polled_answer_404() {
    let polled = [
        ("bluetooth", vec!["/frag/bluetooth?next=%2Fbluetooth"]),
        ("wifi", vec!["/frag/wifi?next=%2Fwifi"]),
        (
            "system",
            vec![
                "/frag/audio/frames",
                "/frag/audio?next=%2Fsystem",
                "/frag/system?next=%2Fsystem",
            ],
        ),
        ("library", vec!["/frag/library?next=%2Flibrary"]),
        ("browse", vec![]),
    ];
    for (name, expected) in polled {
        let value = fixture(name);
        let page = value["page"].as_str().expect("the page");
        assert_eq!(page, format!("/{name}"), "{name}.json records another path");
        let recorded: BTreeSet<String> = value["live_fragments"]
            .as_object()
            .map(|map| map.keys().cloned().collect())
            .unwrap_or_default();
        let expected: BTreeSet<String> = expected.into_iter().map(String::from).collect();
        assert_eq!(recorded, expected, "{name}.json polled other fragments");

        let answer = get(page).await;
        assert_eq!(answer.status, StatusCode::OK, "GET {page}");
        for path in &recorded {
            let answer = get(path).await;
            assert_eq!(answer.status, StatusCode::NOT_FOUND, "GET {path}");
            assert!(!answer.is_a_page(), "GET {path} rendered a page");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bluetooth_page_is_the_page_the_fixture_recorded() {
    let value = fixture("bluetooth");
    let forms: Vec<String> = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fields: Vec<String> = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();

    let answer = get("/bluetooth").await;
    assert_eq!(answer.status, StatusCode::OK);
    let body = &answer.body;
    assert!(
        body.contains("<title>pi-dash</title>"),
        "/bluetooth is not titled the way the fixture recorded it"
    );

    // The controls that do not depend on a device: the adapter's power and the
    // scan. The rest are rows, gated below against a read that has them.
    for action in BLUETOOTH_FORMS {
        assert!(
            forms.iter().any(|recorded| recorded == action),
            "the port posts {action}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "/bluetooth has no form posting to {action}"
        );
    }
    for field in BLUETOOTH_FIELDS {
        assert!(
            fields.iter().any(|recorded| recorded == field),
            "the port reads {field}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "/bluetooth sends no {field} field"
        );
    }
}

/// The Bluetooth panel, form for form, against the page the capture recorded.
/// It is rendered with one of every row - a machine with no bluez has no
/// speaker level and no device to act on - and checked both ways: every field
/// the capture's page has is in the panel, and the panel posts to nothing the
/// capture never posted.
#[test]
fn the_bluetooth_panel_posts_the_forms_the_capture_recorded() {
    let value = fixture("bluetooth");
    let forms = value["forms"].as_array().expect("the forms");
    let actions: BTreeSet<String> = forms
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .filter(|action| action != SPEAKER_LEVEL_FORM)
        .collect();
    let fields: BTreeSet<String> = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .filter(|field| !SPEAKER_LEVEL_FIELDS.contains(&field.as_str()))
        .collect();
    assert!(!actions.is_empty(), "the capture's page had no forms");

    let body = crate::dx::panel::bluetooth::rendered_panel();
    assert!(
        !body.contains(SPEAKER_LEVEL_FORM),
        "the Bluetooth page still carries a speaker level; it belongs to the audio panel"
    );

    for action in &actions {
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "the Bluetooth panel posts nothing to {action}"
        );
    }
    for field in &fields {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the Bluetooth panel sends no {field} field"
        );
    }
    for action in posted(&body) {
        assert!(
            actions.contains(&action),
            "the Bluetooth panel posts to {action}, which the capture never did"
        );
    }
    for heading in strings(&value, "headings") {
        assert!(
            headings(&body).iter().any(|found| found == &heading),
            "the Bluetooth panel heads with {:?}, not '{heading}'",
            headings(&body)
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_wifi_page_is_the_page_the_fixture_recorded() {
    let value = fixture("wifi");
    let forms: Vec<String> = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fields: Vec<String> = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();

    let answer = get("/wifi").await;
    assert_eq!(answer.status, StatusCode::OK);
    let body = &answer.body;
    assert!(
        body.contains("<title>pi-dash</title>"),
        "/wifi is not titled the way the fixture recorded it"
    );

    for action in WIFI_FORMS {
        assert!(
            forms.iter().any(|recorded| recorded == action),
            "the port posts {action}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "/wifi has no form posting to {action}"
        );
    }
    for field in WIFI_FIELDS {
        assert!(
            fields.iter().any(|recorded| recorded == field),
            "the port reads {field}, which the fixture never recorded"
        );
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "/wifi sends no {field} field"
        );
    }
}

/// The Wi-Fi panels, form for form, against the page the capture recorded. It
/// is rendered with one of every row - a connected link and the three states a
/// network can be in - because the capture's page drew the empty networks card.
#[test]
fn the_wifi_panels_post_the_forms_the_capture_recorded() {
    let value = fixture("wifi");
    let actions: BTreeSet<String> = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fields: BTreeSet<String> = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();
    assert!(!actions.is_empty(), "the capture's page had no forms");

    let body = crate::dx::panel::wifi::rendered_panel();

    for action in &actions {
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "the Wi-Fi panels post nothing to {action}"
        );
    }
    for field in &fields {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the Wi-Fi panels send no {field} field"
        );
    }
    for action in WIFI_ROW_FORMS {
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "the Wi-Fi panels post nothing to {action}"
        );
    }
    for field in WIFI_ROW_FIELDS {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the Wi-Fi panels send no {field} field"
        );
    }
    for action in posted(&body) {
        assert!(
            actions.contains(&action) || WIFI_ROW_FORMS.contains(&action.as_str()),
            "the Wi-Fi panels post to {action}, which the capture never did"
        );
    }
    for heading in strings(&value, "headings") {
        assert!(
            headings(&body).iter().any(|found| found == &heading),
            "the Wi-Fi panels head with {:?}, not '{heading}'",
            headings(&body)
        );
    }
}

/// `/system`: the capture's page has no form of its own beyond the audio card,
/// and the vitals fragment it polled has none at all, so the only form added
/// to it is the restart card's, and the vitals themselves stay form-free.
#[tokio::test(flavor = "multi_thread")]
async fn the_system_page_is_the_page_the_fixture_recorded() {
    let value = fixture("system");
    let recorded: BTreeSet<String> = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fragment = &value["live_fragments"]["/frag/system?next=%2Fsystem"];
    assert!(
        fragment["forms"].as_array().is_some_and(Vec::is_empty),
        "the capture's vitals had a form, and the port has none"
    );

    let answer = get("/system").await;
    assert_eq!(answer.status, StatusCode::OK);
    assert!(
        answer.body.contains("<title>pi-dash</title>"),
        "/system is not titled the way the fixture recorded it"
    );
    for action in posted(&answer.body) {
        assert!(
            recorded.contains(&action)
                || TONE_FORMS.contains(&action.as_str())
                || action == RESTART_FORM,
            "/system posts to {action}, which the capture never did"
        );
    }
    let found = headings(&answer.body);
    for heading in strings(&value, "headings") {
        assert!(
            found.iter().any(|one| one == &heading),
            "/system heads with {found:?}, not '{heading}'"
        );
    }
}

/// The vitals card, stat for stat. Rendered against a read with a throttle word
/// and a warm CPU: the capture's page was a healthy machine, and a branch the
/// capture never took is one the port could drop without this test knowing.
#[test]
fn the_vitals_card_is_the_card_the_capture_recorded() {
    let value = fixture("system");
    let fragment = &value["live_fragments"]["/frag/system?next=%2Fsystem"];
    let body = crate::dx::panel::system::rendered_panel();

    assert!(posted(&body).is_empty(), "the vitals card posts nothing");
    for heading in strings(fragment, "headings") {
        assert!(
            headings(&body).iter().any(|found| found == &heading),
            "the vitals card heads with {:?}, not '{heading}'",
            headings(&body)
        );
    }
    for label in ["Temperature", "Load", "Uptime", "Memory", "Disk", "Address"] {
        assert!(
            body.contains(&format!(r#"<div class="k">{label}</div>"#)),
            "the vitals card has no {label} stat"
        );
    }
    for sentence in [
        "Under-voltage right now",
        "CPU frequency is capped right now.",
        "CPU is throttle-capped right now.",
        "Has brown-out history since boot.",
        "Has throttled since boot.",
    ] {
        assert!(
            body.contains(sentence),
            "the throttle banner lost: {sentence}"
        );
    }
    assert!(body.contains("72.5 °C"), "the temperature is not shown");
    assert!(
        !body.contains(r#"<div class="h"></div>"#),
        "a stat with no hint draws an empty hint line"
    );
    assert_eq!(
        body.matches(r#"class="bar"#).count(),
        2,
        "memory and disk meters"
    );
    assert!(body.contains("Raspberry Pi 3 Model B · 6.12 · pi"));
}

/// The forms and field names a fixture's page recorded.
fn recorded(value: &serde_json::Value) -> (BTreeSet<String>, BTreeSet<String>) {
    let forms = value["forms"]
        .as_array()
        .expect("the forms")
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    let fields = value["fields"]
        .as_array()
        .expect("the fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();
    (forms, fields)
}

/// Both directions for a rendered panel: every control the capture recorded is
/// on it, it posts to nothing the capture never did, and every heading holds.
fn assert_panel_matches(what: &str, body: &str, value: &serde_json::Value) {
    let (actions, fields) = recorded(value);
    assert!(!actions.is_empty(), "the capture's {what} had no forms");
    for action in &actions {
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "the {what} posts nothing to {action}"
        );
    }
    for field in &fields {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the {what} sends no {field} field"
        );
    }
    for action in posted(body) {
        assert!(
            actions.contains(&action),
            "the {what} posts to {action}, which the capture never did"
        );
    }
    for heading in strings(value, "headings") {
        assert!(
            headings(body).iter().any(|found| found == &heading),
            "the {what} heads with {:?}, not '{heading}'",
            headings(body)
        );
    }
}

/// `/library`: the rescan form is always on the page, the folder chips are the
/// host's own.
#[tokio::test(flavor = "multi_thread")]
async fn the_library_page_is_the_page_the_fixture_recorded() {
    let value = fixture("library");
    let (actions, fields) = recorded(&value);
    let answer = get("/library").await;
    assert_eq!(answer.status, StatusCode::OK);
    assert!(
        answer.body.contains("<title>pi-dash</title>"),
        "/library is not titled the way the fixture recorded it"
    );
    for action in posted(&answer.body) {
        assert!(
            actions.contains(&action),
            "/library posts to {action}, which the capture never did"
        );
    }
    assert!(answer.body.contains(r#"action="/act/library/rescan""#));
    assert!(fields.contains("next") && answer.body.contains(r#"name="next""#));
    let found = headings(&answer.body);
    for heading in strings(&value, "headings") {
        assert!(
            found.iter().any(|one| one == &heading),
            "/library heads with {found:?}, not '{heading}'"
        );
    }
}

/// The library card against the fragment the capture polled it as, rendered
/// with a fallback index, a service down and folders whose names need escaping:
/// the capture's machine had one index and every service up.
#[test]
fn the_library_card_is_the_card_the_capture_recorded() {
    let value = fixture("library");
    let fragment = &value["live_fragments"]["/frag/library?next=%2Flibrary"];
    let body = crate::dx::panel::library::rendered_panel();
    assert_panel_matches("library card", &body, fragment);
    assert!(
        body.contains(r#"href="/browse?path=Rock%20%26%20Roll""#),
        "a folder chip does not open its level the way the capture's did"
    );
    assert!(body.contains(r#"href="/browse""#), "no link to the browser");
}

/// `/browse`: with no MPD behind the test, the level is the fallback listing
/// and carries no form, so a control the capture never had cannot appear.
#[tokio::test(flavor = "multi_thread")]
async fn the_browse_page_is_the_page_the_fixture_recorded() {
    let value = fixture("browse");
    let (actions, _) = recorded(&value);
    for page in ["/browse", "/browse?path=Rock%20%26%20Roll"] {
        let answer = get(page).await;
        assert_eq!(answer.status, StatusCode::OK, "{page} did not render");
        assert!(answer.body.contains("<title>pi-dash</title>"));
        for action in posted(&answer.body) {
            assert!(
                actions.contains(&action),
                "{page} posts to {action}, which the capture never did"
            );
        }
        let found = headings(&answer.body);
        for heading in strings(&value, "headings") {
            assert!(
                found.iter().any(|one| one == &heading),
                "{page} heads with {found:?}, not '{heading}'"
            );
        }
    }
}

/// A level with a folder open, against the page the capture recorded: the
/// capture was the root, so the controls a folder adds (queue this folder, play
/// now) are held to the same action and fields, not to its button texts.
#[test]
fn the_browse_level_posts_the_forms_the_capture_recorded() {
    let value = fixture("browse");
    let body = crate::dx::panel::browse::rendered_panel();
    assert_panel_matches("browse level", &body, &value);
    for button in strings(&value, "buttons") {
        assert!(body.contains(&format!(">{button}</button>")), "no {button}");
    }
    for label in ["Queue this folder", "Play now", "↑ Up"] {
        assert!(body.contains(label), "the level has no {label}");
    }
    // The next page of the walk is a link, with the reader's place carried by
    // the same escaping the capture's links use.
    assert!(body.contains(r#"href="/browse?path=Rock%20%26%20Roll%2FOld%2FLive""#));
    assert!(body.contains(r#"href="/browse?path=Rock%20%26%20Roll""#));
}

/// The measurement card, control for control, against the page the capture
/// recorded: its one form, every id the script wrote into, the buttons, and the
/// chirp file link. A Pi with nothing switched on has none of the controls.
#[test]
fn the_calibrate_card_is_the_page_the_capture_recorded() {
    let value = fixture("calibrate");
    let body = crate::dx::panel::calibrate::rendered_panel();
    assert_panel_matches("calibrate card", &body, &value);
    for id in strings(&value, "ids") {
        assert!(
            body.contains(&format!(r#"id="{id}""#)),
            "the calibrate card has no #{id}"
        );
    }
    for button in strings(&value, "buttons") {
        assert!(
            body.contains(&format!(">{button}</button>")),
            "the calibrate card has no '{button}' button"
        );
    }
    assert!(body.contains(r#"href="/act/calibrate/chirps.wav""#));
    assert!(body.contains(r#"data-cal-play="HOCO""#));
    assert!(body.contains(r#"data-cal-file="HOCO""#));
    // Nothing has been measured, and Apply has nothing to write.
    assert!(body.contains("nothing measured yet"));
    let apply = body
        .split("<button")
        .find(|button| button.contains(r#"id="cal-apply""#))
        .expect("the Apply button");
    assert!(apply.split('>').next().unwrap().contains("disabled"));

    let empty = crate::dx::panel::calibrate::rendered_without_speakers();
    assert!(empty.contains("No speaker is switched on"));
    assert!(empty.contains(r#"href="/system""#));
    assert!(posted(&empty).is_empty(), "no speaker, no cancel form");
    assert!(!empty.contains(r#"id="cal-go""#));
}

/// Every `action="…"` a piece of markup carries, in the order it appears.
fn posted(body: &str) -> Vec<String> {
    const LEAD: &str = r#"action=""#;
    body.match_indices(LEAD)
        .filter_map(|(at, _)| {
            let rest = &body[at + LEAD.len()..];
            Some(rest[..rest.find('"')?].to_string())
        })
        .collect()
}

/// The audio panel, form for form, against the fragment the capture polled it
/// as. It is rendered with one of every row rather than read off `/`: a machine
/// with no Bluetooth speaker has no sink row to post from, and the capture's
/// page had two. Both directions are checked - every control the capture has is
/// on the panel, and the panel posts to nothing the capture never posted.
#[test]
fn the_audio_panel_posts_the_forms_the_capture_recorded() {
    let value = fixture("root");
    let fragment = &value["live_fragments"]["/frag/audio?next=%2F"];
    let forms = fragment["forms"].as_array().expect("the panel's forms");
    let mut actions: BTreeSet<String> = forms
        .iter()
        .filter_map(|form| form["action"].as_str().map(str::to_string))
        .collect();
    // The speaker's level moved here from the Bluetooth page.
    actions.insert(SPEAKER_LEVEL_FORM.to_string());
    actions.extend(TONE_FORMS.map(str::to_string));
    let fields: BTreeSet<String> = fragment["fields"]
        .as_array()
        .expect("the panel's fields")
        .iter()
        .filter_map(|field| field["name"].as_str().map(str::to_string))
        .collect();
    assert!(!actions.is_empty(), "the capture's panel had no forms");

    let body = crate::dx::panel::audio::rendered_panel();
    for field in SPEAKER_LEVEL_FIELDS.into_iter().chain(TONE_FIELDS) {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the audio panel sends no {field} field the speaker level or tone needs"
        );
    }

    for action in &actions {
        assert!(
            body.contains(&format!(r#"action="{action}""#)),
            "the audio panel posts nothing to {action}"
        );
    }
    for field in &fields {
        assert!(
            body.contains(&format!(r#"name="{field}""#)),
            "the audio panel sends no {field} field"
        );
    }
    for action in posted(&body) {
        assert!(
            actions.contains(&action),
            "the audio panel posts to {action}, which the capture never did"
        );
    }
    for heading in strings(fragment, "headings") {
        assert!(
            headings(&body).iter().any(|found| found == &heading),
            "the audio panel heads with {:?}, not '{heading}'",
            headings(&body)
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_route_the_fixture_recorded_is_a_post_that_answers_in_front_of_the_page() {
    let actions = fixture("actions");
    let mut paths: BTreeSet<String> = actions["post"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["path"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for extra in JSON_ANSWERS
        .into_iter()
        .chain(TONE_FORMS)
        .chain(QUEUE_FORMS)
    {
        paths.insert(extra.to_string());
    }
    paths.insert(RESTART_FORM.to_string());
    assert!(
        paths.len() >= 27,
        "the fixture listed {} action paths",
        paths.len()
    );

    for path in &paths {
        // Registered, and only as a post: a GET is the framework's 405, not a
        // page that happens to answer 200.
        let read = get(path).await;
        if path.ends_with(".wav") {
            assert_eq!(read.status, StatusCode::OK, "GET {path}");
            continue;
        }
        assert_eq!(
            read.status,
            StatusCode::METHOD_NOT_ALLOWED,
            "GET {path} is not a route"
        );

        if !REFUSES_EMPTY.contains(&path.as_str()) {
            continue;
        }

        // Nothing is valid in an empty body, so the rule refuses before the
        // host layer is reached: the answer is a 303 to a page that names the
        // reason, and never a document.
        let answer = post(path, "", FORM).await;
        assert_eq!(answer.status, StatusCode::SEE_OTHER, "POST {path}");
        let location = answer.location.as_deref().unwrap_or("");
        assert!(
            location.starts_with('/') && !location.starts_with("//"),
            "POST {path} pointed at {location:?}"
        );
        assert!(
            location.contains("err="),
            "POST {path} answered {location:?} with no reason"
        );
        assert!(!answer.is_a_page(), "POST {path} rendered a page");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_measure_route_answers_data_and_a_take_it_cannot_use_is_a_message() {
    // An empty take, a median that is not the pairs', and a good take for a run
    // nobody started: each is data the page draws, never a status or a page.
    let takes = [
        (
            r#"{"label":"Loopback","rate":48000,"pairs":[],"delta_ms":0}"#,
            "no chirp pair",
        ),
        (
            r#"{"label":"Loopback","rate":4000,"pairs":[[120,640],[1250,1770]],"delta_ms":1000}"#,
            "520.0 ms",
        ),
        (
            r#"{"label":"Loopback","rate":4000,"pairs":[[120,640],[1250,1770]],"delta_ms":520}"#,
            "no speaker named",
        ),
    ];
    for (body, reason) in takes {
        let answer = post("/act/calibrate/measure", body, JSON).await;
        assert_eq!(answer.status, StatusCode::OK, "{body}");
        assert!(answer.content_type.contains("application/json"));
        assert!(!answer.is_a_page());
        let reply: serde_json::Value = serde_json::from_str(&answer.body).expect("json");
        assert_eq!(reply["ok"].as_bool(), Some(false), "{body} was accepted");
        assert!(
            reply["err"]
                .as_str()
                .is_some_and(|text| text.contains(reason)),
            "{body} was refused for the wrong reason: {}",
            answer.body
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chirp_file_is_the_audio_the_fixture_recorded() {
    let actions = fixture("actions");
    let wanted: Vec<String> = actions["get"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    format!(
                        "{}={}",
                        item["path"].as_str().unwrap_or(""),
                        item["type"].as_str().unwrap_or("")
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    assert!(!wanted.is_empty(), "the fixture recorded no byte route");
    for entry in wanted {
        let (path, kind) = entry.split_once('=').expect("path=type");
        let answer = get(path).await;
        assert_eq!(answer.status, StatusCode::OK, "GET {path}");
        assert!(
            answer.content_type.starts_with(kind),
            "GET {path} answered {} and not {kind}",
            answer.content_type
        );
        assert!(!answer.is_a_page());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gate_holds_on_the_published_host_and_never_on_the_lan() {
    let open = lan();
    assert_eq!(
        gated(&open, "/", "192.168.1.9:8080", None).await.status,
        StatusCode::OK
    );
    assert_eq!(
        gated(&open, "/", "pi.example.sg", None).await.status,
        StatusCode::OK,
        "an unconfigured Pi asked for credentials"
    );

    let closed = published();
    let refused = gated(&closed, "/", "pi.example.sg", None).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    assert!(
        refused.content_type.starts_with("Basic realm="),
        "no challenge"
    );
    assert_eq!(
        gated(&closed, "/", "PI.EXAMPLE.SG:443", None).await.status,
        StatusCode::UNAUTHORIZED,
        "the port and the case of the published host must not matter"
    );
    assert_eq!(
        gated(
            &closed,
            "/",
            "pi.example.sg",
            Some("Basic dHJhdmlzOnNlY3JldA==")
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        gated(&closed, "/", "192.168.1.9:8080", None).await.status,
        StatusCode::OK,
        "the LAN was gated by a tunnel's setting"
    );

    // What the browser fetches to decide the page is installable arrives
    // without the credentials it already holds, so it must not be gated.
    for asset in ["/style.css", "/manifest.webmanifest", "/icon-192.png"] {
        assert_eq!(
            gated(&closed, asset, "pi.example.sg", None).await.status,
            StatusCode::OK,
            "{asset} was gated"
        );
    }

    // The bundle is the page's own code and stays behind the gate.
    if let Some(bundle) = bundle::url("pi-dash.js") {
        assert_eq!(
            gated(&closed, &bundle, "pi.example.sg", None).await.status,
            StatusCode::UNAUTHORIZED,
            "the client bundle was served without credentials"
        );
        assert_eq!(
            gated(&closed, &bundle, "192.168.1.9:8080", None)
                .await
                .status,
            StatusCode::OK
        );
    }
}

/// A proxy over a slow link keeps its heartbeat on `/health`; without it the
/// heartbeat fetches the whole page every few seconds.
#[tokio::test(flavor = "multi_thread")]
async fn health_is_a_word_and_not_a_page() {
    let answer = get("/health").await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body, "ok\n");
}

/// The wasm module goes out gzipped to a reader that accepts it and raw to one
/// that does not, so the Pi's slow uplink carries a third of the bytes.
#[tokio::test(flavor = "multi_thread")]
async fn the_wasm_module_is_gzipped_for_a_reader_that_accepts_it() {
    let Some(url) = bundle::url("pi-dash_bg.wasm") else {
        return; // a build with no client bundle has nothing to serve
    };
    let ask = |encoding: Option<&'static str>| {
        let url = url.clone();
        async move {
            let mut request = Request::builder().uri(url);
            if let Some(encoding) = encoding {
                request = request.header(header::ACCEPT_ENCODING, encoding);
            }
            let response = app(&lan())
                .oneshot(request.body(Body::empty()).expect("request"))
                .await
                .expect("answered");
            let encoding = response
                .headers()
                .get(header::CONTENT_ENCODING)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let bytes = response.into_body().collect().await.expect("body").to_bytes();
            (encoding, bytes.len())
        }
    };
    let (plain_encoding, plain) = ask(None).await;
    let (zipped_encoding, zipped) = ask(Some("gzip, br")).await;
    assert_eq!(plain_encoding, None);
    assert_eq!(zipped_encoding.as_deref(), Some("gzip"));
    assert!(zipped < plain, "{zipped} bytes gzipped, {plain} raw");
}

/// Text over a slow link is sent gzipped to a reader that accepts it, and the
/// body is the same page once decoded.
#[tokio::test(flavor = "multi_thread")]
async fn a_page_is_gzipped_for_a_reader_that_accepts_it() {
    let ask = |encoding: Option<&'static str>| async move {
        let mut request = Request::builder().uri("/system");
        if let Some(encoding) = encoding {
            request = request.header(header::ACCEPT_ENCODING, encoding);
        }
        let response = app(&lan())
            .oneshot(request.body(Body::empty()).expect("request"))
            .await
            .expect("answered");
        let encoded = response.headers().get(header::CONTENT_ENCODING).cloned();
        let bytes = response.into_body().collect().await.expect("body").to_bytes();
        (encoded, bytes.len())
    };
    let (plain_encoding, plain) = ask(None).await;
    let (zipped_encoding, zipped) = ask(Some("gzip")).await;
    assert!(plain_encoding.is_none());
    assert_eq!(zipped_encoding.expect("gzip header"), "gzip");
    assert!(zipped * 2 < plain, "{zipped} gzipped, {plain} plain");
}
