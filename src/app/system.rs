// GET /system — vitals, the throttle warning and the audio cards.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::frag;
use crate::ui::banner;

#[page("/system")]
pub async fn system_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        frag::system::panel()
        frag::audio::panel()
    })
}
