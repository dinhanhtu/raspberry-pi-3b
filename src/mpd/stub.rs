// Scripted MPD server for tests: one thread accepts connections, answers the
// greeting, then replies to each command line from a lookup table keyed by the
// command verb. Keeps the protocol tests honest without a running daemon.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::JoinHandle;

pub struct StubMpd {
    port: u16,
    _thread: JoinHandle<()>,
}

impl StubMpd {
    pub fn start(script: Vec<(&'static str, Vec<u8>)>) -> StubMpd {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub");
        let port = listener.local_addr().expect("addr").port();
        let script: Vec<(String, Vec<u8>)> = script
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let thread = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let script = script.clone();
                std::thread::spawn(move || serve(stream, script));
            }
        });
        StubMpd {
            port,
            _thread: thread,
        }
    }

    pub fn addr(&self) -> (String, u16) {
        ("127.0.0.1".to_string(), self.port)
    }
}

fn serve(stream: TcpStream, script: Vec<(String, Vec<u8>)>) {
    let Ok(write_half) = stream.try_clone() else {
        return;
    };
    let mut writer = write_half;
    let mut reader = BufReader::new(stream);
    if writer.write_all(b"OK MPD 0.23.5\n").is_err() {
        return;
    }
    let _ = writer.flush();
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap_or(0) > 0 {
        let verb = line.split_whitespace().next().unwrap_or("").to_string();
        let reply = script
            .iter()
            .find(|(cmd, _)| *cmd == verb)
            .map(|(_, bytes)| bytes.clone())
            .unwrap_or_else(|| format!("ACK [5@0] {{}} unknown command \"{verb}\"\n").into_bytes());
        if writer.write_all(&reply).is_err() {
            return;
        }
        let _ = writer.flush();
        line.clear();
    }
}
