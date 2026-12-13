// Polled panels. Each `view` renders one block that carries its own
// `data-live` URL, so the page can be opened from cache and still update.

pub mod audio;
pub mod bluetooth;
pub mod library;
pub mod now;
pub mod queue;
pub mod system;
pub mod wifi;
