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
        self.assertEqual((page["page"], page["totalPages"]), (1, 5))
        first = page["results"][0]
        self.assertTrue(first["posterPath"].startswith("/") and first["backdropPath"].startswith("/"))
        self.assertEqual(first["mediaInfo"]["jellyfinMediaId"], mock_seerr.gid(102), "Sintel, in mock_jf --demo")
        movies = [self.json(f"/api/v1/discover/movies?page={n}") for n in (1, 2, 3)]
        self.assertEqual([len(p["results"]) for p in movies], [20, 20, 5], "three pages to page through")
        self.assertEqual(len({r["id"] for p in movies for r in p["results"]}), 45, "no title twice")
        for path in ["movies", "tv", "movies/upcoming", "tv/upcoming"]:
            self.assertTrue(self.json(f"/api/v1/discover/{path}?page=1")["results"], path)

    def test_details_and_a_request_that_is_recorded(self):
        self.assertEqual(self.json("/api/v1/movie/1003")["runtime"], 101)
        self.assertEqual([s["seasonNumber"] for s in self.json("/api/v1/tv/2001")["seasons"]], [1, 2, 3])
        self.assertEqual(self.call("/api/v1/movie/1")[0], 404)
        status, _ = self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "tv", "mediaId": 2001, "seasons": [2]})
        self.assertEqual(status, 201)
        self.assertEqual(self.json("/__requests"), [{"mediaType": "tv", "mediaId": 2001, "seasons": [2], "user": mock_seerr.LINKED_ID}])
        self.assertEqual(self.json("/api/v1/tv/2001")["mediaInfo"]["status"], 2, "now pending")

    def test_a_request_does_not_outlive_its_case(self):
        self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "movie", "mediaId": 1003})
        self.assertEqual(len(self.json("/api/v1/movie/1003")["mediaInfo"]["requests"]), 1)
        self.assertEqual(self.json("/api/v1/discover/movies?page=1")["results"][0]["mediaInfo"]["requests"], [],
                         "the Discover row is not the details' copy")
        mock_seerr.State.requests.clear()
        self.assertEqual(self.json("/api/v1/movie/1003").get("mediaInfo"), None)

    def test_recommendations_and_watch_providers(self):
        recs = self.json("/api/v1/movie/1000/recommendations?page=1")["results"]
        self.assertTrue(recs and all(r["mediaType"] == "movie" for r in recs))
        self.assertTrue(self.json("/api/v1/tv/2000/recommendations?page=1")["results"])
        self.assertEqual(self.call("/api/v1/movie/1/recommendations?page=1")[0], 404)
        regions = [w["iso_3166_1"] for w in self.json("/api/v1/movie/1000")["watchProviders"]]
        self.assertEqual(regions, ["US", "GB", "PL"])
        tv = self.json("/api/v1/tv/2000")
        self.assertEqual([s["seasonNumber"] for s in tv["seasons"]], [1, 2, 3])
        self.assertEqual(tv["mediaInfo"]["seasons"], [{"seasonNumber": 1, "status": 5}], "season 1 is in the library")

    def test_a_request_seerr_would_not_file_is_its_409_or_202(self):
        body = {"mediaType": "movie", "mediaId": 1002}
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body=body)[0], 201)
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body=body)[0], 409, "asked twice")
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "movie", "mediaId": 1001})[0],
                         409, "already pending")
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID,
                                   body={"mediaType": "tv", "mediaId": 2000, "seasons": [1]})[0], 202, "in the library")
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID,
                                   body={"mediaType": "tv", "mediaId": 2000, "seasons": [1, 2]})[0], 201)
        seasons = self.json("/api/v1/tv/2000")["mediaInfo"]["seasons"]
        self.assertEqual(seasons, [{"seasonNumber": 1, "status": 5}, {"seasonNumber": 2, "status": 2}], "season 2 now pending")

    def test_a_deleted_title_keeps_its_completed_request_and_takes_a_new_one(self):
        info = self.json("/api/v1/movie/1004")["mediaInfo"]
        self.assertEqual((info["status"], [r["status"] for r in info["requests"]]), (7, [5]))
        self.assertEqual(self.call("/api/v1/request", user=mock_seerr.LINKED_ID, body={"mediaType": "movie", "mediaId": 1004})[0], 201)
        self.assertEqual([r["status"] for r in self.json("/api/v1/movie/1004")["mediaInfo"]["requests"]], [5, 1])

    def test_the_image_proxy_follows_cache_images(self):
        status, body = self.call("/imageproxy/tmdb/t/p/w500/p1000.jpg", key=None)
        self.assertEqual((status, body[:4]), (200, b"\x89PNG"))
        mock_seerr.State.imageproxy = False
        self.assertFalse(self.json("/api/v1/settings/public", key=None)["cacheImages"])
        self.assertEqual(self.call("/imageproxy/tmdb/t/p/w500/p1000.jpg", key=None)[0], 404)


if __name__ == "__main__":
    unittest.main()
