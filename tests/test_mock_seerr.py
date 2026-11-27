"""tests/mock_seerr.py answers the Seerr client's calls the way the real server shapes them."""
import json
import threading
import unittest
import urllib.error
import urllib.request

import mock_seerr


class MockSeerr(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.httpd = mock_seerr.serve("127.0.0.1", 0)
        cls.base = f"http://127.0.0.1:{cls.httpd.server_address[1]}"
        threading.Thread(target=cls.httpd.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()

    def setUp(self):
        mock_seerr.State.imageproxy, mock_seerr.State.bad_key = True, False
        mock_seerr.State.requests.clear()

    def call(self, path, key=mock_seerr.KEY, user=None, body=None):
        headers = {"X-Api-Key": key} if key else {}
        if user is not None:
            headers["X-Api-User"] = str(user)
        data = json.dumps(body).encode() if body is not None else None
        if data:
            headers["Content-Type"] = "application/json"
        req = urllib.request.Request(self.base + path, data=data, headers=headers)
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, r.read()
        except urllib.error.HTTPError as e:
            with e:
                return e.code, e.read()

    def json(self, path, **kw):
        status, body = self.call(path, **kw)
        self.assertEqual(status // 100, 2, (path, status, body))
        return json.loads(body)

    def test_status_and_public_settings_need_no_key(self):
        self.assertEqual(self.json("/api/v1/status", key=None)["version"], mock_seerr.VERSION)
        self.assertTrue(self.json("/api/v1/settings/public", key=None)["cacheImages"])

    def test_a_bad_key_is_a_403_on_every_keyed_call(self):
        self.assertEqual(self.call("/api/v1/auth/me", key="wrong")[0], 403)
        mock_seerr.State.bad_key = True
        for path in ["/api/v1/auth/me", "/api/v1/user", "/api/v1/discover/trending", "/api/v1/movie/1000"]:
            self.assertEqual(self.call(path)[0], 403, path)
        self.assertEqual(self.call("/api/v1/status")[0], 200, "the public status still answers")

    def test_the_linked_user_is_on_the_second_page(self):
        first = self.json("/api/v1/user?take=50&skip=0")
        self.assertEqual(first["pageInfo"]["results"], 60)
        self.assertNotIn(mock_seerr.JELLYFIN_USER, [u.get("jellyfinUserId") for u in first["results"]])
        second = self.json("/api/v1/user?take=50&skip=50")
        linked = [u for u in second["results"] if u.get("jellyfinUserId") == mock_seerr.JELLYFIN_USER]
        self.assertEqual([u["id"] for u in linked], [mock_seerr.LINKED_ID])
        self.assertEqual(self.json("/api/v1/auth/me", user=mock_seerr.LINKED_ID)["id"], mock_seerr.LINKED_ID)

    def test_discover_pages_carry_artwork_and_media_info(self):
        page = self.json("/api/v1/discover/trending?page=1")
        self.assertEqual((page["page"], page["totalPages"]), (1, 3))
        first = page["results"][0]
        self.assertTrue(first["posterPath"].startswith("/") and first["backdropPath"].startswith("/"))
        self.assertEqual(first["mediaInfo"]["jellyfinMediaId"], "c" * 32)
        for path in ["movies", "tv", "movies/upcoming", "tv/upcoming"]:
            self.assertTrue(self.json(f"/api/v1/discover/{path}?page=1")["results"], path)

    def test_details_and_a_request_that_is_recorded(self):
        self.assertEqual(self.json("/api/v1/movie/1000")["runtime"], 101)
        self.assertEqual([s["seasonNumber"] for s in self.json("/api/v1/tv/2001")["seasons"]], [1, 2])
        self.assertEqual(self.call("/api/v1/movie/1")[0], 404)
        status, _ = self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "tv", "mediaId": 2001, "seasons": [2]})
        self.assertEqual(status, 201)
        self.assertEqual(self.json("/__requests"), [{"mediaType": "tv", "mediaId": 2001, "seasons": [2], "user": mock_seerr.LINKED_ID}])
        self.assertEqual(self.json("/api/v1/tv/2001")["mediaInfo"]["status"], 2, "now pending")

    def test_a_request_does_not_outlive_its_case(self):
        self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "movie", "mediaId": 1000})
        self.assertEqual(len(self.json("/api/v1/movie/1000")["mediaInfo"]["requests"]), 1)
        self.assertEqual(self.json("/api/v1/discover/movies?page=1")["results"][0]["mediaInfo"]["requests"], [],
                         "the Discover row is not the details' copy")
        mock_seerr.State.requests.clear()
        self.assertEqual(self.json("/api/v1/movie/1000")["mediaInfo"]["requests"], [])

    def test_the_image_proxy_follows_cache_images(self):
        status, body = self.call("/imageproxy/tmdb/t/p/w500/p1000.jpg", key=None)
        self.assertEqual((status, body[:4]), (200, b"\x89PNG"))
        mock_seerr.State.imageproxy = False
        self.assertFalse(self.json("/api/v1/settings/public", key=None)["cacheImages"])
        self.assertEqual(self.call("/imageproxy/tmdb/t/p/w500/p1000.jpg", key=None)[0], 404)


if __name__ == "__main__":
    unittest.main()
