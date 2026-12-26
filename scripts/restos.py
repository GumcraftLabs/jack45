#!/usr/bin/env python3
"""Busca restos de dibujo en la ventana de Jack45.

El renderer de software solo repinta lo que cambió entre un cuadro y el
siguiente. Si calcula mal esa zona, quedan píxeles de un cuadro anterior
hasta el próximo repintado completo. Este script captura la ventana tal como
está, fuerza un repintado completo (cambia el ancho 1 px y lo devuelve),
captura de nuevo y compara: todo píxel que cambie es un resto.

Uso: scripts/restos.py [--titulo REGEX] [--umbral N] [--hasta-y Y]

  --titulo   título de la ventana (por omisión, ^Jack45$).
  --umbral   diferencia mínima por canal, de 0 a 255, para contar un píxel
             (por omisión, 8). Los bordes suavizados pueden variar 1 a 3
             niveles por redondeo, y eso no se ve.
  --hasta-y  compara solo las filas de arriba de Y. Sirve para dejar fuera
             la barra del reproductor si hay algo sonando, porque el
             progreso avanza entre las dos capturas.

Hay que correrlo en un servidor X sin gestor de ventanas (Xvfb sirve), con
el mouse lejos de lo que reacciona al pasar por encima. Requiere xdotool y
xwd. Sale con 1 si encuentra restos.

Ver vendor/iced_tiny_skia/PARCHE.md.
"""

import argparse
import struct
import subprocess
import sys
import time


def run(*args):
    return subprocess.run(args, check=True, capture_output=True).stdout


def capture(window):
    """Devuelve (ancho, alto, filas) de la ventana, con píxeles (r, g, b)."""
    data = run("xwd", "-silent", "-id", str(window))
    header = struct.unpack(">25I", data[:100])
    header_size, width, height = header[0], header[4], header[5]
    byte_order, bits, line, colors = header[7], header[11], header[12], header[19]
    if bits != 32:
        sys.exit(f"formato no soportado: {bits} bits por píxel")
    start = header_size + colors * 12
    pixels = data[start : start + line * height]
    rows = []
    for y in range(height):
        row = pixels[y * line : y * line + width * 4]
        if byte_order == 0:  # LSBFirst: B G R X
            rows.append([(row[i + 2], row[i + 1], row[i]) for i in range(0, len(row), 4)])
        else:  # MSBFirst: X R G B
            rows.append([(row[i + 1], row[i + 2], row[i + 3]) for i in range(0, len(row), 4)])
    return width, height, rows


def full_repaint(window, width, height):
    run("xdotool", "windowsize", str(window), str(width + 1), str(height))
    time.sleep(0.6)
    run("xdotool", "windowsize", str(window), str(width), str(height))
    time.sleep(0.8)


def boxes(points):
    """Agrupa los píxeles distintos en cajas, para decir dónde están."""
    found = []
    for x, y in points:
        for box in found:
            if box[0] - 3 <= x <= box[2] + 3 and box[1] - 3 <= y <= box[3] + 3:
                box[0], box[1] = min(box[0], x), min(box[1], y)
                box[2], box[3] = max(box[2], x), max(box[3], y)
                box[4] += 1
                break
        else:
            found.append([x, y, x, y, 1])
    return found


def main():
    parser = argparse.ArgumentParser(description="Busca restos de dibujo en la ventana de Jack45.")
    parser.add_argument("--titulo", default="^Jack45$")
    parser.add_argument("--umbral", type=int, default=8)
    parser.add_argument("--hasta-y", type=int, default=None)
    args = parser.parse_args()

    ids = run("xdotool", "search", "--onlyvisible", "--name", args.titulo).split()
    if not ids:
        sys.exit(f"no hay una ventana visible con el título {args.titulo}")
    window = int(ids[0])

    width, height, before = capture(window)
    full_repaint(window, width, height)
    width_after, height_after, after = capture(window)
    if (width, height) != (width_after, height_after):
        sys.exit("la ventana cambió de tamaño entre las capturas")

    limit = min(height, args.hasta_y) if args.hasta_y is not None else height
    points = [
        (x, y)
        for y in range(limit)
        for x in range(width)
        if max(abs(a - b) for a, b in zip(before[y][x], after[y][x])) > args.umbral
    ]
    print(f"píxeles distintos: {len(points)}")
    for x0, y0, x1, y1, n in boxes(points)[:20]:
        print(f"  x {x0}-{x1}, y {y0}-{y1}: {n} px")
    return 1 if points else 0


if __name__ == "__main__":
    sys.exit(main())
