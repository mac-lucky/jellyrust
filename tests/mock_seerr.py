#!/usr/bin/env python3
"""A small Seerr REST mock for JellyRust's Seerr client (Settings > Plugins > Seerr, `seerr/`).

Serves the calls the client makes, shaped after Seerr's `seerr-api.yml`: `/api/v1/status`,
`/api/v1/settings/public`, `/api/v1/auth/me`, the paged `/api/v1/user` list (one user linked to
tests/mock_jf.py's user through `jellyfinUserId`, on the second page), the five Discover lists with
`posterPath`/`backdropPath` and `mediaInfo`, movie and series details, `POST /api/v1/request` (each
body is recorded and served back at `/__requests`) and `/imageproxy/tmdb/...`. Every `/api/v1` call
but `/status` and `/settings/public` needs `X-Api-Key`, as on the real server. Titles are synthetic.

    python3 tests/mock_seerr.py --port 5055
    python3 tests/mock_seerr.py --port 0 --no-imageproxy   # images from TMDB, as with cacheImages off
    python3 tests/mock_seerr.py --port 0 --bad-key         # every keyed call is a 403

The key is a placeholder (`mock-seerr-key`), never a credential.
"""
from __future__ import annotations

import argparse
import copy
import json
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


MOVIES = [movie(1000 + i, i, media_info(1000 + i, 5, "c" * 32) if i == 0 else None) for i in range(20)]
SERIES = [series(2000 + i, i, media_info(2000 + i, 4) if i == 0 else None) for i in range(20)]
LISTS = {
    "/api/v1/discover/trending": [m for pair in zip(MOVIES, SERIES) for m in pair] + [{"id": 9, "mediaType": "person", "name": "sperson1"}],
    "/api/v1/discover/movies": MOVIES,
    "/api/v1/discover/tv": SERIES,
    "/api/v1/discover/movies/upcoming": MOVIES[10:],
    "/api/v1/discover/tv/upcoming": SERIES[10:],
}
PAGE = 20


class State:
    imageproxy = True
    bad_key = False
    requests: list[dict] = []
    lock = threading.Lock()


def details(path: str) -> dict | None:
    kind, _, tid = path.removeprefix("/api/v1/").partition("/")
    if not tid.isdigit():
        return None
    tmdb = int(tid)
    pool = MOVIES if kind == "movie" else SERIES if kind == "tv" else []
    row = next((r for r in pool if r["id"] == tmdb), None)
    if row is None:
        return None
    # deep: the requests below must not reach the shared row the Discover lists serve
    out = {k: v for k, v in copy.deepcopy(row).items() if k != "mediaType"}
    out["genres"] = [{"id": 18, "name": "sgenre01"}]
    if kind == "movie":
        out["runtime"] = 101
    else:
        out["seasons"] = [{"seasonNumber": n, "name": f"Season {n}", "episodeCount": 8, "airDate": "2026-02-01"}
                          for n in (1, 2)]
    with State.lock:
        asked = [r for r in State.requests if r.get("mediaId") == tmdb]
    if asked and "mediaInfo" not in out:
        out["mediaInfo"] = media_info(tmdb, 2)
    if asked:
        out["mediaInfo"]["requests"] = [{"id": i + 1, "status": 1, "requestedBy": {"id": LINKED_ID}} for i in range(len(asked))]
    return out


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
            return self._send(200, PNG, "image/png")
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
        if path in LISTS:
            rows, page = LISTS[path], max(1, int(q.get("page", 1)))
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
    args = p.parse_args()
    State.imageproxy = not args.no_imageproxy
    State.bad_key = args.bad_key
    serve(args.host, args.port).serve_forever()


if __name__ == "__main__":
    main()
