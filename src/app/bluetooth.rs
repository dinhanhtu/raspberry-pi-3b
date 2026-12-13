// GET /bluetooth — adapter and known devices.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::frag;
use crate::ui::banner;

#[page("/bluetooth")]
pub async fn bluetooth_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        frag::bluetooth::panel()
    })
}
