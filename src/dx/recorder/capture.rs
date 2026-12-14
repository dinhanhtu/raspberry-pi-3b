// One open microphone and the recorder reading it.
//
// Everything the take holds open - the stream's tracks, the recorder, the two
// callbacks - belongs to `Recording`, and `release` lets go of all of it. It
// runs on stop and again from `Drop`, so a take that is abandoned (the panel is
// left, a later step fails) still turns the phone's microphone indicator off.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, MediaDevices, MediaRecorder, MediaRecorderOptions,
    MediaStream, MediaStreamConstraints, MediaStreamTrack, RecordingState,
};

use super::{Fault, Take, decode, signal};

pub struct Recording {
    stream: MediaStream,
    recorder: MediaRecorder,
    chunks: Rc<RefCell<Vec<Blob>>>,
    // Held so the browser's callback stays alive for as long as the recorder
    // can call it; dropping it earlier would turn the call into an exception.
    _on_data: Closure<dyn FnMut(BlobEvent)>,
}

/// What the browser said, as one line: its error's name, else its message, else
/// whatever it threw.
pub(super) fn said(error: &JsValue) -> String {
    for key in ["name", "message"] {
        if let Some(text) = Reflect::get(error, &key.into())
            .ok()
            .and_then(|value| value.as_string())
        {
            return text;
        }
    }
    error.as_string().unwrap_or_else(|| format!("{error:?}"))
}

/// A property of the browser's global scope or navigator, `None` when the
/// browser does not define it. `web_sys` would hand back an undefined cast to
/// the type, which only throws when the first method is called.
fn offered(owner: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(owner, &key.into())
        .ok()
        .filter(|value| !value.is_undefined() && !value.is_null())
}

/// The constraints of a measurement: the processing a call wants (echo
/// cancelling, noise gating, gain) would eat or reshape the chirp.
fn constraints() -> Result<MediaStreamConstraints, JsValue> {
    let audio = Object::new();
    for key in ["echoCancellation", "noiseSuppression", "autoGainControl"] {
        Reflect::set(&audio, &key.into(), &JsValue::FALSE)?;
    }
    Reflect::set(&audio, &"channelCount".into(), &JsValue::from(1))?;
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&audio);
    constraints.set_video(&JsValue::FALSE);
    Ok(constraints)
}

fn release_tracks(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

/// Whether this page has a microphone API at all: false on plain http, where the
/// measurement can only come from a picked recording.
pub fn has_microphone() -> bool {
    offered(&js_sys::global(), "navigator")
        .and_then(|navigator| offered(&navigator, "mediaDevices"))
        .is_some()
}

/// Open the microphone and start recording. The recorder's existence is checked
/// before the prompt, so a browser that cannot record never takes the stream.
pub async fn open() -> Result<Recording, Fault> {
    let global = js_sys::global();
    let navigator = offered(&global, "navigator").ok_or(Fault::InsecureOrigin)?;
    let devices: MediaDevices = offered(&navigator, "mediaDevices")
        .ok_or(Fault::InsecureOrigin)?
        .unchecked_into();
    if offered(&global, "MediaRecorder").is_none() {
        return Err(Fault::NoRecorder);
    }

    let asked = constraints()
        .and_then(|constraints| devices.get_user_media_with_constraints(&constraints))
        .map_err(|error| Fault::Denied(said(&error)))?;
    let stream: MediaStream = JsFuture::from(asked)
        .await
        .map_err(|error| Fault::Denied(said(&error)))?
        .unchecked_into();

    match start(&stream) {
        Ok((recorder, chunks, on_data)) => Ok(Recording {
            stream,
            recorder,
            chunks,
            _on_data: on_data,
        }),
        Err(fault) => {
            release_tracks(&stream);
            Err(fault)
        }
    }
}

type Started = (
    MediaRecorder,
    Rc<RefCell<Vec<Blob>>>,
    Closure<dyn FnMut(BlobEvent)>,
);

fn start(stream: &MediaStream) -> Result<Started, Fault> {
    let recorder = match signal::pick_mime(MediaRecorder::is_type_supported) {
        Some(mime) => {
            let options = MediaRecorderOptions::new();
            options.set_mime_type(mime);
            MediaRecorder::new_with_media_stream_and_media_recorder_options(stream, &options)
        }
        None => MediaRecorder::new_with_media_stream(stream),
    }
    .map_err(|error| Fault::Recorder(said(&error)))?;

    let chunks = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&chunks);
    let on_data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
        if let Some(blob) = event.data().filter(|blob| blob.size() > 0.0) {
            sink.borrow_mut().push(blob);
        }
    });
    recorder.set_ondataavailable(Some(on_data.as_ref().unchecked_ref()));
    recorder
        .start()
        .map_err(|error| Fault::Recorder(said(&error)))?;
    Ok((recorder, chunks, on_data))
}

impl Recording {
    /// End the take: the recorder flushes its last chunk, the microphone is
    /// released, and the recording is decoded to samples at [`signal::RATE`].
    pub async fn stop(self) -> Result<Take, Fault> {
        let stopped = self.until_stopped();
        if self.recorder.state() != RecordingState::Inactive {
            self.recorder
                .stop()
                .map_err(|error| Fault::Recorder(said(&error)))?;
            JsFuture::from(stopped)
                .await
                .map_err(|error| Fault::Recorder(said(&error)))?;
        }
        self.release();

        let parts = Array::new();
        for chunk in self.chunks.borrow().iter() {
            parts.push(chunk);
        }
        let kind = BlobPropertyBag::new();
        kind.set_type(&self.recorder.mime_type());
        let blob = Blob::new_with_blob_sequence_and_options(&parts, &kind)
            .map_err(|error| Fault::Decode(said(&error)))?;
        decode::take(&blob).await
    }

    /// A promise that settles when the recorder has delivered its last chunk.
    fn until_stopped(&self) -> Promise {
        let recorder = self.recorder.clone();
        Promise::new(&mut |resolve, _| {
            let done = Closure::once_into_js(move || {
                let _ = resolve.call0(&JsValue::NULL);
            });
            recorder.set_onstop(Some(done.unchecked_ref()));
        })
    }

    /// Stop what is still running and let go of the microphone. Safe to run
    /// twice: a stopped recorder and a stopped track both ignore a second stop.
    fn release(&self) {
        if self.recorder.state() != RecordingState::Inactive {
            let _ = self.recorder.stop();
        }
        self.recorder.set_ondataavailable(None);
        release_tracks(&self.stream);
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.release();
    }
}
