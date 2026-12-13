// GET / — playback. The panels below the flash message are the same fragments
// the browser polls, so first paint and refresh come from one renderer.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::frag;
use crate::ui::banner;

#[page("/")]
pub async fn player_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        frag::now::panel()
        frag::queue::panel()
        frag::audio::panel()
        <section class="card">
            <h2>"Queue from the library"</h2>
            <form method="post" action="/act/player/add" class="stack">
                <input type="text" name="path" placeholder="Rock/Old" aria-label="Folder or file relative to the music directory" />
                <div class="row">
                    <label class="check"><input type="checkbox" name="replace" value="1" />" replace the queue"</label>
                    <button class="primary">"Queue"</button>
                </div>
                <input type="hidden" name="next" value="/" />
            </form>
            <form method="post" action="/act/player/load" class="row" style="margin-top:10px">
                <input type="hidden" name="next" value="/" />
                <button class="tiny">"Queue the whole library"</button>
            </form>
        </section>
    })
}
