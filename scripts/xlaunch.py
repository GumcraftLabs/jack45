"""Lanza un programa y mide cuándo su ventana aparece en X11.

Escucha MapNotify en la ventana raíz antes de lanzar el proceso, así que no
depende de sondear con xdotool (que revisa cada 500 ms con --sync).

Uso:
  python3 -I scripts/xlaunch.py --title REGEX --log ARCHIVO [--ready REGEX] \
      -- programa [args...]

Las variables VAR=valor que vayan antes del programa se pasan a su entorno.

Imprime: "<pid> <ms_ventana> <ms_listo>", donde ms_listo es el momento en que
REGEX aparece en el registro (o "-" si no se pidió). El proceso sigue vivo.
"""
import argparse
import ctypes
import os
import re
import subprocess
import sys
import time

MAP_NOTIFY = 19
SUBSTRUCTURE_NOTIFY_MASK = 1 << 19


class XMapEvent(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("event", ctypes.c_ulong),
        ("window", ctypes.c_ulong),
        ("override_redirect", ctypes.c_int),
    ]


class XEvent(ctypes.Union):
    _fields_ = [("type", ctypes.c_int), ("xmap", XMapEvent), ("pad", ctypes.c_long * 24)]


def xlib():
    x = ctypes.CDLL("libX11.so.6")
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x.XDefaultRootWindow.restype = ctypes.c_ulong
    x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
    x.XSelectInput.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_long]
    x.XPending.argtypes = [ctypes.c_void_p]
    x.XNextEvent.argtypes = [ctypes.c_void_p, ctypes.POINTER(XEvent)]
    x.XFetchName.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(ctypes.c_char_p)]
    x.XQueryTree.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.POINTER(ctypes.c_ulong),
        ctypes.POINTER(ctypes.c_ulong),
        ctypes.POINTER(ctypes.POINTER(ctypes.c_ulong)),
        ctypes.POINTER(ctypes.c_uint),
    ]
    x.XFree.argtypes = [ctypes.c_void_p]
    x.XFlush.argtypes = [ctypes.c_void_p]
    x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    return x


def name_of(x, d, w):
    out = ctypes.c_char_p()
    if x.XFetchName(d, w, ctypes.byref(out)) and out.value is not None:
        return out.value.decode("utf-8", "replace")
    return None


def names_under(x, d, w):
    """Nombre de la ventana y de sus hijas directas (por si hay un marco del gestor)."""
    names = [name_of(x, d, w)]
    root, parent = ctypes.c_ulong(), ctypes.c_ulong()
    kids, n = ctypes.POINTER(ctypes.c_ulong)(), ctypes.c_uint()
    if x.XQueryTree(d, w, ctypes.byref(root), ctypes.byref(parent), ctypes.byref(kids), ctypes.byref(n)):
        for i in range(n.value):
            names.append(name_of(x, d, kids[i]))
        if kids:
            x.XFree(kids)
    return [s for s in names if s]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--title", required=True)
    ap.add_argument("--log", required=True)
    ap.add_argument("--ready")
    ap.add_argument("--timeout", type=float, default=30.0)
    ap.add_argument("cmd", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    cmd = a.cmd[1:] if a.cmd and a.cmd[0] == "--" else a.cmd
    env = dict(os.environ)
    while cmd and "=" in cmd[0] and not cmd[0].startswith("/"):
        k, v = cmd.pop(0).split("=", 1)
        env[k] = v
    title = re.compile(a.title)

    x = xlib()
    d = x.XOpenDisplay(None)
    if not d:
        sys.exit("sin servidor X (revisa DISPLAY)")
    x.XSelectInput(d, x.XDefaultRootWindow(d), SUBSTRUCTURE_NOTIFY_MASK)
    x.XSync(d, 0)

    log = open(a.log, "wb")
    t0 = time.monotonic()
    p = subprocess.Popen(cmd, env=env, stdout=log, stderr=subprocess.STDOUT)
    win_ms = None
    ev = XEvent()
    while win_ms is None:
        if time.monotonic() - t0 > a.timeout:
            p.kill()
            sys.exit(f"la ventana no apareció en {a.timeout:.0f} s")
        if p.poll() is not None:
            sys.exit(f"el proceso terminó antes de mostrar la ventana ({p.returncode})")
        while x.XPending(d) > 0:
            x.XNextEvent(d, ctypes.byref(ev))
            if ev.type == MAP_NOTIFY and win_ms is None:
                t = time.monotonic()
                if any(title.search(n) for n in names_under(x, d, ev.xmap.window)):
                    win_ms = (t - t0) * 1000
        time.sleep(0.001)

    ready_ms = "-"
    if a.ready:
        pat = re.compile(a.ready.encode())
        while True:
            if time.monotonic() - t0 > a.timeout:
                p.kill()
                sys.exit("no apareció la línea de listo en el registro")
            with open(a.log, "rb") as f:
                if pat.search(f.read()):
                    ready_ms = f"{(time.monotonic() - t0) * 1000:.0f}"
                    break
            time.sleep(0.002)
    print(f"{p.pid} {win_ms:.0f} {ready_ms}")


if __name__ == "__main__":
    main()
