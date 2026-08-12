#!/usr/bin/env bash
# LAN discovery without nmap: ARP-level host inventory + optional port fingerprint.
#
# Usage:
#   ./lan-scan.sh              # inventory the LAN (IP / MAC / vendor / open ports)
#   ./lan-scan.sh --pi         # hunt for the Raspberry Pi (pi-audio) only
#   ./lan-scan.sh --cidr 192.168.1  # scan a different /24
#
# ARP replies come back even from hosts that drop ICMP, so the /24 ping sweep is
# only used to populate the neighbour table — the inventory is read from `ip neigh`.

set -uo pipefail

MODE="inventory"
PREFIX=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --pi) MODE="pi"; shift ;;
    --cidr) PREFIX="$2"; shift 2 ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 1 ;;
  esac
done

IFACE=$(ip route show default | awk '{print $5; exit}')
[[ -n "$IFACE" ]] || { echo "no default route" >&2; exit 1; }
if [[ -z "$PREFIX" ]]; then
  SELF=$(ip -4 -brief addr show "$IFACE" | awk '{print $3}' | cut -d/ -f1)
  PREFIX=${SELF%.*}
fi

# Raspberry Pi Foundation / Trading OUIs
PI_OUI='b8:27:eb|dc:a6:32|e4:5f:01|28:cd:c1|2c:cf:67|d8:3a:dd'
# pi-audio services: ssh, airplay(shairport), dashboard, ttyd, minidlna, samba, plex
PI_PORTS=(22 5000 7000 7100 8080 7681 8200 445 32400)

echo "iface $IFACE  subnet ${PREFIX}.0/24"
echo "sweeping..."
seq 1 254 | xargs -P 254 -I{} ping -c1 -W1 "${PREFIX}.{}" >/dev/null 2>&1
ip neigh flush dev "$IFACE" nud failed 2>/dev/null

mapfile -t HOSTS < <(ip neigh show dev "$IFACE" |
  awk '{for (i=1; i<=NF; i++) if ($i=="lladdr") print $1"\t"$(i+1)}' | sort -t. -k4 -n)
echo "${#HOSTS[@]} hosts answered ARP"

# open_ports IP PORT... -> space-separated list of open TCP ports
open_ports() {
  local ip=$1; shift
  local p pids=() tmp
  tmp=$(mktemp)
  for p in "$@"; do
    { timeout 1 bash -c "exec 3<>/dev/tcp/$ip/$p" 2>/dev/null && echo "$p" >>"$tmp"; } &
    pids+=($!)
  done
  wait "${pids[@]}" 2>/dev/null
  sort -n "$tmp" | tr '\n' ' '
  rm -f "$tmp"
}

if [[ "$MODE" == "pi" ]]; then
  echo "--- Raspberry Pi OUI match"
  found=0
  while IFS=$'\t' read -r ip mac; do
    if [[ "$mac" =~ $PI_OUI ]]; then
      echo "  PI  $ip  $mac  ports: $(open_ports "$ip" "${PI_PORTS[@]}")"
      found=1
    fi
  done < <(printf '%s\n' "${HOSTS[@]}")
  [[ $found -eq 0 ]] && echo "  none (Pi MAC not on this VLAN)"

  # PI_HOSTNAME in pi-sd-setup.sh; override for a card flashed under another name.
  PI_MDNS_NAME="${PI_MDNS_NAME:-raspberrypi}"
  echo "--- mDNS (${PI_MDNS_NAME}.local)"
  avahi-resolve-host-name -4 "${PI_MDNS_NAME}.local" 2>&1 | sed 's/^/  /'

  echo "--- service fingerprint (dashboard 8080 + minidlna 8200 + ttyd 7681)"
  hit=0
  while IFS=$'\t' read -r ip mac; do
    ports=$(open_ports "$ip" 8080 7681 8200)
    [[ -n "${ports// /}" ]] && { echo "  $ip  $mac  ports: $ports"; hit=1; }
  done < <(printf '%s\n' "${HOSTS[@]}")
  [[ $hit -eq 0 ]] && echo "  no Pi services found"
  exit 0
fi

printf '%-16s %-18s %s\n' IP MAC "OPEN PORTS"
while IFS=$'\t' read -r ip mac; do
  tag=""
  [[ "$mac" =~ $PI_OUI ]] && tag=" <-- RaspberryPi"
  printf '%-16s %-18s %s%s\n' "$ip" "$mac" "$(open_ports "$ip" 22 80 443 445 3000 5000 8080 8200 8081)" "$tag"
done < <(printf '%s\n' "${HOSTS[@]}")
