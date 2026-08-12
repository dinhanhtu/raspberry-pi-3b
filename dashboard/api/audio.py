"""ALSA card inventory and hardware mixer control via amixer.

MPD runs a software mixer (see /etc/mpd.conf), so its volume and the card's
hardware volume are independent knobs. Both are exposed: MPD's is always
present, the ALSA one only when the active card actually has a playback
control — plenty of USB DACs expose none at all.
"""

import glob
import os
import re

from . import shell

# Preference order when a card exposes several playback controls.
PREFERRED = ("Master", "PCM", "Speaker", "Headphone", "Digital", "Playback")
PERCENT = re.compile(r"\[(\d{1,3})%\]")
SCONTROL = re.compile(r"^Simple mixer control '([^']+)',(\d+)", re.MULTILINE)
ASOUND_CARD = re.compile(r'slave\.pcm\s+"hw:(\d+)', re.MULTILINE)


def _cards():
    """Every registered ALSA card, flagged with whether it is a USB device."""
    out = []
    for path in sorted(glob.glob("/proc/asound/card[0-9]*")):
        index = path.rsplit("card", 1)[-1]
        if not index.isdigit():
            continue
        out.append(
            {
                "index": int(index),
                "id": os.path.basename(os.path.realpath(path)),
                "name": _read(f"{path}/id") or f"card{index}",
                "usb": os.path.exists(f"{path}/usbid"),
            }
        )
    return out


def _read(path):
    try:
        with open(path, encoding="utf-8") as fh:
            return fh.read().strip()
    except OSError:
        return ""


def _default_card(cards):
    """Card that ALSA "default" resolves to, as pinned by alsa-pick-output.sh."""
    match = ASOUND_CARD.search(_read("/etc/asound.conf"))
    if match:
        return int(match.group(1))
    for card in cards:
        if card["usb"]:
            return card["index"]
    return cards[0]["index"] if cards else None


def _controls(card):
    rc, out = shell.run(["amixer", "-c", str(card), "scontrols"], timeout=3)
    if rc:
        return []
    return [name for name, _idx in SCONTROL.findall(out)]


def _pick_control(names):
    for wanted in PREFERRED:
        for name in names:
            if name == wanted:
                return name
    return names[0] if names else None


def _level(card, control):
    rc, out = shell.run(["amixer", "-c", str(card), "sget", control], timeout=3)
    if rc:
        return None, None
    percents = [int(p) for p in PERCENT.findall(out)]
    level = max(percents) if percents else None
    muted = "[off]" in out
    return level, muted


def status():
    cards = _cards()
    default = _default_card(cards)
    info = {
        "cards": cards,
        "default_card": default,
        "control": None,
        "level": None,
        "muted": None,
    }
    if default is None:
        return info
    control = _pick_control(_controls(default))
    if control is None:
        return info
    level, muted = _level(default, control)
    info.update(control=control, level=level, muted=muted)
    return info


def set_level(level):
    """Set the hardware mixer. Returns the re-read state, not the request."""
    level = max(0, min(100, int(level)))
    current = status()
    if current["control"] is None:
        raise RuntimeError("no ALSA playback control on the active card")
    rc, out = shell.run(
        [
            "amixer",
            "-c",
            str(current["default_card"]),
            "sset",
            current["control"],
            f"{level}%",
        ],
        timeout=3,
    )
    if rc:
        raise RuntimeError(out.strip() or "amixer failed")
    return status()


def set_muted(muted):
    current = status()
    if current["control"] is None:
        raise RuntimeError("no ALSA playback control on the active card")
    rc, out = shell.run(
        [
            "amixer",
            "-c",
            str(current["default_card"]),
            "sset",
            current["control"],
            "mute" if muted else "unmute",
        ],
        timeout=3,
    )
    if rc:
        raise RuntimeError(out.strip() or "amixer failed")
    return status()
