// Minimal MPD client: the line protocol, spoken directly.
//
// One connection per command, like the Python client: MPD's idle semantics and
// a 1 GHz single board make a pooled connection more trouble than a 3 ms
// connect. Reads are byte-oriented and decoded lossily, so a Latin-1 tag from a
// 90s rip costs one replacement character instead of the whole reply.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub mod actions;
pub mod client;
pub mod queue;
#[cfg(test)]
pub mod stub;

const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub struct MpdError(pub String);

impl std::fmt::Display for MpdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MpdError {}

impl From<std::io::Error> for MpdError {
    fn from(err: std::io::Error) -> Self {
        MpdError(err.to_string())
    }
}

pub struct Conn {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Conn {
    pub fn new(host: &str, port: u16) -> Result<Conn, MpdError> {
        let addr = (host, port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| MpdError(format!("{host}:{port} did not resolve")))?;
        let stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let writer = stream.try_clone()?;
        let mut conn = Conn {
            reader: BufReader::new(stream),
            writer,
        };
        let greeting = conn.read_line()?;
        if !greeting.starts_with("OK MPD") {
            return Err(MpdError(format!("unexpected greeting: {greeting:?}")));
        }
        Ok(conn)
    }

    fn read_line(&mut self) -> Result<String, MpdError> {
        let mut buf = Vec::new();
        let read = self.reader.read_until(b'\n', &mut buf)?;
        if read == 0 {
            return Err(MpdError("connection closed mid-reply".into()));
        }
        while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            buf.pop();
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn send(&mut self, cmd: &str, args: &[&str]) -> Result<(), MpdError> {
        let mut line = String::from(cmd);
        for arg in args {
            line.push(' ');
            line.push_str(&quote(arg));
        }
        // Split the request frame so a partial write cannot interleave with the
        // next command on a reused descriptor.
        line.push('\n');
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        Ok(())
    }

    /// Send one command and collect its `key: value` reply.
    pub fn command(&mut self, cmd: &str, args: &[&str]) -> Result<Vec<(String, String)>, MpdError> {
        self.send(cmd, args)?;
        let mut pairs = Vec::new();
        loop {
            let line = self.read_line()?;
            if line == "OK" {
                return Ok(pairs);
            }
            if let Some(rest) = line.strip_prefix("ACK ") {
                return Err(MpdError(rest.to_string()));
            }
            if let Some((key, value)) = line.split_once(": ") {
                pairs.push((key.to_string(), value.to_string()));
            }
        }
    }

    /// `albumart` answers with `size: N`, `binary: N`, N raw bytes, then `OK`.
    pub fn albumart(&mut self, uri: &str, offset: u64) -> Result<Option<Vec<u8>>, MpdError> {
        self.send("albumart", &[uri, &offset.to_string()])?;
        let mut art = None;
        loop {
            let line = self.read_line()?;
            if line == "OK" {
                return Ok(art);
            }
            if let Some(rest) = line.strip_prefix("ACK ") {
                return Err(MpdError(rest.to_string()));
            }
            if let Some(rest) = line.strip_prefix("binary: ") {
                let len: usize = rest
                    .trim()
                    .parse()
                    .map_err(|_| MpdError(format!("bad binary length: {rest}")))?;
                let mut data = vec![0u8; len];
                self.reader.read_exact(&mut data)?;
                art = Some(data);
            }
        }
    }
}

/// MPD quotes arguments containing spaces, quotes or backslashes.
fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '"', '\\', '\'']) {
        return arg.to_string();
    }
    format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_matches_the_protocol() {
        assert_eq!(quote("Rock"), "Rock");
        assert_eq!(quote("Rock/Old"), "Rock/Old");
        assert_eq!(quote("Best Of"), "\"Best Of\"");
        assert_eq!(quote(""), "\"\"");
        assert_eq!(quote(r#"say "hi""#), r#""say \"hi\"""#);
    }

    #[tokio::test]
    async fn greeting_ack_and_binary_replies() {
        let stub = stub::StubMpd::start(vec![
            ("status", b"volume: 42\nstate: play\nOK\n".to_vec()),
            (
                "bogus",
                b"ACK [5@0] {} unknown command \"bogus\"\n".to_vec(),
            ),
            ("albumart", b"size: 4\nbinary: 4\nART!\nOK\n".to_vec()),
        ]);
        let (host, port) = stub.addr();
        let mut conn = Conn::new(&host, port).expect("connect");
        let pairs = conn.command("status", &[]).expect("status");
        assert_eq!(
            pairs,
            vec![
                ("volume".to_string(), "42".to_string()),
                ("state".to_string(), "play".to_string())
            ]
        );

        let err = conn.command("bogus", &[]).unwrap_err();
        assert!(err.0.contains("unknown command"), "{}", err.0);

        let art = conn.albumart("x/y.flac", 0).expect("albumart");
        assert_eq!(art.as_deref(), Some(&b"ART!"[..]));
    }

    #[test]
    fn refused_connection_is_an_error_not_a_panic() {
        // Port 1 on loopback is never an MPD server.
        let err = match Conn::new("127.0.0.1", 1) {
            Ok(_) => panic!("loopback port 1 must refuse"),
            Err(err) => err,
        };
        assert!(!err.0.is_empty());
    }
}
