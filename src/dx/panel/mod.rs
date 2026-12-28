// One module per page. A panel owns its markup, its drafts and its poll, and
// reaches the host only through `crate::dx::api` (reads) and `/act/*` (writes).

pub mod audio;
pub mod bluetooth;
pub mod browse;
pub mod calibrate;
pub mod dial;
pub mod library;
pub mod meter;
pub mod missing;
pub mod player;
pub mod queue;
pub mod queue_tools;
pub mod restart;
pub mod saved;
pub mod search;
pub mod system;
pub mod wifi;
pub mod wifi_tags;
