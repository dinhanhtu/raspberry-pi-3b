"""WiFi management through nmcli.

SSID values from HTTP requests are passed only as subprocess list arguments —
never interpolated into a shell string — so they cannot be used for injection.
"""

import re

from . import shell

SSID_MAX = 64  # generous over the 32-octet 802.11 limit

# nmcli -t escapes embedded colons as \: — split on unescaped ones only.
_COLON = re.compile(r"(?<!\\):")


class WiFiError(RuntimeError):
    pass


def _dev():
    """First wifi device name, fallback wlan0."""
    rc, out = shell.run(["nmcli", "-t", "-f", "DEVICE,TYPE", "device"], timeout=5)
    for line in out.splitlines():
        parts = line.split(":", 1)
        if len(parts) == 2 and parts[1].strip() == "wifi":
            return parts[0].strip()
    return "wlan0"


def _saved_ssids():
    """Set of SSIDs that have a saved connection profile."""
    rc, out = shell.run(
        ["nmcli", "-g", "802-11-wireless.ssid", "connection", "show"], timeout=5
    )
    return {line.strip() for line in out.splitlines() if line.strip()}


def _parse_wifi_list(out):
    """Parse 'nmcli -t -f ACTIVE,SSID,SIGNAL,SECURITY device wifi list' output."""
    entries = []
    for line in out.splitlines():
        parts = _COLON.split(line)
        if len(parts) < 4:
            continue
        active = parts[0] == "yes"
        ssid = parts[1].replace("\\:", ":").strip()
        if not ssid:
            continue  # hidden network
        try:
            signal = int(parts[2])
        except ValueError:
            signal = 0
        security = parts[3].strip()
        if security == "--":
            security = ""
        entries.append({"ssid": ssid, "signal": signal, "security": security, "active": active})
    return entries


def status():
    """Current WiFi state: ssid, signal, state, ip."""
    dev = _dev()

    rc, out = shell.run(
        ["nmcli", "-t", "-f", "ACTIVE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"],
        timeout=6,
    )
    ssid = None
    signal = None
    for entry in _parse_wifi_list(out):
        if entry["active"]:
            ssid = entry["ssid"]
            signal = entry["signal"]
            break

    rc2, out2 = shell.run(
        ["nmcli", "-t", "-f", "DEVICE,STATE", "device", "status"], timeout=5
    )
    state = "unknown"
    for line in out2.splitlines():
        parts = line.split(":", 1)
        if len(parts) == 2 and parts[0].strip() == dev:
            state = parts[1].strip()
            break

    ip = None
    if ssid:
        rc3, out3 = shell.run(
            ["nmcli", "-t", "-f", "IP4.ADDRESS", "device", "show", dev], timeout=5
        )
        for line in out3.splitlines():
            if "IP4.ADDRESS" in line:
                addr = _COLON.split(line, 1)[-1].strip()
                ip = addr.split("/")[0] if addr else None
                break

    return {"ssid": ssid, "signal": signal, "state": state, "ip": ip, "device": dev}


def scan():
    """Trigger a fresh scan, return networks list + current status."""
    rc, out = shell.run(
        ["nmcli", "-t", "-f", "ACTIVE,SSID,SIGNAL,SECURITY",
         "device", "wifi", "list", "--rescan", "yes"],
        timeout=15,
    )
    saved = _saved_ssids()
    # Deduplicate by SSID: keep strongest signal entry.
    seen: dict = {}
    for n in _parse_wifi_list(out):
        s = n["ssid"]
        n["saved"] = s in saved
        if s not in seen or n["signal"] > seen[s]["signal"]:
            seen[s] = n
    networks = sorted(seen.values(), key=lambda n: (-n["active"], -n["signal"]))
    return {"networks": networks, "status": status()}


def connect(ssid, password=None):
    """Connect to a WiFi network. password=None uses saved credentials."""
    if not ssid or len(ssid) > SSID_MAX:
        raise WiFiError("invalid SSID")
    cmd = ["nmcli", "device", "wifi", "connect", ssid]
    if password:
        cmd += ["password", password]
    # nmcli connect negotiates over the air — can take 20-30 s on Pi 3B.
    rc, out = shell.run(cmd, timeout=35)
    text = out.strip()
    if rc or "Error" in text or "Timeout" in text:
        last = text.splitlines()[-1] if text else "connect failed"
        raise WiFiError(last)
    return status()


def disconnect():
    """Disconnect the WiFi device."""
    dev = _dev()
    rc, out = shell.run(["nmcli", "device", "disconnect", dev], timeout=10)
    if rc:
        raise WiFiError(out.strip() or "disconnect failed")
    return status()
