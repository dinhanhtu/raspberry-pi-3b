// The stage in front of the card output.
//
// MPD can start several outputs at once, but it gives no per-output delay and
// no per-output level: a Bluetooth speaker that lags a second behind the wired
// one plays an audible echo, and its AVRCP volume sits on a completely
// different scale. The `fifo` output cannot be used as a tap (its plugin keeps
// its own read end and throws away what a slow reader did not take), so the
// card's output is a `pipe` that runs `cat > /run/pi-dash/card.pcm`: this
// module drains that FIFO, holds the requested number of milliseconds, applies
// the level, and hands raw S16_LE frames to `aplay` on whatever ALSA "default"
// currently points at. Nothing in the ALSA, fifo or pipe plugin does this.
//
// Delay and level are live: the reader thread re-reads them every chunk, so a
// change in the panel never restarts MPD or the stream.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// What MPD resamples this output to (`format "44100:16:2"` in mpd.conf).
pub const RATE: u32 = 44_100;
/// Bytes in one stereo S16_LE frame; delay is always a whole number of these.
pub const FRAME: usize = 4;
/// A Bluetooth speaker's own link can sit a second behind the card, and the
/// card waits for it, so the ceiling has room for a whole second of slack on
/// top of that.
pub const MAX_DELAY_MS: u32 = 3_000;
/// The FIFO MPD's `pipe` command writes into.
pub const FIFO: &str = "/run/pi-dash/card.pcm";
/// The MPD output name the stage belongs to, as written in mpd.conf.
pub const OUTPUT: &str = "USB DAC";

const CHUNK: usize = 8_192;
/// What the card's player may hold while it is behind. MPD hands this stage the
/// same bytes it feeds the Bluetooth outputs, so a card that is late must lose
/// its own frames rather than stall the FIFO — a stalled FIFO backs up MPD's
/// shared music pipe and underruns every other output with it.
const MAX_PENDING: usize = 17_664;
/// Silence this long ends the device lifetime: the player process is stopped
/// so the card is free for AirPlay, a Bluetooth sink or another player.
const IDLE_RELEASE: Duration = Duration::from_millis(1_500);
/// One "default" repair every this often, so a device that stays broken is not
/// re-pinned on every chunk.
const REPAIR_GAP: Duration = Duration::from_secs(2);

/// The two live knobs. `level` is a percentage of the incoming samples, so 100
/// is a bit-exact passthrough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub level: u8,
    pub delay_ms: u32,
}

impl Default for Shape {
    fn default() -> Shape {
        Shape {
            level: 100,
            delay_ms: 0,
        }
    }
}

impl Shape {
    pub fn clamped(self) -> Shape {
        Shape {
            level: self.level.min(100),
            delay_ms: self.delay_ms.min(MAX_DELAY_MS),
        }
    }

    /// Frames that must stay buffered to delay the stream by `delay_ms`.
    pub fn frames(self) -> usize {
        (u64::from(self.clamped().delay_ms) * u64::from(RATE) / 1_000) as usize
    }
}

pub fn render(shape: Shape) -> String {
    let shape = shape.clamped();
    format!("level={}\ndelay_ms={}\n", shape.level, shape.delay_ms)
}

/// Unknown keys and junk lines are ignored, so a hand-edited or older file
/// still loads: the panel shows the defaults rather than refusing to start.
pub fn parse(text: &str) -> Shape {
    let mut shape = Shape::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Ok(value) = value.trim().parse::<u32>() else {
            continue;
        };
        match key.trim() {
            "level" => shape.level = value.min(100) as u8,
            "delay_ms" => shape.delay_ms = value.min(MAX_DELAY_MS),
            _ => {}
        }
    }
    shape
}

/// The buffer that turns "read as fast as MPD writes" into "hold N frames".
///
/// Bytes, not samples: writes go straight back out as a byte slice, so nothing
/// is converted twice. Every length here is a multiple of [`FRAME`].
#[derive(Debug, Default)]
pub struct Ring {
    buf: VecDeque<u8>,
}

impl Ring {
    pub fn len(&self) -> usize {
        self.buf.len() / FRAME
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend(bytes.iter().copied());
    }

    /// Make the buffer hold exactly `frames`, without losing audio.
    ///
    /// Growing prepends silence (it plays before the oldest samples still
    /// buffered); shrinking drops the oldest frames. Both happen at a chunk
    /// boundary, so the audible change is a short gap at most, never a click
    /// in the middle of a sample.
    pub fn shift_to(&mut self, frames: usize) {
        let want = frames * FRAME;
        while self.buf.len() > want {
            self.buf.drain(..FRAME);
        }
        while self.buf.len() < want {
            for _ in 0..FRAME {
                self.buf.push_front(0);
            }
        }
    }

    /// Everything past the delay, ready to hand to the device.
    pub fn drain_ready(&mut self, frames: usize) -> Vec<u8> {
        let want = frames * FRAME;
        if self.buf.len() <= want {
            return Vec::new();
        }
        self.buf.drain(..self.buf.len() - want).collect()
    }
}

/// Scale S16_LE frames in place. 100% returns the input untouched, which keeps
/// the common case free of both the multiply and the rounding drift.
pub fn gain(bytes: &mut [u8], level: u8) {
    if level >= 100 {
        return;
    }
    let level = i32::from(level);
    for pair in bytes.chunks_exact_mut(2) {
        let sample = i16::from_le_bytes([pair[0], pair[1]]);
        let scaled =
            (i32::from(sample) * level / 100).clamp(i32::from(i16::MIN), i32::from(i16::MAX));
        let out = (scaled as i16).to_le_bytes();
        pair[0] = out[0];
        pair[1] = out[1];
    }
}

/// Everything the reader thread and the panel share.
struct Inner {
    shape: Mutex<Shape>,
    file: Mutex<PathBuf>,
    error: Mutex<Option<String>>,
    /// Bumped when the card changes or the level of the device has to be
    /// re-opened; the thread drops its `aplay` and starts a new one.
    generation: AtomicU64,
    ready: AtomicBool,
    /// Last time "default" was re-pinned, so a failing device is not repaired
    /// on every chunk.
    repaired: Mutex<Option<Instant>>,
}

static INNER: OnceLock<Arc<Inner>> = OnceLock::new();

fn inner() -> Option<&'static Arc<Inner>> {
    INNER.get()
}

/// Live values, as the panel renders them. Deliberately not an `async fn`:
/// every field is behind a short-lived lock and nothing here touches the Pi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub shape: Shape,
    pub ready: bool,
    pub error: Option<String>,
}

/// Just the knobs, for a route that changes one of them and keeps the other.
pub fn current() -> Shape {
    inner()
        .map(|inner| *inner.shape.lock().expect("shape lock"))
        .unwrap_or_default()
}

pub fn status() -> Status {
    let Some(inner) = inner() else {
        return Status {
            shape: Shape::default(),
            ready: false,
            error: Some("delay stage not started".into()),
        };
    };
    Status {
        shape: *inner.shape.lock().expect("shape lock"),
        ready: inner.ready.load(Ordering::Relaxed),
        error: inner.error.lock().expect("error lock").clone(),
    }
}

/// Load the saved knobs and start the reader. Returns the shape it loaded so a
/// caller can log it; failures are reported through [`status`], never fatal —
/// a dashboard without the stage still serves every other panel.
pub fn start(state_file: &Path) -> Shape {
    if INNER.get().is_some() {
        return status().shape;
    }
    let shape = std::fs::read_to_string(state_file)
        .map(|text| parse(&text))
        .unwrap_or_default();
    let inner = Arc::new(Inner {
        shape: Mutex::new(shape),
        file: Mutex::new(state_file.to_path_buf()),
        error: Mutex::new(None),
        generation: AtomicU64::new(0),
        ready: AtomicBool::new(false),
        repaired: Mutex::new(None),
    });
    let _ = INNER.set(inner.clone());
    thread::Builder::new()
        .name("shape".into())
        .spawn(move || run(inner))
        .expect("shape thread");
    shape
}

/// Save new knobs. They apply to the next chunk already in flight.
pub fn set(shape: Shape) -> Result<Shape, String> {
    let Some(inner) = inner() else {
        return Err("delay stage not started".into());
    };
    let shape = shape.clamped();
    *inner.shape.lock().expect("shape lock") = shape;
    if let Some(parent) = std::path::Path::new(&*inner.file.lock().expect("file lock")).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let path = inner.file.lock().expect("file lock").clone();
    std::fs::write(&path, render(shape)).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(shape)
}

/// Drop the current device and re-open it — used after `/etc/asound.conf`
/// moved to another card, so the switch no longer needs an MPD restart.
pub fn restart() {
    if let Some(inner) = inner() {
        inner.generation.fetch_add(1, Ordering::SeqCst);
    }
}

/// Let go of the card now, without touching the knobs — the AirPlay router
/// takes the device over and needs it free immediately rather than after the
/// delay stage's idle timeout.
pub fn release() {
    restart();
}

fn run(inner: Arc<Inner>) {
    let fifo = Path::new(FIFO);
    if let Some(parent) = fifo.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            record(&inner, Some(format!("{}: {err}", parent.display())));
        }
    }
    loop {
        let file = match open_fifo(fifo) {
            Ok(file) => file,
            Err(err) => {
                inner.ready.store(false, Ordering::Relaxed);
                record(&inner, Some(format!("{FIFO}: {err}")));
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        inner.ready.store(true, Ordering::Relaxed);
        stream(&inner, file);
    }
}

fn record(inner: &Inner, error: Option<String>) {
    *inner.error.lock().expect("error lock") = error;
}

/// One device lifetime: read the FIFO, hold the delay, write to `aplay`.
///
/// Nothing in here may wait on the card. MPD feeds this FIFO from one of its
/// own outputs, so a stage that blocks on a late device stops MPD's shared
/// music pipe and underruns the Bluetooth speakers too; instead the player is
/// written non-blocking and a player that stays behind drops frames.
fn stream(inner: &Inner, file: File) {
    let generation = inner.generation.load(Ordering::SeqCst);
    let mut stage = Stage::default();
    let mut last_data = Instant::now();
    loop {
        if inner.generation.load(Ordering::SeqCst) != generation {
            // The card moved: nothing already buffered belongs to the new one.
            stage.stop();
            return;
        }
        match stage.pass(inner, &file, super::wired::muted()) {
            Ok(true) => last_data = Instant::now(),
            Ok(false) => {
                // Idle: give the device back. Holding the card open in silence
                // would lock out AirPlay, bluealsa-aplay and anything else that
                // wants it; the delay line has to start over on the next play
                // anyway, so nothing is lost.
                if last_data.elapsed() > IDLE_RELEASE {
                    stage.idle(inner);
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(err) => {
                // The device went away (unplugged DAC, busy card, Bluetooth
                // gone). Keep the FIFO draining so MPD never blocks on a dead
                // sink, and re-open the device on the next pass.
                stage.stop();
                record(inner, Some(format!("aplay stopped: {err}")));
                inner.ready.store(false, Ordering::Relaxed);
                discard(&file);
                thread::sleep(Duration::from_millis(500));
                return;
            }
        }
    }
}

/// What one device lifetime carries between passes.
struct Stage {
    child: Option<Child>,
    ring: Ring,
    pending: Vec<u8>,
    carry: Vec<u8>,
    applied: usize,
    primed: bool,
    next_open: Instant,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            child: None,
            ring: Ring::default(),
            pending: Vec::with_capacity(MAX_PENDING),
            carry: Vec::with_capacity(FRAME),
            applied: usize::MAX,
            primed: false,
            next_open: Instant::now(),
        }
    }
}

impl Stage {
    /// Take at most one run of frames from the FIFO, hold the delay and hand
    /// the player what it will take. `Ok(false)` means no new audio this pass.
    fn pass(&mut self, inner: &Inner, file: &File, muted: bool) -> std::io::Result<bool> {
        let Some(mut chunk) = read_frame(file, &mut self.carry) else {
            // No new frames, but a player that took less than offered last
            // pass still gets its backlog: the FIFO never waits for it.
            if !muted {
                self.feed(inner)?;
            }
            return Ok(false);
        };
        if muted {
            // Switched off: the card is let go and nothing is delayed, but the
            // meter still follows the stream, at the player's own level.
            super::meter::record(&chunk);
            self.stop();
            self.ring = Ring::default();
            self.applied = usize::MAX;
            self.primed = false;
            return Ok(true);
        }
        let shape = *inner.shape.lock().expect("shape lock");
        let target = shape.frames();
        if !self.primed {
            // Start only once a whole delay is buffered, so the first samples
            // are held back rather than played and then chased by silence.
            self.ring.push(&chunk);
            if self.ring.len() < target {
                return Ok(true);
            }
            self.primed = true;
        } else {
            self.ring.push(&chunk);
            if self.applied != target {
                self.ring.shift_to(target);
            }
        }
        self.applied = target;
        chunk = self.ring.drain_ready(target);
        if !chunk.is_empty() {
            gain(&mut chunk, shape.level);
            super::meter::record(&chunk);
            hold(&mut self.pending, &chunk, MAX_PENDING);
        }
        self.feed(inner)?;
        Ok(true)
    }

    fn feed(&mut self, inner: &Inner) -> std::io::Result<()> {
        if self.child.is_none() && Instant::now() < self.next_open {
            // A card that will not open is retried on a timer, not once per
            // pass: this thread runs every few dozen milliseconds.
            self.pending.clear();
            return Ok(());
        }
        let Some(sink) = ensure_aplay(&mut self.child, inner) else {
            // Nothing to hand it to: drop rather than queue, so a stage with no
            // device never holds the FIFO.
            self.pending.clear();
            self.next_open = Instant::now() + Duration::from_millis(500);
            return Ok(());
        };
        let Some(stdin) = sink.stdin.as_mut() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "no aplay stdin",
            ));
        };
        loop {
            if self.pending.is_empty() {
                return Ok(());
            }
            match stdin.write(&self.pending) {
                // The player closed its end: the next pass re-opens it.
                Ok(0) => return Ok(()),
                Ok(written) => {
                    self.pending.drain(..written);
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
                Err(err) => return Err(err),
            }
        }
    }

    fn idle(&mut self, inner: &Inner) {
        self.stop();
        self.ring = Ring::default();
        self.carry.clear();
        self.applied = usize::MAX;
        self.primed = false;
        record(inner, None);
    }

    fn stop(&mut self) {
        stop_aplay(&mut self.child);
        self.pending.clear();
        self.next_open = Instant::now();
    }
}

/// `poll` the FIFO, then take one aligned run of frames. `None` means "nothing
/// yet": a timeout, so the caller can notice a card change or a pending stop.
fn read_frame(file: &File, carry: &mut Vec<u8>) -> Option<Vec<u8>> {
    use std::os::unix::io::AsRawFd;
    let mut pollfd = libc::pollfd {
        fd: file.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ready = unsafe { libc::poll(&mut pollfd, 1, 100) };
    if ready <= 0 {
        return None;
    }
    let mut buf = [0u8; CHUNK];
    let mut file = file;
    let read = file.read(&mut buf).ok()?;
    if read == 0 {
        return None;
    }
    carry.extend_from_slice(&buf[..read]);
    let aligned = carry.len() - carry.len() % FRAME;
    let out = carry[..aligned].to_vec();
    carry.drain(..aligned);
    if out.is_empty() { None } else { Some(out) }
}

/// Re-pin ALSA "default" when the card it names is gone, at most once every
/// `REPAIR_GAP`: the DAC can drop off the bus, and `default` then names a card
/// index no player can open.
fn try_repair(inner: &Inner) -> Option<u32> {
    let mut last = inner.repaired.lock().expect("repair lock");
    if last.is_some_and(|at: Instant| at.elapsed() < REPAIR_GAP) {
        return None;
    }
    *last = Some(Instant::now());
    let card = crate::host::audio::repair_default(
        std::path::Path::new("/proc/asound"),
        std::path::Path::new("/etc/asound.conf"),
    );
    if card.is_some() {
        crate::host::audio::open_up_default();
    }
    card
}

/// The player process, started on the first sample and left running only
/// while audio flows through it.
fn ensure_aplay<'a>(child: &'a mut Option<Child>, inner: &Inner) -> Option<&'a mut Child> {
    if let Some(running) = child.as_mut() {
        // A player that exited (card busy, DAC replugged) is replaced rather
        // than written to: its stdin would fail on every pass otherwise. A
        // pinned card that left the bus is repaired here — `aplay` execs fine
        // and only then fails to open, so its exit is the only signal.
        if matches!(running.try_wait(), Ok(Some(_)) | Err(_)) {
            stop_aplay(child);
            match try_repair(inner) {
                Some(card) => record(inner, Some(format!("default re-pinned to card {card}"))),
                None => record(inner, Some("aplay: device would not open".into())),
            }
        }
    }
    if child.is_none() {
        match spawn_aplay() {
            Ok(spawned) => {
                record(inner, None);
                non_blocking(spawned.stdin.as_ref());
                *child = Some(spawned);
            }
            Err(err) => {
                // The DAC can disappear while the stage holds it (USB
                // brown-out). Re-pin "default" once, then retry rather than
                // reporting a device the Pi can no longer open.
                if let Some(card) = crate::host::audio::repair_default(
                    std::path::Path::new("/proc/asound"),
                    std::path::Path::new("/etc/asound.conf"),
                ) {
                    crate::host::audio::open_up_default();
                    match spawn_aplay() {
                        Ok(spawned) => {
                            record(inner, Some(format!("default re-pinned to card {card}")));
                            non_blocking(spawned.stdin.as_ref());
                            *child = Some(spawned);
                            return child.as_mut();
                        }
                        Err(_) => {
                            record(inner, Some(format!("aplay: {err}")));
                            return None;
                        }
                    }
                }
                record(inner, Some(format!("aplay: {err}")));
                return None;
            }
        }
    }
    child.as_mut()
}

fn stop_aplay(child: &mut Option<Child>) {
    if let Some(mut running) = child.take() {
        let _ = running.kill();
        let _ = running.wait();
    }
}

/// Queue `bytes`, dropping whole frames from the front once `max` is reached:
/// a device that is behind loses audio instead of delaying everything else
/// (and splitting a stereo pair on the way out).
pub fn hold(pending: &mut Vec<u8>, bytes: &[u8], max: usize) -> u64 {
    pending.extend_from_slice(bytes);
    if pending.len() <= max {
        return 0;
    }
    let excess = pending.len() - max;
    let frames = excess.div_ceil(FRAME) * FRAME;
    let cut = frames.min(pending.len()) / FRAME * FRAME;
    pending.drain(..cut);
    (cut / FRAME) as u64
}

/// A player that stops reading must not stop the thread feeding it: writes go
/// out non-blocking, and what the device will not take stays queued (capped).
pub fn non_blocking(stdin: Option<&std::process::ChildStdin>) {
    use std::os::unix::io::AsRawFd;
    let Some(stdin) = stdin else { return };
    let fd = stdin.as_raw_fd();
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

/// Throw away whatever MPD has queued, so a stopped device does not come back
/// to life with a second of stale audio. The FIFO is non-blocking, so this ends
/// at the first read with nothing left.
fn discard(file: &File) {
    let mut buf = [0u8; CHUNK];
    let mut file = file;
    while let Ok(read) = file.read(&mut buf) {
        if read == 0 {
            return;
        }
    }
}

fn open_fifo(path: &Path) -> std::io::Result<File> {
    use std::os::unix::ffi::OsStrExt;
    let raw = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has a NUL"))?;
    // Create it if a fresh boot has not yet: MPD's `cat >` opens the FIFO for
    // writing and would otherwise create a *regular* file that never flows.
    unsafe {
        let made = libc::mkfifo(raw.as_ptr(), 0o666);
        if made != 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(err);
            }
        } else {
            // mkfifo applies the process umask: MPD writes into this as its
            // own user, so the mode has to be set, not merely requested.
            libc::chmod(raw.as_ptr(), 0o666);
        }
        // O_RDWR keeps us a writer as well as a reader: the FIFO then never
        // reports end-of-file when MPD closes its pipe output.
        let fd = libc::open(
            raw.as_ptr(),
            libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC,
        );
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(File::from_raw_fd(fd))
    }
}

fn spawn_aplay() -> std::io::Result<Child> {
    let rate = RATE.to_string();
    Command::new("aplay")
        .args([
            "-q",
            "-t",
            "raw",
            "-f",
            "S16_LE",
            "-r",
            &rate,
            "-c",
            "2",
            // 200 ms is enough to ride out a scheduler hiccup on a Pi 3B and
            // small enough that the delay knob stays the dominant latency.
            "--buffer-time=200000",
            "--period-time=50000",
            "-D",
            "default",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(n: usize) -> Vec<u8> {
        (0..n * FRAME).map(|index| index as u8).collect()
    }

    #[test]
    fn state_roundtrip_and_clamp() {
        assert_eq!(
            render(Shape {
                level: 80,
                delay_ms: 900
            }),
            "level=80\ndelay_ms=900\n"
        );
        assert_eq!(
            parse(&render(Shape {
                level: 80,
                delay_ms: 900
            })),
            Shape {
                level: 80,
                delay_ms: 900
            }
        );
        assert_eq!(
            parse("level=250\ndelay_ms=99999\n"),
            Shape {
                level: 100,
                delay_ms: MAX_DELAY_MS
            }
        );
        // Junk in a hand-edited file falls back to the defaults, not to zero.
        assert_eq!(parse("garbage\nlevel=loud\n"), Shape::default());
        assert_eq!(parse(""), Shape::default());
    }

    fn test_inner() -> Inner {
        Inner {
            shape: Mutex::new(Shape::default()),
            file: Mutex::new(PathBuf::new()),
            error: Mutex::new(None),
            generation: AtomicU64::new(0),
            ready: AtomicBool::new(false),
            repaired: Mutex::new(None),
        }
    }

    /// A pipe standing in for the FIFO, with `bytes` already written to it.
    fn pipe_with(bytes: &[u8]) -> File {
        use std::os::unix::io::FromRawFd;
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let mut writer = unsafe { File::from_raw_fd(fds[1]) };
        std::io::Write::write_all(&mut writer, bytes).expect("write pipe");
        unsafe { File::from_raw_fd(fds[0]) }
    }

    #[test]
    fn a_muted_stage_meters_the_stream_and_plays_none_of_it() {
        let loud: Vec<u8> = (0..FRAME * 64).map(|i| [0x00, 0x40][i % 2]).collect();
        let before = super::super::meter::since(0).seq;
        let mut stage = Stage {
            primed: true,
            pending: vec![1; FRAME],
            ..Stage::default()
        };
        let busy = stage
            .pass(&test_inner(), &pipe_with(&loud), true)
            .expect("pass");
        assert!(busy);
        assert!(stage.pending.is_empty() && stage.child.is_none() && !stage.primed);
        let heard = super::super::meter::since(before);
        assert!(heard.seq > before && heard.peak[0] >= 16_384);
    }

    #[test]
    fn delay_is_whole_frames() {
        assert_eq!(
            Shape {
                level: 100,
                delay_ms: 0
            }
            .frames(),
            0
        );
        assert_eq!(
            Shape {
                level: 100,
                delay_ms: 1_000
            }
            .frames(),
            44_100
        );
        assert_eq!(
            Shape {
                level: 100,
                delay_ms: 500
            }
            .frames(),
            22_050
        );
    }

    #[test]
    fn a_stalled_card_drops_frames_instead_of_queueing() {
        let mut pending = Vec::new();
        // Eight bytes is two frames: the first chunk fits, the second evicts it.
        assert_eq!(hold(&mut pending, &[1u8; 8], 8), 0);
        assert_eq!(hold(&mut pending, &[2u8; 8], 8), 2);
        assert_eq!(pending, vec![2u8; 8]);
        // A chunk wider than the window keeps only its tail.
        assert_eq!(hold(&mut pending, &[9u8; 20], 8), 5);
        assert_eq!(pending, vec![9u8; 8]);
    }

    #[test]
    fn ring_holds_exactly_the_delay() {
        let mut ring = Ring::default();
        ring.push(&frames(10));
        assert_eq!(ring.len(), 10);
        // Holding 4 frames leaves 6 to play.
        assert_eq!(ring.drain_ready(4), frames(10)[..6 * FRAME].to_vec());
        assert_eq!(ring.len(), 4);
        // Nothing to play while the buffer is at the delay.
        assert!(ring.drain_ready(4).is_empty());
    }

    #[test]
    fn growing_the_delay_prepends_silence() {
        let mut ring = Ring::default();
        ring.push(&frames(2));
        ring.shift_to(5);
        assert_eq!(ring.len(), 5);
        let out = ring.drain_ready(0);
        // Three frames of silence, then the two buffered ones unchanged.
        assert_eq!(&out[..3 * FRAME], &[0u8; 3 * FRAME]);
        assert_eq!(&out[3 * FRAME..], &frames(2)[..]);
    }

    #[test]
    fn shrinking_the_delay_drops_the_oldest() {
        let mut ring = Ring::default();
        ring.push(&frames(8));
        ring.shift_to(3);
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.drain_ready(0), frames(8)[5 * FRAME..].to_vec());
    }

    #[test]
    fn gain_is_passthrough_at_full_and_silent_at_zero() {
        let mut loud = vec![0x34, 0x12, 0xf0, 0xff];
        gain(&mut loud, 100);
        assert_eq!(loud, vec![0x34, 0x12, 0xf0, 0xff]);
        let mut muted = loud.clone();
        gain(&mut muted, 0);
        assert_eq!(muted, vec![0, 0, 0, 0]);
        // Half level on a negative sample stays negative and does not wrap.
        let mut half = (-4_000i16).to_le_bytes().to_vec();
        gain(&mut half, 50);
        assert_eq!(i16::from_le_bytes([half[0], half[1]]), -2_000);
        // Full-scale negative does not wrap to positive on the way back.
        let mut edge = i16::MIN.to_le_bytes().to_vec();
        gain(&mut edge, 100);
        assert_eq!(i16::from_le_bytes([edge[0], edge[1]]), i16::MIN);
    }
}
