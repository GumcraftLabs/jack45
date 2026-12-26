"""Saca de la caché de páginas los archivos que usó un proceso, sin root.

Uso:
  python3 -I scripts/evict-cache.py record <pid> <lista>   # guarda los archivos mapeados
  python3 -I scripts/evict-cache.py evict <lista>          # posix_fadvise(DONTNEED) a cada uno

Limitación: el kernel no descarta páginas que otro proceso tiene mapeadas
(libc, por ejemplo), así que es un arranque "lo más frío posible" sin
privilegios, no un drop_caches completo.
"""
import os
import sys


def record(pid, out):
    files = set()
    with open(f"/proc/{pid}/maps") as f:
        for line in f:
            parts = line.split(None, 5)
            if len(parts) == 6 and parts[5].startswith("/"):
                files.add(parts[5].strip())
    # Archivos abiertos sin mapear (fuentes leídas, configuración).
    for fd in os.listdir(f"/proc/{pid}/fd"):
        try:
            p = os.readlink(f"/proc/{pid}/fd/{fd}")
        except OSError:
            continue
        if p.startswith("/") and os.path.isfile(p):
            files.add(p)
    with open(out, "w") as f:
        f.write("\n".join(sorted(files)) + "\n")
    print(len(files))


def evict(lst):
    n = 0
    for p in open(lst).read().split():
        try:
            fd = os.open(p, os.O_RDONLY)
        except OSError:
            continue
        try:
            os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
            n += 1
        finally:
            os.close(fd)
    print(n)


if __name__ == "__main__":
    if sys.argv[1] == "record":
        record(int(sys.argv[2]), sys.argv[3])
    else:
        evict(sys.argv[2])
