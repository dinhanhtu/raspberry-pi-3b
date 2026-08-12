"""Bluetooth control through bluetoothctl.

Device addresses arrive over HTTP, so every one is checked against a strict
MAC pattern before it is handed to a subprocess.
"""

import re

from . import shell

MAC = re.compile(r"^(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$")
DEVICE_LINE = re.compile(r"^Device\s+((?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2})\s*(.*)$")
SHOW_FIELD = re.compile(r"^\s*(\w[\w ]*):\s*(.*)$", re.MULTILINE)

ACTIONS = frozenset({"connect", "disconnect", "pair", "trust", "untrust", "remove"})
# Pairing and connecting negotiate over the air; the rest return immediately.
SLOW_ACTIONS = frozenset({"connect", "pair"})


class BluetoothError(RuntimeError):
    pass


def _check_mac(mac):
    if not MAC.match(mac or ""):
        raise BluetoothError(f"invalid device address: {mac!r}")
    return mac.upper()


def _device_list(*args):
    rc, out = shell.run(["bluetoothctl", "devices", *args], timeout=6)
    if rc:
        return {}
    found = {}
    for line in out.splitlines():
        match = DEVICE_LINE.match(line.strip())
        if match:
            mac, name = match.groups()
            found[mac.upper()] = name.strip() or mac.upper()
    return found


def controller():
    rc, out = shell.run(["bluetoothctl", "show"], timeout=6)
    if rc:
        return {"available": False, "powered": False, "discovering": False}
    fields = {k.strip(): v.strip() for k, v in SHOW_FIELD.findall(out)}
    return {
        "available": bool(fields),
        "name": fields.get("Alias") or fields.get("Name", ""),
        "powered": fields.get("Powered") == "yes",
        "discoverable": fields.get("Discoverable") == "yes",
        "discovering": fields.get("Discovering") == "yes",
    }


def devices():
    known = _device_list()
    paired = _device_list("Paired")
    if not paired:
        # bluez < 5.65 has no `devices Paired` filter.
        rc, out = shell.run(["bluetoothctl", "paired-devices"], timeout=6)
        if rc == 0:
            for line in out.splitlines():
                match = DEVICE_LINE.match(line.strip())
                if match:
                    paired[match.group(1).upper()] = match.group(2).strip()
    connected = _device_list("Connected")
    trusted = _device_list("Trusted")

    known.update(paired)
    known.update(connected)
    out = [
        {
            "mac": mac,
            "name": name,
            "paired": mac in paired,
            "connected": mac in connected,
            "trusted": mac in trusted,
        }
        for mac, name in known.items()
    ]
    # Connected first, then paired, then alphabetical — most actionable on top.
    out.sort(key=lambda d: (not d["connected"], not d["paired"], d["name"].lower()))
    return out


def status():
    return {"controller": controller(), "devices": devices()}


def action(name, mac):
    if name not in ACTIONS:
        raise BluetoothError(f"unsupported action: {name}")
    mac = _check_mac(mac)
    timeout = 25 if name in SLOW_ACTIONS else 8
    rc, out = shell.run(["bluetoothctl", name, mac], timeout=timeout)
    text = out.strip()
    # bluetoothctl exits 0 even when the controller refuses, so the reply text
    # is the real result signal.
    if rc or "Failed" in text or "not available" in text:
        raise BluetoothError(text.splitlines()[-1] if text else f"{name} failed")
    return status()


def power(on):
    rc, out = shell.run(["bluetoothctl", "power", "on" if on else "off"], timeout=8)
    if rc:
        raise BluetoothError(out.strip() or "power change failed")
    return status()


def scan(seconds=8):
    """Blocking discovery window; returns the device list it produced."""
    seconds = max(1, min(30, int(seconds)))
    shell.run(["bluetoothctl", "--timeout", str(seconds), "scan", "on"], timeout=seconds + 8)
    return status()
