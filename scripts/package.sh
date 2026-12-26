#!/usr/bin/env bash
# Empaqueta el asistente de instalación de Jack45 en dist/.
#
#   scripts/package.sh            # Linux y, si hay compilador cruzado, Windows
#   scripts/package.sh linux      # solo dist/jack45-setup
#   scripts/package.sh windows    # solo dist/Jack45-Setup.exe
#
# El asistente es el mismo programa jack45: al llamarse «*setup*» abre los
# primeros pasos y, al terminar, se instala solo y crea los accesos directos.
# Ningún archivo de dist/ lleva credenciales: la sesión y la API key quedan en
# el llavero del equipo donde se instala.
#
# Para Windows desde Linux hace falta el compilador cruzado:
#   sudo apt install gcc-mingw-w64-x86-64
#   rustup target add x86_64-pc-windows-gnu
set -euo pipefail

cd "$(dirname "$0")/.."
want="${1:-all}"
mkdir -p dist
built=()

# El ejecutable lleva dentro las licencias de terceros: que estén al día.
scripts/avisos.py --check

# Los mensajes de error llevan la ruta de cada archivo fuente. Se acortan para
# que el ejecutable no muestre las carpetas de quien lo compila.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$PWD=jack45 --remap-path-prefix=$cargo_home=cargo"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$PWD=jack45 -ffile-prefix-map=$cargo_home=cargo"

# Falla si alguna ruta personal quedó dentro.
clean() {
	if grep -qaF "$HOME/" "$1"; then
		echo "$1 contiene rutas de $HOME" >&2
		return 1
	fi
}

linux() {
	cargo build --release -p jack45-app
	clean target/release/jack45
	install -m 755 target/release/jack45 dist/jack45-setup
	built+=(jack45-setup)
	echo "listo: dist/jack45-setup"
}

windows() {
	local target=x86_64-pc-windows-gnu
	if ! command -v x86_64-w64-mingw32-gcc >/dev/null; then
		echo "falta x86_64-w64-mingw32-gcc (sudo apt install gcc-mingw-w64-x86-64)" >&2
		return 1
	fi
	if ! rustup target list --installed | grep -qx "$target"; then
		echo "falta el target $target (rustup target add $target)" >&2
		return 1
	fi
	# Con «windows || …», set -e no corta aquí: cada paso devuelve su error.
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
		cargo build --release --target "$target" -p jack45-app || return 1
	clean "target/$target/release/jack45.exe" || return 1
	cp "target/$target/release/jack45.exe" dist/Jack45-Setup.exe || return 1
	built+=(Jack45-Setup.exe)
	echo "listo: dist/Jack45-Setup.exe"
}

case "$want" in
linux) linux ;;
windows) windows ;;
all)
	linux
	windows || echo "Windows omitido (ver el error anterior)." >&2
	;;
*)
	echo "uso: $0 [linux|windows|all]" >&2
	exit 2
	;;
esac

# Sumas solo de lo generado en esta ejecución.
(cd dist && sha256sum -- "${built[@]}" | tee SHA256SUMS)
