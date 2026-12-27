// The audio panel: every output the player's sound leaves by - the wired
// headphone/DAC card and each Bluetooth speaker - with its volume and its delay
// together in one block, so one tab sets both.
//
// The markup is the one the deployed dashboard showed - the same card, the
// same headings, the same seven forms carrying the same field names - so a
// reader's page keeps its shape when the front-end changes, and the parity gate
// can hold the port to the capture.
//
// Three rules make the controls usable from a phone:
//  * a number the reader is choosing is theirs until it is sent, so a poll can
//    never put the server's value back under the finger (`Draft`);
//  * a press posts its form by fetch and stays where the reader is, so the tab
//    does not reload and the card keeps its place on the screen;
//  * every form still posts itself when the client has not hydrated, and the
//    action's own `303` carries the answer back to the page it came from.
//
// The card is the DAC knob; MPD's software volume is in the now-playing panel.
// The topcoat page polled this panel as a fragment and filled the AirPlay frame
// count from a second route, because rebuilding the markup moved the sliders.
// The port's poll feeds signals, so the count rides in the same answer and the
// panel is one form-free fragment endpoint fewer.

use std::collections::BTreeMap;

use dioxus::prelude::*;

use crate::dx::api;
use crate::dx::debounce::{SETTLE_MS, use_debounce};
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::{Held, Press};
use crate::dx::nudge::Nudge;
use crate::dx::panel::dial::DelayDial;
use crate::dx::poll;
use crate::dx::post;
use crate::dx::read::audio::{Airplay, BtControl, ChoiceRead, Sink, ToneRead};
use crate::dx::read::{AudioRead, Read};
use crate::dx::routes::Route;

/// The headphone/DAC stage delay found by ear to line the wired output up with the Bluetooth speakers; the dial marks it in red.
const ALIGNED_DELAY_MS: Option<i64> = Some(600);

#[component]
pub fn Audio() -> Element {
    let shown = poll::live(5, api::panel_audio)?;
    // The first answer seeds the drafts, so the markup the server sends already
    // carries the real numbers: a page without the client is not a page whose
    // sliders jump from zero once hydration lands.
    let boot = shown().map(|read| read.value).unwrap_or_default();
    let mut level = use_signal(|| Draft::new(boot.status.level.unwrap_or(-1)));
    let mut stage_level = use_signal(|| Draft::new(i64::from(boot.stage.stage.level)));
    let mut stage_delay = use_signal(|| Draft::new(i64::from(boot.stage.stage.delay_ms)));
    // One draft per speaker, keyed by the label the panel shows. A speaker the
    // router has never listed gets its row's draft on the answer that lists it.
    let mut delays = use_signal(BTreeMap::<String, Draft<i64>>::new);
    // One draft per Bluetooth speaker's own (AVRCP) volume, keyed by the
    // control's name; a speaker whose link is shut has no control and no row.
    let mut bt_levels = use_signal(|| {
        boot.levels
            .iter()
            .map(|control| {
                (
                    control.name.clone(),
                    Draft::new(control.level.unwrap_or(100)),
                )
            })
            .collect::<BTreeMap<String, Draft<i64>>>()
    });

    // Every answer feeds the controls, and only the ones nobody is editing
    // move: `heard` is the rule, and this is the one place it is applied.
    use_effect(move || {
        if let Some(read) = shown() {
            level.with_mut(|draft| draft.heard(read.value.status.level.unwrap_or(-1)));
            stage_level.with_mut(|draft| draft.heard(i64::from(read.value.stage.stage.level)));
            stage_delay.with_mut(|draft| draft.heard(i64::from(read.value.stage.stage.delay_ms)));
            bt_levels.with_mut(|map| {
                for control in &read.value.levels {
                    let value = control.level.unwrap_or(100);
                    match map.get_mut(&control.name) {
                        Some(draft) => draft.heard(value),
                        None => {
                            map.insert(control.name.clone(), Draft::new(value));
                        }
                    }
                }
            });
            delays.with_mut(|map| {
                for sink in &read.value.sinks {
                    match map.get_mut(&sink.label) {
                        Some(draft) => draft.heard(i64::from(sink.delay_ms)),
                        None => {
                            map.insert(sink.label.clone(), Draft::new(i64::from(sink.delay_ms)));
                        }
                    }
                }
            });
        }
    });

    let path = use_route::<Route>().to_string();
    rsx! {
        match shown() {
            None => rsx! {
                section { class: "card",
                    p { class: "muted", "reading the host…" }
                }
            },
            Some(read) => rsx! {
                Card { read, level, stage_level, stage_delay, delays, bt_levels, path }
            },
        }
    }
}

/// The card itself. Split from the poll so the markup reads as the page does.
#[component]
fn Card(
    read: Read<AudioRead>,
    level: Signal<Draft<i64>>,
    stage_level: Signal<Draft<i64>>,
    stage_delay: Signal<Draft<i64>>,
    delays: Signal<BTreeMap<String, Draft<i64>>>,
    bt_levels: Signal<BTreeMap<String, Draft<i64>>>,
    path: String,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let error = read.error.clone();
    let AudioRead {
        status,
        stage,
        airplay,
        sinks,
        outputs,
        max_delay_ms,
        levels: controls,
        tone,
    } = read.value;

    // Each button below draws the state its last press asked for until the Pi
    // has answered, so a tap is seen on the tap.
    let shown_card = held.show(
        "card",
        &status
            .default_card
            .map(|index| index.to_string())
            .unwrap_or_default(),
    );
    let cards = status.cards;
    let default_name = cards
        .iter()
        .find(|card| card.index.to_string() == shown_card)
        .map(|card| card.name.clone())
        .unwrap_or_else(|| "none detected".to_string());
    let muted = held.flag("mute", status.muted.unwrap_or(false));
    let mute_target = if muted { "0" } else { "1" };
    let mute_label = if muted { "Unmute" } else { "Mute" };
    let level_value = *level.cloned().show();
    let stage_level_value = *stage_level.cloned().show();

    let stage_state = if stage.ready { "live" } else { "waiting" };
    let stage_tone = if stage.ready { "good" } else { "bad" };
    let stage_error = stage.error.clone().unwrap_or_default();
    let stage_delay_value = *stage_delay.cloned().show();

    let airplay_state = if airplay.measuring {
        "measuring"
    } else if airplay.streaming {
        "streaming"
    } else if airplay.running {
        "idle"
    } else {
        "off"
    };
    let airplay_tone = if airplay.streaming { "good" } else { "" };
    let detail = airplay_detail(&airplay);
    let airplay_error = airplay.error.clone().unwrap_or_default();
    let frames = airplay.frames;
    let streaming = airplay.streaming;

    let send_stage_level = {
        let path = path.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            send_number(
                "/act/audio/level",
                "level",
                stage_level,
                path.clone(),
                nudge,
                slot,
            );
        }
    };
    let send_card_level = {
        let path = path.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            send_number(
                "/act/audio/volume",
                "level",
                level,
                path.clone(),
                nudge,
                slot,
            );
        }
    };
    let send_stage_delay = {
        let path = path.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            send_number(
                "/act/audio/delay",
                "delay_ms",
                stage_delay,
                path.clone(),
                nudge,
                slot,
            );
        }
    };

    rsx! {
        section { class: "card",
            div { class: "spread",
                h2 { "Card output" }
                span { class: "badge good", "{default_name}" }
            }
            if let Some(text) = error {
                p { class: "banner err", "{text}" }
            }
            div { class: "seg", role: "group", "aria-label": "Card output",
                for card in cards {
                    if card.index.to_string() == shown_card {
                        span { key: "{card.index}", class: "seg-item on", "aria-current": "true", "{card.name}" }
                    } else {
                        form {
                            key: "{card.index}",
                            method: "post",
                            action: "/act/audio/card",
                            input { r#type: "hidden", name: "card", value: "{card.index}" }
                            input { r#type: "hidden", name: "next", value: "{path}" }
                            button {
                                r#type: "submit",
                                class: "seg-item",
                                title: "Send the player's audio to this card",
                                onclick: {
                                    let index = card.index.to_string();
                                    let path = path.clone();
                                    move |evt: MouseEvent| {
                                        evt.prevent_default();
                                        let press = held.ask("card", index.clone());
                                        send_fields(
                                            "/act/audio/card",
                                            vec![("card", index.clone())],
                                            path.clone(),
                                            nudge,
                                            slot,
                                            Some(press),
                                        );
                                    }
                                },
                                "{card.name}"
                            }
                        }
                    }
                }
            }
            if tone.installed {
                Choices {
                    label: "Sound profile",
                    title: "Shape every output's sound",
                    action: "/act/audio/profile",
                    field: "profile",
                    extra: None,
                    current: tone.profile.clone(),
                    options: tone.profiles.clone(),
                    path: path.clone(),
                }
                for effect in tone.effects.clone() {
                    Choices {
                        key: "{effect.key}",
                        label: effect.label.clone(),
                        title: effect.hint.clone(),
                        action: "/act/audio/fx",
                        field: "choice",
                        extra: Some(("effect", effect.key.clone())),
                        current: effect.current.clone(),
                        options: effect.options.clone(),
                        path: path.clone(),
                    }
                }
                if tone.effects.iter().any(|e| (e.key == "reverb" || e.key == "enhance") && e.current != "off") {
                    p { class: "muted small", "Reverb and Enhance take the place of the sound profile and tone. Pick a profile or move a tone to switch them off; Spatial works with all of them." }
                }
            }
            div { class: "out",
                div { class: "spread",
                    span { class: "out-name", "Headphones / DAC" }
                    span { class: "badge {stage_tone}", title: "The delay stage's own player", "{stage_state}" }
                }
                if status.control.is_none() {
                    p { class: "empty", "No playback control on the active card — use the MPD volume above." }
                } else {
                    form {
                        method: "post",
                        action: "/act/audio/volume",
                        class: "row",
                        onsubmit: send_card_level,
                        span { class: "lbl", "Volume" }
                        Pair {
                            value: level_value,
                            max: 100,
                            name: "level",
                            on_input: move |value: i64| level.with_mut(|draft| draft.edited(value)),
                            on_settle: {
                                let path = path.clone();
                                move |_: i64| {
                                    send_number("/act/audio/volume", "level", level, path.clone(), nudge, slot)
                                }
                            },
                        }
                        input { r#type: "hidden", name: "next", value: "{path}" }
                    }
                    div { class: "spread",
                        span { class: "muted small", "{status.control.clone().unwrap_or_default()}" }
                        form { method: "post", action: "/act/audio/mute", class: "row",
                            input { r#type: "hidden", name: "muted", value: "{mute_target}" }
                            input { r#type: "hidden", name: "next", value: "{path}" }
                            button {
                                r#type: "submit",
                                class: "tiny",
                                onclick: {
                                    let muted = mute_target.to_string();
                                    let path = path.clone();
                                    move |evt: MouseEvent| {
                                        evt.prevent_default();
                                        let press = held.ask("mute", muted.clone());
                                        send_fields(
                                            "/act/audio/mute",
                                            vec![("muted", muted.clone())],
                                            path.clone(),
                                            nudge,
                                            slot,
                                            Some(press),
                                        );
                                    }
                                },
                                "{mute_label}"
                            }
                        }
                    }
                }
                form { method: "post", action: "/act/audio/level", class: "row", onsubmit: send_stage_level,
                    span { class: "lbl", "Stage level" }
                    Pair {
                        value: stage_level_value,
                        max: 100,
                        name: "level",
                        on_input: move |value: i64| stage_level.with_mut(|draft| draft.edited(value)),
                        on_settle: {
                            let path = path.clone();
                            move |_: i64| {
                                send_number("/act/audio/level", "level", stage_level, path.clone(), nudge, slot)
                            }
                        },
                    }
                    input { r#type: "hidden", name: "next", value: "{path}" }
                }
                form { method: "post", action: "/act/audio/delay", class: "row", onsubmit: send_stage_delay,
                    DelayDial {
                        value: stage_delay_value,
                        max: max_delay_ms,
                        mark: ALIGNED_DELAY_MS,
                        name: "delay_ms",
                        on_input: move |value: i64| stage_delay.with_mut(|draft| draft.edited(value)),
                        on_settle: {
                            let path = path.clone();
                            move |_: i64| {
                                send_number("/act/audio/delay", "delay_ms", stage_delay, path.clone(), nudge, slot)
                            }
                        },
                    }
                    input { r#type: "hidden", name: "next", value: "{path}" }
                }
                ToneRows { tone: tone.clone(), output: "card".to_string(), path: path.clone() }
                if !stage_error.is_empty() {
                    p { class: "muted small", "{stage_error}" }
                }
                p { class: "muted small",
                    "The stage sets this output's own level and holds it back, so the wired speakers can be lined up with a Bluetooth one (about a second late). "
                    a { href: "/calibrate", "Measure the delays with the phone" }
                }
            }
            div { class: "spread", style: "margin-top:16px",
                span { class: "muted small", "AirPlay" }
                span { class: "badge {airplay_tone}", "{airplay_state}" }
            }
            p { class: "muted small",
                "{detail}"
                if streaming {
                    span { " {frames} frames so far." }
                }
            }
            if !airplay.boost.options.is_empty() {
                Choices {
                    label: "Boost",
                    title: airplay.boost.hint.clone(),
                    action: "/act/audio/boost",
                    field: "choice",
                    extra: None,
                    current: airplay.boost.current.clone(),
                    options: airplay.boost.options.clone(),
                    path: path.clone(),
                }
            }
            for link in &airplay.bt {
                SinkRow {
                    key: "{link.label}",
                    volume: controls
                        .iter()
                        .find(|control| speaks_for(&control.name, &link.label))
                        .map(|control| volume_row(control, &bt_levels, &path, nudge, slot)),
                    trims: rsx! {
                        ToneRows { tone: tone.clone(), output: link.label.clone(), path: path.clone() }
                    },
                    label: link.label.clone(),
                    live: link.live,
                    // The row's own draft, so a poll that lands while the
                    // reader is dragging this speaker's slider leaves it alone.
                    delay: {
                        let label = &link.label;
                        delays
                            .read()
                            .get(label)
                            .map(|draft| *draft.show())
                            .unwrap_or_else(|| i64::from(knobs(&sinks, label).delay_ms))
                    },
                    enabled: held.flag(&sink_key(&link.label), knobs(&sinks, &link.label).enabled),
                    max_delay_ms,
                    path: path.clone(),
                    on_toggle: {
                        let label = link.label.clone();
                        let key = sink_key(&label);
                        let on = held.flag(&key, knobs(&sinks, &label).enabled);
                        let target = if on { "0" } else { "1" };
                        let target = target.to_string();
                        let path = path.clone();
                        move |_: ()| {
                            let press = held.ask(key.clone(), target.clone());
                            send_fields(
                                "/act/audio/sink",
                                vec![("label", label.clone()), ("enabled", target.clone())],
                                path.clone(),
                                nudge,
                                slot,
                                Some(press),
                            );
                        }
                    },
                    on_input: {
                        let label = link.label.clone();
                        move |value: i64| {
                            delays.with_mut(|map| match map.get_mut(&label) {
                                Some(draft) => draft.edited(value),
                                None => {
                                    let mut draft = Draft::new(value);
                                    draft.edited(value);
                                    map.insert(label.clone(), draft);
                                }
                            });
                        }
                    },
                    on_delay: {
                        let label = link.label.clone();
                        let path = path.clone();
                        move |value: i64| {
                            let label = label.clone();
                            let path = path.clone();
                            spawn(async move {
                                let outcome = post::act(
                                    "/act/audio/sink",
                                    &[
                                        ("label", label.clone()),
                                        ("delay_ms", value.to_string()),
                                        ("next", path.clone()),
                                    ],
                                )
                                .await;
                                let good = outcome.good();
                                delays.with_mut(|map| match map.get_mut(&label) {
                                    Some(draft) if good => draft.submitted(value),
                                    Some(draft) => draft.rejected(),
                                    None => {}
                                });
                                settle(outcome, nudge, slot);
                            });
                        }
                    },
                }
            }
            // A speaker that is playing but is not one the router lists has a
            // volume and no delay of its own.
            for control in controls
                .iter()
                .filter(|control| !airplay.bt.iter().any(|link| speaks_for(&control.name, &link.label)))
            {
                div { key: "{control.name}", class: "out",
                    div { class: "spread",
                        span { class: "out-name", "{control.name}" }
                        span { class: "badge good", "playing" }
                    }
                    {volume_row(control, &bt_levels, &path, nudge, slot)}
                }
            }
            if !outputs.is_empty() {
                div { class: "spread", style: "margin-top:16px",
                    span { class: "muted small", "Player outputs" }
                }
                p { class: "muted small", "Every speaker the player can reach." }
                for output in outputs {
                    {
                        let key = format!("output:{}", output.name);
                        let enabled = held.flag(&key, output.enabled);
                        rsx! {
                    div { key: "{output.name}", class: "row",
                        span { class: "mono small", "{output.name}" }
                        form { method: "post", action: "/act/audio/output",
                            input { r#type: "hidden", name: "name", value: "{output.name}" }
                            input {
                                r#type: "hidden",
                                name: "on",
                                value: if enabled { "0" } else { "1" }
                            }
                            input { r#type: "hidden", name: "next", value: "{path}" }
                            button {
                                r#type: "submit",
                                class: "tiny",
                                onclick: {
                                    let name = output.name.clone();
                                    let on = if enabled { "0" } else { "1" }.to_string();
                                    let path = path.clone();
                                    let key = key.clone();
                                    move |evt: MouseEvent| {
                                        evt.prevent_default();
                                        let press = held.ask(key.clone(), on.clone());
                                        send_fields(
                                            "/act/audio/output",
                                            vec![("name", name.clone()), ("on", on.clone())],
                                            path.clone(),
                                            nudge,
                                            slot,
                                            Some(press),
                                        );
                                    }
                                },
                                if enabled {
                                    "On"
                                } else {
                                    "Off"
                                }
                            }
                        }
                    }
                        }
                    }
                }
            }
            if !airplay_error.is_empty() {
                p { class: "muted small", "{airplay_error}" }
            }
        }
    }
}

/// One speaker: its badge, the switch that takes it in or out of the mix, and
/// its own delay.
#[component]
fn SinkRow(
    label: String,
    live: bool,
    delay: i64,
    enabled: bool,
    max_delay_ms: u32,
    path: String,
    on_toggle: EventHandler<()>,
    on_input: EventHandler<i64>,
    on_delay: EventHandler<i64>,
    volume: Option<Element>,
    trims: Element,
) -> Element {
    let tone = if live { "good" } else { "" };
    let target = if enabled { "0" } else { "1" };
    let target_word = if enabled { "off" } else { "on" };
    let toggle = if enabled { "On" } else { "Off" };
    let state = if enabled { "tiny on" } else { "tiny" };
    rsx! {
        div { class: "out",
            div { class: "spread",
                span { class: "badge {tone}", "{label}" }
                form { method: "post", action: "/act/audio/sink",
                    input { r#type: "hidden", name: "label", value: "{label}" }
                    input { r#type: "hidden", name: "enabled", value: "{target}" }
                    input { r#type: "hidden", name: "next", value: "{path}" }
                    button {
                        r#type: "submit",
                        class: "{state}",
                        "aria-pressed": "{enabled}",
                        title: "Tap to switch this speaker {target_word}",
                        onclick: move |evt: MouseEvent| {
                            evt.prevent_default();
                            on_toggle.call(());
                        },
                        "{toggle}"
                    }
                }
            }
            if let Some(volume) = volume {
                {volume}
            } else {
                p { class: "muted small", "Volume appears here while the speaker is playing." }
            }
            {trims}
            form {
                method: "post",
                action: "/act/audio/sink",
                class: "row",
                onsubmit: move |evt: FormEvent| {
                    evt.prevent_default();
                    on_delay.call(delay);
                },
                DelayDial {
                    value: delay,
                    max: max_delay_ms,
                    name: "delay_ms",
                    on_input,
                    on_settle: on_delay,
                }
                input { r#type: "hidden", name: "label", value: "{label}" }
                input { r#type: "hidden", name: "next", value: "{path}" }
            }
        }
    }
}

/// The name a speaker's on/off answer is held under.
fn sink_key(label: &str) -> String {
    format!("sink:{label}")
}

/// A trim as the panel writes it: `+3`, `-2`, and a bare `0`.
fn signed(db: i8) -> String {
    if db > 0 {
        format!("+{db}")
    } else {
        db.to_string()
    }
}

/// A segmented choice that posts the pick at once: the sound profile, each
/// effect (`extra` names which). The chosen one is drawn as plain text, the others as submit buttons
/// that fall back to a form post without the wasm client.
#[component]
fn Choices(
    label: String,
    title: String,
    action: &'static str,
    field: &'static str,
    extra: Option<(&'static str, String)>,
    current: String,
    options: Vec<ChoiceRead>,
    path: String,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    // One answer per choice: the profile, or one effect (named by `extra`).
    let key = match &extra {
        Some((_, value)) => format!("{action}:{value}"),
        None => action.to_string(),
    };
    let current = held.show(&key, &current);
    rsx! {
        div { class: "spread", style: "margin-top:12px",
            span { class: "muted small", "{label}" }
        }
        div { class: "seg", role: "group", "aria-label": "{label}",
            for option in options {
                if option.id == current {
                    span { key: "{option.id}", class: "seg-item on", "aria-current": "true", "{option.label}" }
                } else {
                    form {
                        key: "{option.id}",
                        method: "post",
                        action: "{action}",
                        input { r#type: "hidden", name: "{field}", value: "{option.id}" }
                        if let Some((name, value)) = extra.clone() {
                            input { r#type: "hidden", name: "{name}", value: "{value}" }
                        }
                        input { r#type: "hidden", name: "next", value: "{path}" }
                        button {
                            r#type: "submit",
                            class: "seg-item",
                            title: "{title}",
                            onclick: {
                                let id = option.id.clone();
                                let path = path.clone();
                                let extra = extra.clone();
                                let key = key.clone();
                                move |evt: MouseEvent| {
                                    evt.prevent_default();
                                    let press = held.ask(key.clone(), id.clone());
                                    let mut fields = vec![(field, id.clone())];
                                    fields.extend(extra.clone());
                                    send_fields(action, fields, path.clone(), nudge, slot, Some(press));
                                }
                            },
                            "{option.label}"
                        }
                    }
                }
            }
        }
    }
}

/// One output's sub bass, mid and super treble as steppers: each press is one dB and goes out
/// at once, so there is no draft to hold - the answer is the number. Nothing is
/// drawn when the equaliser is not installed or the output has no trims.
#[component]
fn ToneRows(tone: ToneRead, output: String, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    let Some(trim) = tone.trims.iter().find(|trim| trim.key == output) else {
        return rsx! {};
    };
    if !tone.installed {
        return rsx! {};
    }
    let max = tone.max_trim;
    let rows = [
        ("bass", "Sub bass", "31\u{2013}63 Hz", trim.bass),
        ("mid", "Mid", "250 Hz\u{2013}4 kHz", trim.mid),
        ("treble", "Super treble", "16 kHz", trim.treble),
    ];
    rsx! {
        for (field , label , range , heard) in rows {
            {
                // A press steps the number the reader sees, so two quick presses add up.
                let key = format!("trim:{output}:{field}");
                let value = held.show(&key, &heard.to_string()).parse().unwrap_or(heard);
                rsx! {
            div { key: "{field}", class: "row tone", title: "Added to the sound profile for this output",
                span { class: "lbl",
                    "{label}"
                    span { class: "hz", "{range}" }
                }
                for (step , sign , enabled) in [(-1_i8, "\u{2212}", value > -max), (1, "+", value < max)] {
                    form {
                        key: "{step}",
                        method: "post",
                        action: "/act/audio/trim",
                        input { r#type: "hidden", name: "output", value: "{output}" }
                        input { r#type: "hidden", name: field, value: "{value + step}" }
                        input { r#type: "hidden", name: "next", value: "{path}" }
                        button {
                            r#type: "submit",
                            class: "tiny",
                            disabled: !enabled,
                            "aria-label": "{label} {sign}1 dB",
                            onclick: {
                                let output = output.clone();
                                let path = path.clone();
                                let key = key.clone();
                                move |evt: MouseEvent| {
                                    evt.prevent_default();
                                    let to = (value + step).to_string();
                                    let press = held.ask(key.clone(), to.clone());
                                    send_fields(
                                        "/act/audio/trim",
                                        vec![("output", output.clone()), (field, to)],
                                        path.clone(),
                                        nudge,
                                        slot,
                                        Some(press),
                                    );
                                }
                            },
                            "{sign}"
                        }
                    }
                    if step < 0 {
                        span { class: "mono tone-db", "{signed(value)} dB" }
                    }
                }
            }
                }
            }
        }
    }
}

/// Whether a Bluetooth volume control belongs to a router sink: the control is
/// named after the device ("HOCO HC35 A2DP") and the sink after the alias
/// the router was given ("HOCO"), so the alias is found inside the name.
fn speaks_for(control: &str, label: &str) -> bool {
    let (control, label) = (control.to_lowercase(), label.to_lowercase());
    !label.is_empty() && (control.contains(&label) || label.contains(&control))
}

/// One speaker's volume: a slider that goes out once the reader rests, kept
/// as a draft because the speaker's own level is what a poll would otherwise
/// pull back under the finger.
fn volume_row(
    control: &BtControl,
    levels: &Signal<BTreeMap<String, Draft<i64>>>,
    path: &str,
    nudge: Nudge,
    slot: FlashSlot,
) -> Element {
    let mut levels = *levels;
    let name = control.name.clone();
    let level = levels
        .read()
        .get(&name)
        .map(|draft| *draft.show())
        .unwrap_or(control.level.unwrap_or(100));
    let path = path.to_string();
    rsx! {
        form {
            key: "{name}",
            method: "post",
            action: "/act/bluetooth/volume",
            class: "row",
            onsubmit: {
                let name = name.clone();
                let path = path.clone();
                move |evt: FormEvent| {
                    evt.prevent_default();
                    send_speaker_level(name.clone(), level, levels, path.clone(), nudge, slot);
                }
            },
            span { class: "lbl", "Volume" }
            Pair {
                value: level,
                max: 100,
                name: "level",
                on_input: {
                    let name = name.clone();
                    move |value: i64| {
                        levels.with_mut(|map| match map.get_mut(&name) {
                            Some(draft) => draft.edited(value),
                            None => {
                                let mut draft = Draft::new(value);
                                draft.edited(value);
                                map.insert(name.clone(), draft);
                            }
                        });
                    }
                },
                on_settle: {
                    let name = name.clone();
                    let path = path.clone();
                    move |value: i64| {
                        send_speaker_level(name.clone(), value, levels, path.clone(), nudge, slot)
                    }
                },
            }
            input { r#type: "hidden", name: "control", value: "{name}" }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// Send one speaker's level, and hand a refusal back to what the speaker holds.
fn send_speaker_level(
    control: String,
    value: i64,
    mut levels: Signal<BTreeMap<String, Draft<i64>>>,
    path: String,
    nudge: Nudge,
    slot: FlashSlot,
) {
    spawn(async move {
        let outcome = post::act(
            "/act/bluetooth/volume",
            &[
                ("control", control.clone()),
                ("level", value.to_string()),
                ("next", path),
            ],
        )
        .await;
        let good = outcome.good();
        levels.with_mut(|map| {
            if let Some(draft) = map.get_mut(&control) {
                if good {
                    draft.submitted(value);
                } else {
                    draft.rejected();
                }
            }
        });
        settle(outcome, nudge, slot);
    });
}

/// A number and its slider: one draft, so dragging moves the number and typing
/// moves the slider, and both show the same value a poll may not take back. The
/// value goes out once the reader rests, so there is no button to press.
#[component]
fn Pair(
    value: i64,
    max: u32,
    name: String,
    on_input: EventHandler<i64>,
    on_settle: EventHandler<i64>,
) -> Element {
    let debounce = use_debounce();
    let on_input = move |value: i64| {
        on_input.call(value);
        debounce.after(SETTLE_MS, move || on_settle.call(value));
    };
    rsx! {
        input {
            r#type: "range",
            min: "0",
            max: "{max}",
            value: "{value}",
            oninput: move |evt: FormEvent| {
                on_input(evt.value().parse().unwrap_or(0));
            },
        }
        input {
            r#type: "number",
            class: "num",
            name: "{name}",
            min: "0",
            max: "{max}",
            step: "1",
            value: "{value}",
            oninput: move |evt: FormEvent| {
                on_input(evt.value().parse().unwrap_or(0));
            },
        }
    }
}

/// One number control's submit: send what the field shows, keep it under the
/// finger, and hand a refusal back to the value the server holds.
fn send_number(
    action: &'static str,
    field: &'static str,
    mut draft: Signal<Draft<i64>>,
    path: String,
    nudge: Nudge,
    slot: FlashSlot,
) {
    let value = *draft.cloned().show();
    spawn(async move {
        let outcome = post::act(action, &[(field, value.to_string()), ("next", path)]).await;
        let good = outcome.good();
        draft.with_mut(|draft| {
            if good {
                draft.submitted(value);
            } else {
                draft.rejected();
            }
        });
        settle(outcome, nudge, slot);
    });
}

/// One press that is only buttons and hidden fields: post them and stay where
/// the reader is.
fn send_fields(
    action: &'static str,
    fields: Vec<(&'static str, String)>,
    path: String,
    nudge: Nudge,
    slot: FlashSlot,
    press: Option<Press>,
) {
    spawn(async move {
        let mut sent = fields;
        sent.push(("next", path));
        let outcome = post::act(action, &sent).await;
        let good = outcome.good();
        settle(outcome, nudge, slot);
        if let Some(press) = press {
            press.answered(good).await;
        }
    });
}

/// The knobs the host keeps for a speaker, or the ones it would start it with:
/// on, and level with the wired output until someone moves it.
fn knobs(sinks: &[Sink], label: &str) -> Sink {
    sinks
        .iter()
        .find(|sink| sink.label == label)
        .cloned()
        .unwrap_or(Sink {
            label: label.to_string(),
            enabled: true,
            delay_ms: 0,
        })
}

/// `a`, `a and b`, `a, b, and c` - small lists read better than a join.
fn names(list: &[&str]) -> String {
    match list {
        [] => "nothing".to_string(),
        [one] => (*one).to_string(),
        [first, second] => format!("{first} and {second}"),
        _ => format!(
            "{}, and {}",
            list[..list.len() - 1].join(", "),
            list[list.len() - 1]
        ),
    }
}

/// What the router is doing, in one sentence: a chip run holding the outputs,
/// a stopped run, or which speakers are open and which are not.
fn airplay_detail(airplay: &Airplay) -> String {
    let live: Vec<&str> = airplay
        .bt
        .iter()
        .filter(|link| link.live)
        .map(|link| link.label.as_str())
        .collect();
    let dead: Vec<&str> = airplay
        .bt
        .iter()
        .filter(|link| !link.live)
        .map(|link| link.label.as_str())
        .collect();
    if airplay.measuring {
        "The chirp run is holding the outputs while it measures. A receiver that starts from a stopped run takes them back; Apply or Start over on the measure page hands them back at once.".to_string()
    } else if !airplay.streaming {
        "The receiver plays into a loopback; when AirPlay starts the router takes the card over and MPD stops.".to_string()
    } else if airplay.wired && live.is_empty() && dead.is_empty() {
        "Playing to the wired output only — no Bluetooth sink is configured.".to_string()
    } else if airplay.wired && dead.is_empty() {
        format!(
            "Playing to the wired output (delayed and levelled here) and to {}.",
            names(&live)
        )
    } else if airplay.wired && live.is_empty() {
        format!(
            "Playing to the wired output only: {} not open.",
            names(&dead)
        )
    } else if airplay.wired {
        format!(
            "Playing to the wired output and to {}; {} not open.",
            names(&live),
            names(&dead)
        )
    } else if !live.is_empty() {
        format!(
            "Playing to {} only: the wired card is not open.",
            names(&live)
        )
    } else {
        "Streaming, but no output opened — see the error below.".to_string()
    }
}

/// The panel rendered with one of every row, for the parity gate. A page on a
/// machine with no Bluetooth speaker has no sink row to post from, and the
/// capture's page was the Pi's, which had two - so the gate reads the panel
/// itself rather than a page whose rows belong to the host it runs on.
#[cfg(all(test, feature = "server"))]
pub(crate) fn rendered_panel() -> String {
    dioxus::ssr::render_element(rsx! {
        Harness { read: one_of_every_row() }
    })
}

/// The read the gate renders: two cards with a mixer, a live stage, a streaming
/// router with a speaker open and one shut, and MPD's two outputs.
#[cfg(all(test, feature = "server"))]
fn one_of_every_row() -> Read<AudioRead> {
    use crate::dx::read::audio::{
        Airplay, Audio, Card as Card_, Link, Output, Sink as Knobs, Stage, StageStatus,
    };
    Read::ok(AudioRead {
        status: Audio {
            cards: vec![
                Card_ {
                    index: 0,
                    name: "Loopback".to_string(),
                    usb: false,
                },
                Card_ {
                    index: 1,
                    name: "vc4hdmi".to_string(),
                    usb: false,
                },
            ],
            default_card: Some(0),
            control: Some("PCM".to_string()),
            level: Some(70),
            muted: Some(false),
        },
        stage: StageStatus {
            stage: Stage {
                level: 90,
                delay_ms: 120,
            },
            ready: true,
            error: None,
        },
        airplay: Airplay {
            running: true,
            streaming: true,
            wired: true,
            bt: vec![
                Link {
                    label: "hoco".to_string(),
                    live: true,
                },
                Link {
                    label: "btr5".to_string(),
                    live: false,
                },
            ],
            frames: 42,
            boost: crate::dx::read::audio::EffectRead {
                key: "boost".to_string(),
                label: "Boost".to_string(),
                hint: "Gain on top of the iPad's volume".to_string(),
                current: "off".to_string(),
                options: vec![
                    crate::dx::read::audio::ChoiceRead { id: "off".to_string(), label: "Off".to_string() },
                    crate::dx::read::audio::ChoiceRead { id: "10".to_string(), label: "+10 dB".to_string() },
                ],
            },
            ..Airplay::default()
        },
        sinks: vec![
            Knobs {
                label: "hoco".to_string(),
                enabled: true,
                delay_ms: 300,
            },
            Knobs {
                label: "btr5".to_string(),
                enabled: false,
                delay_ms: 900,
            },
        ],
        outputs: vec![
            Output {
                name: "Card output".to_string(),
                enabled: true,
            },
            Output {
                name: "hoco".to_string(),
                enabled: false,
            },
        ],
        max_delay_ms: 3000,
        tone: crate::dx::read::audio::ToneRead {
            installed: true,
            profile: "music".to_string(),
            profiles: vec![
                crate::dx::read::audio::ChoiceRead {
                    id: "music".to_string(),
                    label: "Music".to_string(),
                },
                crate::dx::read::audio::ChoiceRead {
                    id: "night".to_string(),
                    label: "Night".to_string(),
                },
            ],
            trims: vec![
                crate::dx::read::audio::TrimRead {
                    key: "card".to_string(),
                    bass: 0,
                    mid: 0,
                    treble: -2,
                },
                crate::dx::read::audio::TrimRead {
                    key: "hoco".to_string(),
                    bass: 3,
                    mid: -1,
                    treble: 0,
                },
            ],
            effects: vec![
                crate::dx::read::audio::EffectRead {
                    key: "reverb".to_string(),
                    label: "Reverb".to_string(),
                    hint: "Add room".to_string(),
                    current: "off".to_string(),
                    options: vec![
                        crate::dx::read::audio::ChoiceRead {
                            id: "off".to_string(),
                            label: "Off".to_string(),
                        },
                        crate::dx::read::audio::ChoiceRead {
                            id: "hall".to_string(),
                            label: "Hall".to_string(),
                        },
                    ],
                },
                crate::dx::read::audio::EffectRead {
                    key: "space".to_string(),
                    label: "Spatial".to_string(),
                    hint: "Widen".to_string(),
                    current: "off".to_string(),
                    options: vec![
                        crate::dx::read::audio::ChoiceRead {
                            id: "off".to_string(),
                            label: "Off".to_string(),
                        },
                        crate::dx::read::audio::ChoiceRead {
                            id: "wide".to_string(),
                            label: "Wide".to_string(),
                        },
                    ],
                },
            ],
            max_trim: 10,
        },
        levels: vec![
            crate::dx::read::audio::BtControl {
                name: "hoco HC3 A2DP".to_string(),
                level: Some(80),
            },
            crate::dx::read::audio::BtControl {
                name: "Unlisted speaker".to_string(),
                level: None,
            },
        ],
    })
}

/// The panel without a host or a router: the drafts its card reads are made
/// here, and the two providers the card's controls settle into are mounted
/// empty so a press in the markup has somewhere to go.
#[cfg(all(test, feature = "server"))]
#[component]
fn Harness(read: Read<AudioRead>) -> Element {
    let boot = read.value.clone();
    let level = use_signal(|| Draft::new(boot.status.level.unwrap_or(-1)));
    let stage_level = use_signal(|| Draft::new(i64::from(boot.stage.stage.level)));
    let stage_delay = use_signal(|| Draft::new(i64::from(boot.stage.stage.delay_ms)));
    let delays = use_signal(|| {
        boot.sinks
            .iter()
            .map(|sink| (sink.label.clone(), Draft::new(i64::from(sink.delay_ms))))
            .collect::<BTreeMap<String, Draft<i64>>>()
    });
    let bt_levels = use_signal(|| {
        boot.levels
            .iter()
            .map(|control| {
                (
                    control.name.clone(),
                    Draft::new(control.level.unwrap_or(100)),
                )
            })
            .collect::<BTreeMap<String, Draft<i64>>>()
    });
    FlashSlot::provide(crate::format::Flash::default());
    Nudge::provide();
    Held::provide();
    rsx! {
        Card { read, level, stage_level, stage_delay, delays, bt_levels, path: "/".to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dx::read::audio::Link;

    fn link(label: &str, live: bool) -> Link {
        Link {
            label: label.to_string(),
            live,
        }
    }

    /// A control is named after the device and a sink after the router's alias,
    /// so the match is the alias found inside the name, whatever its case.
    #[test]
    fn a_volume_control_is_matched_to_its_sink_by_the_alias() {
        assert!(speaks_for("HOCO HC35 A2DP", "hoco"));
        assert!(speaks_for("Fosi Audio BT30D A2DP", "FOSI"));
        assert!(!speaks_for("HOCO HC35 A2DP", "fosi"));
        assert!(!speaks_for("HOCO HC35 A2DP", ""));
    }

    /// The sentence is assembled from counts of one, two and more, which is
    /// exactly where a join reads wrong.
    #[test]
    fn a_short_list_of_speakers_reads_as_a_sentence() {
        assert_eq!(names(&[]), "nothing");
        assert_eq!(names(&["hoco"]), "hoco");
        assert_eq!(names(&["hoco", "btr5"]), "hoco and btr5");
        assert_eq!(names(&["hoco", "btr5", "fosi"]), "hoco, btr5, and fosi");
    }

    /// The detail is the only place a reader learns why the wired card is not
    /// in the mix, so each state says its own thing.
    #[test]
    fn the_detail_says_what_the_mix_is() {
        let measuring = Airplay {
            running: true,
            streaming: true,
            measuring: true,
            wired: true,
            ..Airplay::default()
        };
        assert!(airplay_detail(&measuring).contains("chirp run"));

        let stopped = Airplay::default();
        assert!(airplay_detail(&stopped).contains("loopback"));

        let only_wired = Airplay {
            running: true,
            streaming: true,
            wired: true,
            bt: vec![link("hoco", false)],
            ..Airplay::default()
        };
        assert_eq!(
            airplay_detail(&only_wired),
            "Playing to the wired output only: hoco not open."
        );

        let both = Airplay {
            running: true,
            streaming: true,
            wired: true,
            bt: vec![link("hoco", true), link("btr5", true)],
            ..Airplay::default()
        };
        assert_eq!(
            airplay_detail(&both),
            "Playing to the wired output (delayed and levelled here) and to hoco and btr5."
        );

        let no_output = Airplay {
            running: true,
            streaming: true,
            ..Airplay::default()
        };
        assert!(airplay_detail(&no_output).contains("no output opened"));
    }
}
