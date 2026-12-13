// Panel refresher: each element marked data-live is replaced by the fragment
// its attribute names, so a slow host tool never blocks the page it is on and
// no JSON contract exists between server and browser.
//
// Skips a region while it holds focus (typing into the WiFi password field must
// not be undone by a poll) and while the tab is hidden.
//
// A poll that answers with the markup already on screen leaves the DOM alone:
// swapping equal markup repaints the card and restarts its transitions for no
// new information, which a reader sees as flicker on every beat. Only a poll
// slow enough to notice dims its panel at all, so a responsive host never
// blinks while a hung one still says it is waiting.

(() => {
    const DEFAULT_INTERVAL = 2000;
    const SLOW = 1200;
    const lastPolled = new WeakMap();
    const lastMarkup = new WeakMap();

    async function refresh(el) {
        if (document.hidden || el.contains(document.activeElement)) return;
        let dim = 0;
        const timer = setTimeout(() => { dim = 1; el.classList.add("stale"); }, SLOW);
        try {
            const response = await fetch(el.dataset.live, { cache: "no-store", headers: { accept: "text/html" } });
            if (!response.ok) return;
            const html = (await response.text()).trim();
            if (lastMarkup.get(el) === html) return;
            lastMarkup.set(el, html);
            const template = document.createElement("template");
            template.innerHTML = html;
            const fresh = template.content.firstElementChild;
            if (!fresh) return;
            lastMarkup.set(fresh, html);
            el.replaceWith(fresh);
        } catch (err) {
            // A poll that fails is not an error to show: the next tick retries,
            // and the visible numbers simply stop moving.
        } finally {
            clearTimeout(timer);
            if (dim) el.classList.remove("stale");
        }
    }

    function tick() {
        const now = Date.now();
        for (const el of document.querySelectorAll("[data-live]")) {
            const interval = Number(el.dataset.interval || DEFAULT_INTERVAL);
            const at = lastPolled.get(el) || 0;
            if (now - at < interval) continue;
            lastPolled.set(el, now);
            refresh(el);
        }
    }

    setInterval(tick, 500);

    document.addEventListener("visibilitychange", () => {
        if (document.hidden) return;
        for (const el of document.querySelectorAll("[data-live]")) lastPolled.set(el, 0);
    });
})();
