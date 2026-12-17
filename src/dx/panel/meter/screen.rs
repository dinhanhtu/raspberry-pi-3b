// Taking the meter over the whole screen.
//
// The page is made fullscreen where the browser allows it, and the meter fills
// the viewport by its own stylesheet either way: a phone browser that has no
// element fullscreen (iPhone) or a frame that does not permit it still gets the
// big meter, just with its address bar.

use dioxus::prelude::*;

/// Ask the browser for fullscreen, or give it back. A refusal changes nothing
/// else: the meter's own layout does not depend on the answer.
pub(super) fn set(on: bool) {
    document::eval(if on {
        "try{var p=document.documentElement.requestFullscreen();if(p)p.catch(function(){})}catch(e){}"
    } else {
        "try{if(document.fullscreenElement)document.exitFullscreen()}catch(e){}"
    });
}

/// Follow the browser out of fullscreen, which Escape or a swipe does without
/// asking the page. Escape also leaves the meter's own layout where the browser
/// had no fullscreen to leave.
pub(super) fn watch(mut full: Signal<bool>) {
    use_future(move || async move {
        let mut changes = document::eval(
            "document.addEventListener('fullscreenchange', () => dioxus.send(!!document.fullscreenElement)); \
             document.addEventListener('keydown', e => { if (e.key === 'Escape') dioxus.send(false); });",
        );
        while let Ok(on) = changes.recv::<bool>().await {
            full.set(on);
        }
    });
}
