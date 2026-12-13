// GET /browse — walk the MPD database one folder at a time.
//
// MPD refuses to list the root, so the page opens on the library listing from
// the music directory and every level below it comes from `lsinfo`.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use crate::host::library;
use crate::mpd::client::{self, BrowseLevel};
use crate::ui::format;
use crate::ui::{banner, empty};

#[page("/browse")]
pub async fn browse_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    let query = topcoat::router::request::uri(cx).query();
    let path = format::query_value(query, "path").unwrap_or_default();
    let cfg = super::cfg(cx);
    let (level, error) = match client::browse(&cfg, &path) {
        Ok(level) => (level, String::new()),
        Err(err) => {
            // Root is not addressable over MPD: fall back to the directory
            // listing so the browser still has an entry point.
            let level = BrowseLevel {
                path: String::new(),
                parent: None,
                directories: library::music_dir_entries(&cfg.music_dir, 500)
                    .into_iter()
                    .map(|(name, _)| client::BrowseDir {
                        path: name.clone(),
                        name,
                    })
                    .collect(),
                files: Vec::new(),
            };
            (level, err.0)
        }
    };
    let mut crumbs: Vec<(String, String)> = vec![("music".to_string(), String::new())];
    let mut accrued = String::new();
    for part in level.path.split('/').filter(|part| !part.is_empty()) {
        if !accrued.is_empty() {
            accrued.push('/');
        }
        accrued.push_str(part);
        crumbs.push((part.to_string(), accrued.clone()));
    }
    let folder = level.path.clone();
    let parent = level.parent.clone();
    let directories = level.directories.clone();
    let files = level.files.clone();
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        <section class="card full">
            <div class="spread">
                <h2>"Browse"</h2>
                <span class="muted small mono">(if folder.is_empty() { "/".to_string() } else { folder.clone() })</span>
            </div>
            <nav class="crumbs" aria-label="Path">
                for (name, target) in &crumbs {
                    <a href=(format!("/browse?path={}", format::encode_component(target)))>(name)</a>
                }
            </nav>
            if !error.is_empty() {
                <p class="banner warn">(error)</p>
            }
            <div class="row">
                if parent.is_some() {
                    <a class="chip" href=(format!("/browse?path={}", format::encode_component(parent.as_deref().unwrap_or_default())))>"↑ Up"</a>
                }
                if !folder.is_empty() {
                    <form method="post" action="/act/player/add" class="row">
                        <input type="hidden" name="path" value=(folder.clone()) />
                        <input type="hidden" name="next" value=(format!("/browse?path={}", format::encode_component(&folder))) />
                        <button class="tiny" name="replace" value="0">"Queue this folder"</button>
                    </form>
                }
                <a class="chip" href="/">"Player"</a>
            </div>
            if directories.is_empty() && files.is_empty() {
                empty(text: "Nothing here.")
            }
            if !directories.is_empty() {
                <ul class="list">
                    for directory in &directories {
                        <li class="spread">
                            <a class="link" href=(format!("/browse?path={}", format::encode_component(&directory.path)))>
                                "📁 " (directory.name.as_str())
                            </a>
                            <form method="post" action="/act/player/add" class="row">
                                <input type="hidden" name="path" value=(directory.path.clone()) />
                                <input type="hidden" name="next" value=(format!("/browse?path={}", format::encode_component(&folder))) />
                                <button class="tiny" name="replace" value="0">"Queue"</button>
                            </form>
                        </li>
                    }
                </ul>
            }
            if !files.is_empty() {
                <ul class="list">
                    for file in &files {
                        <li>
                            <div class="spread">
                                <div>
                                    <div class="t">(file.title.as_str())</div>
                                    <div class="muted small">(file.artist.as_str())</div>
                                </div>
                                <span class="muted small mono">(format::duration(file.time as f64))</span>
                            </div>
                            <form method="post" action="/act/player/add" class="row" style="margin-top:6px">
                                <input type="hidden" name="path" value=(file.path.clone()) />
                                <input type="hidden" name="next" value=(format!("/browse?path={}", format::encode_component(&folder))) />
                                <button class="tiny" name="replace" value="0">"Queue"</button>
                                <button class="tiny primary" name="replace" value="1">"Play now"</button>
                            </form>
                        </li>
                    }
                </ul>
            }
        </section>
    })
}
