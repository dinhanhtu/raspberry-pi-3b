// The Pi's push channel for the meter: a WebSocket the browser opens to
// `/meter/ws`, over which the Pi sends a reading every few tens of milliseconds.
//
// Asking over HTTP costs a round trip per reading, and over Tailscale or the
// em-pi proxy that is ~200 ms: the bars then move three times a second. A pushed
// reading arrives at the Pi's own pace, so the glide has something to glide
// between. The component keeps polling as the fallback for a hop that does not
// carry sockets.

use crate::dx::read::meter::MeterRead;

/// The socket's address on the page's own origin. A page served under another
/// app's prefix (em-pi's `/pi`) has to ask under it, or the proxy never sees it.
// Only the browser opens sockets; the server build keeps it for its test.
#[cfg_attr(not(feature = "web"), allow(dead_code))]
pub fn ws_url(secure: bool, host: &str, prefix: Option<&str>) -> String {
    let scheme = if secure { "wss" } else { "ws" };
    format!("{scheme}://{host}{}/meter/ws", prefix.unwrap_or(""))
}

#[cfg(feature = "web")]
mod socket {
    use std::cell::Cell;
    use std::rc::Rc;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    use super::{MeterRead, ws_url};

    /// One open connection. Dropping it closes the socket and frees its handlers.
    pub struct Feed {
        ws: web_sys::WebSocket,
        closed: Rc<Cell<bool>>,
        heard: Rc<Cell<u32>>,
        _handlers: (
            Closure<dyn FnMut(web_sys::MessageEvent)>,
            Closure<dyn FnMut()>,
        ),
    }

    impl Feed {
        /// `None` when the page cannot name its own address or the browser refuses
        /// the socket outright; a socket that fails later reads as `closed`.
        pub fn open(mut on_read: impl FnMut(MeterRead) + 'static) -> Option<Feed> {
            let location = web_sys::window()?.location();
            let secure = location.protocol().ok()? == "https:";
            let prefix = crate::dx::served_under();
            let url = ws_url(secure, &location.host().ok()?, prefix.as_deref());
            let ws = web_sys::WebSocket::new(&url).ok()?;
            let closed = Rc::new(Cell::new(false));
            let heard = Rc::new(Cell::new(0u32));

            let count = heard.clone();
            let message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
                move |event: web_sys::MessageEvent| {
                    let read = event
                        .data()
                        .as_string()
                        .and_then(|text| serde_json::from_str::<MeterRead>(&text).ok());
                    if let Some(read) = read {
                        count.set(count.get().wrapping_add(1));
                        on_read(read);
                    }
                },
            );
            let gone = closed.clone();
            let end = Closure::<dyn FnMut()>::new(move || gone.set(true));
            ws.set_onmessage(Some(message.as_ref().unchecked_ref()));
            ws.set_onclose(Some(end.as_ref().unchecked_ref()));
            ws.set_onerror(Some(end.as_ref().unchecked_ref()));
            Some(Feed {
                ws,
                closed,
                heard,
                _handlers: (message, end),
            })
        }

        pub fn closed(&self) -> bool {
            self.closed.get()
        }

        /// How many readings have arrived; a count that stops moving is a socket
        /// the network dropped without telling anyone.
        pub fn heard(&self) -> u32 {
            self.heard.get()
        }
    }

    impl Drop for Feed {
        fn drop(&mut self) {
            self.ws.set_onmessage(None);
            self.ws.set_onclose(None);
            self.ws.set_onerror(None);
            let _ = self.ws.close();
        }
    }
}

// The server renders the same component tree but never opens a socket, so its
// build only needs the type to exist.
#[cfg(not(feature = "web"))]
mod socket {
    use super::MeterRead;

    pub struct Feed;

    impl Feed {
        pub fn open(_on_read: impl FnMut(MeterRead) + 'static) -> Option<Feed> {
            None
        }

        pub fn closed(&self) -> bool {
            true
        }

        pub fn heard(&self) -> u32 {
            0
        }
    }
}

pub use socket::Feed;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_follows_the_pages_scheme_and_any_proxy_prefix() {
        assert_eq!(
            ws_url(false, "100.89.17.83:8080", None),
            "ws://100.89.17.83:8080/meter/ws"
        );
        assert_eq!(
            ws_url(true, "pi.example.com", Some("/pi")),
            "wss://pi.example.com/pi/meter/ws"
        );
    }
}
