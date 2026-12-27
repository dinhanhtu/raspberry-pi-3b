// Whether the wired speaker is switched on.
//
// MPD's "USB DAC" pipe is the only place the level meter can hear MPD, so that
// output stays enabled in MPD for good and "off" lives here instead: the delay
// stage still reads what MPD plays and meters it, and just does not hand it to
// the card. Switching MPD's output off would silence the meter for every
// Bluetooth speaker played on its own. Not saved: a restart turns the wired
// speaker back on, as cycling the pipe output at boot already did.

use std::sync::atomic::{AtomicBool, Ordering};

static MUTED: AtomicBool = AtomicBool::new(false);

pub fn muted() -> bool {
    MUTED.load(Ordering::Relaxed)
}

pub fn set_muted(muted: bool) {
    MUTED.store(muted, Ordering::Relaxed);
}
