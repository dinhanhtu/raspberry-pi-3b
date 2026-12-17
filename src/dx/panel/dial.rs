// A delay as a dial: turn it to move through the range, nudge it by a
// millisecond or ten for the last bit.
//
// A speaker's delay runs from nothing to a few seconds and is tuned by ear to a
// millisecond, which a thumb cannot do on a slider the width of a phone. The
// dial gives the coarse move (one sweep is the whole range, snapped to a
// `SNAP_MS` step); the four buttons give the fine one. The number field stays,
// carrying the form's `delay_ms` and taking a typed value.
//
// The dial is pointer-driven. A touch keeps delivering moves to the dial it
// started on; a mouse is followed by a transparent sheet laid over the page for
// as long as the button is down, so the turn does not stop at the dial's edge.

use dioxus::prelude::*;

use crate::dx::debounce::{SETTLE_MS, use_debounce};

/// The dial's size in CSS pixels; `.dial` in the stylesheet is the same.
const SIZE: f64 = 128.0;
const RADIUS: f64 = 52.0;
/// The arc runs 270 degrees: from the lower left, over the top, to the lower
/// right, leaving the bottom open for the readout's weight.
const SWEEP: f64 = 270.0;
/// The coarse step the dial snaps to.
const SNAP_MS: i64 = 5;

/// A delay: the dial, the fine buttons and the typed number. `mark` puts a red
/// dot on the arc at a delay worth finding again, such as one measured to line
/// the speakers up.
#[component]
pub fn DelayDial(
    value: i64,
    max: u32,
    #[props(default)] mark: Option<i64>,
    name: String,
    on_input: EventHandler<i64>,
    on_settle: EventHandler<i64>,
) -> Element {
    let debounce = use_debounce();
    let mut drag = use_signal(|| None::<(f64, f64)>);
    let max_ms = i64::from(max);
    // Every change - a turn, a button, a key, a typed number - lands here: it
    // moves the draft at once and sends once the reader stops.
    let change = move |next: i64| {
        let next = next.clamp(0, max_ms);
        on_input.call(next);
        debounce.after(SETTLE_MS, move || on_settle.call(next));
    };
    let turn = move |evt: PointerEvent| {
        if let Some(center) = drag() {
            let at = evt.client_coordinates();
            change(value_at(center, (at.x, at.y), value, max_ms));
        }
    };
    let release = move |_: PointerEvent| drag.set(None);
    let fraction = if max_ms > 0 {
        value.clamp(0, max_ms) as f64 / max_ms as f64
    } else {
        0.0
    };
    let track = arc(0.0, SWEEP);
    let fill = arc(0.0, SWEEP * fraction);
    let (thumb_x, thumb_y) = point(SWEEP * fraction);
    let mark_at = mark.and_then(|ms| mark_point(ms, max_ms));

    rsx! {
        div { class: "dial-wrap",
            div {
                class: "dial",
                role: "slider",
                tabindex: "0",
                "aria-label": "Delay in milliseconds",
                "aria-valuemin": "0",
                "aria-valuemax": "{max_ms}",
                "aria-valuenow": "{value}",
                onpointerdown: move |evt: PointerEvent| {
                    let client = evt.client_coordinates();
                    let inside = evt.element_coordinates();
                    let center = (client.x - inside.x + SIZE / 2.0, client.y - inside.y + SIZE / 2.0);
                    drag.set(Some(center));
                    change(value_at(center, (client.x, client.y), value, max_ms));
                },
                onpointermove: turn,
                onpointerup: release,
                onpointercancel: release,
                onkeydown: move |evt: KeyboardEvent| {
                    let step = if evt.modifiers().shift() { 10 } else { 1 };
                    let next = match evt.key() {
                        Key::ArrowRight | Key::ArrowUp => value + step,
                        Key::ArrowLeft | Key::ArrowDown => value - step,
                        Key::PageUp => value + 100,
                        Key::PageDown => value - 100,
                        Key::Home => 0,
                        Key::End => max_ms,
                        _ => return,
                    };
                    evt.prevent_default();
                    change(next);
                },
                svg { view_box: "0 0 {SIZE} {SIZE}", "aria-hidden": "true",
                    path { class: "dial-track", d: "{track}" }
                    path { class: "dial-fill", d: "{fill}" }
                    circle { class: "dial-thumb", cx: "{thumb_x:.2}", cy: "{thumb_y:.2}", r: "7" }
                    // After the thumb: the dial rests on the mark when it is set to it, and the thumb must not hide it.
                    if let Some((x, y)) = mark_at {
                        circle { class: "dial-mark", cx: "{x:.2}", cy: "{y:.2}", r: "4" }
                    }
                }
                span { class: "dial-value",
                    b { "{value}" }
                    small { "ms" }
                }
            }
            if drag().is_some() {
                div { class: "dial-sheet", onpointermove: turn, onpointerup: release, onpointercancel: release }
            }
            div { class: "dial-steps",
                for (label, by) in [("−10", -10_i64), ("−1", -1)] {
                    button {
                        key: "{label}",
                        r#type: "button",
                        class: "tiny",
                        "aria-label": "{label} milliseconds",
                        onclick: move |_| change(value + by),
                        "{label}"
                    }
                }
                input {
                    r#type: "number",
                    class: "num",
                    name: "{name}",
                    min: "0",
                    max: "{max}",
                    step: "1",
                    value: "{value}",
                    "aria-label": "Delay in milliseconds, typed",
                    oninput: move |evt: FormEvent| change(evt.value().parse().unwrap_or(0)),
                }
                for (label, by) in [("+1", 1_i64), ("+10", 10)] {
                    button {
                        key: "{label}",
                        r#type: "button",
                        class: "tiny",
                        "aria-label": "{label} milliseconds",
                        onclick: move |_| change(value + by),
                        "{label}"
                    }
                }
            }
        }
    }
}

/// Degrees from the top, clockwise, to a point on the circle.
fn point(degrees: f64) -> (f64, f64) {
    let angle = (degrees - SWEEP / 2.0).to_radians();
    let center = SIZE / 2.0;
    (center + RADIUS * angle.sin(), center - RADIUS * angle.cos())
}

/// Where a marked delay sits on the arc; none when it is outside the range.
fn mark_point(ms: i64, max: i64) -> Option<(f64, f64)> {
    (max > 0 && (0..=max).contains(&ms)).then(|| point(SWEEP * ms as f64 / max as f64))
}

/// The SVG path of the arc from `from` to `to` degrees along the sweep.
fn arc(from: f64, to: f64) -> String {
    let (x0, y0) = point(from);
    let (x1, y1) = point(to);
    let large = u8::from(to - from > 180.0);
    format!("M {x0:.2} {y0:.2} A {RADIUS} {RADIUS} 0 {large} 1 {x1:.2} {y1:.2}")
}

/// The delay the finger points at. `center` and `at` are page coordinates, and
/// `previous` is the value now shown: a finger in the open gap at the bottom
/// holds whichever end it left by, so the dial does not jump from full to zero.
fn value_at(center: (f64, f64), at: (f64, f64), previous: i64, max: i64) -> i64 {
    let (dx, dy) = (at.0 - center.0, at.1 - center.1);
    if dx == 0.0 && dy == 0.0 {
        return previous;
    }
    // 0 degrees is straight up, positive is clockwise.
    let degrees = dx.atan2(-dy).to_degrees();
    let half = SWEEP / 2.0;
    let fraction = if degrees.abs() > half {
        if previous * 2 >= max { 1.0 } else { 0.0 }
    } else {
        (degrees + half) / SWEEP
    };
    let raw = (fraction * max as f64).round() as i64;
    ((raw + SNAP_MS / 2) / SNAP_MS * SNAP_MS).clamp(0, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CENTER: (f64, f64) = (100.0, 100.0);

    #[test]
    fn straight_up_is_the_middle_of_the_range() {
        assert_eq!(value_at(CENTER, (100.0, 40.0), 0, 3000), 1500);
    }

    #[test]
    fn the_ends_of_the_sweep_are_zero_and_full() {
        // Lower left is where the arc starts, lower right is where it ends.
        let left = (
            100.0 - 52.0 * std::f64::consts::FRAC_1_SQRT_2,
            100.0 + 52.0 * std::f64::consts::FRAC_1_SQRT_2,
        );
        let right = (
            100.0 + 52.0 * std::f64::consts::FRAC_1_SQRT_2,
            100.0 + 52.0 * std::f64::consts::FRAC_1_SQRT_2,
        );
        assert_eq!(value_at(CENTER, left, 900, 3000), 0);
        assert_eq!(value_at(CENTER, right, 900, 3000), 3000);
    }

    #[test]
    fn the_gap_at_the_bottom_keeps_the_end_the_finger_came_from() {
        let below = (100.0, 160.0);
        assert_eq!(value_at(CENTER, below, 2900, 3000), 3000);
        assert_eq!(value_at(CENTER, below, 100, 3000), 0);
    }

    #[test]
    fn a_turn_lands_on_a_step() {
        let value = value_at(CENTER, (130.0, 60.0), 0, 3000);
        assert_eq!(value % SNAP_MS, 0, "{value} is between steps");
    }

    #[test]
    fn a_mark_sits_on_the_arc_where_the_dial_would_put_that_delay() {
        assert_eq!(mark_point(1500, 3000), Some(point(SWEEP / 2.0)));
        assert_eq!(mark_point(0, 3000), Some(point(0.0)));
    }

    #[test]
    fn a_mark_outside_the_range_is_not_drawn() {
        assert_eq!(mark_point(3001, 3000), None);
        assert_eq!(mark_point(-1, 3000), None);
        assert_eq!(mark_point(600, 0), None);
    }

    #[test]
    fn the_thumb_and_the_arc_meet() {
        let (x, y) = point(SWEEP);
        assert!(arc(0.0, SWEEP).ends_with(&format!("{x:.2} {y:.2}")));
    }
}
