// The measurement page: line the speakers up with the phone's microphone.
//
// The markup is the `/calibrate` page the deployed dashboard showed. Its
// client script is `steps.rs` here: the phone, not the Pi, holds the
// microphone and the clock, so every measurement is a POST from the client and
// the page only shows what the steps write into `Bench`.
//
// Pressing a chirp button starts a stream that plays until the next tap, and
// that tap may land anywhere on the card - a wrapper catches the click - so the
// stop does not have to be aimed at a small button while the phone is held
// between two speakers.

mod bench;
mod mic;
mod steps;

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::nudge::Nudge;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::CalibRead;
use crate::dx::read::Read;
use bench::{Bench, Phase};

#[component]
pub fn Calibrate() -> Element {
    let shown = poll::live(5, api::panel_calib)?;
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Card { read }
            },
        }
    }
}

/// The topcoat page re-reads this on every load, and Start over was a reload.
fn hint_without_microphone(bench: Bench) {
    if !mic::has_microphone() {
        bench.place(
            "the microphone needs the https address; use a recording and the file pickers below",
        );
    }
}

/// Each speaker the page can measure and what its delay is now. While a run is
/// open the run's own list is the one to show: it soloes the speakers, so the
/// enabled set shrinks under the page mid-run.
fn speakers(read: &CalibRead) -> Vec<(String, u32)> {
    let listed = match &read.run {
        Some(run) => &run.knobs,
        None => &read.sinks,
    };
    listed
        .iter()
        .filter(|sink| sink.enabled)
        .map(|sink| {
            let now = read
                .sinks
                .iter()
                .find(|current| current.label == sink.label)
                .map_or(sink.delay_ms, |current| current.delay_ms);
            (sink.label.clone(), now)
        })
        .collect()
}

#[component]
fn Card(read: Read<CalibRead>) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let bench = Bench::new();
    // Server-rendered markup cannot know whether the browser has a microphone,
    // so the hint is written once the page is the browser's.
    use_effect(move || hint_without_microphone(bench));

    let max = read.value.max_delay_ms;
    let stage = read.value.stage.stage.delay_ms;
    let speakers = speakers(&read.value);
    let labels: Vec<String> = speakers.iter().map(|(label, _)| label.clone()).collect();
    let phase = (bench.phase)();
    // Only a step in flight disables the buttons: a disabled button swallows
    // the tap, and while a stream chirps a tap on any of them must still stop it.
    let busy = phase == Phase::Busy;
    let apply_enabled = !busy && (bench.can_apply)();
    let rows = (bench.rows)();
    let log = (bench.log)();
    let whereabouts = (bench.whereabouts)();
    let states = (bench.states)();
    let picks = (bench.picks)();
    let error = read.error.clone();

    rsx! {
        div {
            style: "display:contents",
            // Tap anywhere while chirping: the stream stops and the take is
            // measured. A button that starts a step claims the page first, so
            // the click that started a stream does not also stop it.
            onclick: move |_| {
                if let Some(stream) = bench.claim_chirping() {
                    spawn(steps::stop_chirps(bench, stream, max));
                }
            },
            section { class: "card",
                div { class: "spread",
                    h2 { "Align the delays" }
                    a { class: "muted small", href: "/", "Back to the player" }
                }
                if let Some(text) = error {
                    p { class: "banner err", "{text}" }
                }
                p { class: "muted small",
                    "Each speaker is late by its own amount and the wired output can only ever wait for the slowest one, so the delays have been a guess. This measures them: the Pi chirps over and over on the wired output and on one speaker, the phone records every copy, and the gap between each wired copy and its speaker copy is that speaker's delay - averaged over as many chirps as the take holds."
                }
                p { class: "muted small",
                    "Put the phone between the speakers at roughly the same distance from each, and turn both up. On the wired output the chirp is played "
                    span { id: "cal-stage", "{stage}" }
                    " ms late."
                }
                if speakers.is_empty() {
                    p { class: "muted small",
                        "No speaker is switched on, so there is nothing to line up. Switch one on in the "
                        a { href: "/system", "audio panel" }
                        "."
                    }
                } else {
                    div { class: "row",
                        button {
                            id: "cal-go",
                            r#type: "button",
                            disabled: busy,
                            onclick: move |_| {
                                if bench.claim_idle() {
                                    spawn(steps::measure_all(bench, max));
                                }
                            },
                            "Measure"
                        }
                        button {
                            id: "cal-apply",
                            r#type: "button",
                            class: "tiny",
                            disabled: !apply_enabled,
                            onclick: {
                                let labels = labels.clone();
                                move |_| {
                                    if bench.claim_idle() {
                                        spawn(steps::apply(bench, labels.clone(), max, nudge));
                                    }
                                }
                            },
                            "Apply"
                        }
                        form {
                            method: "post",
                            action: "/act/calibrate/cancel",
                            onsubmit: move |evt: FormEvent| {
                                evt.prevent_default();
                                bench.reset();
                                hint_without_microphone(bench);
                                spawn(async move {
                                    let outcome = post::act(
                                        "/act/calibrate/cancel",
                                        &[("next", "/calibrate".to_string())],
                                    )
                                    .await;
                                    settle(outcome, nudge, slot);
                                });
                            },
                            input { r#type: "hidden", name: "next", value: "/calibrate" }
                            button { r#type: "submit", class: "tiny", "Start over" }
                        }
                    }
                    p { id: "cal-where", class: "muted small", "{whereabouts}" }
                    for (label, now) in speakers.iter() {
                        div {
                            class: "row",
                            style: "margin-top:8px",
                            "data-cal-label": "{label}",
                            span { class: "mono small", "{label}" }
                            span { class: "muted small", "data-cal-now": "{label}", "{now} ms" }
                            span {
                                class: "muted small",
                                "data-cal-state": "idle",
                                "{states.get(label).cloned().unwrap_or_default()}"
                            }
                        }
                    }
                    p { class: "muted small", style: "margin-top:16px",
                        "A chirp button plays one audio file on a loop, five chirps in it with a gap between each, the same file on the wired output and on the speaker - "
                        a { class: "muted", href: "/act/calibrate/chirps.wav", "chirps.wav" }
                        " is that file, so you can hear what the phone is recording. A phone with a microphone measures on the second press; that press stops the chirps but not the stream, because a speaker that falls quiet drops its link and must wake again. Apply or Start over hand the outputs back. Without a microphone (or without https), chirp with a recorder app open and pick the recording below - five chirps a pass means the number is a median, not one lucky copy."
                    }
                    for (label, _) in speakers.iter() {
                        div { class: "row",
                            button {
                                r#type: "button",
                                class: "tiny",
                                "data-cal-play": "{label}",
                                onclick: {
                                    let label = label.clone();
                                    move |_| {
                                        if bench.claim_idle() {
                                            spawn(steps::chirp(bench, label.clone()));
                                        }
                                    }
                                },
                                if phase == Phase::Chirping(label.clone()) {
                                    "Stop {label}"
                                } else {
                                    "Chirp {label}"
                                }
                            }
                            label { class: "muted small",
                                "recording "
                                // A `key` only counts on the root of a loop body, so a one-item loop is how
                                // a pick rebuilds the input empty and lets the same file be chosen again.
                                for pick in [picks] {
                                    input {
                                        key: "{label}-{pick}",
                                        r#type: "file",
                                        accept: "audio/*",
                                        "data-cal-file": "{label}",
                                        onchange: {
                                            let label = label.clone();
                                            move |evt: FormEvent| {
                                                let Some(file) = evt.files().into_iter().next() else {
                                                    return;
                                                };
                                                if !bench.claim_idle() {
                                                    return;
                                                }
                                                let label = label.clone();
                                                spawn(async move {
                                                    match file.read_bytes().await {
                                                        Ok(bytes) => {
                                                            steps::from_file(bench, label, bytes.to_vec(), max).await;
                                                        }
                                                        Err(why) => {
                                                            bench.say(why.to_string());
                                                            bench.set_phase(Phase::Idle);
                                                        }
                                                    }
                                                });
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }
                    table { class: "list", style: "margin-top:16px",
                        thead {
                            tr {
                                th { "Speaker" }
                                th { "Heard" }
                                th { "New delay" }
                            }
                        }
                        tbody { id: "cal-results",
                            if rows.is_empty() {
                                tr { "data-cal-placeholder": "yes",
                                    td { class: "muted small", colspan: "3", "nothing measured yet" }
                                }
                            }
                            for row in rows.iter() {
                                tr { "data-cal-row": "{row.label}",
                                    td { "{row.label}" }
                                    td { "{row.heard}" }
                                    td { "{row.next}" }
                                }
                            }
                        }
                    }
                    p { id: "cal-log", class: "muted small", "{log}" }
                }
                p { class: "muted small",
                    "Measuring stops the player and leaves one speaker on. If you close this page mid-run, open it again and press Start over: the run puts the speakers back before it starts."
                }
                p { class: "muted small", "the wired output's ceiling is {max} ms" }
            }
        }
    }
}

/// The card with one speaker switched on, as the first poll answers it.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    rendered(speaker_read(&[("HOCO", true, 120)], None))
}

/// The card on a Pi with nothing switched on.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_without_speakers() -> String {
    rendered(speaker_read(&[("HOCO", false, 0)], None))
}

#[cfg(all(test, feature = "server"))]
fn rendered(read: CalibRead) -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: Read::ok(read) }
    })
}

/// The card without a host or a router: the two providers its buttons settle
/// into are mounted empty.
#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<CalibRead>) -> Element {
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    rsx! {
        Card { read }
    }
}

#[cfg(all(test, feature = "server"))]
fn speaker_read(
    sinks: &[(&str, bool, u32)],
    run: Option<crate::dx::read::calib::Run>,
) -> CalibRead {
    use crate::dx::read::audio::Sink;
    CalibRead {
        sinks: sinks
            .iter()
            .map(|(label, enabled, delay_ms)| Sink {
                label: label.to_string(),
                enabled: *enabled,
                delay_ms: *delay_ms,
            })
            .collect(),
        run,
        max_delay_ms: 3_000,
        ..CalibRead::default()
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use crate::dx::read::audio::Sink;
    use crate::dx::read::calib::Run;

    fn sink(label: &str, enabled: bool, delay_ms: u32) -> Sink {
        Sink {
            label: label.to_string(),
            enabled,
            delay_ms,
        }
    }

    #[test]
    fn only_the_speakers_switched_on_are_listed_with_the_delay_they_hold() {
        let read = speaker_read(&[("HOCO", true, 120), ("FOSI", false, 40)], None);
        assert_eq!(speakers(&read), [("HOCO".to_string(), 120)]);
    }

    #[test]
    fn an_open_run_keeps_listing_the_speakers_it_started_with() {
        // The run solos one speaker at a time, so the live sinks shrink to one;
        // the page must not drop the other row (and its button) mid-run.
        let run = Run {
            knobs: vec![sink("HOCO", true, 120), sink("FOSI", true, 40)],
            ..Run::default()
        };
        let mut read = speaker_read(&[("HOCO", true, 120), ("FOSI", false, 40)], Some(run));
        assert_eq!(speakers(&read).len(), 2);
        // The delay shown is the one now in force, not the one the run started at.
        read.sinks[1].delay_ms = 90;
        assert_eq!(speakers(&read)[1], ("FOSI".to_string(), 90));
    }
}
