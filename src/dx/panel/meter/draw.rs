// The two ways to draw a level: rails (flat or tall) and analog needles.
//
// Pure views of the `Channel`s the ballistics keep, so the geometry is tested
// without a browser.

use dioxus::prelude::*;

use super::ballistics::{AMBER_DB, Channel, FLOOR_DB, RED_DB, fraction};

/// The needle swings this far either side of straight up.
const SWING: f32 = 50.0;

/// How the peak reads under a channel: whole dB below full scale, or a dash when
/// nothing has played.
fn readout(peak: f32) -> String {
    if peak <= FLOOR_DB + 0.5 {
        return "–".into();
    }
    // `+ 0.0` turns a rounded -0 into 0.
    format!("{:.0}", peak.round() + 0.0)
}

pub(super) fn rails(vertical: bool, channels: [Channel; 2]) -> Element {
    let class = if vertical {
        "meter-rails tall"
    } else {
        "meter-rails"
    };
    rsx! {
        div { class: "{class}",
            for (name, channel) in ["L", "R"].into_iter().zip(channels) {
                div { key: "{name}", class: "meter-ch",
                    span { class: "meter-name", "{name}" }
                    div { class: "meter-rail",
                        div { class: "meter-track dim" }
                        div { class: "meter-track lit", style: "{lit(vertical, channel.level)}" }
                        span { class: "meter-tick", style: "{tick(vertical, channel.peak)}" }
                    }
                    span { class: "meter-db", "{readout(channel.peak)}" }
                }
            }
        }
    }
}

/// The lit part of a rail: the unlit end is clipped away.
fn lit(vertical: bool, level: f32) -> String {
    let off = 100.0 * (1.0 - fraction(level));
    if vertical {
        format!("clip-path: inset({off:.1}% 0 0 0)")
    } else {
        format!("clip-path: inset(0 {off:.1}% 0 0)")
    }
}

fn tick(vertical: bool, peak: f32) -> String {
    let at = 100.0 * fraction(peak);
    if vertical {
        format!("bottom: {at:.1}%")
    } else {
        format!("left: {at:.1}%")
    }
}

/// Degrees from straight up: the floor is the left end of the swing, full scale
/// the right.
fn angle(db: f32) -> f32 {
    -SWING + 2.0 * SWING * fraction(db)
}

/// The pivot and the scale's radius, in the gauge's own units.
const PIVOT: (f32, f32) = (60.0, 72.0);
const SCALE: f32 = 50.0;

fn on_scale(degrees: f32, radius: f32) -> (f32, f32) {
    let angle = degrees.to_radians();
    (
        PIVOT.0 + radius * angle.sin(),
        PIVOT.1 - radius * angle.cos(),
    )
}

/// A coloured stretch of the scale, from one level to another.
fn zone(from: f32, to: f32) -> String {
    let (x0, y0) = on_scale(angle(from), SCALE);
    let (x1, y1) = on_scale(angle(to), SCALE);
    format!("M {x0:.2} {y0:.2} A {SCALE} {SCALE} 0 0 1 {x1:.2} {y1:.2}")
}

pub(super) fn needles(channels: [Channel; 2]) -> Element {
    const MARKS: [(f32, &str); 5] = [
        (-36.0, "-36"),
        (-24.0, "-24"),
        (-12.0, "-12"),
        (-6.0, "-6"),
        (0.0, "0"),
    ];
    rsx! {
        div { class: "meter-needles",
            for (name, channel) in ["L", "R"].into_iter().zip(channels) {
                div { key: "{name}", class: "meter-ch",
                    svg { class: "gauge", view_box: "0 0 120 80", role: "img", "aria-label": "{name} level",
                        path { class: "zone good", d: zone(FLOOR_DB, AMBER_DB) }
                        path { class: "zone warn", d: zone(AMBER_DB, RED_DB) }
                        path { class: "zone bad", d: zone(RED_DB, 0.0) }
                        for (mark, text) in MARKS {
                            text {
                                key: "{text}",
                                class: "gauge-mark",
                                x: "{on_scale(angle(mark), SCALE + 11.0).0:.1}",
                                y: "{on_scale(angle(mark), SCALE + 11.0).1:.1}",
                                text_anchor: "middle",
                                "{text}"
                            }
                        }
                        text { class: "gauge-name", x: "4", y: "78", "{name}" }
                        circle {
                            class: "gauge-peak",
                            cx: "{PIVOT.0}",
                            cy: "{PIVOT.1 - SCALE}",
                            r: "2.6",
                            style: "transform: rotate({angle(channel.peak):.1}deg)",
                        }
                        line {
                            class: "gauge-needle",
                            x1: "{PIVOT.0}",
                            y1: "{PIVOT.1}",
                            x2: "{PIVOT.0}",
                            y2: "{PIVOT.1 - SCALE + 6.0}",
                            style: "transform: rotate({angle(channel.level):.1}deg)",
                        }
                        circle { class: "gauge-hub", cx: "{PIVOT.0}", cy: "{PIVOT.1}", r: "4" }
                    }
                    span { class: "meter-db", "{readout(channel.peak)}" }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needle_rests_at_the_left_end_and_full_scale_is_the_right() {
        assert_eq!(angle(FLOOR_DB), -SWING);
        assert_eq!(angle(0.0), SWING);
        assert_eq!(angle(FLOOR_DB / 2.0), 0.0, "half the scale is straight up");
    }

    #[test]
    fn a_scale_point_is_where_the_needle_would_point() {
        let (x, y) = on_scale(0.0, SCALE);
        assert_eq!((x, y), (PIVOT.0, PIVOT.1 - SCALE));
        let (x, _) = on_scale(SWING, SCALE);
        assert!(x > PIVOT.0, "a positive angle leans right");
    }

    #[test]
    fn a_rail_clips_what_is_not_lit_from_the_far_end() {
        assert_eq!(lit(false, FLOOR_DB), "clip-path: inset(0 100.0% 0 0)");
        assert_eq!(lit(false, 0.0), "clip-path: inset(0 0.0% 0 0)");
        assert_eq!(lit(true, FLOOR_DB / 2.0), "clip-path: inset(50.0% 0 0 0)");
    }

    #[test]
    fn the_readout_is_whole_db_a_dash_for_nothing_and_never_minus_zero() {
        assert_eq!(readout(FLOOR_DB), "–");
        assert_eq!(readout(-12.4), "-12");
        assert_eq!(readout(-0.2), "0");
    }
}
