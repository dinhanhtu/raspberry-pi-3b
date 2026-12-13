// Wait, in whatever target is running.
//
// The panel's poll is the same code on the Pi and in the browser, so the wait
// cannot be `std::thread::sleep` (it would block a wasm worker) or an axum
// future (absent from the client). Each feature names its own clock.

pub async fn sleep(seconds: u64) {
    #[cfg(feature = "web")]
    {
        gloo_timers::future::TimeoutFuture::new((seconds * 1000) as u32).await;
    }
    #[cfg(not(feature = "web"))]
    {
        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
    }
}
