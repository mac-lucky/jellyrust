#!/usr/bin/env python3
"""A small Seerr REST mock for JellyRust's Seerr client (Settings > Plugins > Seerr, `seerr/`).

Serves the calls the client makes, shaped after Seerr's `seerr-api.yml`: `/api/v1/status`,
`/api/v1/settings/public`, `/api/v1/auth/me`, the paged `/api/v1/user` list (one user linked to
tests/mock_jf.py's user through `jellyfinUserId`, on the second page), the five Discover lists with
`posterPath`/`backdropPath` and `mediaInfo`, three pages each, movie and series details (seasons with their status, `watchProviders` for US,
GB and PL), recommendations, `POST /api/v1/request` (each body is recorded and served back at
`/__requests`; a film asked for twice is Seerr's 409, a series with no season left to ask for its
202) and `/imageproxy/tmdb/...`. The first film is available with a `jellyfinMediaId` that exists
in tests/mock_jf.py --demo (Sintel), the first series is partly available, the second film pending,
the fifth film deleted from the library with the request that once brought it completed.
Every `/api/v1` call but `/status` and `/settings/public` needs `X-Api-Key`, as on the real server.
Titles and services are synthetic; `--demo` serves the demo library's titles and artwork instead
(tests/mock_jf.py's, under the TMDB ids that mock gives its items), for screenshots.

    python3 tests/mock_seerr.py --port 5055
    python3 tests/mock_seerr.py --port 0 --demo            # the demo library's titles and posters
    python3 tests/mock_seerr.py --port 0 --no-imageproxy   # images from TMDB, as with cacheImages off
    python3 tests/mock_seerr.py --port 0 --bad-key         # every keyed call is a 403

The key is a placeholder (`mock-seerr-key`), never a credential.
"""
from __future__ import annotations

import argparse
import copy
import json
import pathlib
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

KEY = "mock-seerr-key"
VERSION = "2.7.3"
JELLYFIN_USER = "a" * 32  # tests/mock_jf.py USER_ID
LINKED_ID = 57
USERS = [{"id": 1, "displayName": "sadmin01", "userType": 1}] + [
    {"id": i, "displayName": f"suser{i:04d}", "userType": 3, "jellyfinUserId": f"{i:032x}"} for i in range(2, 61)
]
for u in USERS:
    if u["id"] == LINKED_ID:
        u["jellyfinUserId"] = JELLYFIN_USER
        u["displayName"] = "sdemo001"

# A 1x1 transparent PNG: what the proxy serves for any poster.
PNG = bytes.fromhex(
    "89504e470d0a1a0a0000000d4948445200000001000000010806000000"
    "1f15c4890000000d49444154789c6360000002000154a24f5d0000000049454e44ae426082")


def media_info(tmdb: int, status: int, jellyfin: str | None = None) -> dict:
    info = {"id": tmdb % 1000, "tmdbId": tmdb, "status": status, "requests": [], "seasons": []}
    if jellyfin:
        info["jellyfinMediaId"] = jellyfin
    return info


def movie(tmdb: int, n: int, info: dict | None = None) -> dict:
    row = {"id": tmdb, "mediaType": "movie", "title": f"sfilm{n:04d}", "overview": "o", "releaseDate": "2026-05-01",
           "posterPath": f"/p{tmdb}.jpg", "backdropPath": f"/b{tmdb}.jpg", "voteAverage": 7.5}
    if info:
        row["mediaInfo"] = info
    return row


def series(tmdb: int, n: int, info: dict | None = None) -> dict:
    row = {"id": tmdb, "mediaType": "tv", "name": f"sshow{n:04d}", "overview": "o", "firstAirDate": "2026-02-01",
           "posterPath": f"/p{tmdb}.jpg", "backdropPath": f"/b{tmdb}.jpg", "voteAverage": 8.0}
    if info:
        row["mediaInfo"] = info
    return row


def gid(rk: int) -> str:
    """tests/mock_jf.py's GUID for ratingKey `rk`."""
    return f"{rk:013x}{'0' * 19}"


SINTEL = gid(102)  # tests/mock_jf.py --demo has it; the app opens it as ratingKey 102
CAMINANDES = gid(201)
PAGE = 20
COUNT = 45  # three pages of a list
PROVIDERS = [{"iso_3166_1": region, "link": "https://www.themoviedb.org/",
              "flatrate": [{"id": 8 + i, "name": f"sstream{region.lower()}{i}", "displayPriority": i, "logoPath": f"/l{8 + i}.jpg"}
                           for i in (2, 1)],
              "buy": [{"id": 30, "name": f"sbuy{region.lower()}", "displayPriority": 1, "logoPath": "/l30.jpg"}]}
             for region in ("US", "GB", "PL")]
SEASONS = 3


def build(demo=None):
    """The lists: synthetic, or the demo library's films and series (`demo` a mock_jf.DemoJf)."""
    if demo:
        lib = demo.lib
        films = sorted((int(it["ratingKey"]), it) for it in lib.items.values() if it["type"] == "movie")
        shows = sorted((int(it["ratingKey"]), it) for it in lib.items.values() if it["type"] == "show")
        art = {}
        movies, tv = [], []
        for i in range(COUNT):
            rk, it = films[i % len(films)]
            tmdb = DEMO_TMDB + rk if i < len(films) else 1000 + i
            art[tmdb] = rk
            row = movie(tmdb, i)
            row.update(title=it["title"] if i < len(films) else f"{it['title']} ({i})",
                       releaseDate=it.get("originallyAvailableAt", f"{it.get('year', 2020)}-01-01"), overview=it.get("summary", ""))
            movies.append(row)
        pool = shows + films
        for i in range(COUNT):
            rk, it = pool[i % len(pool)]
            tmdb = DEMO_TMDB + rk if i < len(pool) and it["type"] == "show" else 2000 + i
            art[tmdb] = rk
            row = series(tmdb, i)
            row.update(name=it["title"] if i < len(pool) else f"{it['title']} ({i})",
                       firstAirDate=it.get("originallyAvailableAt", f"{it.get('year', 2020)}-01-01"), overview=it.get("summary", ""))
            tv.append(row)
        sintel = next(m for m in movies if m["id"] == DEMO_TMDB + 102)
        movies.remove(sintel)
        movies.insert(0, sintel)
    else:
        art = {}
        movies = [movie(1000 + i, i) for i in range(COUNT)]
        tv = [series(2000 + i, i) for i in range(COUNT)]
    movies[0]["mediaInfo"] = media_info(movies[0]["id"], 5, SINTEL)
    movies[1]["mediaInfo"] = media_info(movies[1]["id"], 2)
    # Delivered, then deleted: Seerr keeps the COMPLETED request and files a new one over it.
    movies[4]["mediaInfo"] = media_info(movies[4]["id"], 7)
    movies[4]["mediaInfo"]["requests"] = [{"id": 90, "status": 5, "requestedBy": {"id": LINKED_ID}, "seasons": []}]
    tv[0]["mediaInfo"] = media_info(tv[0]["id"], 4, CAMINANDES)
    tv[0]["mediaInfo"]["seasons"] = [{"seasonNumber": 1, "status": 5}]
    return movies, tv, art


DEMO_TMDB = 900_000  # tests/mock_jf.py's DEMO_TMDB: its demo items carry these ids
MOVIES, SERIES, ART = build()


def lists():
    return {
        "/api/v1/discover/trending": [m for pair in zip(MOVIES, SERIES) for m in pair] + [{"id": 9, "mediaType": "person", "name": "sperson1"}],
        "/api/v1/discover/movies": MOVIES,
        "/api/v1/discover/tv": SERIES,
        "/api/v1/discover/movies/upcoming": MOVIES[10:],
        "/api/v1/discover/tv/upcoming": SERIES[10:],
    }


class State:
    imageproxy = True
    bad_key = False
    requests: list[dict] = []
    lock = threading.Lock()
    demo = None  # a mock_jf.DemoJf under --demo


def find(kind: str, tmdb: int) -> dict | None:
    pool = MOVIES if kind == "movie" else SERIES if kind == "tv" else []
    return next((r for r in pool if r["id"] == tmdb), None)


def asked_seasons(tmdb: int) -> set:
    with State.lock:
        return {n for r in State.requests if r.get("mediaId") == tmdb for n in r.get("seasons", [])}


def details(path: str) -> dict | None:
    kind, _, tid = path.removeprefix("/api/v1/").partition("/")
    if not tid.isdigit():
        return None
    tmdb = int(tid)
    row = find(kind, tmdb)
    if row is None:
        return None
    # deep: the requests below must not reach the shared row the Discover lists serve
    out = {k: v for k, v in copy.deepcopy(row).items() if k != "mediaType"}
    out["genres"] = [{"id": 18, "name": "sgenre01"}, {"id": 878, "name": "sgenre02"}]
    out["watchProviders"] = copy.deepcopy(PROVIDERS)
    if kind == "movie":
        out["runtime"] = 101
    else:
        out["seasons"] = [{"seasonNumber": n, "name": f"Season {n}", "episodeCount": 8, "airDate": "2026-02-01"}
                          for n in range(1, SEASONS + 1)]
    with State.lock:
        asked = [r for r in State.requests if r.get("mediaId") == tmdb]
    if asked and "mediaInfo" not in out:
        out["mediaInfo"] = media_info(tmdb, 2)
    if asked:
        out["mediaInfo"]["requests"] += [{"id": i + 1, "status": 1, "requestedBy": {"id": LINKED_ID},
                                         "seasons": [{"seasonNumber": n} for n in r.get("seasons", [])]}
                                        for i, r in enumerate(asked)]
        known = {s["seasonNumber"] for s in out["mediaInfo"]["seasons"]}
        out["mediaInfo"]["seasons"] += [{"seasonNumber": n, "status": 2} for n in sorted(asked_seasons(tmdb) - known)]
    return out


def recommendations(path: str) -> list | None:
    parts = path.removeprefix("/api/v1/").split("/")
    if len(parts) != 3 or parts[2] != "recommendations" or not parts[1].isdigit() or find(parts[0], int(parts[1])) is None:
        return None
    return (MOVIES if parts[0] == "movie" else SERIES)[1:1 + PAGE]


def image(name: str):
    """`(content type, bytes)` of a poster (`p<tmdb>.jpg`) or backdrop (`b<tmdb>.jpg`) at the path's
    TMDB size (`/t/p/w342/...`: at most 342 wide, as TMDB serves it)."""
    stem = name.rsplit("/", 1)[-1].split(".")[0]
    size = name.split("/t/p/", 1)[-1].split("/", 1)[0]
    width = size[1:] if size.startswith("w") and size[1:].isdigit() else "1280"
    if State.demo and stem[1:].isdigit() and int(stem[1:]) in ART:
        kind = "Primary" if stem[0] == "p" else "Backdrop"
        box = {"maxWidth": width, "maxHeight": str(int(width) * 3 // 2)}
        got = State.demo.image(gid(ART[int(stem[1:])]), kind, box)
        if got is None and kind == "Backdrop":
            got = State.demo.image(gid(ART[int(stem[1:])]), "Primary", box)
        if got:
            return got
    return "image/png", PNG


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        print(f"mock_seerr: {fmt % args}", flush=True)

    def _send(self, status: int, body, ctype="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _keyed(self) -> bool:
        """The real server's rule: a wrong or missing key leaves no user, and the route is a 403."""
        if State.bad_key or self.headers.get("X-Api-Key") != KEY:
            self._send(403, {"status": 403, "error": "You do not have permission to access this endpoint"})
            return False
        return True

    def _viewer(self) -> dict:
        uid = self.headers.get("X-Api-User")
        return next((u for u in USERS if str(u["id"]) == uid), USERS[0])

    def do_GET(self):
        url = urlparse(self.path)
        path, q = url.path.rstrip("/") or "/", {k: v[-1] for k, v in parse_qs(url.query).items()}
        if path == "/api/v1/status":
            return self._send(200, {"version": VERSION, "commitTag": f"v{VERSION}", "restartRequired": False})
        if path == "/api/v1/settings/public":
            return self._send(200, {"initialized": True, "cacheImages": State.imageproxy, "applicationTitle": "Seerr"})
        if path.startswith("/imageproxy/"):
            if not State.imageproxy:
                return self._send(404, {"message": "Image caching is disabled."})
            ctype, data = image(path)
            return self._send(200, data, ctype)
        if path == "/__requests":
            with State.lock:
                return self._send(200, list(State.requests))
        if not self._keyed():
            return
        if path == "/api/v1/auth/me":
            return self._send(200, self._viewer())
        if path == "/api/v1/user":
            take, skip = int(q.get("take", 10)), int(q.get("skip", 0))
            return self._send(200, {"pageInfo": {"pages": -(-len(USERS) // take), "pageSize": take, "results": len(USERS),
                                                 "page": skip // take + 1}, "results": USERS[skip:skip + take]})
        rows = lists().get(path)
        if rows is None:
            rows = recommendations(path)
        if rows is not None:
            page = max(1, int(q.get("page", 1)))
            return self._send(200, {"page": page, "totalPages": -(-len(rows) // PAGE), "totalResults": len(rows),
                                    "results": rows[(page - 1) * PAGE:page * PAGE]})
        found = details(path)
        if found is not None:
            return self._send(200, found)
        self._send(404, {"message": "Not found"})

    def do_POST(self):
        path = urlparse(self.path).path.rstrip("/")
        if not self._keyed():
            return
        if path != "/api/v1/request":
            return self._send(404, {"message": "Not found"})
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        if body.get("mediaType") not in ("movie", "tv") or not isinstance(body.get("mediaId"), int):
            return self._send(400, {"message": "mediaType and mediaId are required"})
        row = find(body["mediaType"], body["mediaId"])
        status = (row or {}).get("mediaInfo", {}).get("status", 1)
        with State.lock:
            before = [r for r in State.requests if r.get("mediaId") == body["mediaId"]]
        if body["mediaType"] == "movie" and (before or status in (2, 3, 5)):
            print(f"mock_seerr: request refused 409 {json.dumps(body, sort_keys=True)}", flush=True)
            return self._send(409, {"message": "Request for this media already exists."})
        if body["mediaType"] == "tv":
            have = asked_seasons(body["mediaId"]) | {s["seasonNumber"] for s in (row or {}).get("mediaInfo", {}).get("seasons", [])
                                                     if s.get("status") in (2, 3, 4, 5)}
            if not [n for n in body.get("seasons", []) if n not in have]:
                print(f"mock_seerr: request refused 202 {json.dumps(body, sort_keys=True)}", flush=True)
                return self._send(202, {"message": "No seasons available to request"})
        with State.lock:
            State.requests.append({**body, "user": self._viewer()["id"]})
            n = len(State.requests)
        print(f"mock_seerr: request {json.dumps(body, sort_keys=True)}", flush=True)
        seasons = [{"seasonNumber": s} for s in body.get("seasons", [])] if isinstance(body.get("seasons"), list) else []
        self._send(201, {"id": n, "status": 1, "is4k": False, "requestedBy": self._viewer(), "seasons": seasons})


def serve(host: str, port: int) -> ThreadingHTTPServer:
    httpd = ThreadingHTTPServer((host, port), Handler)
    print(f"mock_seerr: serving on http://{host}:{httpd.server_address[1]}", flush=True)
    return httpd


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=5055, help="0 picks a free one (printed)")
    p.add_argument("--no-imageproxy", action="store_true", help="answer cacheImages false and 404 the proxy")
    p.add_argument("--bad-key", action="store_true", help="refuse every keyed call with a 403")
    p.add_argument("--demo", action="store_true", help="the demo library's titles and artwork (make demo-library once)")
    args = p.parse_args()
    State.imageproxy = not args.no_imageproxy
    State.bad_key = args.bad_key
    if args.demo:
        global MOVIES, SERIES, ART
        sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
        import mock_jf  # beside this file; only the demo needs it
        State.demo = mock_jf.DemoJf()
        MOVIES, SERIES, ART = build(State.demo)
    serve(args.host, args.port).serve_forever()


if __name__ == "__main__":
    main()
