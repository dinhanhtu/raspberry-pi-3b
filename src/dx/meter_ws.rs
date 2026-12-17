// The meter's push channel: the Pi sends a reading every few tens of
// milliseconds to whoever opens the socket, instead of waiting to be asked.
//
// Each frame is the same JSON a `meter_read` answer carries, so the page has one
// shape to read. A reading is sent even when nothing played (all zeros), because
// the bars need to see silence to sink.

use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use tokio::time::{MissedTickBehavior, interval};

use crate::dx::read::meter::MeterRead;
use crate::host::meter;

/// How often a reading goes out; the page steps its ballistics by the same.
const PUSH: Duration = Duration::from_millis(50);

pub async fn upgrade(socket: WebSocketUpgrade) -> Response {
    socket.on_upgrade(push)
}

async fn push(mut socket: WebSocket) {
    let mut every = interval(PUSH);
    // A stalled phone gets the next reading, not a burst of the ones it missed.
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut seq = 0;
    loop {
        tokio::select! {
            _ = every.tick() => {
                let reading = meter::since(seq);
                seq = reading.seq;
                if socket.send(Message::text(frame(reading))).await.is_err() {
                    break;
                }
            }
            // Nothing is expected from the page; hearing it close, or fail, ends this.
            heard = socket.recv() => {
                if !matches!(heard, Some(Ok(_))) {
                    break;
                }
            }
        }
    }
}

fn frame(reading: meter::Reading) -> String {
    serde_json::to_string(&MeterRead::from(reading)).expect("a plain struct serialises")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_the_json_the_page_reads_back() {
        let sent = frame(meter::Reading {
            seq: 7,
            peak: [100, 20_000],
            rms: [50, 9_000],
        });
        let read: MeterRead = serde_json::from_str(&sent).unwrap();
        assert_eq!(
            read,
            MeterRead {
                seq: 7,
                peak: [100, 20_000],
                rms: [50, 9_000]
            }
        );
    }
}
