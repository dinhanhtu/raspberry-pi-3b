"""Subprocess helper.

Every caller passes argv as a list — a shell is never spawned, so values that
reach here from HTTP cannot be interpreted as shell syntax.
"""

import subprocess


def run(args, timeout=5):
    """Run argv, return (returncode, stdout+stderr). Never raises."""
    try:
        proc = subprocess.run(
            args,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except FileNotFoundError:
        return 127, f"{args[0]}: not found"
    except subprocess.TimeoutExpired:
        return 124, f"{args[0]}: timed out after {timeout}s"
    except OSError as exc:
        return 1, str(exc)
    return proc.returncode, (proc.stdout or "") + (proc.stderr or "")


def service_active(unit):
    """systemd unit state as a plain string: active / inactive / failed / unknown."""
    rc, out = run(["systemctl", "is-active", unit], timeout=3)
    state = out.strip().splitlines()
    if state:
        return state[-1]
    return "unknown" if rc else "active"
