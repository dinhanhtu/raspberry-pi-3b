// The Wi-Fi switches the dashboard knows: an address and a name each, kept in one
// small file under the state directory so they survive a restart. The file is a
// line per switch, `address<TAB>name`.

use std::fs;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub ip: Ipv4Addr,
    pub name: String,
}

const NAME_MAX: usize = 40;

/// Two writers racing would each rewrite the whole file from a list the other has changed.
static WRITE: Mutex<()> = Mutex::new(());

/// An address a person typed or a scan found. Loopback and broadcast are never a switch on the
/// network, and a Pi that opened connections to them on request would be an odd thing to hand out.
pub fn parse_ip(text: &str) -> Result<Ipv4Addr, String> {
    let ip: Ipv4Addr = text
        .trim()
        .parse()
        .map_err(|_| format!("{:?} is not an address like 192.168.1.20", text.trim()))?;
    if ip.is_loopback() || ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() {
        return Err(format!("{ip} cannot be a switch"));
    }
    Ok(ip)
}

/// What a switch is called: a tab or line break would break the file, and a long name the app's row.
fn clean_name(name: &str) -> String {
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(NAME_MAX)
        .collect();
    if name.is_empty() {
        "Switch".into()
    } else {
        name
    }
}

fn parse(text: &str) -> Vec<Saved> {
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .filter_map(|(ip, name)| {
            Some(Saved {
                ip: ip.parse().ok()?,
                name: clean_name(name),
            })
        })
        .collect()
}

fn render(list: &[Saved]) -> String {
    list.iter()
        .map(|saved| format!("{}\t{}\n", saved.ip, saved.name))
        .collect()
}

pub fn load(path: &Path) -> Vec<Saved> {
    fs::read_to_string(path)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

fn store(path: &Path, list: &[Saved]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|err| format!("cannot keep the switches: {err}"))?;
    }
    // Whole or not at all: a half-written list would forget the rest.
    let part = path.with_extension("part");
    fs::write(&part, render(list))
        .and_then(|()| fs::rename(&part, path))
        .map_err(|err| format!("cannot keep the switches: {err}"))
}

/// Adds the switch, or renames it when its address is already listed.
pub fn add(path: &Path, ip: Ipv4Addr, name: &str) -> Result<(), String> {
    let _guard = WRITE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut list = load(path);
    let name = clean_name(name);
    match list.iter_mut().find(|saved| saved.ip == ip) {
        Some(saved) => saved.name = name,
        None => list.push(Saved { ip, name }),
    }
    store(path, &list)
}

pub fn remove(path: &Path, ip: Ipv4Addr) -> Result<(), String> {
    let _guard = WRITE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut list = load(path);
    list.retain(|saved| saved.ip != ip);
    store(path, &list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 1, last)
    }

    #[test]
    fn only_an_address_on_the_network_is_taken() {
        assert_eq!(parse_ip(" 192.168.1.20 "), Ok(ip(20)));
        for bad in [
            "",
            "kitchen",
            "300.1.1.1",
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
        ] {
            assert!(parse_ip(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_cannot_break_the_file_or_be_empty() {
        assert_eq!(clean_name("  Living\troom \n lamp "), "Living room lamp");
        assert_eq!(clean_name("\t\n"), "Switch");
        assert_eq!(clean_name(&"x".repeat(100)).chars().count(), NAME_MAX);
    }

    #[test]
    fn the_list_survives_a_round_trip_and_skips_bad_lines() {
        let list = vec![
            Saved {
                ip: ip(20),
                name: "Left speaker".into(),
            },
            Saved {
                ip: ip(21),
                name: "Right speaker".into(),
            },
        ];
        assert_eq!(parse(&render(&list)), list);
        assert_eq!(
            parse("nonsense\nnot-an-ip\tX\n192.168.1.5\tOK\n"),
            vec![Saved {
                ip: ip(5),
                name: "OK".into()
            }]
        );
    }

    #[test]
    fn adding_twice_renames_and_removing_forgets() {
        let dir = std::env::temp_dir().join(format!("pi-switches-{}", std::process::id()));
        let path = dir.join("switches.conf");
        add(&path, ip(20), "Left").unwrap();
        add(&path, ip(21), "Right").unwrap();
        add(&path, ip(20), "Left speaker").unwrap();
        let names: Vec<_> = load(&path).into_iter().map(|saved| saved.name).collect();
        assert_eq!(names, ["Left speaker", "Right"]);
        remove(&path, ip(21)).unwrap();
        assert_eq!(load(&path).len(), 1);
        fs::remove_dir_all(&dir).ok();
    }
}
