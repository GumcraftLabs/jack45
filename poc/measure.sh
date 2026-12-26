#!/usr/bin/env bash
# Mide una ventana nativa bajo un servidor X (por defecto Xvfb :99).
# Uso: measure.sh <binario> <título de ventana> <etiqueta> [VAR=valor ...]
# Requiere: xdotool y python3. Imprime una línea CSV:
# etiqueta,arranque_ms,rss_reposo_kb,pss_reposo_kb,cpu_reposo_pct,cpu_scroll_pct,rss_scroll_kb,cpu_loader_pct
set -euo pipefail
BIN=$1; TITLE=$2; LABEL=$3; shift 3
export DISPLAY=${DISPLAY:-:99}
HZ=$(getconf CLK_TCK)
XLAUNCH="$(cd "$(dirname "$0")/.." && pwd)/scripts/xlaunch.py"

ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
rss() { awk '/^VmRSS/ {print $2}' "/proc/$1/status"; }
pss() { awk '/^Pss:/ {print $2}' "/proc/$1/smaps_rollup"; }
cpu_over() { # pid seconds
  local a b; a=$(ticks "$1"); sleep "$2"; b=$(ticks "$1")
  awk -v d=$((b - a)) -v hz="$HZ" -v s="$2" 'BEGIN {printf "%.2f", d / hz / s * 100}'
}
launch() { # pid y ms hasta que la ventana se mapea (MapNotify, sin sondeo)
  local pid ms
  read -r pid ms _ < <(python3 -I "$XLAUNCH" --title "$TITLE" --log /dev/null -- "$@" "$BIN")
  echo "$pid $ms"
}

# Arranque: mediana de 5 lanzamientos.
starts=()
for _ in 1 2 3 4 5; do
  read -r pid ms < <(launch "$@")
  starts+=("$ms"); kill "$pid"; wait "$pid" 2>/dev/null || true; sleep 1
done
start_ms=$(printf '%s\n' "${starts[@]}" | sort -n | sed -n 3p)

# Reposo y scroll.
read -r pid _ < <(launch "$@")
sleep 5
rss_idle=$(rss "$pid"); pss_idle=$(pss "$pid")
cpu_idle=$(cpu_over "$pid" 20)
wid=$(xdotool search --onlyvisible --name "$TITLE" | head -1)
xdotool mousemove --window "$wid" 640 400
( xdotool click --repeat 300 --delay 16 5 ) &
cpu_scroll=$(cpu_over "$pid" 5)
wait
sleep 2
rss_scroll=$(rss "$pid")
kill "$pid"; wait "$pid" 2>/dev/null || true; sleep 1

# Loader animado.
read -r pid _ < <(launch POC_LOADER=1 "$@")
sleep 3
cpu_loader=$(cpu_over "$pid" 10)
kill "$pid"; wait "$pid" 2>/dev/null || true

echo "$LABEL,$start_ms,$rss_idle,$pss_idle,$cpu_idle,$cpu_scroll,$rss_scroll,$cpu_loader"
