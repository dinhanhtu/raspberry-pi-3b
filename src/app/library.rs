// GET /library — index size, service health and the folder entry points.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::frag;
use crate::ui::banner;

#[page("/library")]
pub async fn library_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        frag::library::panel()
    })
}
