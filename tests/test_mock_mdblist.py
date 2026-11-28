"""tests/mock_mdblist.py answers the MDBList client's calls the way MDBList's API shapes them, and
tests/mock_jf.py --provider-ids hands the demo library the ids it answers for."""
import json
import threading
import unittest
import urllib.error
import urllib.request

import mock_jf
import mock_mdblist


class MockMdbList(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.httpd = mock_mdblist.serve("127.0.0.1", 0)
        cls.base = f"http://127.0.0.1:{cls.httpd.server_address[1]}"
        threading.Thread(target=cls.httpd.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()

    def setUp(self):
        mock_mdblist.State.bad_key = mock_mdblist.State.rate_limit = False
        mock_mdblist.State.requests.clear()

    def call(self, path, key=mock_mdblist.KEY):
        sep = "&" if "?" in path else "?"
        url = self.base + path + (f"{sep}apikey={key}" if key else "")
        try:
            with urllib.request.urlopen(url) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            with e:
                return e.code, json.loads(e.read())

    def test_the_account_names_its_daily_limit_and_use(self):
        status, body = self.call("/user")
        self.assertEqual(status, 200)
        self.assertEqual(body["api_requests"], mock_mdblist.LIMIT)
        self.assertIsInstance(body["api_requests_count"], int)

    def test_a_demo_film_and_series_answer_by_imdb_and_tmdb(self):
        film = mock_jf.demo_provider_ids  # the ids the Jellyfin mock hands the app
        mock_jf.PROVIDER_IDS = True
        try:
            imdb = film(105, "movie")["Imdb"]
            tmdb = film(201, "show")["Tmdb"]
            self.assertEqual(film(2011, "season"), {})
        finally:
            mock_jf.PROVIDER_IDS = False
        self.assertEqual(mock_jf.demo_provider_ids(105, "movie"), {"Tmdb": str(mock_jf.DEMO_TMDB + 105)},
                         "without the flag the demo carries only the Seerr mock's TMDB id")
        status, body = self.call(f"/imdb/movie/{imdb}/")
        self.assertEqual(status, 200)
        sources = [r["source"] for r in body["ratings"]]
        for source in ("imdb", "tmdb", "tomatoes", "popcorn", "metacritic", "metacriticuser", "trakt", "letterboxd"):
            self.assertIn(source, sources)
        self.assertTrue(all(set(r) == {"source", "value", "score", "votes", "url"} for r in body["ratings"]))
        self.assertGreater(body["score_average"], 0)
        status, body = self.call(f"/tmdb/show/{tmdb}/")
        self.assertEqual(status, 200)
        self.assertEqual(body["type"], "show")
        self.assertEqual(mock_mdblist.State.requests, [f"/imdb/movie/{imdb}/?apikey=<redacted>",
                                                       f"/tmdb/show/{tmdb}/?apikey=<redacted>"])

    def test_some_critics_tomatoes_are_rotten_and_some_fresh(self):
        scores = {mock_mdblist.title(rk, "movie")["ratings"][4]["score"] for rk in range(101, 108)}
        self.assertTrue(any(s < 60 for s in scores) and any(s >= 60 for s in scores), scores)

    def test_an_unknown_title_or_the_wrong_kind_is_a_404(self):
        self.assertEqual(self.call("/imdb/movie/tt0073195/")[0], 404)
        self.assertEqual(self.call(f"/imdb/show/tt{mock_mdblist.BASE + 105}/")[0], 404)

    def test_a_missing_or_wrong_key_and_bad_key_mode_are_401s(self):
        self.assertEqual(self.call("/user", key=None)[0], 401)
        self.assertEqual(self.call("/user", key="nope")[0], 401)
        mock_mdblist.State.bad_key = True
        status, body = self.call("/user")
        self.assertEqual((status, body["error"]), (401, "Invalid API key!"))

    def test_rate_limit_mode_is_a_429(self):
        mock_mdblist.State.rate_limit = True
        status, body = self.call(f"/imdb/movie/tt{mock_mdblist.BASE + 105}/")
        self.assertEqual((status, body["error"]), (429, "Daily API limit exceeded!"))
        self.assertEqual(mock_mdblist.State.requests, [], "a refused call is not a title request")


if __name__ == "__main__":
    unittest.main()
