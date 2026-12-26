#!/usr/bin/env python3
"""Servidor de prueba local con datos ficticios, solo para revisar pantallas.

Imita las rutas de la Web API y de Accounts que usa Jack45. Sirve para
probar sin cuenta una build de depuración:

    python3 scripts/mock_spotify.py 8899 /tmp/ordenes.jsonl &
    JACK45_DEV_API=http://127.0.0.1:8899/v1 \\
    JACK45_DEV_ACCOUNTS=http://127.0.0.1:8899 \\
    target/debug/jack45

Las builds de release ignoran esas variables. Nada de esto es contenido de
Spotify: los nombres son de prueba y las carátulas son cuadrados de color.
Cada orden de reproducción (PUT /me/player/play, cola, saltos, aleatorio)
se agrega como una línea JSON al archivo indicado, para verificarla.
"""

import json
import struct
import sys
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8899
LOG = sys.argv[2] if len(sys.argv) > 2 else None
# Con «rechazar-coleccion», responde 400 al contexto de «Me gusta», como
# podría hacerlo Spotify (no lo documenta), para probar el plan B.
REJECT_COLLECTION = "rechazar-coleccion" in sys.argv[3:]
# Con «rechazar-desplazamiento», responde 400 a una lista de canciones con
# `offset` (la referencia lo documenta solo para álbumes y playlists).
REJECT_URIS_OFFSET = "rechazar-desplazamiento" in sys.argv[3:]
BASE = f"http://127.0.0.1:{PORT}"
USER = "usuarioprueba"
SCOPES = " ".join(
    [
        "user-read-playback-state",
        "user-modify-playback-state",
        "user-read-currently-playing",
        "user-read-recently-played",
        "user-top-read",
        "user-library-read",
        "user-library-modify",
        "user-follow-read",
        "playlist-read-private",
        "playlist-read-collaborative",
        "playlist-modify-private",
        "playlist-modify-public",
    ]
)
COLORS = ["1f5f57", "7fa8a1", "6fdcc6", "d5e6e1", "14302d", "e9a05b", "f4f8f6"]


def img(i):
    c = COLORS[i % len(COLORS)]
    return [{"url": f"{BASE}/img/{c}.png", "width": 300, "height": 300}]


ARTISTS = [
    {"uri": f"spotify:artist:art{i:02d}", "name": f"Artista de prueba {chr(65 + i)}"}
    for i in range(12)
]
ALBUMS = []
for i in range(24):
    a = ARTISTS[i % len(ARTISTS)]
    ALBUMS.append(
        {
            "uri": f"spotify:album:alb{i:02d}",
            "name": f"Disco de prueba {i + 1}",
            "images": img(i),
            "artists": [a],
            "album_type": "single" if i % 3 == 0 else "album",
            "release_date": f"20{14 + i % 12:02d}-0{1 + i % 9}-1{i % 9}",
            "total_tracks": 6,
        }
    )


def track(n):
    al = ALBUMS[n % len(ALBUMS)]
    return {
        "type": "track",
        "uri": f"spotify:track:trk{n:04d}",
        "name": f"Canción de prueba {n + 1}",
        "artists": al["artists"],
        "album": al,
        "duration_ms": 150_000 + (n * 7_919) % 120_000,
        "explicit": n % 11 == 0,
        "is_playable": True,
    }


TRACKS = {f"spotify:track:trk{n:04d}": track(n) for n in range(400)}
LIKED = [track(n) for n in range(0, 300, 2)]  # 150 me gusta
TOP = [track(n) for n in range(5, 25)]
RECENT = [track(n) for n in range(40, 60)]
PLAYLISTS = [
    {
        "uri": f"spotify:playlist:pl{i:02d}",
        "name": name,
        "description": "",
        "owner": {"id": USER, "display_name": "Persona de prueba"},
        "images": img(i + 3),
        "collaborative": False,
        "public": False,
        "snapshot_id": "s1",
        "items": {"total": 25},
    }
    for i, name in enumerate(["Para correr", "Domingo", "Concentración"])
]
PLAYLIST_TRACKS = {p["uri"]: [track(300 + i * 25 + k) for k in range(25)] for i, p in enumerate(PLAYLISTS)}

# `queued`: la canción de la cola que suena ahora. No entra en la lista: al
# saltar o retroceder se pierde, como en Spotify (visto el 2026-12-25).
STATE = {"uris": [], "index": 0, "context": None, "playing": False, "shuffle": False, "queue": [], "queued": None}


def paging(items, q, limit_default=20):
    off = int(q.get("offset", ["0"])[0])
    lim = int(q.get("limit", [str(limit_default)])[0])
    page = items[off : off + lim]
    nxt = f"{BASE}/next" if off + lim < len(items) else None
    return {"items": page, "offset": off, "limit": lim, "total": len(items), "next": nxt}


def png(hexcolor):
    r, g, b = (int(hexcolor[i : i + 2], 16) for i in (0, 2, 4))
    w = h = 64
    raw = b"".join(b"\0" + bytes([r, g, b]) * w for _ in range(h))

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


def log(entry):
    if LOG:
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(json.dumps(entry, ensure_ascii=False) + "\n")


def current():
    if STATE["queued"]:
        return TRACKS.get(STATE["queued"])
    if STATE["uris"] and 0 <= STATE["index"] < len(STATE["uris"]):
        return TRACKS.get(STATE["uris"][STATE["index"]])
    return None


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, code, body=None, ctype="application/json"):
        data = b""
        if body is not None:
            data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        if data:
            self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(n) if n else b""
        try:
            return json.loads(raw) if raw else None
        except ValueError:
            return raw.decode(errors="replace")

    def do_POST(self):
        u = urlparse(self.path)
        q = parse_qs(u.query)
        self.body()
        if u.path == "/api/token":
            return self.send(
                200,
                {
                    "access_token": "token-de-prueba",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "refresh_token": "refresco-de-prueba",
                    "scope": SCOPES,
                },
            )
        if u.path == "/v1/me/player/queue":
            uri = q.get("uri", [""])[0]
            STATE["queue"].append(uri)
            log({"op": "queue", "uri": uri})
            return self.send(204)
        if u.path in ("/v1/me/player/next", "/v1/me/player/previous"):
            nxt = u.path.endswith("next")
            if nxt and STATE["queue"]:
                # La cola suena antes que el resto de la lista.
                STATE["queued"] = STATE["queue"].pop(0)
            elif not nxt and STATE["queued"]:
                # «Anterior» vuelve a la lista, no a lo que sonó de la cola.
                STATE["queued"] = None
            else:
                STATE["queued"] = None
                STATE["index"] = max(0, min(len(STATE["uris"]) - 1, STATE["index"] + (1 if nxt else -1)))
            log({"op": "next" if nxt else "previous", "now": (current() or {}).get("uri")})
            return self.send(204)
        return self.send(404, {"error": {"status": 404, "message": "ruta de prueba no existe"}})

    def do_PUT(self):
        u = urlparse(self.path)
        q = parse_qs(u.query)
        b = self.body()
        if u.path == "/v1/me/player/play":
            log({"op": "play", "query": {k: v[0] for k, v in q.items()}, "body": b})
            if isinstance(b, dict) and "context_uri" in b:
                ctx = b["context_uri"]
                if REJECT_COLLECTION and ctx.endswith(":collection"):
                    return self.send(400, {"error": {"status": 400, "message": "Invalid context uri"}})
                if ctx == f"spotify:user:{USER}:collection":
                    uris = [t["uri"] for t in LIKED]
                elif ctx in PLAYLIST_TRACKS:
                    uris = [t["uri"] for t in PLAYLIST_TRACKS[ctx]]
                else:
                    uris = [t["uri"] for t in TRACKS.values() if t["album"]["uri"] == ctx]
                start = 0
                off = b.get("offset") or {}
                if "uri" in off and off["uri"] in uris:
                    start = uris.index(off["uri"])
                elif "position" in off:
                    start = int(off["position"])
                STATE.update(uris=uris, index=start, context=ctx, playing=True)
            elif isinstance(b, dict) and "uris" in b:
                uris = list(b["uris"])
                off = b.get("offset") or {}
                if off and REJECT_URIS_OFFSET:
                    return self.send(400, {"error": {"status": 400, "message": "Invalid offset"}})
                start = 0
                if "uri" in off and off["uri"] in uris:
                    start = uris.index(off["uri"])
                elif "position" in off:
                    start = int(off["position"])
                STATE.update(uris=uris, index=start, context=None, playing=True)
            else:
                STATE["playing"] = True
            if b:
                # Otra lista no vacía la cola.
                STATE["queued"] = None
            return self.send(204)
        if u.path == "/v1/me/player/pause":
            STATE["playing"] = False
            return self.send(204)
        if u.path == "/v1/me/player/shuffle":
            STATE["shuffle"] = q.get("state", ["false"])[0] == "true"
            log({"op": "shuffle", "state": STATE["shuffle"]})
            return self.send(204)
        if u.path.startswith("/v1/me/player"):
            return self.send(204)
        if u.path.startswith("/v1/me/library"):
            return self.send(200, {})
        return self.send(404, {"error": {"status": 404, "message": "ruta de prueba no existe"}})

    def do_DELETE(self):
        self.body()
        return self.send(200, {})

    def do_GET(self):
        u = urlparse(self.path)
        q = parse_qs(u.query)
        p = u.path
        if p.startswith("/img/"):
            return self.send(200, png(p[5:11]), "image/png")
        if p == "/v1/me":
            return self.send(200, {"id": USER, "display_name": "Persona de prueba"})
        if p == "/v1/me/tracks":
            items = [{"added_at": "2026-01-01T00:00:00Z", "track": t} for t in LIKED]
            return self.send(200, paging(items, q))
        if p == "/v1/me/top/tracks":
            return self.send(200, paging(TOP, q))
        if p == "/v1/me/player/recently-played":
            items = [
                {"track": t, "played_at": f"2026-12-18T1{i % 10}:00:00Z", "context": None}
                for i, t in enumerate(RECENT)
            ]
            return self.send(200, {"items": items, "next": None, "cursors": {"after": None}})
        if p == "/v1/me/playlists":
            return self.send(200, paging(PLAYLISTS, q))
        if p.startswith("/v1/playlists/"):
            pid = "spotify:playlist:" + p.split("/")[3]
            pl = next((x for x in PLAYLISTS if x["uri"] == pid), None)
            if pl is None:
                return self.send(404, {"error": {"status": 404, "message": "no existe"}})
            if p.endswith("/items"):
                return self.send(200, paging([{"item": t} for t in PLAYLIST_TRACKS[pid]], q))
            return self.send(200, pl)
        if p == "/v1/me/following":
            items = [dict(a, images=img(i), genres=[]) for i, a in enumerate(ARTISTS[:8])]
            return self.send(200, {"artists": {"items": items, "next": None, "cursors": {"after": None}, "total": len(items)}})
        if p.startswith("/v1/artists/"):
            aid = "spotify:artist:" + p.split("/")[3]
            if p.endswith("/albums"):
                albums = [a for a in ALBUMS if a["artists"][0]["uri"] == aid]
                albums.sort(key=lambda a: a["release_date"], reverse=True)
                return self.send(200, paging(albums, q, 10))
            a = next((x for x in ARTISTS if x["uri"] == aid), None)
            return self.send(200, dict(a, images=img(1), genres=[])) if a else self.send(404, {})
        if p.startswith("/v1/albums/"):
            alid = "spotify:album:" + p.split("/")[3]
            al = next((x for x in ALBUMS if x["uri"] == alid), None)
            if al is None:
                return self.send(404, {})
            if p.endswith("/tracks"):
                ts = [dict(t, album=None) for t in TRACKS.values() if t["album"]["uri"] == alid]
                return self.send(200, paging(ts, q))
            return self.send(200, al)
        if p in ("/v1/me/albums", "/v1/me/shows", "/v1/me/episodes"):
            return self.send(200, paging([], q))
        if p == "/v1/me/library/contains":
            uris = q.get("uris", [""])[0].split(",")
            liked = {t["uri"] for t in LIKED}
            return self.send(200, [x in liked for x in uris])
        if p == "/v1/me/player/devices":
            return self.send(200, {"devices": [{"id": "dev1", "name": "Computador de prueba", "type": "Computer", "is_active": True, "volume_percent": 60, "supports_volume": True}]})
        if p == "/v1/me/player":
            t = current()
            if t is None:
                return self.send(204)
            return self.send(
                200,
                {
                    "device": {"id": "dev1", "name": "Computador de prueba", "type": "Computer", "is_active": True, "volume_percent": 60, "supports_volume": True},
                    "repeat_state": "off",
                    "shuffle_state": STATE["shuffle"],
                    "context": {"uri": STATE["context"]} if STATE["context"] else None,
                    "progress_ms": 42_000,
                    "is_playing": STATE["playing"],
                    "item": t,
                    "actions": {"disallows": {} if STATE["queued"] or STATE["index"] else {"skipping_prev": True}},
                },
            )
        if p == "/v1/me/player/queue":
            upcoming = [TRACKS[u] for u in STATE["queue"] if u in TRACKS]
            upcoming += [TRACKS[u] for u in STATE["uris"][STATE["index"] + 1 :] if u in TRACKS]
            return self.send(200, {"currently_playing": current(), "queue": upcoming[:20]})
        if p == "/v1/search":
            return self.send(200, {})
        return self.send(404, {"error": {"status": 404, "message": "ruta de prueba no existe"}})


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
