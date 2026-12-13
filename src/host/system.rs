// Host vitals from /proc and /sys, statvfs for the data partition, and the
// VideoCore throttle word (sysfs first, vcgencmd as the real source).

use std::io::ErrorKind;
use std::net::UdpSocket;
use std::path::Path;
use std::time::Duration;

use crate::config::Config;
use crate::exec;

const THERMAL: &str = "/sys/class/thermal/thermal_zone0/temp";
const THROTTLE_SYSFS: &str = "/sys/devices/platform/soc/soc:firmware/get_throttled";

#[derive(Debug, Clone, Copy, Default)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub used: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Disk {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Throttled {
    pub undervoltage_now: bool,
    pub freq_capped_now: bool,
    pub throttled_now: bool,
    pub undervoltage_ever: bool,
    pub throttled_ever: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SystemStatus {
    pub hostname: String,
    pub ip: String,
    pub uptime: f64,
    pub kernel: String,
    pub model: String,
    pub cpu_temp: Option<f64>,
    pub load: [f64; 3],
    pub memory: Memory,
    pub disk: Disk,
    pub throttled: Option<Throttled>,
}

pub fn read_text(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(_) => None,
    }
}

pub fn parse_meminfo(text: &str) -> Memory {
    let mut total = 0u64;
    let mut available = 0u64;
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let kb: u64 = rest
            .trim()
            .split(' ')
            .next()
            .unwrap_or("")
            .parse()
            .unwrap_or(0);
        match key {
            "MemTotal" => total = kb * 1024,
            "MemAvailable" => available = kb * 1024,
            _ => {}
        }
    }
    Memory {
        total,
        available,
        used: total.saturating_sub(available),
    }
}

pub fn parse_loadavg(text: &str) -> [f64; 3] {
    let mut load = [0.0; 3];
    for (slot, part) in load.iter_mut().zip(text.split_whitespace()) {
        *slot = part.parse().unwrap_or(0.0);
    }
    load
}

pub fn parse_uptime(text: &str) -> f64 {
    text.split_whitespace()
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0)
}

pub fn parse_temp_milli(raw: &str) -> Option<f64> {
    let milli: f64 = raw.trim().parse().ok()?;
    Some((milli / 1000.0 * 10.0).round() / 10.0)
}

/// "throttled=0x50005" (vcgencmd) or a bare "0x50005" (sysfs).
pub fn parse_throttle(raw: &str) -> Option<u32> {
    let value = raw.trim().rsplit('=').next()?.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse().ok()
    }
}

pub fn decode_throttle(raw: u32) -> Throttled {
    Throttled {
        undervoltage_now: raw & 0x1 != 0,
        freq_capped_now: raw & 0x2 != 0,
        throttled_now: raw & 0x4 != 0,
        undervoltage_ever: raw & 0x1_0000 != 0,
        throttled_ever: raw & 0x4_0000 != 0,
    }
}

/// Source address of the default route. A UDP connect sends nothing; it only
/// asks the kernel which local address it would use.
pub fn primary_ip() -> String {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return String::new();
    };
    if sock.connect("192.0.2.1:9").is_err() {
        return String::new();
    }
    sock.local_addr()
        .map(|addr| addr.ip().to_string())
        .unwrap_or_default()
}

pub fn disk_usage(path: &str) -> Disk {
    let Ok(name) = std::ffi::CString::new(path) else {
        return Disk::default();
    };
    // SAFETY: statvfs writes into a zeroed struct of its own type and the path
    // is a valid NUL-terminated C string.
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(name.as_ptr(), &mut st) != 0 {
            return Disk::default();
        }
        let unit = st.f_frsize as u64;
        let total = st.f_blocks as u64 * unit;
        let free = st.f_bavail as u64 * unit;
        let used = total.saturating_sub(st.f_bfree as u64 * unit);
        Disk { total, used, free }
    }
}

/// Local wall clock, formatted on the Pi: the container and unit run in the
/// host timezone, and strftime honours /etc/localtime without a date crate.
pub fn local_clock() -> (String, String) {
    let format = |fmt: &[u8]| -> String {
        let mut buf = [0u8; 32];
        // SAFETY: fmt is a static NUL-terminated format string and buf is owned.
        unsafe {
            // clock_gettime keeps the seconds in a field, so the deprecated
            // `time_t` alias never appears here.
            let mut now: libc::timespec = std::mem::zeroed();
            if libc::clock_gettime(libc::CLOCK_REALTIME, &mut now) != 0 {
                return String::new();
            }
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now.tv_sec, &mut tm).is_null() {
                return String::new();
            }
            let len = libc::strftime(
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                fmt.as_ptr() as *const libc::c_char,
                &tm,
            );
            String::from_utf8_lossy(&buf[..len]).into_owned()
        }
    };
    (format(b"%H:%M\0"), format(b"%a %d %b %Y\0"))
}

async fn throttle_word() -> Option<u32> {
    if let Some(raw) = read_text(Path::new(THROTTLE_SYSFS)) {
        if let Some(bits) = parse_throttle(&raw) {
            return Some(bits);
        }
    }
    let out = exec::run(&["vcgencmd", "get_throttled"], Duration::from_secs(3)).await;
    if !out.ok() {
        return None;
    }
    parse_throttle(&out.text)
}

pub async fn status(cfg: &Config) -> SystemStatus {
    SystemStatus {
        hostname: read_text(Path::new("/proc/sys/kernel/hostname"))
            .map(|v| v.trim().to_string())
            .unwrap_or_default(),
        ip: primary_ip(),
        uptime: parse_uptime(&read_text(Path::new("/proc/uptime")).unwrap_or_default()),
        kernel: read_text(Path::new("/proc/sys/kernel/osrelease"))
            .map(|v| v.trim().to_string())
            .unwrap_or_default(),
        model: read_text(Path::new("/proc/device-tree/model"))
            .map(|v| v.trim_end_matches('\0').to_string())
            .unwrap_or_else(|| "unknown".into()),
        cpu_temp: read_text(Path::new(THERMAL)).and_then(|raw| parse_temp_milli(&raw)),
        load: parse_loadavg(&read_text(Path::new("/proc/loadavg")).unwrap_or_default()),
        memory: parse_meminfo(&read_text(Path::new("/proc/meminfo")).unwrap_or_default()),
        disk: disk_usage(&cfg.data_dir.to_string_lossy()),
        throttled: throttle_word().await.map(decode_throttle),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_uses_bytes_and_available() {
        let mem =
            parse_meminfo("MemTotal:        949448 kB\nMemFree: 1 kB\nMemAvailable:   402112 kB\n");
        assert_eq!(mem.total, 949448 * 1024);
        assert_eq!(mem.available, 402112 * 1024);
        assert_eq!(mem.used, (949448 - 402112) * 1024);
    }

    #[test]
    fn loadavg_takes_three() {
        assert_eq!(
            parse_loadavg("0.52 0.31 0.24 1/123 4567"),
            [0.52, 0.31, 0.24]
        );
        assert_eq!(parse_loadavg(""), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn uptime_is_the_first_field() {
        assert_eq!(parse_uptime("86400.50 3430000.00"), 86400.5);
        assert_eq!(parse_uptime("garbage"), 0.0);
    }

    #[test]
    fn temperature_is_millidegrees_rounded_to_tenths() {
        assert_eq!(parse_temp_milli("47812\n"), Some(47.8));
        assert_eq!(parse_temp_milli("x"), None);
    }

    #[test]
    fn throttle_parses_both_sources() {
        assert_eq!(parse_throttle("throttled=0x50005\n"), Some(0x50005));
        assert_eq!(parse_throttle("0x0"), Some(0));
        assert_eq!(parse_throttle("nonsense"), None);
    }

    #[test]
    fn throttle_bits_decode_both_windows() {
        let now = decode_throttle(0x5);
        assert!(now.undervoltage_now && now.throttled_now && !now.freq_capped_now);
        assert!(!now.undervoltage_ever);
        let ever = decode_throttle(0x50000);
        assert!(ever.undervoltage_ever && ever.throttled_ever && !ever.undervoltage_now);
        assert!(!decode_throttle(0).undervoltage_ever);
    }

    #[test]
    fn disk_usage_reads_a_real_path() {
        let disk = disk_usage("/");
        assert!(disk.total > 0, "{disk:?}");
        assert!(disk.used <= disk.total);
    }

    #[test]
    fn clock_formats_local_time() {
        let (clock, date) = local_clock();
        assert_eq!(clock.len(), 5, "{clock}");
        assert!(clock.contains(':'));
        assert!(date.contains(' '), "{date}");
    }

    #[test]
    fn primary_ip_is_an_address_or_empty() {
        let ip = primary_ip();
        assert!(
            ip.is_empty() || ip.parse::<std::net::IpAddr>().is_ok(),
            "{ip}"
        );
    }
}
