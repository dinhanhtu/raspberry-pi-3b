// Wait, in whatever target is running.
//
// The panel's poll is the same code on the Pi and in the browser, so the wait
// cannot be `std::thread::sleep` (it would block a wasm worker) or an axum
// future (absent from the client). Each feature names its own clock.

/// A wait shorter than a beat: the poll looks for an action's nudge on this
/// clock, so a press is seen a quarter of a second later rather than a whole
/// interval later.
pub async fn millis(ms: u32) {
    #[cfg(feature = "web")]
    {
        gloo_timers::future::TimeoutFuture::new(ms).await;
    }
    #[cfg(not(feature = "web"))]
    {
        tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
    }
}
