// Panel refresher: each element marked data-live is replaced by the fragment
// its attribute names, so a slow host tool never blocks the page it is on and
// no JSON contract exists between server and browser.
//
// Skips a region while the reader is using it — focus (typing into the WiFi
// password field must not be undone by a poll) or a pointer held down inside it
// (a drag on the volume or delay slider must not be pulled back to the server's
// value mid-gesture, and a button must still be under the pointer when it comes
// back up) — and while the tab is hidden.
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
    // Radios, ranges and selects keep focus after a click, so focus alone covers
    // a finished gesture; this covers the gesture in flight, whose pointer can
    // leave the panel before it is released.
    const pressed = new Set();
    // A control that was just moved keeps its value for a moment: the drag ends
    // before the Set button is pressed, and a poll landing in that gap would put
    // the old value back under the reader's finger.
    const HOLD = 8000;
    const touched = new WeakMap();

    function panelOf(target) {
        return target instanceof Element ? target.closest("[data-live]") : null;
    }

    // Focus only holds a panel back for a control that is typed into: a slider
    // or a select keeps focus after it is used, and freezing the panel then
    // would leave its numbers stale for as long as the reader leaves it.
    function typing(el) {
        const active = document.activeElement;
        if (!(active instanceof HTMLElement) || active === document.body || !el.contains(active)) return false;
        if (active.isContentEditable || active.tagName === "TEXTAREA") return true;
        if (active.tagName !== "INPUT") return false;
        return !["range", "checkbox", "radio", "button", "submit", "reset", "file", "color"].includes(active.type);
    }

    // Panels with an action in flight: a poll must not swap the form out from
    // under a button that is already sending.
    const sending = new WeakSet();

    function busy(el) {
        if (document.hidden || pressed.has(el) || sending.has(el)) return true;
        if ((touched.get(el) || 0) > Date.now()) return true;
        return typing(el);
    }

    document.addEventListener(
        "pointerdown",
        (event) => {
            const el = panelOf(event.target);
            if (el) pressed.add(el);
        },
        true,
    );
    document.addEventListener(
        "pointerup",
        (event) => {
            const el = panelOf(event.target);
            if (el) pressed.delete(el);
        },
        true,
    );
    // A gesture released anywhere ends for every panel: one pointer at a time.
    const release = () => pressed.clear();
    window.addEventListener("pointerup", release);
    window.addEventListener("pointercancel", release);
    window.addEventListener("blur", release);
    for (const type of ["input", "change"]) {
        document.addEventListener(
            type,
            (event) => {
                const el = panelOf(event.target);
                if (el) touched.set(el, Date.now() + HOLD);
            },
            true,
        );
    }

    // A number beside its slider: one value, two ways in. Dragging writes the
    // number and typing moves the slider, so the form posts what is on screen
    // even on a phone where a slider is hard to hit exactly. Setting the twin
    // programmatically fires no `input`, so this cannot loop.
    function syncTwin(el) {
        if (!el.dataset.pair || !el.form) return;
        const twin = Array.from(el.form.elements).find(
            (other) =>
                other !== el &&
                other instanceof HTMLInputElement &&
                other.dataset.pair === el.dataset.pair &&
                other.type !== el.type,
        );
        if (twin && twin.value !== el.value) twin.value = el.value;
    }

    // What the reader set but has not sent yet. A panel re-renders for reasons
    // that have nothing to do with this control - a number that moves inside
    // it, a toggle pressed somewhere else - and the server's old value would
    // come back with the new markup, which is the value snapping away under
    // the reader's hand. Keyed by the form's action and the field's name, so a
    // value survives the node it was typed into.
    const unsent = new Map();
    const TEXTY = ["number", "text", "password", "email", "url", "tel", "range"];

    function fieldKey(el) {
        const form = el.form;
        if (!form) return null;
        return `${form.getAttribute("action") || form.action}|${el.name || el.dataset.pair || ""}`;
    }

    function keep(el) {
        if (!TEXTY.includes(el.type)) return;
        const key = fieldKey(el);
        if (key) unsent.set(key, el.value);
    }

    function restore(root) {
        for (const el of root.querySelectorAll("input")) {
            const key = fieldKey(el);
            if (!key || !unsent.has(key)) continue;
            if (el.value === unsent.get(key)) continue;
            el.value = unsent.get(key);
            syncTwin(el);
        }
    }

    document.addEventListener(
        "input",
        (event) => {
            const el = event.target;
            if (!(el instanceof HTMLInputElement)) return;
            syncTwin(el);
            keep(el);
        },
        true,
    );

    // Actions stay on the page. A form post takes the whole document down and
    // brings it back: a white flash, a lost scroll position, and sliders that
    // snap back to the server's value under the finger that moved them. Posting
    // the same fields through fetch and then asking the live panels again shows
    // the new state in place. Every action form carries `next`, which is what
    // marks it as one of ours.
    async function act(form) {
        const panel = panelOf(form);
        if (panel && sending.has(panel)) return;
        const button = form.querySelector("button");
        if (panel) sending.add(panel);
        if (button) button.disabled = true;
        let ok = true;
        let landed = form.getAttribute("action") || form.action;
        try {
            const response = await fetch(landed, {
                method: "POST",
                body: new URLSearchParams(new FormData(form)),
                headers: { "content-type": "application/x-www-form-urlencoded" },
            });
            ok = response.ok;
            landed = response.url;
        } catch (err) {
            ok = false;
        } finally {
            if (panel) sending.delete(panel);
            if (button) button.disabled = false;
        }
        // A failed action has no panel to show it: the route answers with a
        // redirect to `next` carrying `err=`, and that page renders the reason.
        // A form post used to land there by itself, so go there now - the only
        // time an action still takes the page down.
        const next = form.querySelector('input[name="next"]')?.value || "";
        const was = new URL(next, location.href).searchParams.get("err");
        const now = new URL(landed, location.href).searchParams.get("err");
        if (!ok || (now && now !== was)) {
            if (now) {
                location.href = landed;
            } else {
                location.reload();
            }
            return;
        }
        // The values just sent are the server's now: let its markup win from
        // here on.
        for (const el of form.querySelectorAll("input")) {
            const key = fieldKey(el);
            if (key) unsent.delete(key);
        }
        // The action changed state on the server, and not necessarily in this
        // form's own panel (a card switch re-renders every card): re-ask all of
        // them now rather than on each one's own beat.
        for (const el of document.querySelectorAll("[data-live]")) {
            lastPolled.delete(el);
            lastMarkup.delete(el);
        }
        // The value the reader set is now the server's: stop holding the panel.
        if (panel) touched.delete(panel);
        tick();
    }

    document.addEventListener(
        "submit",
        (event) => {
            const form = event.target;
            if (!(form instanceof HTMLFormElement)) return;
            if (!form.querySelector('input[name="next"]')) return;
            event.preventDefault();
            act(form);
        },
        true,
    );

    async function refresh(el) {
        if (busy(el)) return;
        let dim = 0;
        const timer = setTimeout(() => { dim = 1; el.classList.add("stale"); }, SLOW);
        try {
            const response = await fetch(el.dataset.live, { cache: "no-store", headers: { accept: "text/html" } });
            if (!response.ok) return;
            const html = (await response.text()).trim();
            if (lastMarkup.get(el) === html) return;
            // The answer spent time on the network, and the reader may have
            // taken the panel over while it was out: a finger down on a slider,
            // a field focused. Swapping now would retire the node under that
            // finger and the gesture would end with the server's value back.
            // Drop the answer and ask again the moment the panel is free.
            if (busy(el)) {
                lastPolled.delete(el);
                return;
            }
            lastMarkup.set(el, html);
            const template = document.createElement("template");
            template.innerHTML = html;
            const fresh = template.content.firstElementChild;
            if (!fresh) return;
            lastMarkup.set(fresh, html);
            el.replaceWith(fresh);
            if (unsent.size) restore(fresh);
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
            // A panel being used is not polled, and not counted as polled
            // either: it gets its turn back as soon as the gesture is over.
            if (busy(el)) continue;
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
