"use strict";

const $ = (id) => document.getElementById(id);
const POLL_MS = 2000;

// Slider drags must not be yanked back by an in-flight poll; while the user
// holds one, the poll skips writing that control.
let holding = null;
// Which slice of the queue is currently rendered, so the poll can tell whether
// a refetch is actually needed. `length` is MPD's playlist_length, not the
// window size.
let queueWindow = { length: -1, start: -1, end: -1 };
const invalidateQueue = () => { queueWindow = { length: -1, start: -1, end: -1 }; };
let queueFetchedAt = 0;

// ---------- helpers ----------

async function api(path, body) {
  const opts = body === undefined
    ? {}
    : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  const res = await fetch(path, opts);
  const data = await res.json().catch(() => ({ error: `HTTP ${res.status}` }));
  if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

let toastTimer;
function toast(msg, kind) {
  const el = $("toast");
  el.textContent = msg;
  el.dataset.kind = kind || "ok";
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.hidden = true; }, 3200);
}

function conn(state, text) {
  const el = $("conn");
  el.dataset.state = state;
  el.textContent = text;
}

const clock = (s) => {
  s = Math.max(0, Math.round(s || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
};

function bytes(n) {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)));
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${u[i]}`;
}

function uptime(s) {
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  return d ? `${d}d ${h}h` : h ? `${h}h ${m}m` : `${m}m`;
}

function kv(el, rows) {
  el.replaceChildren(...rows.flatMap(([k, v]) => {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    return [dt, dd];
  }));
}

// ---------- renderers ----------

function renderSystem(s) {
  kv($("sys-kv"), [
    ["Host", s.hostname],
    ["Address", s.ip || "—"],
    ["Model", (s.model || "").replace(/^Raspberry Pi /, "Pi ")],
    ["Uptime", uptime(s.uptime)],
    ["CPU temp", s.cpu_temp == null ? "—" : `${s.cpu_temp} °C`],
    ["Load", s.load.map((n) => n.toFixed(2)).join("  ")],
  ]);

  const mem = s.memory.total ? (s.memory.used / s.memory.total) * 100 : 0;
  $("bar-mem").value = mem;
  $("mem-val").textContent = `${bytes(s.memory.used)} / ${bytes(s.memory.total)}`;

  const disk = s.disk.total ? (s.disk.used / s.disk.total) * 100 : 0;
  $("bar-disk").value = disk;
  $("disk-val").textContent = `${bytes(s.disk.free)} free`;

  // A live undervoltage means the board is browning out right now — that is a
  // different severity from "it happened once since boot", so it gets the
  // header pill and a red banner, not a grey footnote.
  const t = s.throttled;
  const now = [];
  const past = [];
  if (t) {
    if (t.undervoltage_now) now.push("UNDER-VOLTAGE");
    else if (t.undervoltage_ever) past.push("undervoltage since boot");
    if (t.throttled_now) now.push("THROTTLED");
    else if (t.throttled_ever) past.push("throttled since boot");
    if (t.freq_capped_now) now.push("CPU CAPPED");
  }
  const warn = $("sys-warn");
  warn.hidden = now.length === 0 && past.length === 0;
  warn.classList.toggle("critical", now.length > 0);
  warn.textContent = now.length
    ? `${now.join(" · ")} — check the 5 V supply and USB load (${t.bits})`
    : past.join(" · ");
  $("power").hidden = now.length === 0;
}

function renderLibrary(l) {
  kv($("lib-kv"), [
    ["Tracks", l.tracks.toLocaleString()],
    ["Artists", l.artists == null ? "—" : l.artists.toLocaleString()],
    ["Albums", l.albums == null ? "—" : l.albums.toLocaleString()],
    ["Size", bytes(l.bytes)],
    ["Indexed", l.scanned_at ? new Date(l.scanned_at * 1000).toLocaleString() : "—"],
    ["Source", l.source],
  ]);

  $("lib-services").replaceChildren(...Object.entries(l.services).map(([name, state]) => {
    const el = document.createElement("span");
    el.className = "svc";
    el.dataset.up = state === "active" ? "1" : "0";
    el.textContent = `${name} ${state}`;
    return el;
  }));
}

function renderPlayer(p) {
  if (!p) {
    $("np-title").textContent = "MPD unavailable";
    $("np-artist").textContent = "";
    $("np-album").textContent = "";
    $("np-meta").textContent = "";
    return;
  }
  const t = p.track;
  $("np-title").textContent = t.title || (p.playlist_length ? "—" : "queue empty");
  $("np-artist").textContent = t.artist || "";
  $("np-album").textContent = [t.album, t.date].filter(Boolean).join(" · ");
  $("btn-toggle").innerHTML = p.state === "play" ? "&#9208;" : "&#9205;";

  const seek = $("seek");
  seek.disabled = !p.duration;
  if (holding !== "seek") {
    seek.value = p.duration ? Math.round((p.elapsed / p.duration) * 1000) : 0;
  }
  $("np-elapsed").textContent = clock(p.elapsed);
  $("np-duration").textContent = clock(p.duration);

  const bits = [p.state];
  if (p.bitrate) bits.push(`${p.bitrate} kbps`);
  if (p.audio) bits.push(p.audio);
  if (p.playlist_length) bits.push(`${p.song_pos + 1}/${p.playlist_length}`);
  if (p.error) bits.push(`error: ${p.error}`);
  $("np-meta").textContent = bits.join("  ·  ");

  if (holding !== "vol-mpd" && p.volume >= 0) {
    $("vol-mpd").value = p.volume;
    $("vol-mpd-val").textContent = `${p.volume}%`;
  } else if (p.volume < 0) {
    $("vol-mpd-val").textContent = "n/a";
  }
}

function renderAudio(a) {
  const row = $("vol-alsa-row");
  const has = a.control !== null && a.level !== null;
  row.hidden = !has;
  $("btn-mute").hidden = !has;
  if (has && holding !== "vol-alsa") {
    $("vol-alsa").value = a.level;
    $("vol-alsa-val").textContent = `${a.level}%${a.muted ? " (muted)" : ""}`;
    $("btn-mute").textContent = a.muted ? "Unmute" : "Mute";
  }
  const active = a.cards.find((c) => c.index === a.default_card);
  $("audio-cards").textContent = a.cards.length
    ? `output: ${active ? `${active.name}${active.usb ? " (USB DAC)" : " (SoC jack)"}` : "?"}` +
      `  ·  cards: ${a.cards.map((c) => `${c.index}:${c.name}`).join(", ")}` +
      (a.control ? `  ·  mixer: ${a.control}` : "  ·  no hardware mixer")
    : "no ALSA cards";
}

function renderQueue(songs, pos) {
  $("queue-count").textContent = songs.length ? `(${songs.length})` : "";
  $("queue").replaceChildren(...songs.map((s) => {
    const li = document.createElement("li");
    li.className = s.pos === pos ? "active" : "";
    li.dataset.pos = s.pos;
    const n = document.createElement("span");
    n.className = "n";
    n.textContent = s.pos + 1;
    const t = document.createElement("span");
    t.className = "t";
    t.textContent = s.artist ? `${s.artist} — ${s.title}` : s.title;
    li.append(n, t);
    return li;
  }));
}

function renderBluetooth(b) {
  const c = b.controller;
  $("bt-meta").textContent = c.available
    ? `${c.name || "controller"} · ${c.powered ? "powered" : "off"}${c.discovering ? " · scanning" : ""}`
    : "no bluetooth controller";
  $("btn-bt-power").textContent = c.powered ? "Power off" : "Power on";
  $("btn-bt-power").dataset.on = c.powered ? "1" : "0";
  $("btn-bt-scan").disabled = !c.powered;

  $("bt-devices").replaceChildren(...b.devices.map((d) => {
    const li = document.createElement("li");
    const dot = document.createElement("span");
    dot.className = `dot${d.connected ? " on" : ""}`;
    const name = document.createElement("span");
    name.className = "name";
    name.textContent = d.name;
    const mac = document.createElement("span");
    mac.className = "mac";
    mac.textContent = d.mac;
    const btn = document.createElement("button");
    btn.className = "small";
    btn.textContent = d.connected ? "Disconnect" : d.paired ? "Connect" : "Pair";
    btn.dataset.mac = d.mac;
    btn.dataset.action = d.connected ? "disconnect" : d.paired ? "connect" : "pair";
    li.append(dot, name, mac, btn);
    return li;
  }));
}

// ---------- polling ----------

async function refreshQueue(pos, playlistLength) {
  const { queue } = await api("/api/player/queue");
  renderQueue(queue, pos);
  // Track the window MPD actually returned. Comparing against queue.length
  // would never match playlist_length once the window caps at 200, which
  // silently turned the 2 s tick into a 32 KB refetch every time.
  queueWindow = {
    length: playlistLength,
    start: queue.length ? queue[0].pos : -1,
    end: queue.length ? queue[queue.length - 1].pos : -1,
  };
  queueFetchedAt = Date.now();
}

async function poll() {
  try {
    const all = await api("/api/all");
    renderSystem(all.system);
    renderLibrary(all.library);
    renderAudio(all.audio);
    renderPlayer(all.player);
    conn("ok", all.player ? "live" : "mpd down");

    const p = all.player;
    if (p) {
      // Refetch only when the queue changed length, the current song moved
      // outside the loaded window, or the window went stale.
      const outsideWindow = p.song_pos >= 0 &&
        (p.song_pos < queueWindow.start || p.song_pos > queueWindow.end);
      if (queueWindow.length !== p.playlist_length || outsideWindow ||
          Date.now() - queueFetchedAt > 30000) {
        await refreshQueue(p.song_pos, p.playlist_length);
      } else {
        document.querySelectorAll("#queue li").forEach((li) => {
          li.classList.toggle("active", Number(li.dataset.pos) === p.song_pos);
        });
      }
    }
  } catch (err) {
    conn("bad", "offline");
    console.error(err);
  }
}

async function act(fn) {
  try {
    await fn();
  } catch (err) {
    toast(err.message, "bad");
  }
  poll();
}


// ---------- browse ----------

let browsePath = "";

function renderCrumbs(path) {
  const crumbs = $("crumbs");
  const parts = path ? path.split("/") : [];
  const nodes = [];

  const crumb = (label, target, isHere) => {
    if (isHere) {
      const span = document.createElement("span");
      span.className = "here";
      span.textContent = label;
      return span;
    }
    const b = document.createElement("button");
    b.textContent = label;
    b.dataset.path = target;
    return b;
  };

  nodes.push(crumb("Library", "", parts.length === 0));
  parts.forEach((part, i) => {
    const sep = document.createElement("span");
    sep.className = "sep";
    sep.textContent = "/";
    nodes.push(sep, crumb(part, parts.slice(0, i + 1).join("/"), i === parts.length - 1));
  });
  crumbs.replaceChildren(...nodes);
}

function renderTree(data) {
  const tree = $("tree");
  const rows = [];

  if (data.parent !== null) {
    const up = document.createElement("li");
    up.className = "dir";
    up.dataset.dir = data.parent;
    up.innerHTML = '<span class="ico">&#8617;</span><span class="label">..</span>';
    rows.push(up);
  }

  for (const d of data.directories) {
    const li = document.createElement("li");
    li.className = "dir";
    li.dataset.dir = d.path;
    const ico = document.createElement("span");
    ico.className = "ico";
    ico.textContent = "\u25B8";
    const label = document.createElement("span");
    label.className = "label";
    label.textContent = d.name;
    li.append(ico, label);
    rows.push(li);
  }

  for (const f of data.files) {
    const li = document.createElement("li");
    li.dataset.file = f.path;
    const ico = document.createElement("span");
    ico.className = "ico";
    ico.textContent = "\u266A";
    const label = document.createElement("span");
    label.className = "label";
    label.textContent = f.artist ? `${f.artist} — ${f.title || f.name}` : f.title || f.name;
    const dur = document.createElement("span");
    dur.className = "dur";
    dur.textContent = f.time ? clock(f.time) : "";
    const add = document.createElement("button");
    add.className = "small";
    add.textContent = "+";
    add.title = "Add to queue";
    add.dataset.add = f.path;
    li.append(ico, label, dur, add);
    rows.push(li);
  }

  if (rows.length === 0) {
    const li = document.createElement("li");
    li.className = "empty";
    li.textContent = "empty folder";
    rows.push(li);
  }
  tree.replaceChildren(...rows);
}

async function browse(path) {
  try {
    const data = await api(`/api/library/browse?path=${encodeURIComponent(path || "")}`);
    browsePath = data.path;
    renderCrumbs(data.path);
    renderTree(data);
    const atRoot = data.path === "";
    $("btn-folder-play").disabled = atRoot;
    $("btn-folder-add").disabled = atRoot;
    $("browse-meta").textContent =
      `${data.directories.length} folders · ${data.files.length} tracks` +
      (atRoot ? "  ·  open a folder to queue it" : `  ·  ${data.path}`);
  } catch (err) {
    $("browse-meta").textContent = err.message;
  }
}

$("tree").addEventListener("click", (ev) => {
  const addBtn = ev.target.closest("button[data-add]");
  if (addBtn) {
    ev.stopPropagation();
    act(async () => {
      await api("/api/player/add", { path: addBtn.dataset.add });
      invalidateQueue();
      toast("added to queue");
    });
    return;
  }
  const dir = ev.target.closest("li[data-dir]");
  if (dir) browse(dir.dataset.dir);
});

$("crumbs").addEventListener("click", (ev) => {
  const b = ev.target.closest("button[data-path]");
  if (b) browse(b.dataset.path);
});

$("btn-folder-play").addEventListener("click", () => act(async () => {
  await api("/api/player/add", { path: browsePath, replace: true });
  invalidateQueue();
  toast(`playing ${browsePath}`);
}));

$("btn-folder-add").addEventListener("click", () => act(async () => {
  await api("/api/player/add", { path: browsePath });
  invalidateQueue();
  toast(`queued ${browsePath}`);
}));

// ---------- wiring ----------

document.querySelectorAll(".transport button").forEach((btn) => {
  btn.addEventListener("click", () =>
    act(() => api("/api/player/command", { command: btn.dataset.cmd })));
});

$("queue").addEventListener("click", (ev) => {
  const li = ev.target.closest("li[data-pos]");
  if (li) act(() => api("/api/player/play", { pos: Number(li.dataset.pos) }));
});

$("btn-load").addEventListener("click", () => act(async () => {
  await api("/api/player/load", {});
  invalidateQueue();
}));

$("btn-rescan").addEventListener("click", () => act(async () => {
  await api("/api/library/rescan", {});
  toast("minidlna restarted — reindexing");
}));

function bindSlider(id, onCommit, onInput) {
  const el = $(id);
  const hold = () => { holding = id; };
  const release = () => { holding = null; };
  el.addEventListener("pointerdown", hold);
  el.addEventListener("keydown", hold);
  el.addEventListener("input", () => { hold(); onInput(Number(el.value)); });
  el.addEventListener("change", () => {
    const value = Number(el.value);
    release();
    act(() => onCommit(value));
  });
  el.addEventListener("pointerup", release);
  el.addEventListener("pointercancel", release);
  el.addEventListener("blur", release);
}

bindSlider("vol-mpd",
  (v) => api("/api/player/volume", { level: v }),
  (v) => { $("vol-mpd-val").textContent = `${v}%`; });

bindSlider("vol-alsa",
  (v) => api("/api/audio/volume", { level: v }),
  (v) => { $("vol-alsa-val").textContent = `${v}%`; });

bindSlider("seek",
  async (v) => {
    const p = await api("/api/player");
    if (p.duration) await api("/api/player/seek", { seconds: Math.round((v / 1000) * p.duration) });
  },
  (v) => { $("np-elapsed").textContent = `${Math.round(v / 10)}%`; });

$("btn-mute").addEventListener("click", () =>
  act(() => api("/api/audio/mute", { muted: $("btn-mute").textContent === "Mute" })));

$("btn-bt-power").addEventListener("click", () =>
  act(() => api("/api/bluetooth/power", { on: $("btn-bt-power").dataset.on !== "1" })));

$("btn-bt-scan").addEventListener("click", () => act(async () => {
  const btn = $("btn-bt-scan");
  btn.disabled = true;
  btn.textContent = "Scanning…";
  try {
    renderBluetooth(await api("/api/bluetooth/scan", { seconds: 8 }));
  } finally {
    btn.textContent = "Scan 8s";
    btn.disabled = false;
  }
}));

$("bt-devices").addEventListener("click", (ev) => {
  const btn = ev.target.closest("button[data-mac]");
  if (!btn) return;
  const label = btn.textContent;
  btn.disabled = true;
  btn.textContent = "…";
  act(async () => {
    try {
      renderBluetooth(await api("/api/bluetooth/action", {
        action: btn.dataset.action, mac: btn.dataset.mac,
      }));
    } catch (err) {
      btn.textContent = label;
      btn.disabled = false;
      throw err;
    }
  });
});

// Bluetooth is polled lazily: bluetoothctl is slow and the state rarely moves.
async function loadBluetooth() {
  try {
    renderBluetooth(await api("/api/bluetooth"));
  } catch (err) {
    $("bt-meta").textContent = err.message;
  }
}

poll();
loadBluetooth();
browse("");
setInterval(poll, POLL_MS);
setInterval(loadBluetooth, 20000);
