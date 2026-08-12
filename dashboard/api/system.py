"""Host vitals from /proc and /sys, plus vcgencmd for the throttle word."""

import os
import shutil
import socket
import time

from . import shell

DATA_DIR = os.environ.get("PI_DATA_DIR", "/mnt/data")
THERMAL = "/sys/class/thermal/thermal_zone0/temp"


def _read(path, default=""):
    try:
        with open(path, encoding="utf-8") as fh:
            return fh.read().strip()
    except OSError:
        return default


def _primary_ip():
    """Address of the interface holding the default route.

    A UDP connect() performs no traffic; it only asks the kernel which source
    address it would pick, which is exactly the LAN address we want to show.
    """
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        sock.connect(("192.0.2.1", 9))  # TEST-NET-1, never routed
        return sock.getsockname()[0]
    except OSError:
        return ""
    finally:
        sock.close()


def _uptime():
    raw = _read("/proc/uptime", "0")
    try:
        return float(raw.split()[0])
    except (IndexError, ValueError):
        return 0.0


def _cpu_temp():
    raw = _read(THERMAL)
    try:
        return round(int(raw) / 1000.0, 1)
    except ValueError:
        return None


def _memory():
    fields = {}
    for line in _read("/proc/meminfo").splitlines():
        key, _, rest = line.partition(":")
        value = rest.strip().split(" ")[0]
        if value.isdigit():
            fields[key] = int(value) * 1024
    total = fields.get("MemTotal", 0)
    available = fields.get("MemAvailable", 0)
    return {"total": total, "available": available, "used": max(0, total - available)}


def _disk(path):
    try:
        usage = shutil.disk_usage(path)
    except OSError:
        return {"total": 0, "used": 0, "free": 0, "path": path}
    return {
        "total": usage.total,
        "used": usage.used,
        "free": usage.free,
        "path": path,
    }


def _loadavg():
    parts = _read("/proc/loadavg").split()[:3]
    try:
        return [float(p) for p in parts]
    except ValueError:
        return [0.0, 0.0, 0.0]


def _throttle_bits():
    """Raw throttle word from the VideoCore firmware, or None.

    The sysfs export does not exist on current Pi OS kernels (checked on
    6.18.34+rpt-rpi-v7), so `vcgencmd` is the real source and sysfs is only
    the fast path. Getting this wrong meant the undervoltage panel silently
    reported nothing on the exact hardware it exists to warn about.
    """
    raw = _read("/sys/devices/platform/soc/soc:firmware/get_throttled")
    if not raw:
        rc, out = shell.run(["vcgencmd", "get_throttled"], timeout=3)
        if rc:
            return None
        # "throttled=0x50005"
        _, _, raw = out.strip().partition("=")
    try:
        return int(raw, 0)
    except ValueError:
        return None


def _throttled():
    bits = _throttle_bits()
    if bits is None:
        return None
    return {
        "bits": f"0x{bits:x}",
        "undervoltage_now": bool(bits & 0x1),
        "throttled_now": bool(bits & 0x4),
        "freq_capped_now": bool(bits & 0x2),
        "undervoltage_ever": bool(bits & 0x10000),
        "throttled_ever": bool(bits & 0x40000),
    }


def status():
    return {
        "hostname": socket.gethostname(),
        "ip": _primary_ip(),
        "uptime": _uptime(),
        "time": time.time(),
        "kernel": os.uname().release,
        "model": _read("/proc/device-tree/model").rstrip("\x00") or "unknown",
        "cpu_temp": _cpu_temp(),
        "load": _loadavg(),
        "memory": _memory(),
        "disk": _disk(DATA_DIR),
        "throttled": _throttled(),
    }
