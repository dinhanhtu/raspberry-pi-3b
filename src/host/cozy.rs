// CozyLife Wi-Fi switches, spoken to over the local network: one JSON line over
// TCP port 5555 per command, no cloud and no account. `cmd` 0 names the device,
// 2 reads its state, 3 sets it; data point "1" is the power. The same devices
// answer a UDP broadcast on port 6095, which is how they are found.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

pub const PORT: u16 = 5555;
const DISCOVERY_PORT: u16 = 6095;
const TIMEOUT: Duration = Duration::from_secs(3);
const INFO: u64 = 0;
const QUERY: u64 = 2;
const SET: u64 = 3;
/// The data point that holds on/off.
const POWER: &str = "1";
/// A device that is chatty before it answers is not worth waiting out.
const LINES: usize = 5;

pub fn at(ip: Ipv4Addr) -> SocketAddr {
    SocketAddr::from((ip, PORT))
}

/// One command as the device wants it: a line of JSON ending in CRLF.
fn frame(cmd: u64, msg: Value) -> String {
    let sn = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    format!(
        "{}\r\n",
        json!({"pv": 0, "cmd": cmd, "sn": sn.to_string(), "msg": msg})
    )
}

/// The first line of `reply` that answers `cmd`; the device's refusal (`res` not 0) is an error.
fn answer(reader: impl BufRead, cmd: u64) -> Result<Value, String> {
    for line in reader.lines().take(LINES) {
        let line = line.map_err(|err| format!("no answer from the switch: {err}"))?;
        let Ok(reply) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if reply["cmd"].as_u64() != Some(cmd) {
            continue;
        }
        return match reply["res"].as_i64() {
            Some(0) | None => Ok(reply),
            Some(code) => Err(format!("the switch refused it (code {code})")),
        };
    }
    Err("the switch did not answer".into())
}

fn talk(addr: SocketAddr, cmd: u64, msg: Value) -> Result<Value, String> {
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|err| format!("cannot reach the switch at {}: {err}", addr.ip()))?;
    // A switch that goes quiet mid-answer must not hold the timer or a page poll.
    stream.set_read_timeout(Some(TIMEOUT)).ok();
    stream.set_write_timeout(Some(TIMEOUT)).ok();
    stream
        .write_all(frame(cmd, msg).as_bytes())
        .map_err(|err| format!("cannot send to the switch: {err}"))?;
    answer(BufReader::new(stream), cmd)
}

/// Whether the switch is on, from a state query's answer.
fn power_of(reply: &Value) -> Option<bool> {
    reply["msg"]["data"][POWER].as_i64().map(|value| value != 0)
}

pub fn power(addr: SocketAddr) -> Result<bool, String> {
    let reply = talk(addr, QUERY, json!({"attr": [0]}))?;
    power_of(&reply).ok_or_else(|| "the switch did not say if it is on".into())
}

pub fn set_power(addr: SocketAddr, on: bool) -> Result<(), String> {
    let data = json!({POWER: i32::from(on)});
    talk(addr, SET, json!({"attr": [1], "data": data})).map(|_| ())
}

/// Every device that answers a broadcast within a few seconds, with its product id.
/// Three broadcasts, because a device may miss one.
pub fn discover() -> Vec<(Ipv4Addr, String)> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    socket.set_broadcast(true).ok();
    let mut found: Vec<(Ipv4Addr, String)> = Vec::new();
    let start = Instant::now();
    let mut buffer = [0u8; 2048];
    for round in 1..=3u32 {
        let probe = frame(INFO, json!({}));
        socket
            .send_to(probe.as_bytes(), (Ipv4Addr::BROADCAST, DISCOVERY_PORT))
            .ok();
        let until = start + Duration::from_secs(2) * round;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            socket
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .ok();
            let Ok((len, from)) = socket.recv_from(&mut buffer) else {
                break;
            };
            if let (std::net::IpAddr::V4(ip), Some(pid)) = (from.ip(), product(&buffer[..len]))
                && !found.iter().any(|(seen, _)| *seen == ip)
            {
                found.push((ip, pid));
            }
        }
    }
    found
}

/// The product id in a device's answer to the broadcast; anything else on the port is not one.
fn product(datagram: &[u8]) -> Option<String> {
    let reply: Value = serde_json::from_slice(datagram).ok()?;
    if reply["cmd"].as_u64() != Some(INFO) {
        return None;
    }
    reply["msg"]["did"].as_str()?;
    Some(reply["msg"]["pid"].as_str().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    /// A device on loopback that reads one line and answers with `reply`; returns the line it was sent.
    fn device(reply: &'static str) -> (SocketAddr, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(stream.try_clone().unwrap())
                .read_line(&mut line)
                .unwrap();
            // Closing after the reply is what lets a test of a silent device end at once.
            stream.write_all(reply.as_bytes()).unwrap();
            line
        });
        (addr, handle)
    }

    #[test]
    fn switching_off_sends_data_point_one_as_zero_and_waits_for_the_ok() {
        let (addr, sent) = device("{\"cmd\":3,\"pv\":0,\"msg\":{},\"res\":0}\r\n");
        assert_eq!(set_power(addr, false), Ok(()));
        let sent: Value = serde_json::from_str(&sent.join().unwrap()).unwrap();
        assert_eq!(sent["cmd"], 3);
        assert_eq!(sent["msg"]["attr"], json!([1]));
        assert_eq!(sent["msg"]["data"], json!({"1": 0}));
    }

    #[test]
    fn the_state_answer_says_on_or_off() {
        let (on, _) = device("{\"cmd\":2,\"msg\":{\"attr\":[1],\"data\":{\"1\":1}},\"res\":0}\r\n");
        assert_eq!(power(on), Ok(true));
        let (off, _) =
            device("{\"cmd\":2,\"msg\":{\"attr\":[1],\"data\":{\"1\":0}},\"res\":0}\r\n");
        assert_eq!(power(off), Ok(false));
    }

    #[test]
    fn a_refusal_and_a_silent_device_are_errors_not_a_state() {
        let (addr, _) = device("{\"cmd\":3,\"msg\":{},\"res\":1}\r\n");
        assert!(set_power(addr, true).unwrap_err().contains("refused"));
        let (addr, _) = device("not json\r\n{\"cmd\":9,\"res\":0}\r\n");
        assert!(set_power(addr, true).is_err());
    }

    #[test]
    fn nothing_listening_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        assert!(power(addr).unwrap_err().contains("cannot reach"));
    }

    #[test]
    fn only_a_device_answer_counts_as_found() {
        let device = br#"{"cmd":0,"pv":0,"msg":{"did":"abc","dtp":"00","pid":"p1"},"res":0}"#;
        assert_eq!(product(device), Some("p1".to_string()));
        assert_eq!(product(b"hello"), None);
        assert_eq!(product(br#"{"cmd":0,"msg":{}}"#), None);
    }
}
