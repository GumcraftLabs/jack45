#!/usr/bin/env bash
# Mide una ventana nativa de Jack45 bajo un servidor X (por defecto :99).
#
# Uso: scripts/measure.sh <binario> <título de ventana> <etiqueta> [VAR=valor ...]
# Requiere: xdotool, python3 y /proc (Linux).
#
# Imprime una línea CSV:
# etiqueta,arranque_ms,rss_reposo_kb,pss_reposo_kb,cpu_reposo_pct,cpu_scroll_pct,rss_scroll_kb
#
# - arranque_ms: mediana de 5 lanzamientos hasta que la ventana se mapea
#   (scripts/xlaunch.py escucha MapNotify; xdotool --sync revisa cada 500 ms).
# - rss/pss_reposo: 5 s después de abrir.
# - cpu_reposo: promedio de 20 s sin interacción.
# - cpu_scroll: 300 pasos de rueda, uno cada 16 ms, en el centro de la ventana.
set -euo pipefail
BIN=$1; TITLE=$2; LABEL=$3; shift 3
export DISPLAY=${DISPLAY:-:99}
HZ=$(getconf CLK_TCK)
XLAUNCH="$(cd "$(dirname "$0")" && pwd)/xlaunch.py"

ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
rss() { awk '/^VmRSS/ {print $2}' "/proc/$1/status"; }
pss() { awk '/^Pss:/ {print $2}' "/proc/$1/smaps_rollup"; }
cpu_over() {
  local a b; a=$(ticks "$1"); sleep "$2"; b=$(ticks "$1")
  awk -v d=$((b - a)) -v hz="$HZ" -v s="$2" 'BEGIN {printf "%.2f", d / hz / s * 100}'
}
launch() { # pid y ms hasta que la ventana se mapea (MapNotify, sin sondeo)
  local pid ms
  read -r pid ms _ < <(python3 -I "$XLAUNCH" --title "$TITLE" --log /dev/null -- "$@" "$BIN")
  echo "$pid $ms"
}

starts=()
for _ in 1 2 3 4 5; do
  read -r pid ms < <(launch "$@")
  starts+=("$ms"); kill "$pid"; wait "$pid" 2>/dev/null || true; sleep 1
done
start_ms=$(printf '%s\n' "${starts[@]}" | sort -n | sed -n 3p)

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
kill "$pid"; wait "$pid" 2>/dev/null || true

echo "$LABEL,$start_ms,$rss_idle,$pss_idle,$cpu_idle,$cpu_scroll,$rss_scroll"
