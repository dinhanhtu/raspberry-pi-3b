// AirPlay fan-out: one receiver, two speakers.
//
// shairport-sync plays into a single ALSA device, and an ALSA `multi` has no
// delay — but a Bluetooth speaker reaches you ~1 s after the wired one, so the
// wired output has to be *held back* to line up. That is the same problem the
// MPD path solves in `shape.rs`, so this module reuses its ring, gain and
// knobs: shairport-sync writes into an ALSA loopback (`snd-aloop`), this thread
// captures that loopback, and hands the very same bytes to `aplay -D default`
// (delay + level, like the card output) and to `aplay -D bluealsa:…` (straight
// through; the speaker's AVRCP volume is its own control).
//
// AirPlay takes the outputs over: when a sender begins to play, the delay
// stage's card is released and MPD is stopped, so the A2DP transport and
// `default` are free; when the sender's session ends, both go back. The
// receiver's session is what decides that — its stream between tracks is
// keep-alive noise, not silence, so the audio level cannot tell.
//
// A sink never blocks this thread: `aplay`'s pipe is non-blocking and each sink
// keeps at most 100 ms of frames. A Bluetooth link that stalls drops its own
// frames (and is re-opened) instead of freezing the wired speakers.

use std::io::{Read, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::audio::repair_default;
use crate::host::{avsync, boost, shape, sinks};

const CHUNK: usize = 8_192;
/// A sink may hold this long; past it the sink is behind realtime and frames
/// are dropped rather than queued into a growing delay. A 250 ms window is
/// what a Pi 3B's SBC encoder needs to ride out a scheduling hiccup without
/// the Bluetooth speaker clicking; the wired sink is the one whose delay is
/// tuned, so queueing here costs nothing audible.
const MAX_PENDING: usize = 44_100;
/// The receiver writes `1` here while a sender session is up (its
/// `sessioncontrol` hooks). Between tracks it keeps streaming keep-alive
/// noise, so this file — not the audio level — says whether AirPlay owns the
/// outputs. `/run/pi-dash` is shared with the receiver user (mode 0666, from
/// `/etc/tmpfiles.d/pi-dash.conf`), and the dashboard's unit has PrivateTmp.
pub const SENDER_STATE: &str = "/run/pi-dash/airplay.state";
/// A marker whose audio stopped arriving (receiver crashed) is not trusted
/// forever.
const NO_DATA: Duration = Duration::from_secs(3);
/// How long a burst waits for its outputs to open before going out anyway.
const OPEN_WAIT: Duration = Duration::from_secs(4);
/// A sink that has taken nothing for this long is treated as gone.
const STALL: Duration = Duration::from_secs(3);
/// Time the delay stage gets to drop the card after `shape::release()`.
const STAGE_GRACE: Duration = Duration::from_millis(250);
/// Time BlueALSA gets to take the A2DP transport back after MPD stops.
const BT_GRACE: Duration = Duration::from_millis(400);
/// A player whose device will not open exits straight away; re-spawning it on
/// every frame would fork ten processes a second, so a dead sink waits this
/// long before it is tried again.
const REOPEN: Duration = Duration::from_secs(2);
/// One `default` repair every this often, however many sinks are failing.
const REPAIR_GAP: Duration = Duration::from_secs(2);

/// What the router needs to take the outputs over.
#[derive(Clone, Debug)]
pub struct Route {
    /// Loopback capture end (`hw:Loopback,1,0`); the receiver writes the
    /// matching playback end.
    pub capture: String,
    /// BlueALSA A2DP devices, in order; empty is wired-only. Each entry may
    /// carry a `label@` prefix that only names it in the panel.
    pub bt: Vec<String>,
    pub mpd_host: String,
    pub mpd_port: u16,
}

/// One Bluetooth sink as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BtLink {
    pub label: String,
    pub live: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub running: bool,
    pub streaming: bool,
    /// A chirp run owns the outputs, so a receiver waits behind it.
    pub measuring: bool,
    pub wired: bool,
    pub bt: Vec<BtLink>,
    pub frames: u64,
    pub error: Option<String>,
}

impl Status {
    fn idle() -> Status {
        Status {
            running: false,
            streaming: false,
            measuring: false,
            wired: false,
            bt: Vec::new(),
            frames: 0,
            error: None,
        }
    }
}

struct Inner {
    streaming: AtomicBool,
    wired: AtomicBool,
    /// One flag per configured Bluetooth sink, in `Route::bt` order.
    bt: Vec<AtomicBool>,
    labels: Vec<String>,
    frames: AtomicU64,
    error: Mutex<Option<String>>,
    repaired: Mutex<Option<Instant>>,
}

static INNER: OnceLock<Arc<Inner>> = OnceLock::new();

/// A burst waiting to be played in place of the receiver: the calibration's
/// chirp, which is the one sound this process makes on purpose.
struct Burst {
    /// Written once before the repeating part, or the whole burst when nothing
    /// repeats.
    head: Vec<u8>,
    /// The pattern written over and over after the head, empty for one burst.
    body: Vec<u8>,
    /// Bytes of `head` written so far.
    head_done: usize,
    /// Frames of `body` written so far, wrapped at its length.
    body_frames: u64,
    /// Frames written in total, which is what paces the stream; a rounding
    /// error cannot accumulate over a burst that never ends.
    sent: u64,
    /// When the first chunk went out.
    started: Option<Instant>,
    /// When the burst was queued: a sink that is still opening gets this long
    /// to come up before the chirp goes out without it.
    queued: Instant,
    /// When the stream was last handed something to say. Silence is a thing to
    /// say, so a page that stops chirping still tells the router it is there;
    /// this is what [`HOLD_MAX`] is measured from.
    touched: Instant,
    /// Whether this stream only holds the links warm rather than chirping: a
    /// run that has been stopped keeps the speakers awake, and a receiver that
    /// starts in the meantime takes the outputs back instead of playing into a
    /// card this stream is holding.
    holding: bool,
}

static BURST: Mutex<Option<Burst>> = Mutex::new(None);

/// Whether the queued stream is holding the links warm rather than chirping.
fn holding() -> bool {
    TESTING.load(Ordering::Relaxed)
        && BURST
            .lock()
            .is_ok_and(|slot| slot.as_ref().is_some_and(|b| b.holding))
}
static TESTING: AtomicBool = AtomicBool::new(false);
/// Since when the outputs have been fed without a gap, if they have.
static WARM: Mutex<Option<Instant>> = Mutex::new(None);
/// How long a stream with nothing new asked of it keeps the outputs before it
/// hands them back: a page left open on a measurement must not keep a Bluetooth
/// speaker playing silence for the rest of the day.
const HOLD_MAX: Duration = Duration::from_secs(600);

/// Hand the router something to play instead of the receiver: it takes the
/// outputs the way a sender's session does, plays `head` once and then `body`
/// over and over, until [`stop`] or [`HOLD_MAX`] with nothing more asked of it.
///
/// It never ends by itself, and that is the point: a burst that runs out hands
/// the outputs back, a Bluetooth speaker that has gone quiet drops its link and
/// has to wake again for the next chirp. A caller that wants a gap puts silence
/// in `body` instead of letting the stream stop, and gets a warm link back. A
/// second call replaces a stream still going.
pub fn stream(head: Vec<u8>, body: Vec<u8>) -> Result<(), String> {
    if body.is_empty() {
        return Err("a stream needs a body to repeat".into());
    }
    if head.len() % shape::FRAME != 0 || body.len() % shape::FRAME != 0 {
        return Err("the burst is not whole frames".into());
    }
    let mut slot = BURST.lock().map_err(|_| "the burst slot is poisoned")?;
    *slot = Some(Burst {
        head,
        body,
        head_done: 0,
        body_frames: 0,
        sent: 0,
        started: None,
        queued: Instant::now(),
        touched: Instant::now(),
        holding: false,
    });
    TESTING.store(true, Ordering::Relaxed);
    if let Ok(mut warm) = WARM.lock()
        && warm.is_none()
    {
        *warm = Some(Instant::now());
    }
    Ok(())
}

/// Keep the links warm with `body` instead of chirping: the measuring is over,
/// but a speaker that goes quiet closes its link and has to wake again. A
/// receiver that starts before the run is applied takes the outputs straight
/// back - a held link is not worth an AirPlay session with no card to play into.
pub fn hold(body: Vec<u8>) -> Result<(), String> {
    stream(Vec::new(), body)?;
    if let Ok(mut slot) = BURST.lock()
        && let Some(burst) = slot.as_mut()
    {
        burst.holding = true;
    }
    Ok(())
}

/// Stop the stream and hand the outputs back to the receiver. Returns whether
/// anything was playing.
pub fn stop() -> bool {
    let Ok(mut slot) = BURST.lock() else {
        return false;
    };
    let was = slot.take().is_some();
    TESTING.store(false, Ordering::Relaxed);
    if let Ok(mut warm) = WARM.lock() {
        *warm = None;
    }
    was
}

/// How long the router has been streaming without a gap. A speaker that has been
/// fed that whole time is already awake, so its next chirp needs no wake.
pub fn warm_for() -> Option<Duration> {
    let warm = *WARM.lock().ok()?.as_ref()?;
    Some(warm.elapsed())
}

/// Whether a burst is queued or going out. The panel greys out playback while
/// it is, because the burst owns the outputs.
pub fn testing() -> bool {
    TESTING.load(Ordering::Relaxed)
}

/// The next slice of the queued burst, paced so it plays at realtime: every
/// sink holds a bounded window and drops what overruns it, so a burst written
/// faster than it plays would lose its chirp.
fn burst_chunk(all_open: bool) -> Option<Vec<u8>> {
    let mut slot = BURST.lock().ok()?;
    let burst = slot.as_mut()?;
    // A player that is still opening would take the chirp as silence it never
    // heard: wait for every output, but not forever - a Bluetooth speaker that
    // is switched off must not hold the burst past the phone's recording.
    if burst.started.is_none() && !all_open && burst.queued.elapsed() < OPEN_WAIT {
        return None;
    }
    // A stream nobody has added to for ten minutes is a page that was left
    // open: give the outputs back rather than hold a speaker awake for it.
    if burst.touched.elapsed() > HOLD_MAX {
        *slot = None;
        TESTING.store(false, Ordering::Relaxed);
        if let Ok(mut warm) = WARM.lock() {
            *warm = None;
        }
        return None;
    }
    let started = *burst.started.get_or_insert_with(Instant::now);
    let due = started + Duration::from_micros(burst.sent * 1_000_000 / u64::from(shape::RATE));
    let now = Instant::now();
    if due > now {
        thread::sleep(due - now);
    }
    // One region per chunk, so the head-to-body seam is a chunk boundary and the
    // wrap is a whole number of frames: both lengths are.
    let out = if burst.head_done < burst.head.len() {
        let take = CHUNK.min(burst.head.len() - burst.head_done);
        let out = burst.head[burst.head_done..burst.head_done + take].to_vec();
        burst.head_done += take;
        out
    } else if !burst.body.is_empty() {
        let start = (burst.body_frames as usize * shape::FRAME) % burst.body.len();
        let take = CHUNK.min(burst.body.len() - start);
        let out = burst.body[start..start + take].to_vec();
        burst.body_frames += (take / shape::FRAME) as u64;
        out
    } else {
        // Only reachable with an empty body, which `stream` refuses: a stream
        // always has something to say, so this never ends one.
        return None;
    };
    burst.sent += (out.len() / shape::FRAME) as u64;
    Some(out)
}

pub fn status() -> Status {
    let Some(inner) = INNER.get() else {
        return Status::idle();
    };
    Status {
        running: true,
        streaming: inner.streaming.load(Ordering::Relaxed),
        measuring: testing(),
        wired: inner.wired.load(Ordering::Relaxed),
        bt: inner
            .labels
            .iter()
            .zip(&inner.bt)
            .map(|(label, live)| BtLink {
                label: label.clone(),
                live: live.load(Ordering::Relaxed),
            })
            .collect(),
        frames: inner.frames.load(Ordering::Relaxed),
        error: inner.error.lock().expect("airplay error lock").clone(),
    }
}

/// Start the router once. A missing loopback card only shows as a status
/// error; the dashboard keeps serving everything else.
pub fn start(route: Route) {
    if INNER.get().is_some() {
        return;
    }
    let inner = Arc::new(Inner {
        streaming: AtomicBool::new(false),
        wired: AtomicBool::new(false),
        bt: route.bt.iter().map(|_| AtomicBool::new(false)).collect(),
        labels: route.bt.iter().map(|entry| label(entry)).collect(),
        frames: AtomicU64::new(0),
        error: Mutex::new(None),
        repaired: Mutex::new(None),
    });
    let _ = INNER.set(inner.clone());
    thread::Builder::new()
        .name("airplay".into())
        .spawn(move || run(inner, route))
        .expect("airplay thread");
}

fn record(inner: &Inner, error: Option<String>) {
    *inner.error.lock().expect("airplay error lock") = error;
}

/// Re-pin ALSA "default" when the card it names is gone, at most once every
/// `REPAIR_GAP` — every sink that cannot open calls this, and a repair that
/// keeps failing must not write the file ten times a second.
fn try_repair(inner: &Inner) -> Option<u32> {
    let mut last = inner.repaired.lock().expect("repair lock");
    if last.is_some_and(|at: Instant| at.elapsed() < REPAIR_GAP) {
        return None;
    }
    *last = Some(Instant::now());
    let card = repair_default(Path::new("/proc/asound"), Path::new("/etc/asound.conf"));
    if card.is_some() {
        crate::host::audio::open_up_default();
    }
    card
}

fn run(inner: Arc<Inner>, route: Route) {
    loop {
        // `arecord` on a loopback never ends on its own, so it is restarted
        // only when it dies (card gone, module unloaded).
        let mut capture = match spawn_capture(&route.capture) {
            Ok(child) => child,
            Err(err) => {
                record(&inner, Some(format!("arecord {}: {err}", route.capture)));
                thread::sleep(Duration::from_millis(1_000));
                continue;
            }
        };
        session(&inner, &route, &mut capture);
        let _ = capture.kill();
        let _ = capture.wait();
        thread::sleep(Duration::from_millis(500));
    }
}

/// One capture lifetime: read, decide silence, feed both sinks.
fn session(inner: &Inner, route: &Route, capture: &mut Child) {
    let Some(mut source) = capture.stdout.take() else {
        record(inner, Some("arecord: no stdout".into()));
        return;
    };
    let mut carry: Vec<u8> = Vec::with_capacity(shape::FRAME);
    let mut ring = shape::Ring::default();
    let mut limiter = boost::Limiter::default();
    let mut wired = Sink::new("default");
    let mut bt: Vec<Sink> = route
        .bt
        .iter()
        .map(|entry| Sink::new(&play_device(entry)))
        .collect();
    let mut applied = usize::MAX;
    let mut primed = false;
    let mut last_read = Instant::now();
    let mut follower = avsync::Follower::new(Instant::now());

    loop {
        // A sink that stopped taking frames must not be left holding the card.
        wired.poll(&inner.wired, inner);
        for ((sink, live), name) in bt.iter_mut().zip(&inner.bt).zip(&inner.labels) {
            if sinks::get(name).enabled {
                sink.poll(live, inner);
            } else {
                // Switched off in the panel: it holds nothing and is closed, so
                // its A2DP link is free for another player.
                sink.close(live);
            }
        }
        let sender = sender_active();
        // A receiver starting while the stream only holds the links warm takes
        // the outputs back: the measuring is over, and a warm link is not worth
        // an AirPlay session that cannot open the card.
        if sender && holding() {
            stop();
            record(inner, None);
        }
        let pending = testing();
        let streaming = inner.streaming.load(Ordering::Relaxed);
        // Only while nothing plays: the receiver restarts to take the new offset.
        if !sender && !pending && !streaming {
            if let Some(seconds) = follower.due(shape::current().delay_ms, Instant::now()) {
                follower.applied(seconds);
                if let Err(err) = avsync::apply(seconds) {
                    record(inner, Some(err));
                }
            }
        }
        // A burst keeps the outputs taken until its last frame is out; then the
        // session ends the way a receiver's does.
        if streaming && !pending && (!sender || last_read.elapsed() > NO_DATA) {
            end(&mut wired, &mut bt, inner);
            ring = shape::Ring::default();
            limiter.reset();
            applied = usize::MAX;
            primed = false;
        }
        // Taking the outputs comes before reading anything, because a burst may
        // be all there is: with no sender the loopback hands over no data at
        // all, so a burst that waited for a capture read would never play.
        if !streaming && (pending || sender) {
            if pending {
                // A burst is the only thing that needs a Bluetooth speaker awake
                // and connected; the receiver's stream is the panel's problem,
                // and a link that is up stays up.
                wake_links(inner, route);
            }
            preempt(route);
            inner.streaming.store(true, Ordering::Relaxed);
            record(inner, None);
            last_read = Instant::now();
        }
        // While a burst runs its own frames replace the capture: the receiver
        // is silent then, and its pause is not the outputs going quiet.
        let chunk = if pending {
            // A player that is still opening takes no frames, and the chirp it
            // misses is the one the phone was told to listen for: bring every
            // output the burst is meant for up before the first chunk goes out.
            let mut open = wired.ensure(inner).is_some();
            for ((sink, live), name) in bt.iter_mut().zip(&inner.bt).zip(&inner.labels) {
                if sinks::get(name).enabled && sink.ensure(inner).is_none() {
                    live.store(false, Ordering::Relaxed);
                    open = false;
                }
            }
            burst_chunk(open)
        } else {
            read_capture(&mut source, &mut carry)
        };
        let Some(chunk) = chunk else {
            continue;
        };
        last_read = Instant::now();
        // Nobody is playing: drain the loopback (a full buffer would stall the
        // receiver) but write it nowhere.
        if !pending && !sender {
            continue;
        }
        inner
            .frames
            .fetch_add((chunk.len() / shape::FRAME) as u64, Ordering::Relaxed);
        // A chirp burst is a measurement: the phone listens for it at its own
        // level, so it is never boosted.
        let chunk = if pending {
            chunk
        } else {
            boosted(&mut limiter, chunk)
        };

        // The wired path takes the stage's delay and level. The Bluetooth
        // sinks do not wait on it: each holds its own delay line, filled from
        // the capture itself, so one speaker's hold never starves another.
        let shape = shape::current();
        if let Some(levelled) = stage_out(
            &mut ring,
            &mut primed,
            &mut applied,
            shape.frames(),
            &chunk,
            shape.level,
        ) {
            // The meter reads what the wired card is handed, from AirPlay as it
            // does from MPD's stage.
            super::meter::record(&levelled);
            wired.feed(&levelled, 0, &inner.wired, inner);
        }
        // Bluetooth gets the frames straight through (its AVRCP volume is the
        // control there, so a second software level would just double-attenuate)
        // and holds its own delay, because no two links are equally late.
        for ((sink, live), name) in bt.iter_mut().zip(&inner.bt).zip(&inner.labels) {
            let knobs = sinks::get(name);
            if !knobs.enabled {
                sink.close(live);
                continue;
            }
            sink.feed(&chunk, knobs.frames(), live, inner);
        }
    }
}

/// The capture with the panel's boost applied, untouched while it is Off.
fn boosted(limiter: &mut boost::Limiter, chunk: Vec<u8>) -> Vec<u8> {
    let step = boost::current();
    if step.db <= 0.0 {
        limiter.reset();
        return chunk;
    }
    limiter.process(&chunk, boost::linear(step.db))
}

/// The wired path's bytes for this pass: the capture held back by the stage's
/// delay and levelled. `None` while the line is still filling, which is time the
/// Bluetooth sinks do not lose — they take the capture directly.
fn stage_out(
    ring: &mut shape::Ring,
    primed: &mut bool,
    applied: &mut usize,
    target: usize,
    chunk: &[u8],
    level: u8,
) -> Option<Vec<u8>> {
    let mut out;
    if target == 0 {
        out = chunk.to_vec();
    } else {
        if !*primed {
            ring.push(chunk);
            if ring.len() < target {
                return None;
            }
            *primed = true;
        } else {
            ring.push(chunk);
            if *applied != target {
                // The knob moved: growing prepends silence, shrinking drops the
                // oldest frames, both at a chunk boundary so nothing clicks.
                ring.shift_to(target);
            }
        }
        *applied = target;
        out = ring.drain_ready(target);
        if out.is_empty() {
            return None;
        }
    }
    shape::gain(&mut out, level);
    Some(out)
}

/// Everything the router plays into is an `aplay` reading raw S16_LE frames
/// from a pipe. The pipe is non-blocking and the outstanding frames bounded, so
/// one stalled device can never stop the other (or the capture) — it drops its
/// own frames instead.
struct Sink {
    device: String,
    child: Option<Child>,
    pending: Vec<u8>,
    /// This sink's own delay line: one AirPlay stream reaches speakers whose
    /// links are all differently late, so the hold is per device.
    ring: shape::Ring,
    applied: usize,
    primed: bool,
    progressed: Instant,
    /// Earliest next attempt after the player died (its device would not open).
    next_open: Instant,
}

impl Sink {
    fn new(device: &str) -> Sink {
        Sink {
            device: device.to_string(),
            child: None,
            pending: Vec::with_capacity(MAX_PENDING),
            ring: shape::Ring::default(),
            applied: usize::MAX,
            primed: false,
            progressed: Instant::now(),
            next_open: Instant::now(),
        }
    }

    /// Hand `bytes` to the device once this sink's own delay has passed. Zero
    /// frames is the common case and passes the bytes through untouched.
    fn feed(&mut self, bytes: &[u8], frames: usize, live: &AtomicBool, inner: &Inner) {
        if frames == 0 {
            // Dropped frames are what a window-behind sink costs; nothing to
            // report per pass, the sink is re-opened when it stalls.
            let _ = shape::hold(&mut self.pending, bytes, MAX_PENDING);
            self.flush(live, inner);
            return;
        }
        self.ring.push(bytes);
        if !self.primed && self.ring.len() < frames {
            // Still filling the delay: nothing is old enough to play yet, but a
            // backlog from the previous device lifetime still needs flushing.
            self.flush(live, inner);
            return;
        }
        if !self.primed {
            self.primed = true;
        } else if self.applied != frames {
            // The knob moved: growing prepends silence, shrinking drops the
            // oldest frames, both at a chunk boundary so nothing clicks.
            self.ring.shift_to(frames);
        }
        self.applied = frames;
        let ready = self.ring.drain_ready(frames);
        if ready.is_empty() {
            self.flush(live, inner);
            return;
        }
        let _ = shape::hold(&mut self.pending, &ready, MAX_PENDING);
        self.flush(live, inner);
    }

    /// Write whatever the device will take right now. `WouldBlock` leaves the
    /// rest queued for the next pass; a closed pipe kills the player so the
    /// next pass opens it again.
    fn flush(&mut self, live: &AtomicBool, inner: &Inner) {
        if self.ensure(inner).is_none() {
            live.store(false, Ordering::Relaxed);
            return;
        }
        loop {
            if self.pending.is_empty() {
                live.store(true, Ordering::Relaxed);
                self.progressed = Instant::now();
                return;
            }
            let Some(stdin) = self.child.as_mut().and_then(|child| child.stdin.as_mut()) else {
                live.store(false, Ordering::Relaxed);
                return;
            };
            match stdin.write(&self.pending) {
                Ok(0) => break,
                Ok(written) => {
                    self.pending.drain(..written);
                    self.progressed = Instant::now();
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => return,
                Err(err) => {
                    let device = self.device.clone();
                    self.close(live);
                    record(inner, Some(format!("{device}: {err}")));
                    return;
                }
            }
        }
    }

    /// Drop a player that has not taken a frame in `STALL`, so a dead A2DP link
    /// is re-opened rather than fed forever.
    fn poll(&mut self, live: &AtomicBool, inner: &Inner) {
        if stalled(
            testing(),
            self.pending.is_empty(),
            self.progressed.elapsed(),
        ) {
            let device = self.device.clone();
            self.close(live);
            record(inner, Some(format!("{device}: stalled, re-opening")));
        }
    }

    fn ensure(&mut self, inner: &Inner) -> Option<&mut Child> {
        if let Some(running) = self.child.as_mut() {
            if matches!(running.try_wait(), Ok(Some(_)) | Err(_)) {
                // `aplay` execs fine and only then fails to open the device, so
                // a spawn that "succeeded" says nothing; its exit is the signal.
                stop_child(&mut self.child);
                self.pending.clear();
                self.next_open = Instant::now() + REOPEN;
                if self.device == "default" {
                    // A pinned card that vanished silences every player at
                    // once; re-pin it and retry immediately.
                    match try_repair(inner) {
                        Some(card) => {
                            record(inner, Some(format!("default re-pinned to card {card}")));
                            self.next_open = Instant::now();
                        }
                        None => record(inner, Some(format!("{}: cannot open", self.device))),
                    }
                }
            }
        }
        if self.child.is_none() {
            if Instant::now() < self.next_open {
                return None;
            }
            match spawn_player(&self.device) {
                Ok(spawned) => {
                    shape::non_blocking(spawned.stdin.as_ref());
                    self.child = Some(spawned);
                }
                Err(err) => {
                    self.next_open = Instant::now() + REOPEN;
                    record(inner, Some(format!("{}: {err}", self.device)));
                    return None;
                }
            }
        }
        self.child.as_mut()
    }

    fn close(&mut self, live: &AtomicBool) {
        stop_child(&mut self.child);
        self.pending.clear();
        // A new session starts its delay line over rather than replaying what
        // the last one left buffered.
        self.ring = shape::Ring::default();
        self.applied = usize::MAX;
        self.primed = false;
        self.progressed = Instant::now();
        // A new session opens at once; the backoff only spaces out retries
        // inside one session.
        self.next_open = Instant::now();
        live.store(false, Ordering::Relaxed);
    }
}

/// Give every device back when AirPlay goes quiet.
fn end(wired: &mut Sink, bt: &mut [Sink], inner: &Inner) {
    wired.close(&inner.wired);
    for (sink, live) in bt.iter_mut().zip(&inner.bt) {
        sink.close(live);
    }
    inner.streaming.store(false, Ordering::Relaxed);
    inner.wired.store(false, Ordering::Relaxed);
    for live in &inner.bt {
        live.store(false, Ordering::Relaxed);
    }
}

fn stop_child(child: &mut Option<Child>) {
    if let Some(mut running) = child.take() {
        let _ = running.kill();
        let _ = running.wait();
    }
}

/// One `bluetoothctl` call with a deadline of its own. The tool waits on the
/// controller far longer than a burst can afford, so the child is killed rather
/// than waited for; its reply is the only thing anyone wants back.
fn bt(args: &[&str], limit: Duration) -> Option<String> {
    let mut child = Command::new("bluetoothctl")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + limit;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    Some(out)
}

/// Bring an enabled speaker's link up before a burst. A speaker that went to
/// sleep, or that the controller dropped while nothing played to it, has no
/// transport at all: `aplay` then fails to open its `bluealsa` PCM and the burst
/// plays to a device that is not there. The panel says "not open" and the
/// speaker makes only the click of an amplifier hoping for audio.
fn wake_links(inner: &Inner, route: &Route) {
    for entry in &route.bt {
        if !sinks::get(&label(entry)).enabled {
            continue;
        }
        let device = device_of(entry);
        let Some(mac) = device
            .split("DEV=")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
        else {
            continue;
        };
        let mac = mac.trim();
        let info = bt(&["info", mac], Duration::from_secs(4)).unwrap_or_default();
        if info.contains("Connected: yes") {
            continue;
        }
        match bt(&["connect", mac], Duration::from_secs(8)) {
            Some(reply) if reply.contains("Connection successful") => {
                record(inner, Some(format!("{mac}: reconnected for the burst")));
            }
            _ => record(inner, Some(format!("{mac}: not connected"))),
        }
    }
}

/// Free both devices for AirPlay: the delay stage lets the card go, and MPD
/// stops so it releases the A2DP transport the Bluetooth sink needs.
fn preempt(route: &Route) {
    shape::release();
    thread::sleep(STAGE_GRACE);
    let port = route.mpd_port.to_string();
    let _ = Command::new("mpc")
        .args(["-h", &route.mpd_host, "-p", &port, "stop"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    thread::sleep(BT_GRACE);
}

/// Read one run of whole frames from the capture, or `None` on a poll timeout.
fn read_capture(source: &mut ChildStdout, carry: &mut Vec<u8>) -> Option<Vec<u8>> {
    let mut pollfd = libc::pollfd {
        fd: source.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ready = unsafe { libc::poll(&mut pollfd, 1, 100) };
    if ready <= 0 {
        return None;
    }
    let mut buf = [0u8; CHUNK];
    let read = source.read(&mut buf).ok()?;
    if read == 0 {
        return None;
    }
    align(carry, &buf[..read])
}

/// Append what was read to the carry and hand back whole frames only, so a
/// chunk boundary never shifts a stereo pair.
fn align(carry: &mut Vec<u8>, read: &[u8]) -> Option<Vec<u8>> {
    carry.extend_from_slice(read);
    let aligned = carry.len() - carry.len() % shape::FRAME;
    if aligned == 0 {
        return None;
    }
    let out = carry[..aligned].to_vec();
    carry.drain(..aligned);
    Some(out)
}

/// Whether a sink has to be torn down and re-opened. A burst in flight is not
/// evidence of a dead link: a Bluetooth speaker that is still waking takes
/// nothing for seconds, and closing its player would end the A2DP transport and
/// restart the very wake the burst is waiting out. Anything else that stopped
/// taking frames while it still held a backlog is a link that has gone.
fn stalled(burst: bool, pending_empty: bool, waited: Duration) -> bool {
    !burst && !pending_empty && waited > STALL
}

/// Whether the receiver currently has a sender session, per its own hooks.
fn sender_active() -> bool {
    state_at(Path::new(SENDER_STATE))
}

/// `1` means the receiver has a sender; anything else (missing, `0`, garbage
/// after a receiver restart) means the outputs belong to MPD.
fn state_at(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.trim() == "1")
}

/// The panel's name for a sink entry: an explicit `label@` prefix, else the
/// BlueALSA device's MAC, else the device string itself. It is also the key
/// its delay and on/off are saved under.
pub fn label(entry: &str) -> String {
    if let Some((name, _)) = entry.split_once('@') {
        return name.trim().to_string();
    }
    if let Some(mac) = entry
        .split("DEV=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
    {
        return mac.trim().to_string();
    }
    entry.to_string()
}

/// The BlueALSA MAC a sink entry names, as written there.
pub fn mac(entry: &str) -> Option<String> {
    device_of(entry)
        .split("DEV=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .map(|mac| mac.trim().to_string())
        .filter(|mac| !mac.is_empty())
}

/// The device the router plays a sink to: through the speaker's equaliser when
/// the plugin is installed, else the entry's own device.
fn play_device(entry: &str) -> String {
    match mac(entry) {
        Some(mac) if crate::host::tone::installed() => format!("pidash_eq:{mac}"),
        _ => device_of(entry).to_string(),
    }
}

/// The ALSA device behind a sink entry: everything after `label@`.
fn device_of(entry: &str) -> &str {
    match entry.split_once('@') {
        Some((_, device)) => device,
        None => entry,
    }
}

fn spawn_capture(device: &str) -> std::io::Result<Child> {
    let mut cmd = Command::new("arecord");
    cmd.args(raw_args(device))
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    spawn(cmd)
}

fn spawn_player(device: &str) -> std::io::Result<Child> {
    let mut cmd = Command::new("aplay");
    cmd.args(raw_args(device))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    spawn(cmd)
}

/// A dashboard restart must not leave `arecord`/`aplay` orphaned on the cards.
fn spawn(mut cmd: Command) -> std::io::Result<Child> {
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    cmd.spawn()
}

/// Both ends speak the same fixed format, so capture and playback share it.
fn raw_args(device: &str) -> Vec<String> {
    [
        "-q",
        "-t",
        "raw",
        "-f",
        "S16_LE",
        "-r",
        "44100",
        "-c",
        "2",
        "--buffer-time=200000",
        "-D",
        device,
        "-",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sinks_use_the_same_raw_format() {
        for device in ["default", "bluealsa:DEV=F6:40:D0:A0:46:10,PROFILE=a2dp"] {
            let args = raw_args(device);
            assert!(args.windows(2).any(|pair| pair == ["-f", "S16_LE"]));
            assert!(args.windows(2).any(|pair| pair == ["-r", "44100"]));
            assert!(args.windows(2).any(|pair| pair == ["-c", "2"]));
            let device_at = args.len() - 2;
            assert_eq!(args[device_at], device);
            assert_eq!(args[device_at - 1], "-D");
            assert_eq!(args[args.len() - 1], "-");
        }
    }

    #[test]
    fn capture_reads_whole_frames_only() {
        let mut carry = Vec::new();
        // 6 bytes is one whole stereo frame plus 2 carried bytes.
        let first = align(&mut carry, &[1u8, 2, 3, 4, 5, 6]);
        assert_eq!(first.as_deref(), Some(&[1u8, 2, 3, 4][..]));
        assert_eq!(carry, vec![5u8, 6]);
        assert_eq!(align(&mut carry, &[7u8]), None);
        assert_eq!(align(&mut carry, &[8u8]), Some(vec![5u8, 6, 7, 8]));
    }

    #[test]
    fn only_a_one_holds_the_outputs() {
        let path = std::env::temp_dir().join("pi-dash-airplay-state-test");
        let _ = std::fs::remove_file(&path);
        assert!(!state_at(&path), "missing file");
        std::fs::write(&path, b"0\n").expect("state");
        assert!(!state_at(&path), "receiver idle");
        std::fs::write(&path, b"1\n").expect("state");
        assert!(state_at(&path), "receiver playing");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_window_behind_sink_drops_instead_of_queueing() {
        let mut pending = Vec::new();
        // Eight bytes is two frames: the first chunk fits, the second evicts it.
        assert_eq!(shape::hold(&mut pending, &[1u8; 8], 8), 0);
        assert_eq!(shape::hold(&mut pending, &[2u8; 8], 8), 2);
        assert_eq!(pending, vec![2u8; 8]);
        assert_eq!(shape::hold(&mut pending, &[3u8; 8], 8), 2);
        assert_eq!(pending, vec![3u8; 8]);
        // A chunk wider than the window keeps only its tail.
        assert_eq!(shape::hold(&mut pending, &[9u8; 20], 8), 5);
        assert_eq!(pending, vec![9u8; 8]);
    }

    #[test]
    fn a_sink_entry_carries_an_optional_label() {
        let hoco = "bluealsa:DEV=F6:40:D0:A0:46:10,PROFILE=a2dp";
        assert_eq!(label(hoco), "F6:40:D0:A0:46:10");
        assert_eq!(label(&format!("HOCO@{hoco}")), "HOCO");
        assert_eq!(label("default"), "default");
        assert_eq!(device_of(hoco), hoco);
        assert_eq!(device_of(&format!("HOCO@{hoco}")), hoco);
    }

    #[test]
    fn status_lists_every_configured_sink() {
        let status = Status {
            running: true,
            streaming: false,
            measuring: false,
            wired: false,
            bt: vec![
                BtLink {
                    label: "HOCO".into(),
                    live: true,
                },
                BtLink {
                    label: "BTR5".into(),
                    live: false,
                },
            ],
            frames: 0,
            error: None,
        };
        assert_eq!(status.bt.len(), 2);
        assert!(status.bt[0].live);
    }

    #[test]
    fn idle_status_before_start() {
        let status = Status::idle();
        assert!(!status.running);
        assert!(!status.streaming);
    }

    /// A sleeping Bluetooth speaker takes nothing until it wakes, and the
    /// watchdog must not close its player for that: the close would end the
    /// A2DP transport and the speaker would start waking again.
    #[test]
    fn a_burst_in_flight_is_never_a_stalled_sink() {
        assert!(
            !stalled(true, false, STALL * 10),
            "a waking speaker is not dead"
        );
        assert!(
            !stalled(false, true, STALL * 10),
            "an idle sink holds nothing"
        );
        assert!(
            stalled(false, false, STALL * 2),
            "a backlog nobody takes is dead"
        );
    }

    /// A chirp written while a player is still opening is silence that player
    /// never heard, so the burst holds its first chunk until every output is
    /// up. Everything after that plays regardless.
    #[test]
    fn a_stream_waits_for_its_outputs_then_wraps_until_stopped() {
        // One test for all of it, because the slot is one process-wide and the
        // tests run on several threads.
        let head = vec![0u8; shape::FRAME];
        let body = vec![1u8; shape::FRAME * 2];
        stream(head.clone(), body.clone()).expect("stream");
        assert!(
            burst_chunk(false).is_none(),
            "the chirp went out before the outputs were up"
        );
        assert_eq!(
            burst_chunk(true).as_deref(),
            Some(&head[..]),
            "the head plays once the outputs are up"
        );
        // The head is done and the body keeps coming: a stream that ended here
        // would hand the outputs back and put a Bluetooth speaker to sleep.
        for _ in 0..3 {
            assert_eq!(
                burst_chunk(true).as_deref(),
                Some(&body[..]),
                "the body wraps"
            );
        }
        assert!(testing(), "a stream is still going");
        assert!(
            warm_for().is_some(),
            "the outputs have been fed without a gap"
        );
        assert!(
            stream(Vec::new(), Vec::new()).is_err(),
            "a stream needs a body to repeat"
        );
        assert!(stop(), "stop finds the stream it started");
        assert!(
            burst_chunk(true).is_none(),
            "a stopped stream writes nothing"
        );
        assert!(!testing());
        assert!(
            warm_for().is_none(),
            "a stopped stream has fed nobody since"
        );
        assert!(!stop(), "there is nothing left to stop");
        // A stopped run holds the links warm instead of chirping, and that hold
        // is what a starting receiver takes back: the session loop asks
        // `holding` before a stream keeps the outputs, so the flag has to mean
        // exactly the stopped-run case and not a chirp in flight.
        let warm = vec![1u8; shape::FRAME];
        hold(warm.clone()).expect("a hold needs a body");
        assert!(holding(), "a hold keeps the links warm");
        stop();
        assert!(!holding(), "a stopped hold holds nothing");
        stream(Vec::new(), warm).expect("stream");
        assert!(!holding(), "a chirp run is not a hold");
        stop();
        assert!(!holding());
    }
}
