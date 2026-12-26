#!/usr/bin/env python3
"""Genera assets/legal/avisos-de-terceros.txt: los créditos y licencias de todo
lo ajeno que queda dentro de los ejecutables de Linux y Windows.

    scripts/avisos.py            # escribe el archivo
    scripts/avisos.py --check    # falla si está desactualizado o falta algo

Correrlo cada vez que cambie Cargo.lock o la versión de Rust. Cubre lo que se
distribuye: la compilación por defecto, sin `--features wgpu`. No usa la red: lee los textos que cada
biblioteca trae en el registro local de Cargo.

Cuando una biblioteca se ofrece bajo varias licencias, se usa Apache-2.0 si está
entre ellas (su texto va una sola vez); si no, la primera de PREFERENCE. Si una
biblioteca no trae el texto que le corresponde y no figura en WITHOUT_TEXT, el
script falla en vez de omitirla.
"""

import html
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/legal/avisos-de-terceros.txt"
TARGETS = {"x86_64-unknown-linux-gnu": "Linux", "x86_64-pc-windows-gnu": "Windows"}

PREFERENCE = ["Apache-2.0", "MIT", "ISC", "BSD-3-Clause", "BSD-2-Clause", "Zlib", "Unicode-3.0"]
ALLOWED = set(PREFERENCE) | {
    "Apache-2.0 WITH LLVM-exception", "MPL-2.0", "BSL-1.0", "CC0-1.0", "0BSD", "Unlicense", "MIT-0",
}
# Licencias que no piden acompañar el ejecutable con su texto.
NO_NOTICE = {"CC0-1.0", "0BSD", "Unlicense", "MIT-0", "BSL-1.0"}

# Bibliotecas que no incluyen el archivo de licencia en su paquete.
ICED = ROOT / "vendor/iced_tiny_skia/LICENSE"  # la misma licencia de todo Iced
WITHOUT_TEXT = {
    # Sin archivo de licencia en su repositorio (revisado el 2026-12-25). Declara
    # MIT y dice que la mayor parte de su código viene de lnk-rs, que es MIT.
    "mslnk": ROOT / "assets/legal/lnk-rs-MIT.txt",
}

LICENSE_FILE = re.compile(r"(?i)^(licen[sc]es?|copying|notices?|copyright|unlicense)([-._].*)?$")
RULE = "=" * 78


def run(*args):
    return subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True).stdout


# --- expresiones SPDX -------------------------------------------------------


def choose(expression):
    """Conjunto de licencias que se usan de una expresión SPDX."""
    tokens = re.findall(r"\(|\)|[^\s()]+", expression.replace("/", " OR "))

    def alternatives():
        options = [all_of()]
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            options.append(all_of())
        options = [o for o in options if o <= ALLOWED]
        if not options:
            raise ValueError(f"licencia no admitida: {expression}")
        return min(options, key=lambda o: (len(o), [rank(x) for x in sorted(o, key=rank)]))

    def all_of():
        found = set(atom())
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            found |= atom()
        return found

    def atom():
        token = tokens.pop(0)
        if token == "(":
            inner = alternatives()
            tokens.pop(0)
            return inner
        if tokens and tokens[0] == "WITH":
            tokens.pop(0)
            token = f"{token} WITH {tokens.pop(0)}"
        return {token}

    return alternatives()


def rank(name):
    return PREFERENCE.index(name) if name in PREFERENCE else len(PREFERENCE)


# --- textos -----------------------------------------------------------------


def squash(text):
    return re.sub(r"\W+", " ", text).strip().lower()


def is_apache(text):
    """Solo el texto común de Apache-2.0. Si el archivo trae además otra
    licencia, se incluye completo."""
    plain = squash(text)
    others = ("permission to use copy", "permission is hereby granted", "redistribution and use in source",
              "this software is provided", "third party", "llvm exceptions")
    return "apache license version 2 0 january 2004" in plain[:200] and not any(o in plain for o in others)


class Texts:
    """Textos de licencia sin repetir, con quién usa cada uno."""

    def __init__(self):
        self.items = {}

    def add(self, text, user):
        text = "\n".join(line.rstrip() for line in text.expandtabs(4).splitlines()).strip("\n")
        _, users = self.items.setdefault(squash(text), (text, []))
        if user not in users:
            users.append(user)


def license_files(folder):
    found = []
    for path in sorted(folder.iterdir()):
        if path.is_dir() and path.name.upper() in ("LICENSES", "LICENSE"):
            found += [p for p in sorted(path.iterdir()) if p.is_file()]
        elif path.is_file() and LICENSE_FILE.match(path.name) and path.suffix not in (".rs", ".py"):
            found.append(path)
    # Código ajeno que ring y aws-lc copian dentro de su paquete.
    for pattern in ("third_party/*/*", "*/third_party/*/*"):
        found += [p for p in sorted(folder.glob(pattern)) if p.is_file() and LICENSE_FILE.match(p.name)]
    return found


# --- bibliotecas de Cargo ---------------------------------------------------


def shipped():
    """{(nombre, versión): {plataformas}} de lo que se enlaza en cada ejecutable."""
    found = {}
    for target, label in TARGETS.items():
        tree = run("cargo", "tree", "--locked", "--offline", "-e", "normal", "--target", target,
                   "-p", "jack45-app", "--prefix", "none", "-f", "{p}")
        for line in tree.splitlines():
            name, version = line.split()[:2]
            if not name.startswith("jack45-"):
                found.setdefault((name, version.removeprefix("v")), set()).add(label)
    return found


def crates(texts):
    packages = {}
    for target in TARGETS:
        metadata = json.loads(run("cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                                  "--filter-platform", target))
        packages |= {(p["name"], p["version"]): p for p in metadata["packages"]}
    rows, problems = [], []
    for key, platforms in sorted(shipped().items()):
        name, version = key
        package = packages[key]
        expression = package["license"]
        try:
            used = choose(expression)
        except (TypeError, ValueError) as e:
            problems.append(f"{name} {version}: {e}")
            continue
        user = f"{name} {version}"
        folder = Path(package["manifest_path"]).parent
        own = [(p, p.read_text(encoding="utf-8", errors="replace")) for p in license_files(folder)]
        if name in WITHOUT_TEXT:
            own.append((WITHOUT_TEXT[name], WITHOUT_TEXT[name].read_text(encoding="utf-8")))
        elif not own and "github.com/iced-rs/iced" in (package["repository"] or ""):
            own.append((ICED, ICED.read_text(encoding="utf-8")))

        if used - NO_NOTICE == {"Apache-2.0"}:
            # Basta el texto común, más los avisos propios si los hay.
            extra = [t for p, t in own if p.name.upper().startswith("NOTICE")]
        else:
            extra = [t for _, t in own if not is_apache(t)]
            if not extra and used - NO_NOTICE - {"Apache-2.0"}:
                problems.append(f"{user}: falta el texto de {expression}")
        for text in extra:
            texts.add(text, user)

        where = "" if len(platforms) == len(TARGETS) else f" (solo {next(iter(platforms))})"
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a).strip() for a in package["authors"])
        rows.append(f"{user}{where}\n    Licencia usada: {', '.join(sorted(used, key=rank))}"
                    + (f"\n    Autoría: {authors}" if authors else "")
                    + f"\n    https://crates.io/crates/{name}/{version}")
    if problems:
        sys.exit("avisos.py: no se puede generar\n  " + "\n  ".join(problems))
    return rows


# --- biblioteca estándar de Rust ----------------------------------------------


def standard_library(texts):
    """Lo que Rust declara sobre su biblioteca estándar, enlazada siempre."""
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    page = (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    start, end = page.index('<h2 id="in-tree-files">'), page.index('<h2 id="out-of-tree-dependencies"')
    in_tree = html.unescape(re.sub(r"<[^>]+>", "", page[start:end])).splitlines()[1:]
    lines = [line.strip() for line in in_tree if line.strip()]

    linked = set()
    for target in TARGETS:
        folder = sysroot / "lib/rustlib" / target / "lib"
        for lib in folder.glob("*.rlib"):
            linked.add(re.sub(r"^lib|-[0-9a-f]+\.rlib$", "", lib.name).replace("_", "-"))
    rows = []
    for entry in re.split(r"<h3>", page[end:])[1:]:
        title = re.sub(r"[^\w.+-]", "", html.unescape(entry.split("</h3>")[0]))
        name, version = re.match(r"(.+?)-(\d.*)$", title).groups()
        if name.replace("_", "-") not in linked:
            continue
        expression = html.unescape(re.search(r"<b>License:</b>\s*(.*?)</p>", entry, re.S).group(1))
        used = choose(expression)
        rows.append(f"{name} {version}: {', '.join(sorted(used, key=rank))}")
        if used - NO_NOTICE != {"Apache-2.0"}:
            for text in re.findall(r"<pre>(.*?)</pre>", entry, re.S):
                text = html.unescape(text)
                if not is_apache(text):
                    texts.add(text, f"{name} {version} (biblioteca estándar)")
    return lines, rows


# --- documento ---------------------------------------------------------------


def section(title, *body):
    return "\n\n".join([f"{RULE}\n{title}\n{RULE}", *body])


def document():
    texts = Texts()
    rows = crates(texts)
    std_lines, std_rows = standard_library(texts)
    common = "\n\n".join(
        f"--- Usado por: {', '.join(users)}\n\n{text}" for text, users in texts.items.values()
    )
    return "\n\n\n".join([
        "AVISOS DE TERCEROS\n\n"
        "Jack45 incluye el trabajo de otras personas. Aquí están sus créditos y licencias.\n"
        "Este archivo lo genera scripts/avisos.py; no se edita a mano.\n\n"
        "Spotify Soloist no se incluye con Jack45: cada persona lo descarga de Spotify.",
        section(
            "1. TIPOGRAFÍA BESLEY",
            (ROOT / "assets/fonts/OFL-Besley.txt").read_text(encoding="utf-8").strip(),
        ),
        section(
            f"2. BIBLIOTECAS ({len(rows)})",
            "iced_tiny_skia lleva cambios propios de Jack45, descritos en\n"
            "vendor/iced_tiny_skia/PARCHE.md. Las demás se usan sin modificar, y el enlace de\n"
            "cada una lleva a su código fuente.",
            "\n".join(rows),
        ),
        section(
            "3. BIBLIOTECA ESTÁNDAR DE RUST",
            "\n".join(std_lines),
            "Dependencias:\n" + "\n".join(std_rows),
        ),
        section(
            "4. ENTORNO DE EJECUCIÓN DE MINGW-W64 (solo Windows)",
            "El ejecutable también enlaza libgcc, bajo GPL-3.0 con la excepción de la biblioteca\n"
            "de ejecución de GCC 3.1, que permite distribuir el resultado con otra licencia.",
            (ROOT / "assets/legal/mingw-w64.txt").read_text(encoding="utf-8").strip(),
        ),
        section("5. APACHE LICENSE 2.0", (ROOT / "LICENSE-APACHE").read_text(encoding="utf-8").strip("\n")),
        section("6. OTROS TEXTOS DE LICENCIA", common),
    ]) + "\n"


def main():
    new = document()
    if "--check" in sys.argv[1:]:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != new:
            sys.exit(f"{OUT.relative_to(ROOT)} está desactualizado: corre scripts/avisos.py")
        print("avisos al día")
        return
    OUT.write_text(new, encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)}: {len(new.encode())} bytes")


if __name__ == "__main__":
    main()
