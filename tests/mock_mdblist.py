#!/usr/bin/env python3
"""A small MDBList API mock for JellyRust's MDBList client (Settings > Plugins > MDBList, `mdblist/`).

Serves the two calls the client makes, shaped after MDBList's API documentation (api.mdblist.com
docs): `GET /user` (the key's account: `api_requests` is the daily limit, `api_requests_count`
the use) and `GET /{imdb|tmdb}/{movie|show}/{id}/` (a title's `ratings`, each `{source, value,
score, votes, url}`, and its `score_average`). Every call needs `?apikey=`, as on the real API; a
wrong key is a 401 with MDBList's `{"error": ...}` body.

Titles answer for the ids tests/mock_jf.py's demo library carries under `--provider-ids`
(`tt9000001xx` for a film, TMDB `9000002xx` for a series: the demo's ratingKey plus 900000000,
outside every real title's range). The ratings are synthetic, derived from that ratingKey, and
cover every source Litefin formats: some critics' tomatoes are rotten, some fresh. Each title
request is recorded (the key replaced by `<redacted>`) and served back at `/__requests`, so a shot
can show that a page opened twice asked once.

    python3 tests/mock_mdblist.py --port 0                # prints its port
    python3 tests/mock_mdblist.py --port 0 --bad-key      # every call is a 401
    python3 tests/mock_mdblist.py --port 0 --rate-limit   # every call is a 429, the daily limit spent

The key is a placeholder (`mock-mdblist-key`), never a credential.
"""
from __future__ import annotations

import argparse
import json
import re
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

KEY = "mock-mdblist-key"
LIMIT = 1000
BASE = 900_000_000  # tests/mock_jf.py --provider-ids: a demo ratingKey plus this


class State:
    lock = threading.Lock()
    bad_key = False
    rate_limit = False
    requests: list[str] = []
    used = 0


def rk_of(provider: str, kind: str, media_id: str) -> int | None:
    """The demo ratingKey behind an id, or None for an id the demo library does not carry."""
    m = re.fullmatch(r"tt(\d{9})", media_id) if provider == "imdb" else re.fullmatch(r"(\d{9})", media_id)
    if not m:
        return None
    rk = int(m.group(1)) - BASE
    films, series = 101 <= rk < 200, 201 <= rk < 300
    return rk if (kind == "movie" and films) or (kind == "show" and series) else None


def title(rk: int, kind: str) -> dict:
    """A title's answer, as MDBList shapes it. Deterministic per ratingKey."""
    s = rk % 7
    tomatoes = 52 + s * 7
    ratings = [
        {"source": "imdb", "value": round(6.4 + s * 0.3, 1), "score": 64 + s * 3, "votes": 12_000 + rk, "url": 12},
        {"source": "metacritic", "value": 58 + s * 4, "score": 58 + s * 4, "votes": 21, "url": "/m"},
        {"source": "metacriticuser", "value": round(6.9 + s * 0.2, 1), "score": 69 + s * 2, "votes": 90, "url": None},
        {"source": "trakt", "value": 70 + s * 2, "score": 70 + s * 2, "votes": 1400, "url": None},
        {"source": "tomatoes", "value": tomatoes, "score": tomatoes, "votes": 102, "url": "/m/x"},
        {"source": "popcorn", "value": 61 + s * 5, "score": 61 + s * 5, "votes": 2500, "url": "/m/x"},
        {"source": "tmdb", "value": 68 + s * 2, "score": 68 + s * 2, "votes": 3100, "url": None},
        {"source": "letterboxd", "value": round(6.6 + s * 0.3, 1), "score": 66 + s * 3, "votes": 8800, "url": "/film/x/"},
        {"source": "rogerebert", "value": 3.5 if kind == "movie" else None, "score": None, "votes": None, "url": None},
        {"source": "myanimelist", "value": None, "score": None, "votes": None, "url": None},
    ]
    scores = [r["score"] for r in ratings if r["score"] is not None]
    return {"id": rk, "title": f"demo {rk}", "type": kind, "score": round(sum(scores) / len(scores)),
            "score_average": round(sum(scores) / len(scores)), "ratings": ratings,
            "ids": {"imdb": f"tt{BASE + rk}" if kind == "movie" else None, "tmdb": BASE + rk}}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def _send(self, status: int, body, headers: dict | None = None):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        url = urlparse(self.path)
        path, q = url.path, parse_qs(url.query)
        if path == "/__requests":
            with State.lock:
                return self._send(200, list(State.requests))
        if State.bad_key or q.get("apikey", [""])[0] != KEY:
            return self._send(401, {"error": "Invalid API key!"})
        if State.rate_limit:
            return self._send(429, {"error": "Daily API limit exceeded!"},
                              {"Retry-After": "3600", "X-RateLimit-Limit": str(LIMIT), "X-RateLimit-Remaining": "0"})
        with State.lock:
            State.used += 1
            used = State.used
            if path != "/user":
                State.requests.append(path + "?apikey=<redacted>")
        limits = {"X-RateLimit-Limit": str(LIMIT), "X-RateLimit-Remaining": str(max(LIMIT - used, 0))}
        if path == "/user":
            return self._send(200, {"api_requests": LIMIT, "api_requests_count": used, "user_id": 1,
                                    "username": "mockuser", "is_supporter": False, "plan": "Free"}, limits)
        m = re.fullmatch(r"/(imdb|tmdb)/(movie|show)/([A-Za-z0-9]+)/?", path)
        rk = rk_of(*m.groups()) if m else None
        if rk is None:
            return self._send(404, {"error": "Not found"})
        print(f"mock_mdblist: title {m.group(1)} {m.group(2)} rk={rk}", flush=True)
        self._send(200, title(rk, m.group(2)), limits)


def serve(host: str, port: int) -> ThreadingHTTPServer:
    httpd = ThreadingHTTPServer((host, port), Handler)
    print(f"mock_mdblist: serving on http://{host}:{httpd.server_address[1]}", flush=True)
    return httpd


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=0, help="0 picks a free one (printed)")
    p.add_argument("--bad-key", action="store_true", help="refuse every call with a 401")
    p.add_argument("--rate-limit", action="store_true", help="answer every keyed call with a 429")
    args = p.parse_args()
    State.bad_key, State.rate_limit = args.bad_key, args.rate_limit
    serve(args.host, args.port).serve_forever()


if __name__ == "__main__":
    main()
