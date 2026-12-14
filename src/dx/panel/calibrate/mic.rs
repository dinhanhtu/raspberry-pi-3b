// The microphone, or the honest absence of one.
//
// The panel renders on the Pi (server-side, for the first paint) and runs in the
// browser. Only the browser has a microphone, so the server build gets stubs
// that fail the way a browser without one does: the page compiles once and the
// stubs are never reached, because no event fires before hydration.

#[cfg(feature = "web")]
pub use crate::dx::recorder::capture::{Recording, has_microphone, open};
#[cfg(feature = "web")]
pub use crate::dx::recorder::file;

#[cfg(not(feature = "web"))]
pub use stub::*;

#[cfg(not(feature = "web"))]
mod stub {
    use crate::dx::recorder::{Fault, Take};

    pub struct Recording;

    impl Recording {
        pub async fn stop(self) -> Result<Take, Fault> {
            Err(Fault::InsecureOrigin)
        }
    }

    pub fn has_microphone() -> bool {
        false
    }

    pub async fn open() -> Result<Recording, Fault> {
        Err(Fault::InsecureOrigin)
    }

    pub async fn file(_data: &[u8]) -> Result<Take, Fault> {
        Err(Fault::InsecureOrigin)
    }
}
