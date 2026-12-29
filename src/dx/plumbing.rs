// What the server answers besides the pages: the stylesheet, the icons, the
// manifest, the client bundle, and the auth gate over all of it.
//
// These are plain axum routes merged in front of dioxus's SSR handler, so a
// request for a file never reaches the render path, and a request the gate
// refuses is answered before a component is ever built.

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::get;

use crate::auth;
use crate::config::Config;
use crate::dx::{assets, bundle};
use dioxus::server::FullstackState;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{NotForContentType, Predicate, SizeAbove};

/// The dashboard's own routes. The pages and the `#[server]` functions are
/// added by dioxus afterwards; anything here wins because it is a route, not the
/// SSR fallback.
pub fn routes() -> Router<FullstackState> {
    Router::new()
        .route("/health", get(health))
        .route("/style.css", get(style))
        .route("/manifest.webmanifest", get(manifest))
        .route("/icon-192.png", get(icon_192))
        .route("/icon-512.png", get(icon_512))
        .route("/icon-maskable.png", get(icon_maskable))
        .route("/dx/{*path}", get(bundled))
        .route("/meter/ws", get(super::meter_ws::upgrade))
        // The topcoat pages polled their panels as fragments. The port reads
        // its live data through server functions, so a fragment path is not a
        // page: a stale tab asking for one is told it is gone, rather than
        // being handed the "not ported yet" notice in place of its panel.
        .route(
            "/frag/{*path}",
            axum::routing::any(|| async { StatusCode::NOT_FOUND }),
        )
        .merge(super::act::routes())
        .merge(super::media::routes())
        .merge(super::native::routes())
        .merge(super::native_home::routes())
        .merge(super::upload::routes())
}

/// Wrap the finished server - dioxus's pages and server functions included - in
/// the gate. It goes on last on purpose: a layer only covers the routes that
/// exist when it is added, and the pages are the fallback dioxus appends.
pub fn guard(app: Router, cfg: &Config) -> Router {
    let app = match gate(cfg) {
        Some(state) => app.layer(axum::middleware::from_fn_with_state(state, admit)),
        None => app,
    };
    app.layer(compression())
}

/// Gzip for what is text: pages, the stylesheet, the polled reads. Audio and
/// images are already dense or are ranged, and a file that carries its own
/// `content-encoding` (the bundle) is left as it is.
fn compression() -> CompressionLayer<impl Predicate> {
    CompressionLayer::new().compress_when(
        SizeAbove::new(256)
            .and(NotForContentType::IMAGES)
            .and(NotForContentType::const_new("audio/"))
            .and(NotForContentType::const_new("application/octet-stream")),
    )
}

/// The gate's state, present only when the Pi was configured to publish the
/// dashboard on a hostname: an unconfigured Pi is unchanged, and its LAN hosts
/// keep answering without credentials.
fn gate(cfg: &Config) -> Option<Gate> {
    match (&cfg.auth, &cfg.public_host) {
        (Some(credentials), Some(published)) => Some(Gate {
            credentials: credentials.clone(),
            published: published.clone(),
        }),
        _ => None,
    }
}

#[derive(Clone)]
struct Gate {
    credentials: String,
    published: String,
}

async fn admit(State(state): State<Gate>, request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok());
    let authorization = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    if auth::admits(
        host,
        request.uri().path(),
        authorization,
        &state.credentials,
        &state.published,
    ) {
        next.run(request).await
    } else {
        unauthorized()
    }
}

fn unauthorized() -> Response {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header(
            "www-authenticate",
            "Basic realm=\"pi-dash\", charset=\"UTF-8\"",
        )
        .header("content-type", "text/plain; charset=utf-8")
        .header("cache-control", "no-store")
        .body(Body::from("authentication required\n"))
        .expect("response")
}

pub(super) fn reply(content_type: &str, cache: &str, body: impl Into<Body>) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", content_type)
        .header("cache-control", cache)
        .body(body.into())
        .expect("response")
}

/// A word and no page work, for a proxy that keeps a heartbeat on the Pi over a
/// slow link: without it the heartbeat falls back to fetching the whole page.
async fn health() -> Response {
    reply("text/plain; charset=utf-8", "no-store", "ok\n")
}

async fn style() -> Response {
    reply("text/css; charset=utf-8", "no-cache", assets::STYLE)
}

async fn manifest() -> Response {
    reply("application/manifest+json", "no-cache", assets::manifest())
}

async fn icon_192() -> Response {
    reply("image/png", "public, max-age=86400", assets::ICON_192)
}

async fn icon_512() -> Response {
    reply("image/png", "public, max-age=86400", assets::ICON_512)
}

async fn icon_maskable() -> Response {
    reply("image/png", "public, max-age=86400", assets::ICON_MASKABLE)
}

/// The client bundle. Its path carries the stamp of its bytes, so the files
/// under it may be kept for good: a deploy changes the stamp, never the file.
/// The route captures everything after `/dx/`, stamp included: a request for an
/// older stamp is a deploy the page outlived, and it gets a 404 rather than
/// today's bytes under yesterday's name.
async fn bundled(Path(path): Path<String>, headers: axum::http::HeaderMap) -> Response {
    let name = bundle::name_of(&path);
    let accepts_gzip = headers
        .get(header::ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("gzip"));
    // The Pi's uplink can be slower than a phone's, so the big files go out
    // compressed when the reader can take it.
    if let (true, Some(name)) = (accepts_gzip, name) {
        if let Some(zipped) = bundle::get_gzip(name) {
            let mut response = reply(
                bundle::content_type(name),
                "public, max-age=31536000, immutable",
                Body::from(zipped),
            );
            response
                .headers_mut()
                .insert(header::CONTENT_ENCODING, "gzip".parse().expect("header"));
            response
                .headers_mut()
                .insert(header::VARY, "accept-encoding".parse().expect("header"));
            return response;
        }
    }
    match name.and_then(bundle::get) {
        Some((body, content_type)) => reply(
            content_type,
            "public, max-age=31536000, immutable",
            Body::from(body),
        ),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header("content-type", "text/plain; charset=utf-8")
            .header("cache-control", "no-store")
            .body(Body::from("not in this bundle\n"))
            .expect("response"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page names the client bundle at the stamp the binary embedded, so the
    /// script the document carries and the library that serves it agree.
    #[test]
    fn the_bundle_is_reachable_at_the_url_a_page_emits() {
        let url = bundle::url("pi-dash.js").expect("no client bundle in this build");
        assert!(url.starts_with("/dx/"));
        assert!(url.ends_with("/pi-dash.js"));
        assert!(bundle::get("pi-dash_bg.wasm").is_some(), "no wasm module");
    }
}
