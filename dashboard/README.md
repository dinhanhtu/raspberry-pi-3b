# Dashboard

Web UI served from the Pi itself on `:8080`.

## Planned panels

- **Status** — Pi hostname, IP, uptime, CPU/temp, storage
- **Library** — minidlna index stats, last scan time
- **Player** — MPD now playing, queue, prev/next/pause, seek
- **Volume** — ALSA master, DAC card info
- **Bluetooth** — paired devices, scan, connect/disconnect

## Stack

- Frontend: plain HTML + vanilla JS (no build step — served directly from Pi)
- Backend: small Python/Flask on the Pi calling `mpc`, `bluetoothctl`, `amixer`

## Deploy

```bash
# from this machine
rsync -av dashboard/ travis@raspberrypi.local:~/dashboard/
ssh travis@raspberrypi.local 'sudo systemctl restart pi-dashboard'
```
