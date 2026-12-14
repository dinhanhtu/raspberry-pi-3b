// The measurement run, driven from the phone.
//
// The Pi cannot hear its own speakers, so the phone is both the microphone and
// the clock: it records from before the chirp until after both copies have
// arrived, decodes the take, thins it to 4 kHz and posts the samples back. The
// Pi correlates them with the chirp it knows and replies with the gap.
//
// Every route answers 200 with `ok`/`err`; a failed round is reported next to
// the speaker that caused it and does not abort the run.

(function () {
  "use strict";

  const RATE = 4000;
  // A take longer than this is thinned: the chirps in a stream are spread over
  // the whole of it, and the phone has to hold the lot before it posts them.
  const MAX_SECONDS = 30;
  // Two rounds per speaker: the first one wakes a Bluetooth link up.
  const ROUNDS = 2;

  const go = document.getElementById("cal-go");
  const apply = document.getElementById("cal-apply");
  const log = document.getElementById("cal-log");
  const where = document.getElementById("cal-where");
  const results = document.getElementById("cal-results");
  const rows = Array.from(document.querySelectorAll("[data-cal-label]"));
  const labels = rows.map(function (row) {
    return row.getAttribute("data-cal-label");
  });

  function sleep(ms) {
    return new Promise(function (resolve) {
      setTimeout(resolve, ms);
    });
  }

  function say(message) {
    log.textContent = message;
  }

  // Why `recordOpen` could not open the microphone, so a later "chirps stopped"
  // can still say it instead of losing it; see `recordOpen`.
  let micError = null;

  function state(label, text) {
    const row = rows.find(function (node) {
      return node.getAttribute("data-cal-label") === label;
    });
    if (!row) return;
    const cell = row.querySelector("[data-cal-state]");
    if (cell) cell.textContent = text;
  }

  async function post(path, body) {
    // The page can be served under a prefix (a proxy that mounts it at /pi/):
    // that proxy rewrites the markup's paths but cannot see one built here, so
    // resolve against the page's own directory instead of the origin root.
    const here = location.pathname.replace(/[^/]*$/, "");
    const reply = await fetch(here + path.replace(/^\//, ""), {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body || {}),
    });
    if (!reply.ok) throw new Error(path + ": HTTP " + reply.status);
    return reply.json();
  }

  function pickMime() {
    const choices = [
      "audio/webm;codecs=opus",
      "audio/webm",
      "audio/ogg;codecs=opus",
      "audio/mp4",
    ];
    if (typeof MediaRecorder === "undefined") return null;
    for (const choice of choices) {
      if (MediaRecorder.isTypeSupported(choice)) return choice;
    }
    return "";
  }

  // One take around one chirp: open the microphone, ask for the chirp, and keep
  // recording until both copies are in - the Pi's lead-in plus the longest
  // delay on the way to the speaker.
  async function record(trigger) {
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: false,
          noiseSuppression: false,
          autoGainControl: false,
          channelCount: 1,
        },
        video: false,
      });
    } catch (error) {
      // A frame, a plain-http address or a refused prompt all land here: say so
      // and name the path that still works instead of a bare "Permission denied".
      throw new Error(
        "the microphone is not available to this page (" +
          String((error && error.name) || error) +
          ") - open the dashboard over https and allow the microphone, or record a chirp with a recorder app and pick the file below",
      );
    }
    const mime = pickMime();
    const recorder = new MediaRecorder(stream, mime ? { mimeType: mime } : undefined);
    const chunks = [];
    recorder.ondataavailable = function (event) {
      if (event.data && event.data.size) chunks.push(event.data);
    };
    const stopped = new Promise(function (resolve) {
      recorder.onstop = function () {
        resolve(new Blob(chunks, { type: recorder.mimeType }));
      };
    });
    try {
      recorder.start();
      await sleep(250);
      const burst = await trigger();
      if (!burst.ok) throw new Error(burst.err || "the chirp was not played");
      await sleep(burst.burst_ms + 900);
    } finally {
      if (recorder.state !== "inactive") recorder.stop();
      stream.getTracks().forEach(function (track) {
        track.stop();
      });
    }
    return { blob: await stopped };
  }

  // A take that runs until the caller stops it: the same microphone as `record`,
  // but the end is the user's second press rather than a known burst length.
  // Answers null when the page has no microphone, so the chirps can still be
  // played and recorded with a recorder app. Sets `micError` to the reason so
  // `stopChirps` can still say it once the loop is stopped - without this, the
  // message here was overwritten by "chirps stopped" a few seconds later and
  // the person never learned why it fell back to the file picker.
  async function recordOpen() {
    micError = null;
    if (!navigator.mediaDevices) {
      micError = "no microphone API on this page";
      return null;
    }
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: false,
          noiseSuppression: false,
          autoGainControl: false,
          channelCount: 1,
        },
        video: false,
      });
    } catch (error) {
      micError = "the microphone is not available to this page (" + String((error && error.name) || error) + ")";
      say(micError + ": record the chirps with a recorder app and pick the file below");
      return null;
    }
    const mime = pickMime();
    const recorder = new MediaRecorder(stream, mime ? { mimeType: mime } : undefined);
    const chunks = [];
    recorder.ondataavailable = function (event) {
      if (event.data && event.data.size) chunks.push(event.data);
    };
    const stopped = new Promise(function (resolve) {
      recorder.onstop = function () {
        resolve(new Blob(chunks, { type: recorder.mimeType }));
      };
    });
    recorder.start();
    return {
      async stop() {
        if (recorder.state !== "inactive") recorder.stop();
        stream.getTracks().forEach(function (track) {
          track.stop();
        });
        return stopped;
      },
    };
  }

  // Decode a take to mono i16 at RATE. The chirp lives below 2 kHz, so the
  // browser's own resampler is filter enough.
  async function decode(blob) {
    const context = new AudioContext();
    let buffer;
    try {
      buffer = await context.decodeAudioData(await blob.arrayBuffer());
    } finally {
      context.close();
    }
    const channels = buffer.numberOfChannels;
    const length = Math.min(
      buffer.length,
      Math.ceil(buffer.sampleRate * MAX_SECONDS),
    );
    const mono = new Float32Array(length);
    for (let channel = 0; channel < channels; channel += 1) {
      const data = buffer.getChannelData(channel);
      for (let index = 0; index < length; index += 1) {
        mono[index] += data[index] / channels;
      }
    }
    const frames = Math.max(1, Math.floor((length * RATE) / buffer.sampleRate));
    const offline = new OfflineAudioContext(1, frames, RATE);
    const source = offline.createBufferSource();
    const copy = offline.createBuffer(1, length, buffer.sampleRate);
    copy.copyToChannel(mono, 0);
    source.buffer = copy;
    source.connect(offline.destination);
    source.start();
    const rendered = await offline.startRendering();
    const samples = rendered.getChannelData(0);
    const pcm = new Int16Array(samples.length);
    for (let index = 0; index < samples.length; index += 1) {
      const value = Math.max(-1, Math.min(1, samples[index]));
      pcm[index] = Math.round(value * 32767);
    }
    return pcm;
  }

  // One speaker's line in the results table. A file measurement answers only
  // for the speaker it was recorded for, so its line is written the moment the
  // take is read - waiting for Apply left the table saying nothing measured
  // while the number sat in a grey line below it.
  function writeRow(label, heard, next) {
    if (!results) return;
    const placeholder = results.querySelector("[data-cal-placeholder]");
    if (placeholder) placeholder.remove();
    let line = results.querySelector('[data-cal-row="' + label + '"]');
    if (!line) {
      line = document.createElement("tr");
      line.setAttribute("data-cal-row", label);
      line.append(
        document.createElement("td"),
        document.createElement("td"),
        document.createElement("td"),
      );
      results.append(line);
    }
    const cells = line.children;
    cells[0].textContent = label;
    cells[1].textContent = heard;
    cells[2].textContent = next;
  }

  function publish(reply) {
    if (!results) return;
    results.textContent = "";
    // The page states two settings the run changes: the wired output's hold and
    // each speaker's own delay. Leaving them at their pre-run numbers would
    // describe a setting the Apply just replaced.
    const stageLine = document.getElementById("cal-stage");
    if (stageLine) stageLine.textContent = String(reply.stage_ms);
    const measured = {};
    rows.forEach(function (row) {
      const label = row.getAttribute("data-cal-label");
      if (row.dataset.delta) measured[label] = Number(row.dataset.delta);
    });
    labels.forEach(function (label) {
      const written = (reply.sinks || []).find(function (knob) {
        return knob.label === label;
      });
      writeRow(
        label,
        measured[label] === undefined
          ? "—"
          : Math.round(measured[label]) + " ms late",
        written ? written.delay_ms + " ms" : "unchanged",
      );
      const now = document.querySelector('[data-cal-now="' + label + '"]');
      if (now && written) now.textContent = written.delay_ms + " ms";
    });
  }

  async function measureLabel(label, index, total) {
    let last = null;
    for (let round = 1; round <= ROUNDS; round += 1) {
      state(label, "round " + round);
      where.textContent =
        "measuring " + label + " (" + (index + 1) + " of " + total + "), round " + round;
      const solo = await post("/act/calibrate/solo", { label: label });
      if (!solo.ok) throw new Error(solo.err || "the speaker could not be soloed");
      const take = await record(function () {
        return post("/act/calibrate/play", { label: label });
      });
      const pcm = await decode(take.blob);
      const reply = await post("/act/calibrate/measure", {
        label: label,
        rate: RATE,
        samples: Array.from(pcm),
      });
      if (!reply.ok) throw new Error(reply.err || "the recording was not readable");
      last = reply;
      const row = rows.find(function (node) {
        return node.getAttribute("data-cal-label") === label;
      });
      if (row) row.dataset.delta = String(reply.delta_ms);
      state(label, Math.round(reply.delta_ms) + " ms late");
      say(
        label +
          ": the speaker arrives " +
          Math.round(reply.delta_ms) +
          " ms after the wired output (" +
          Math.round(reply.arrivals_ms[0]) +
          " and " +
          Math.round(reply.arrivals_ms[1]) +
          " ms into the take).",
      );
    }
    return last;
  }

  // The routes that switch a speaker or keep a delta need a run open, and only
  // Measure used to open one: a chirp or a file chosen first was answered with
  // "no alignment run in progress". Every entry point opens the run if it is
  // not already open, and applies or drops it from there.
  let running = false;

  async function ensureRun() {
    if (running) return null;
    const begin = await post("/act/calibrate/begin", {});
    if (!begin.ok) throw new Error(begin.err || "the run could not start");
    if (!begin.listening || begin.listening.length === 0) {
      throw new Error("no speaker is switched on");
    }
    running = true;
    return begin;
  }

  async function run() {
    go.disabled = true;
    apply.disabled = true;
    try {
      running = false;
      const begin = await post("/act/calibrate/begin", {});
      if (!begin.ok) {
        say(begin.err || "the run could not start");
        return;
      }
      if (!begin.listening || begin.listening.length === 0) {
        say("no speaker is switched on");
        return;
      }
      running = true;
      if (begin.playing) say("the player is stopped for the run and resumed on Apply.");
      // Plain http on a LAN address has no microphone API at all: the run is
      // open, so the file pickers below are the whole measurement.
      if (!navigator.mediaDevices) {
        where.textContent = "run open - pick a recording for each speaker below";
        say("no microphone on this address: upload a recording per speaker, then press Apply.");
        go.disabled = false;
        return;
      }
      where.textContent = "starting";
      const names = begin.listening;
      for (let index = 0; index < names.length; index += 1) {
        await measureLabel(names[index], index, names.length);
      }
      where.textContent = "measured " + names.length + " speaker(s); press Apply";
      apply.disabled = false;
    } catch (error) {
      where.textContent = "";
      say(String(error && error.message ? error.message : error));
      // The run stays open on the Pi so a retry does not re-snapshot the knobs.
      go.disabled = false;
    }
  }

  async function commit() {
    apply.disabled = true;
    try {
      const reply = await post("/act/calibrate/apply", {});
      if (!reply.ok) {
        say(reply.err || "the delays were not written");
        apply.disabled = false;
        return;
      }
      running = false;
      publish(reply);
      let line =
        "the wired output now waits " + reply.stage_ms + " ms; every speaker took the difference.";
      if (reply.spread_ms > 3000) {
        line +=
          " The speakers are " +
          Math.round(reply.spread_ms) +
          " ms apart, more than the wired output can hold: measure again.";
      }
      say(line);
      where.textContent = "applied";
      go.disabled = false;
    } catch (error) {
      say(String(error && error.message ? error.message : error));
      apply.disabled = false;
    }
  }

  async function fromFile(label, input) {
    const file = input.files && input.files[0];
    if (!file) return;
    try {
      state(label, "reading");
      await ensureRun();
      const solo = await post("/act/calibrate/solo", { label: label });
      if (!solo.ok) throw new Error(solo.err || "the speaker could not be soloed");
      const pcm = await decode(file);
      const reply = await post("/act/calibrate/measure", {
        label: label,
        rate: RATE,
        samples: Array.from(pcm),
      });
      if (!reply.ok) throw new Error(reply.err || "the recording was not readable");
      const row = rows.find(function (node) {
        return node.getAttribute("data-cal-label") === label;
      });
      if (row) row.dataset.delta = String(reply.delta_ms);
      state(label, Math.round(reply.delta_ms) + " ms late");
      writeRow(
        label,
        Math.round(reply.delta_ms) + " ms late",
        "apply to write it",
      );
      say(label + ": " + Math.round(reply.delta_ms) + " ms late, from the file.");
      apply.disabled = false;
    } catch (error) {
      const why = error && error.message ? error.message : String(error);
      state(label, "failed");
      writeRow(label, "failed", why);
      say(why);
    } finally {
      input.value = "";
    }
  }

  if (go) go.addEventListener("click", run);
  if (apply) apply.addEventListener("click", commit);
  // Measure a recording the phone made while the chirps ran, and keep the delay
  // it holds: the Pi answers with the median of every chirp in the take and how
  // many that was.
  async function measureTake(label, blob) {
    const pcm = await decode(blob);
    if (pcm.length < RATE) {
      throw new Error("the take is too short to hold a chirp: chirp for a little longer");
    }
    const reply = await post("/act/calibrate/measure", {
      label: label,
      rate: RATE,
      samples: Array.from(pcm),
    });
    if (!reply.ok) throw new Error(reply.err || "the recording was not readable");
    const row = rows.find(function (node) {
      return node.getAttribute("data-cal-label") === label;
    });
    if (row) row.dataset.delta = String(reply.delta_ms);
    state(label, Math.round(reply.delta_ms) + " ms late");
    say(
      label +
        " arrives " +
        Math.round(reply.delta_ms) +
        " ms after the wired output, the median of " +
        reply.chirps +
        (reply.chirps === 1 ? " chirp" : " chirps") +
        " (" +
        Math.round(reply.arrivals_ms[0]) +
        " and " +
        Math.round(reply.arrivals_ms[1]) +
        " ms into the take). The longer you chirp, the tighter the number.",
    );
  }

  // Chirping runs until the button is pressed again, and the phone records the
  // whole time: a stream of chirps answers every reading the recording holds, so
  // one missed copy cannot become the delay.
  let chirping = null;

  async function stopChirps() {
    const current = chirping;
    chirping = null;
    if (!current) return null;
    current.button.textContent = "Chirp " + current.label;
    await post("/act/calibrate/chirps/stop", {});
    if (!current.take) {
      state(current.label, "—");
      say(
        (micError ? micError + " - " : "") + "chirps stopped. Pick the recording below to measure it.",
      );
      micError = null;
      return null;
    }
    return { label: current.label, blob: await current.take.stop() };
  }

  document.querySelectorAll("[data-cal-play]").forEach(function (button) {
    button.addEventListener("click", async function () {
      const label = button.getAttribute("data-cal-play");
      try {
        if (chirping && chirping.label === label) {
          const take = await stopChirps();
          if (take) await measureTake(label, take.blob);
          return;
        }
        const other = await stopChirps();
        if (other) await measureTake(other.label, other.blob);
        const begin = await ensureRun();
        if (begin && begin.playing) {
          say("the player is stopped for the run and resumed on Apply.");
        }
        const solo = await post("/act/calibrate/solo", { label: label });
        if (!solo.ok) throw new Error(solo.err || "the speaker could not be soloed");
        const take = await recordOpen();
        const reply = await post("/act/calibrate/chirps/start", { label: label });
        if (!reply.ok) {
          if (take) await take.stop();
          throw new Error(reply.err || "the chirps did not start");
        }
        chirping = { label: label, button: button, take: take };
        button.textContent = "Stop " + label;
        state(label, "chirping");
        const wake = Math.round((reply.wake_ms || 0) / 1000);
        const file = Math.round((reply.file_ms || 0) / 1000);
        say(
          (wake
            ? label + " is waking: the first chirp comes after " + wake + " s. "
            : "") +
            "Playing the chirp file: " +
            (reply.chirps || 5) +
            " chirps " +
            (Math.round(reply.period_ms / 100) / 10) +
            " s apart, " +
            file +
            " s a pass, on a loop until you press Stop. " +
            label +
            " keeps playing silence after that, so it stays awake.",
        );
      } catch (error) {
        say(String(error && error.message ? error.message : error));
      }
    });
  });
  document.querySelectorAll("[data-cal-file]").forEach(function (input) {
    input.addEventListener("change", function () {
      fromFile(input.getAttribute("data-cal-file"), input);
    });
  });

  if (!window.isSecureContext || !navigator.mediaDevices) {
    where.textContent =
      "the microphone needs the https address; use a recording and the file pickers below";
  }
})();