#!/usr/bin/env bash
# Banco de rendimiento de Jack45 sin cuenta de Spotify.
#
# Mide la compilación release sobre un servidor X (Xvfb sirve):
#   - arranque en frío (aproximado, sin root) y en caliente;
#   - reposo en la bienvenida: RSS, PSS, memoria privada, hilos y CPU;
#   - espera de inicio de sesión con el loader animado;
#   - sesión prolongada con el loader animado (RSS cada 30 s);
#   - cierre: tiempo hasta salir, puerto de callback y procesos restantes;
#   - listas virtualizadas de 100, 1000 y 10 000 filas (ejemplo de jack45-ui).
#
# Uso: scripts/bench.sh [segundos_de_sesion_larga] > resultados.csv
# Requiere:
#   cargo build --release
#   cargo build --release -p jack45-ui --example virtual_list
#   DISPLAY con un servidor X, xdotool, python3, ss y pgrep.
#
# No toca la configuración real: usa un perfil temporal y un xdg-open que no
# abre nada. El Client ID de la espera de login es ficticio; la app solo abre
# el listener de loopback y no contacta a Spotify.
#
# Salida: CSV "escenario,metrica,valor,unidad". Memoria en kB (smaps_rollup),
# sumando los procesos hijos vivos. CPU en % de un núcleo.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
S=$ROOT/scripts
APP=${APP:-$ROOT/target/release/jack45}
LIST=${LIST:-$ROOT/target/release/examples/virtual_list}
LONG_S=${1:-240}
export DISPLAY=${DISPLAY:-:99}
HZ=$(getconf CLK_TCK)
FAKE_CLIENT_ID=00000000000000000000000000000000

TMP=$(mktemp -d)
PID=
cleanup() {
  if [ -n "$PID" ]; then kill "$PID" 2>/dev/null || true; fi
  rm -rf "$TMP"
}
trap cleanup EXIT

export XDG_CONFIG_HOME=$TMP/config XDG_DATA_HOME=$TMP/data XDG_CACHE_HOME=$TMP/cache
mkdir -p "$TMP/bin" "$TMP/config/jack45"
# Con los textos legales ya aceptados, para medir la bienvenida.
printf '[legal]\naccepted = "%s"\n' \
  "$(sed -n 's/^pub const VERSION: &str = "\(.*\)";$/\1/p' "$ROOT/crates/jack45-app/src/legal.rs")" \
  > "$TMP/config/jack45/config.toml"
printf '#!/bin/sh\nexit 0\n' > "$TMP/bin/xdg-open"
chmod +x "$TMP/bin/xdg-open"
export PATH=$TMP/bin:$PATH

out() { echo "$1,$2,$3,$4"; }
median() { sort -n | awk '{a[NR] = $1} END {print a[int((NR + 1) / 2)]}'; }
maxof() { sort -n | tail -1; }
tree() { echo "$1"; pgrep -P "$1" || true; }

ticks() {
  local t=0 p
  for p in $(tree "$1"); do
    if [ -r "/proc/$p/stat" ]; then
      t=$((t + $(awk '{print $14 + $15}' "/proc/$p/stat")))
    fi
  done
  echo "$t"
}
cpu_over() {
  local a b
  a=$(ticks "$1"); sleep "$2"; b=$(ticks "$1")
  awk -v d=$((b - a)) -v hz="$HZ" -v s="$2" 'BEGIN {printf "%.2f", d / hz / s * 100}'
}
mem() { # rss pss privada, en kB
  local r=0 p=0 v=0 a b c pid
  for pid in $(tree "$1"); do
    read -r a b c < <(awk '/^Rss:/ {r = $2} /^Pss:/ {p = $2}
      /^Private_(Clean|Dirty):/ {v += $2} END {print r + 0, p + 0, v + 0}' "/proc/$pid/smaps_rollup")
    r=$((r + a)); p=$((p + b)); v=$((v + c))
  done
  echo "$r $p $v"
}
launch() {
  local w r
  PID=
  read -r PID w r < <(python3 -I "$S/xlaunch.py" --title '^Jack45$' --log "$TMP/app.log" \
    --ready 'listo para usar' -- JACK45_LOG=info "$APP") || true
  if [ -z "$PID" ]; then echo "no se pudo lanzar $APP" >&2; exit 1; fi
  WIN=$w; READY=$r
}
window() { xdotool search --onlyvisible --name '^Jack45$' | head -1; }
close() {
  local ms
  ms=$(python3 -I "$S/xclose.py" "$(window)" "$PID")
  PID=
  echo "$ms"
}

echo "escenario,metrica,valor,unidad"
out binario jack45 "$(stat -c %s "$APP")" bytes
out binario virtual_list "$(stat -c %s "$LIST")" bytes

# Calentamiento: registra los archivos que abre la app.
launch
sleep 3
python3 -I "$S/evict-cache.py" record "$PID" "$TMP/files" >/dev/null
# fontdb lee las fuentes del sistema sin dejarlas mapeadas.
find /usr/share/fonts /usr/local/share/fonts "$HOME/.local/share/fonts" -type f \
  >> "$TMP/files" 2>/dev/null || true
close >/dev/null
sleep 1

# 1. Arranque en frío (aproximado): se sacan de la caché de páginas el
#    binario, sus bibliotecas y las fuentes antes de cada lanzamiento.
w=(); r=()
for _ in 1 2 3 4 5; do
  python3 -I "$S/evict-cache.py" evict "$TMP/files" >/dev/null
  sleep 1
  launch; w+=("$WIN"); r+=("$READY")
  sleep 2; close >/dev/null; sleep 1
done
out arranque_frio ventana_mediana "$(printf '%s\n' "${w[@]}" | median)" ms
out arranque_frio ventana_max "$(printf '%s\n' "${w[@]}" | maxof)" ms
out arranque_frio listo_mediana "$(printf '%s\n' "${r[@]}" | median)" ms
out arranque_frio listo_max "$(printf '%s\n' "${r[@]}" | maxof)" ms

# 2. Arranque en caliente.
w=(); r=()
for _ in 1 2 3 4 5; do
  launch; w+=("$WIN"); r+=("$READY")
  sleep 2; close >/dev/null; sleep 1
done
out arranque_caliente ventana_mediana "$(printf '%s\n' "${w[@]}" | median)" ms
out arranque_caliente ventana_max "$(printf '%s\n' "${w[@]}" | maxof)" ms
out arranque_caliente listo_mediana "$(printf '%s\n' "${r[@]}" | median)" ms
out arranque_caliente listo_max "$(printf '%s\n' "${r[@]}" | maxof)" ms

# 3. Abierta sin reproducir (bienvenida, sin sesión).
launch
sleep 5
read -r rss pss priv < <(mem "$PID")
out reposo rss "$rss" kB
out reposo pss "$pss" kB
out reposo privada "$priv" kB
out reposo hilos "$(awk '/^Threads/ {print $2}' "/proc/$PID/status")" hilos
out reposo procesos_hijos "$(pgrep -P "$PID" | wc -l || true)" procesos
out reposo cpu_60s "$(cpu_over "$PID" 60)" %

# 4. Espera de inicio de sesión: loader animado y listener de loopback.
wid=$(window)
xdotool windowfocus "$wid" 2>/dev/null || true
xdotool mousemove --window "$wid" 640 591 click 1
xdotool type --delay 5 "$FAKE_CLIENT_ID"
xdotool key Return
sleep 2
out espera_login listener_8898 "$(ss -ltnH 'sport = :8898' | wc -l)" sockets
read -r rss pss priv < <(mem "$PID")
out espera_login rss "$rss" kB
out espera_login pss "$pss" kB
out espera_login cpu_30s "$(cpu_over "$PID" 30)" %

# 5. Sesión prolongada con el loader animado (el login caduca a los 300 s).
samples=()
for ((t = 0; t < LONG_S; t += 30)); do
  read -r rss _ _ < <(mem "$PID")
  samples+=("$rss")
  sleep 30
done
read -r rss _ _ < <(mem "$PID")
samples+=("$rss")
out sesion_larga duracion "$LONG_S" s
out sesion_larga rss_inicio "${samples[0]}" kB
out sesion_larga rss_fin "${samples[-1]}" kB
out sesion_larga rss_max "$(printf '%s\n' "${samples[@]}" | maxof)" kB
out sesion_larga muestras_rss "$(IFS=' '; echo "${samples[*]}")" kB

# 6. Cierre con el login pendiente: la app guarda la configuración, cancela
#    el listener y termina.
pid=$PID
out cierre tiempo "$(close)" ms
PID=
sleep 0.5
out cierre listener_8898 "$(ss -ltnH 'sport = :8898' | wc -l)" sockets
out cierre proceso_vivo "$([ -e "/proc/$pid" ] && echo si || echo no)" -
out cierre config_guardada "$(grep -q "^\[window\]" "$XDG_CONFIG_HOME/jack45/config.toml" && echo si || echo no)" -

# 7. Listas virtualizadas (ejemplo con filas genéricas de jack45-ui).
for n in 100 1000 10000; do
  "$S/measure.sh" "$LIST" '^jack45-bench-lista$' "lista_$n" JACK45_ROWS=$n |
    awk -F, '{
      print $1 ",arranque_ventana," $2 ",ms"
      print $1 ",rss_reposo," $3 ",kB"
      print $1 ",pss_reposo," $4 ",kB"
      print $1 ",cpu_reposo_20s," $5 ",%"
      print $1 ",cpu_scroll," $6 ",%"
      print $1 ",rss_tras_scroll," $7 ",kB"
    }'
done

# 8. Scroll sostenido en 10 000 filas: ¿crece la memoria?
read -r PID _ _ < <(python3 -I "$S/xlaunch.py" --title '^jack45-bench-lista$' \
  --log /dev/null -- JACK45_ROWS=10000 "$LIST")
sleep 3
wid=$(xdotool search --onlyvisible --name '^jack45-bench-lista$' | head -1)
xdotool mousemove --window "$wid" 640 400
read -r before _ _ < <(mem "$PID")
xdotool click --repeat 3600 --delay 16 5
read -r after _ _ < <(mem "$PID")
kill "$PID"; PID=
out scroll_sostenido_10000 clics 3600 clics
out scroll_sostenido_10000 rss_antes "$before" kB
out scroll_sostenido_10000 rss_despues "$after" kB
