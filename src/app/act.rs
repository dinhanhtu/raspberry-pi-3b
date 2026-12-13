// Form endpoints. Every one of them answers with a 303 back to the page that
// posted it, carrying `?ok=`/`?err=` when the host tool had something to say,
// so a refresh never re-runs the action.

pub mod audio;
pub mod bluetooth;
pub mod calibrate;
pub mod library;
pub mod player;
pub mod wifi;
