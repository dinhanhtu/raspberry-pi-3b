// GET /calibrate — line the speakers up with the phone's microphone.
//
// The page is a shell: every measurement is a POST (see `app/act/calibrate.rs`)
// and the timing lives in `assets/calibrate.js`, because the phone, not the Pi,
// is the one holding the microphone and the clock.

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::page;
use topcoat::view::{View, view};

use super::{assets, calibrate_js};
use crate::host::{shape, sinks};
use crate::ui::banner;

#[page("/calibrate")]
pub async fn calibrate_page(cx: &Cx) -> Result<impl View> {
    let flash = super::flash(cx);
    let stage = shape::current();
    let all = sinks::all();
    let listening: Vec<sinks::SinkShape> = all.into_iter().filter(|knob| knob.enabled).collect();
    let wired = shape::MAX_DELAY_MS;
    Ok(view! {
        banner(ok: flash.ok.as_deref(), err: flash.err.as_deref())
        <section class="card">
            <div class="spread">
                <h2>"Align the delays"</h2>
                <a class="muted small" href="/">"Back to the player"</a>
            </div>
            <p class="muted small">
                "Each speaker is late by its own amount and the wired output can only ever wait for the slowest one, so the delays have been a guess. This measures them: the Pi plays a short chirp on the wired output and on one speaker, the phone records both copies in one take, and the gap between them is that speaker's delay."
            </p>
            <p class="muted small">
                "Put the phone between the speakers at roughly the same distance from each, and turn both up. On the wired output the chirp is played " <span id="cal-stage">(stage.delay_ms)</span> " ms late."
            </p>
            if listening.is_empty() {
                <p class="muted small">
                    "No speaker is switched on, so there is nothing to line up. Switch one on in the " <a href="/system">"audio panel"</a> "."
                </p>
            } else {
                <div class="row">
                    <button id="cal-go" type="button">"Measure"</button>
                    <button id="cal-apply" type="button" class="tiny" disabled="disabled">"Apply"</button>
                    <form method="post" action="/act/calibrate/cancel">
                        <input type="hidden" name="next" value="/calibrate" />
                        <button type="submit" class="tiny">"Start over"</button>
                    </form>
                </div>
                <p id="cal-where" class="muted small"></p>
                for knob in &listening {
                    <div class="row" style="margin-top:8px" data-cal-label=(knob.label.clone())>
                        <span class="mono small">(knob.label.clone())</span>
                        <span class="muted small" data-cal-now=(knob.label.clone())>(knob.delay_ms) " ms"</span>
                        <span class="muted small" data-cal-state="idle"></span>
                    </div>
                }
                <p class="muted small" style="margin-top:16px">
                    "No microphone (or no https address)? Play a chirp below and record it with any recorder app you have, keeping the phone still and the app open; then pick the recording here. Two copies must be in it."
                </p>
                for knob in &listening {
                    <div class="row">
                        <button type="button" class="tiny" data-cal-play=(knob.label.clone())>"Chirp " (knob.label.clone())</button>
                        <label class="muted small">
                            "recording " <input type="file" accept="audio/*" data-cal-file=(knob.label.clone()) />
                        </label>
                    </div>
                }
                <table class="list" style="margin-top:16px">
                    <thead>
                        <tr><th>"Speaker"</th><th>"Heard"</th><th>"New delay"</th></tr>
                    </thead>
                    <tbody id="cal-results">
                        <tr><td class="muted small" colspan="3">"nothing measured yet"</td></tr>
                    </tbody>
                </table>
                <p id="cal-log" class="muted small"></p>
            }
            <p class="muted small">
                "Measuring stops the player and leaves one speaker on. If you close this page mid-run, open it again and press Start over: the run puts the speakers back before it starts."
            </p>
            <p class="muted small">(format!("the wired output's ceiling is {wired} ms"))</p>
        </section>
        <script src=(assets::url("/calibrate.js", calibrate_js::BODY)) defer="defer"></script>
    })
}
