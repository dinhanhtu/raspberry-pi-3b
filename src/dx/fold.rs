// Cards start folded to their heading; tapping the heading opens one, and the
// device remembers each card it was told to open or close. A card marked `keep`
// starts open instead; once the reader has chosen, the choice wins.
//
// It is one delegated script in the document head rather than a wrapper in each
// panel: the panels re-render on every poll and some replace their whole card,
// so the folded state lives in the page and is re-applied when the tree changes.
// A card with no `h2` (the "reading the host" placeholder) has nothing to tap.

/// The script. Cards are keyed by page and heading, so the same heading on two
/// pages folds on its own.
pub const FOLD: &str = r#"(function(){var K="pi-dash-opens",q=0;function load(){try{return JSON.parse(localStorage.getItem(K))||{}}catch(e){return{}}}function save(m){try{localStorage.setItem(K,JSON.stringify(m))}catch(e){}}function key(h){return location.pathname+"|"+h.textContent.trim()}function head(h,c){var e=h;while(e.parentElement&&e.parentElement!==c)e=e.parentElement;return e}function sync(){q=0;var m=load();document.querySelectorAll(".card").forEach(function(c){var h=c.querySelector("h2");if(!h)return;var k=key(h),f=k in m?!m[k]:!c.classList.contains("keep");head(h,c).classList.add("fold-head");h.setAttribute("role","button");h.tabIndex=0;h.setAttribute("aria-expanded",f?"false":"true");c.classList.toggle("folded",f)})}function flip(h){var m=load(),c=h.closest(".card");m[key(h)]=c.classList.contains("folded")?1:0;save(m);sync()}function tap(e){return e.target.closest&&e.target.closest(".card h2")}document.addEventListener("click",function(e){var h=tap(e);if(h)flip(h)});document.addEventListener("keydown",function(e){if(e.key!=="Enter"&&e.key!==" ")return;var h=tap(e);if(h){e.preventDefault();flip(h)}});new MutationObserver(function(){if(!q)q=requestAnimationFrame(sync)}).observe(document,{childList:true,subtree:true})})();"#;

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::FOLD;

    #[test]
    fn the_script_cannot_close_the_tag_it_is_inlined_in() {
        assert!(!FOLD.contains("</"));
    }

    #[test]
    fn the_document_carries_the_script_in_its_head() {
        let html = crate::dx::assets::index_html();
        let head = html.split("</head>").next().unwrap_or("");
        assert!(head.contains(FOLD), "the fold script is not in the head");
    }
}
