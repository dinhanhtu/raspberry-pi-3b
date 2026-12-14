// A recorded blob to the samples the correlator reads.
//
// The browser decodes the container, one channel is made of the take, and an
// offline context renders it at 4 kHz: its resampler is the low-pass the chirp
// needs, so no filter is written here. Both audio contexts are closed on every
// path, success or not, because a phone only allows a handful of them.

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioBuffer, AudioContext, Blob, OfflineAudioContext};

use super::{Fault, Take, capture::said, signal};

/// An `AudioContext` that closes itself, so a decode that fails half way does
/// not leave one open.
struct Context(AudioContext);

impl Drop for Context {
    fn drop(&mut self) {
        let _ = self.0.close();
    }
}

fn unreadable(error: JsValue) -> Fault {
    Fault::Decode(said(&error))
}

/// Decode `blob` to mono 16-bit samples at [`signal::RATE`].
pub async fn take(blob: &Blob) -> Result<Take, Fault> {
    let bytes = JsFuture::from(blob.array_buffer())
        .await
        .map_err(unreadable)?;
    render(bytes).await
}

/// Decode a recording the page already holds as bytes: the file a user picked,
/// when the phone has no microphone to offer.
pub async fn file(data: &[u8]) -> Result<Take, Fault> {
    render(js_sys::Uint8Array::from(data).buffer().into()).await
}

/// Decode an `ArrayBuffer` of an audio container.
async fn render(bytes: JsValue) -> Result<Take, Fault> {
    let decoded: AudioBuffer = {
        let context = Context(AudioContext::new().map_err(unreadable)?);
        let promise = context
            .0
            .decode_audio_data(&bytes.unchecked_into())
            .map_err(unreadable)?;
        JsFuture::from(promise)
            .await
            .map_err(unreadable)?
            .unchecked_into()
    };

    let sample_rate = decoded.sample_rate();
    let kept = signal::kept_frames(decoded.length() as usize, sample_rate);
    let channels = (0..decoded.number_of_channels())
        .map(|index| decoded.get_channel_data(index))
        .collect::<Result<Vec<_>, _>>()
        .map_err(unreadable)?;
    let mut mixed = signal::mono(&channels, kept);

    let offline = OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(
        1,
        signal::thinned_frames(kept, sample_rate),
        signal::RATE as f32,
    )
    .map_err(unreadable)?;
    let source = offline.create_buffer_source().map_err(unreadable)?;
    let copy = offline
        .create_buffer(1, kept as u32, sample_rate)
        .map_err(unreadable)?;
    copy.copy_to_channel(&mut mixed, 0).map_err(unreadable)?;
    source.set_buffer(Some(&copy));
    source
        .connect_with_audio_node(&offline.destination())
        .map_err(unreadable)?;
    source.start().map_err(unreadable)?;
    let rendered: AudioBuffer = JsFuture::from(offline.start_rendering().map_err(unreadable)?)
        .await
        .map_err(unreadable)?
        .unchecked_into();
    let thinned = rendered.get_channel_data(0).map_err(unreadable)?;

    Ok(Take {
        samples: signal::pcm(&thinned),
        rate: signal::RATE,
    })
}
