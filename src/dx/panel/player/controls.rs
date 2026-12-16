// Transport and MPD volume: the buttons a reader presses between tracks.
//
// Every button is a submit button of one form, so the browser's own answer -
// a form post to `/act/player/command` - is the page working without the
// client. With the client running, the press posts the same fields through
// `post::act` and the page stays where it is.
//
// `shuffle` and `repeat` exist in the MPD status the read carries, but the
// reference dashboard has no control for either (`src/app/frag/now.rs`), so the
// port does not invent one: parity first, flags as they come.

use dioxus::prelude::*;

use crate::dx::debounce::{VOLUME_SETTLE_MS, use_debounce};
use crate::dx::draft::Draft;
use crate::dx::flash::{FlashSlot, settle};
use crate::dx::held::Held;
use crate::dx::icons::Icon;
use crate::dx::nudge::Nudge;
use crate::dx::post;
use crate::dx::timer;

/// How long a press is believed before the Pi's own answer is: a track that
/// cannot start (an empty queue) must not leave the button lying.
const HOLD_MS: u32 = 3000;

/// A press the page shows before the Pi has answered: the state the reader had
/// (`from`) and the one the press asks for (`to`). It holds only while the
/// player still reports `from`, so the Pi's answer replaces it without a reset.
type Asked = Signal<Option<(bool, bool)>>;

/// The song a step lands on, when it can be known: `step` is `1` or `-1`.
/// Shuffle picks the next song itself, and the end of the queue without repeat
/// goes nowhere, so neither is guessed.
fn step_to(pos: i64, length: i64, repeat: bool, random: bool, step: i64) -> Option<i64> {
    if random || pos < 0 || length <= 0 || pos >= length {
        return None;
    }
    match pos + step {
        to if (0..length).contains(&to) => Some(to),
        _ if repeat => Some(if step > 0 { 0 } else { length - 1 }),
        _ => None,
    }
}

/// The transport: previous, play/pause, stop, next.
#[component]
pub fn Transport(
    playing: bool,
    song_pos: i64,
    length: i64,
    repeat: bool,
    random: bool,
    path: String,
) -> Element {
    let held = use_context::<Held>();
    let asked: Asked = use_signal(|| None);
    // Steps count from the song the page shows, so two quick presses go two
    // songs, and only to a song whose title the page already has.
    let shown_pos = held
        .show("queue:pos", &song_pos.to_string())
        .parse()
        .unwrap_or(song_pos);
    let jump = |step| {
        step_to(shown_pos, length, repeat, random, step).filter(|to| held.entry(*to).is_some())
    };
    let actual = playing;
    let playing = match asked() {
        Some((from, to)) if from == actual => to,
        _ => actual,
    };
    let transport = if playing { "pause" } else { "play" };
    // The reader a screen reader announces says what the press does, in the
    // same voice as the three beside it.
    let named = if playing { "Pause" } else { "Play" };
    rsx! {
        form {
            method: "post",
            action: "/act/player/command",
            class: "transport",
            onsubmit: move |evt: FormEvent| evt.prevent_default(),
            Command {
                command: "previous",
                icon: "previous",
                aria: "Previous",
                path: path.clone(),
                actual,
                asked,
                jump: jump(-1),
            }
            Command {
                command: transport,
                icon: transport,
                aria: named,
                class: "primary play",
                path: path.clone(),
                actual,
                asked,
            }
            Command { command: "stop", icon: "stop", aria: "Stop", path: path.clone(), actual, asked }
            Command {
                command: "next",
                icon: "next",
                aria: "Next",
                path: path.clone(),
                actual,
                asked,
                jump: jump(1),
            }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// One transport button: a submit button for the no-client path, a post of the
/// same field for the client.
#[component]
fn Command(
    command: String,
    icon: String,
    aria: String,
    #[props(default)] class: String,
    path: String,
    actual: bool,
    asked: Asked,
    #[props(default)] jump: Option<i64>,
) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let held = use_context::<Held>();
    rsx! {
        button {
            r#type: "submit",
            name: "command",
            value: "{command}",
            class: "{class}",
            "aria-label": "{aria}",
            onclick: move |evt: MouseEvent| {
                evt.prevent_default();
                let command = command.clone();
                let path = path.clone();
                // The icon moves on the press; the Pi is told after.
                let target = match command.as_str() {
                    "play" => Some(true),
                    "pause" | "stop" => Some(false),
                    _ => None,
                };
                let press = target.map(|to| (actual, to));
                if press.is_some() {
                    asked.set(press);
                }
                // A step shows the song it lands on, until the Pi has moved.
                let stepped = jump.map(|pos| held.ask("queue:pos", pos.to_string()));
                spawn(async move {
                    let outcome = post::act(
                        "/act/player/command",
                        &[("command", command), ("next", path)],
                    )
                    .await;
                    let good = outcome.good();
                    settle(outcome, nudge, slot);
                    if let Some(stepped) = stepped {
                        stepped.answered(good).await;
                    }
                    if press.is_some() {
                        if good {
                            timer::millis(HOLD_MS).await;
                        }
                        // A later press owns the slot now; leave its answer be.
                        if *asked.peek() == press {
                            asked.set(None);
                        }
                    }
                });
            },
            Icon { name: icon }
        }
    }
}

/// MPD's own volume, which is the player's gain and not the Pi's mixer: the two
/// are separate controls because a card can be loud while MPD is quiet.
#[component]
pub fn Volume(volume: i64, level: Signal<Draft<i64>>, path: String) -> Element {
    let slot = use_context::<FlashSlot>();
    let nudge = use_context::<Nudge>();
    let debounce = use_debounce();
    let shown = *level.cloned().show();
    // A player that has no volume to report (-1) shows the slider at zero; the
    // draft takes over as soon as the reader moves it.
    let value = if volume >= 0 { shown } else { 0 };
    let submit_path = path.clone();
    let input_path = path.clone();
    rsx! {
        form {
            method: "post",
            action: "/act/player/volume",
            class: "row",
            onsubmit: move |evt: FormEvent| {
                evt.prevent_default();
                send_level(level, submit_path.clone(), nudge, slot);
            },
            label { r#for: "mpd-level", "MPD volume" }
            input {
                id: "mpd-level",
                r#type: "range",
                name: "level",
                min: "0",
                max: "100",
                // The reader's value while unsent: the same number under the
                // finger as the one the badge shows, once it is sent.
                value: "{value}",
                // The level goes out once the slider rests: no button to press.
                oninput: move |evt| {
                    let value = evt.value().parse().unwrap_or(0);
                    level.with_mut(|draft| draft.edited(value));
                    let path = input_path.clone();
                    debounce.after(VOLUME_SETTLE_MS, move || send_level(level, path, nudge, slot));
                },
            }
            input { r#type: "hidden", name: "next", value: "{path}" }
        }
    }
}

/// Send what the slider shows now and keep it there until the Pi answers; a
/// refusal gives the slider back to the value the player holds.
fn send_level(mut level: Signal<Draft<i64>>, path: String, nudge: Nudge, slot: FlashSlot) {
    let value = *level.peek().show();
    spawn(async move {
        let outcome = post::act(
            "/act/player/volume",
            &[("level", value.to_string()), ("next", path)],
        )
        .await;
        level.with_mut(|draft| {
            if outcome.good() {
                draft.submitted(value)
            } else {
                draft.rejected()
            }
        });
        settle(outcome, nudge, slot);
    });
}

#[cfg(test)]
mod tests {
    use super::step_to;

    /// A step is drawn only where the Pi will land it: inside the queue, wrapped
    /// when repeat is on, and never guessed under shuffle.
    #[test]
    fn a_step_lands_only_where_the_player_would() {
        assert_eq!(step_to(2, 5, false, false, 1), Some(3));
        assert_eq!(step_to(2, 5, false, false, -1), Some(1));
        assert_eq!(step_to(4, 5, false, false, 1), None, "past the end stops");
        assert_eq!(step_to(0, 5, false, false, -1), None);
        assert_eq!(step_to(4, 5, true, false, 1), Some(0), "repeat wraps");
        assert_eq!(step_to(0, 5, true, false, -1), Some(4));
        assert_eq!(step_to(2, 5, false, true, 1), None, "shuffle picks its own");
        assert_eq!(step_to(-1, 5, false, false, 1), None, "nothing is current");
        assert_eq!(step_to(0, 0, true, false, 1), None, "an empty queue");
    }
}
