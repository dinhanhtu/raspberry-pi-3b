// POST /native/upload?name=<file>&dir=<folder> - the app sends a song as the raw
// request body. It is written straight to disk as it arrives (a Pi 3B has 1 GB
// of memory, an album is more) and appears under the music folder only when it
// is whole. Answers are plain text, the status says what happened:
// 201 stored, 400 refused, 409 already there, 507 disk full.
// GET with the same query asks whether the song is there: 200 yes, 404 no.

use std::io;

use axum::Router;
use axum::body::Body;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use http_body_util::BodyExt;
use serde::Deserialize;

use crate::config::Config;
use crate::host::upload::{self, Failure, Partial};
use crate::mpd::queue;

pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new().route("/native/upload", post(upload).get(have))
}

#[derive(Deserialize)]
struct Params {
    name: String,
    #[serde(default)]
    dir: String,
}

/// GET /native/upload?name=&dir=: 200 when the song is already there, 404 when it
/// is not. The phone asks first, because a refusal after the fact comes only
/// once the whole file has been sent.
async fn have(Query(params): Query<Params>) -> Response {
    let cfg = Config::from_env();
    match upload::destination(&cfg.music_dir, &params.dir, &params.name) {
        Ok(dest) => match tokio::fs::try_exists(&dest).await {
            Ok(true) => (StatusCode::OK, "Already on the Pi.").into_response(),
            Ok(false) => (StatusCode::NOT_FOUND, "Not on the Pi.").into_response(),
            Err(err) => refusal(Failure::Io(err)).into_response(),
        },
        Err(failure) => refusal(failure).into_response(),
    }
}

async fn upload(Query(params): Query<Params>, mut body: Body) -> Response {
    let cfg = Config::from_env();
    match store(&cfg, &params, &mut body).await {
        Ok(()) => {
            // So it shows in Library at once; a failed ask only delays that.
            tokio::task::spawn_blocking(move || queue::update_database(&cfg));
            (StatusCode::CREATED, "Stored.").into_response()
        }
        Err(failure) => {
            // A client that is still sending when the answer arrives sees a
            // broken pipe instead of the reason, so the rest is read and dropped.
            while let Some(Ok(_)) = body.frame().await {}
            refusal(failure).into_response()
        }
    }
}

async fn store(cfg: &Config, params: &Params, body: &mut Body) -> Result<(), Failure> {
    let dest = upload::destination(&cfg.music_dir, &params.dir, &params.name)?;
    let mut part = Partial::create(&cfg.music_dir, dest).await?;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| io::Error::other("The upload was cut off."))?;
        if let Some(data) = frame.data_ref() {
            part.write(data).await?;
        }
    }
    Ok(part.finish().await?)
}

fn refusal(failure: Failure) -> (StatusCode, String) {
    match failure {
        Failure::Refused(why) => (StatusCode::BAD_REQUEST, why.to_string()),
        Failure::Exists => (StatusCode::CONFLICT, "Already on the Pi.".to_string()),
        Failure::Io(err) if err.kind() == io::ErrorKind::StorageFull => (
            StatusCode::INSUFFICIENT_STORAGE,
            "The Pi's disk is full.".to_string(),
        ),
        Failure::Io(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ENV_LOCK;
    use axum::http::Request;
    use tower::ServiceExt;

    async fn post_file(app: Router, uri: &str, bytes: Vec<u8>) -> StatusCode {
        let request = Request::post(uri).body(Body::from(bytes)).expect("request");
        app.oneshot(request).await.expect("answered").status()
    }

    async fn ask(app: Router, uri: &str) -> StatusCode {
        let request = Request::get(uri).body(Body::empty()).expect("request");
        app.oneshot(request).await.expect("answered").status()
    }

    /// One test, because it owns two environment variables for its whole run.
    /// The body is past axum's 2 MB extractor limit on purpose: a song is.
    #[tokio::test]
    async fn a_song_is_stored_once_and_only_inside_the_music_folder() {
        let _env = ENV_LOCK.lock().await;
        let dir = std::env::temp_dir().join(format!("pi-upload-route-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("music dir");
        let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        let port = closed.local_addr().expect("addr").port();
        drop(closed);
        unsafe {
            std::env::set_var("PI_MUSIC_DIR", &dir);
            std::env::set_var("MPD_PORT", port.to_string());
        }

        let song = vec![7u8; 3 << 20];
        let app = routes::<()>();
        let put = "/native/upload?name=Song%20One.mp3&dir=Rock%2FNew";
        assert_eq!(ask(app.clone(), put).await, StatusCode::NOT_FOUND);
        assert_eq!(
            post_file(app.clone(), put, song.clone()).await,
            StatusCode::CREATED
        );
        assert_eq!(ask(app.clone(), put).await, StatusCode::OK);
        let other = "/native/upload?name=Other.mp3&dir=Rock%2FNew";
        assert_eq!(ask(app.clone(), other).await, StatusCode::NOT_FOUND);
        let climb = "/native/upload?name=a.mp3&dir=..";
        assert_eq!(ask(app.clone(), climb).await, StatusCode::BAD_REQUEST);
        assert_eq!(
            std::fs::read(dir.join("Rock/New/Song One.mp3")).expect("stored"),
            song
        );
        assert_eq!(
            post_file(app.clone(), put, vec![1]).await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            std::fs::read(dir.join("Rock/New/Song One.mp3"))
                .expect("kept")
                .len(),
            song.len()
        );

        for bad in ["name=..%2Fout.mp3", "name=a.mp3&dir=..", "name=notes.txt"] {
            let status = post_file(app.clone(), &format!("/native/upload?{bad}"), vec![1]).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        }
        assert!(!dir.parent().expect("parent").join("out.mp3").exists());
        unsafe {
            std::env::remove_var("PI_MUSIC_DIR");
            std::env::remove_var("MPD_PORT");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
