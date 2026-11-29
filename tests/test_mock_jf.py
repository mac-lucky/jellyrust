"""tests/mock_jf.py: the synthetic library keeps its shapes, and `--demo` serves the demo library
the way the app's Jellyfin client reads it. The demo cases need the derived artwork cache
(`make demo-library`) and ffmpeg; they skip, and say so, without them."""
import json
import math
import shutil
import subprocess
import sys
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer

import mock_jf
import mock_pms

HAVE_CACHE = (mock_pms.demo_cache_dir() / "derived").is_dir() and shutil.which("ffmpeg") and shutil.which("ffprobe")


def decode_corners(h):
    """jf/blurhash.rs `corners`, transcribed: the sRGB (0..255) colour at 15 % / 85 % of each corner."""
    d83 = lambda s: sum(mock_jf.B83.index(c) * 83 ** i for i, c in enumerate(reversed(s)))
    size = d83(h[0])
    nx, ny = size % 9 + 1, size // 9 + 1
    top = (d83(h[1]) + 1) / 166
    dc = d83(h[2:6])
    comps = [[mock_jf._linear(dc >> 16), mock_jf._linear((dc >> 8) & 255), mock_jf._linear(dc & 255)]]
    for i in range(1, nx * ny):
        v = d83(h[4 + i * 2:6 + i * 2])
        comps.append([math.copysign(((c - 9) / 9) ** 2, c - 9) * top for c in (v // 361, v // 19 % 19, v % 19)])

    def sample(u, v):
        return [mock_jf._srgb(sum(comps[i + j * nx][ch] * math.cos(math.pi * u * i) * math.cos(math.pi * v * j)
                                  for j in range(ny) for i in range(nx))) for ch in range(3)]
    return [sample(0.15, 0.15), sample(0.85, 0.15), sample(0.85, 0.85), sample(0.15, 0.85)]


class BlurHash(unittest.TestCase):
    def test_the_four_corners_read_back(self):
        # a backdrop's 2x2 average: corners near one another (the Sintel header's, a flat grey,
        # a dark frame lit at one side)
        for corners in ([(92, 74, 61), (121, 96, 78), (60, 52, 47), (70, 66, 63)], [(120, 120, 120)] * 4,
                        [(20, 22, 30), (70, 60, 50), (40, 38, 36), (25, 25, 28)]):
            h = mock_jf.blurhash(*corners)
            self.assertEqual(len(h), 12, h)
            for want, got in zip(corners, decode_corners(h)):
                self.assertLessEqual(max(abs(a - b) for a, b in zip(want, got)), 12, (h, want, got))


class Synthetic(unittest.TestCase):
    """Without --demo nothing changed: the synthetic rows, and no artwork route."""

    def test_the_synthetic_library_is_unchanged(self):
        with Served(None) as get:
            views = json.loads(get("/UserViews")[2])["Items"]
            self.assertEqual([v["Name"] for v in views], ["s11111111", "s22222222", "s33333333"])
            movies = json.loads(get(f"/Items?ParentId={mock_jf.LIBRARY_ID}")[2])["Items"]
            self.assertEqual([m["Name"] for m in movies], ["s3fa90c12"])
            self.assertEqual(get(f"/Items/{mock_jf.MOVIE_ID}/Images/Primary")[0], 404)


class Account(unittest.TestCase):
    """The account configuration as the server applies it (jf/preferences.rs's module doc): a POST
    replaces it and is kept, `/UserViews` and `/Items/Latest` follow it."""

    def setUp(self):
        self.config, self.posted = dict(mock_jf.CONFIG), list(mock_jf.POSTED)

    def tearDown(self):
        mock_jf.CONFIG.clear()
        mock_jf.CONFIG.update(self.config)
        mock_jf.POSTED[:] = self.posted

    def test_a_post_replaces_the_configuration_and_is_kept(self):
        with Served(None) as get:
            me = json.loads(get("/Users/Me")[2])["Configuration"]
            for key in ("OrderedViews", "MyMediaExcludes", "LatestItemsExcludes", "GroupedFolders", "HidePlayedInLatest",
                        "EnableNextEpisodeAutoPlay", "DisplayMissingEpisodes", "DisplayCollectionsView",
                        "RememberAudioSelections", "RememberSubtitleSelections"):
                self.assertIn(key, me)
            changed = dict(me, MyMediaExcludes=[mock_jf.MIXED_ID])
            self.assertEqual(get(f"/Users/Configuration?userId={mock_jf.USER_ID}", data=json.dumps(changed).encode(),
                                 headers={"Content-Type": "application/json"})[0], 204)
            self.assertEqual(mock_jf.POSTED[-1], changed)
            diff = {k for k in changed if changed[k] != me.get(k)}
            self.assertEqual(diff, {"MyMediaExcludes"})
            self.assertEqual(json.loads(get("/Users/Me")[2])["Configuration"], changed)

    def test_user_views_follow_order_and_excludes(self):
        mock_jf.CONFIG.update(OrderedViews=[mock_jf.HOME_VIDEOS_ID, mock_jf.LIBRARY_ID], MyMediaExcludes=[mock_jf.MIXED_ID])
        with Served(None) as get:
            names = lambda path: [v["Name"] for v in json.loads(get(path)[2])["Items"]]
            self.assertEqual(names("/UserViews"), ["s33333333", "s11111111"])
            self.assertEqual(names("/UserViews?includeHidden=true"), ["s33333333", "s11111111", "s22222222"])
            groups = json.loads(get("/UserViews/GroupingOptions")[2])
            self.assertEqual([g["Id"] for g in groups], [mock_jf.LIBRARY_ID, mock_jf.MIXED_ID], "home videos cannot group")

    def test_latest_follows_hide_watched_and_its_excludes(self):
        with Served(None) as get:
            latest = lambda path: [i["Id"] for i in json.loads(get(path)[2])]
            self.assertEqual(latest("/Items/Latest"), [mock_jf.MOVIE_ID])
            mock_jf.CONFIG["LatestItemsExcludes"] = [mock_jf.LIBRARY_ID]
            self.assertEqual(latest("/Items/Latest"), [], "an unscoped request leaves the library out")
            self.assertEqual(latest(f"/Items/Latest?ParentId={mock_jf.LIBRARY_ID}"), [mock_jf.MOVIE_ID], "a scoped one does not")
            mock_jf.CONFIG.update(LatestItemsExcludes=[], HidePlayedInLatest=True)
            mock_jf.CATALOG[1]["UserData"]["Played"] = True
            try:
                self.assertEqual(latest("/Items/Latest"), [])
                self.assertEqual(latest("/Items/Latest?IsPlayed=true"), [mock_jf.MOVIE_ID], "IsPlayed wins over the switch")
            finally:
                mock_jf.CATALOG[1]["UserData"]["Played"] = False


class AdminLibraries(unittest.TestCase):
    """admin-libraries slice: the user administers the server unless `--no-admin`, and both library
    refreshes are recorded with their query (a plain user's refused with 403, as Jellyfin does)."""

    def setUp(self):
        self.admin, self.refreshed = mock_jf.ADMIN, list(mock_jf.REFRESHED)

    def tearDown(self):
        mock_jf.ADMIN = self.admin
        mock_jf.REFRESHED[:] = self.refreshed

    def post(self, get, path):
        return get(path, data=b"")[0]

    def test_the_user_is_an_administrator_by_default_on_both_libraries(self):
        # the demo answers /Users/Me itself; a stand-in demo is enough for that route
        for demo in (None, object()):
            with Served(demo) as get:
                me = json.loads(get("/Users/Me")[2])
                self.assertIs(me["Policy"]["IsAdministrator"], True, demo)
                mock_jf.ADMIN = False
                self.assertIs(json.loads(get("/Users/Me")[2])["Policy"]["IsAdministrator"], False, demo)
                mock_jf.ADMIN = True

    def test_each_refresh_is_recorded_with_its_query(self):
        query = ("MetadataRefreshMode=FullRefresh&ImageRefreshMode=FullRefresh&ReplaceAllMetadata=true"
                 "&ReplaceAllImages=true&Recursive=true")
        mock_jf.REFRESHED.clear()
        for demo in (None, object()):
            with Served(demo) as get:
                self.assertEqual(self.post(get, "/Library/Refresh"), 204)
                self.assertEqual(self.post(get, f"/Items/{mock_jf.LIBRARY_ID}/Refresh?{query}"), 204)
                mock_jf.ADMIN = False
                self.assertEqual(self.post(get, "/Library/Refresh"), 403)
                mock_jf.ADMIN = True
        want = [{"path": "/Library/Refresh", "query": "", "status": 204},
                {"path": f"/Items/{mock_jf.LIBRARY_ID}/Refresh", "query": query, "status": 204},
                {"path": "/Library/Refresh", "query": "", "status": 403}]
        self.assertEqual(mock_jf.REFRESHED, want * 2)
        with Served(None) as get:
            self.assertEqual(self.post(get, f"/Items/{mock_jf.LIBRARY_ID}/PlaybackInfo"), 200, "other POSTs are not refreshes")
        self.assertEqual(len(mock_jf.REFRESHED), 6)


class Quiet(mock_jf.Handler):
    def log_message(self, fmt, *args):
        pass


class Served:
    """mock_jf's handler on a free loopback port, serving `demo` (None: the synthetic library)."""

    def __init__(self, demo):
        self.demo = demo

    def __enter__(self):
        self.saved, mock_jf.DEMO = mock_jf.DEMO, self.demo
        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), Quiet)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{self.srv.server_address[1]}"

        def get(path, headers=None, data=None):
            req = urllib.request.Request(base + path, headers=headers or {}, data=data)
            try:
                with urllib.request.urlopen(req, timeout=30) as r:
                    return r.status, r.headers.get("Content-Type"), r.read()
            except urllib.error.HTTPError as e:
                with e:
                    return e.code, e.headers.get("Content-Type"), e.read()
        return get

    def __exit__(self, *exc):
        self.srv.shutdown()
        self.srv.server_close()
        mock_jf.DEMO = self.saved


@unittest.skipUnless(HAVE_CACHE, "no derived demo cache (make demo-library) or no ffmpeg/ffprobe")
class Demo(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.demo = mock_jf.DemoJf()

    def jget(self, get, path):
        status, ctype, body = get(path)
        self.assertEqual((status, ctype), (200, "application/json"), path)
        return json.loads(body)

    def test_views_listings_and_artwork(self):
        with Served(self.demo) as get:
            views = {v["CollectionType"]: v for v in self.jget(get, "/UserViews")["Items"]}
            self.assertEqual(set(views), {"movies", "tvshows"})
            page = self.jget(get, f"/Items?ParentId={views['movies']['Id']}&IncludeItemTypes=Movie&Recursive=true"
                                  "&SortBy=SortName&SortOrder=Ascending&StartIndex=0&Limit=5")
            self.assertEqual((len(page["Items"]), page["TotalRecordCount"]), (5, 27))
            names = [m["SortName"] for m in page["Items"]]
            self.assertEqual(names, sorted(names, key=str.lower))  # "Cabinet of Dr. Caligari, The"
            first = page["Items"][0]
            status, ctype, body = get(f"/Items/{first['Id']}/Images/Primary?maxWidth=300&maxHeight=450&quality=90"
                                      f"&tag={first['ImageTags']['Primary']}")
            self.assertEqual((status, ctype, body[:2]), (200, "image/jpeg", b"\xff\xd8"))
            spring = self.jget(get, f"/Items/{mock_jf.gid(101)}")
            self.assertEqual(spring["Name"], "Spring")
            self.assertIn("Logo", spring["ImageTags"])
            self.assertIn("Backdrop", spring["ImageBlurHashes"])
            status, ctype, body = get(f"/Items/{spring['Id']}/Images/Logo?maxWidth=600&maxHeight=300&format=Png")
            self.assertEqual((status, ctype, body[:4]), (200, "image/png", b"\x89PNG"))
            self.assertEqual(get(f"/Items/{'f' * 32}")[0], 404)

    def test_local_intros_play_before_films_and_episodes_only(self):
        """player-extras slice: `--intros` lists its items before a film or an episode, none
        before a series."""
        saved = list(mock_jf.INTROS)
        mock_jf.INTROS[:] = [2011002]
        try:
            with Served(self.demo) as get:
                film = self.jget(get, f"/Items/{mock_jf.gid(102)}/Intros")
                self.assertEqual([i["Id"] for i in film["Items"]], [mock_jf.gid(2011002)])
                self.assertEqual(self.jget(get, f"/Items/{mock_jf.gid(201)}/Intros")["Items"], [], "a series has none")
        finally:
            mock_jf.INTROS[:] = saved

    def test_fill_covers_the_box_and_max_fits_inside_it(self):
        """The app asks fillWidth x fillHeight, which Jellyfin answers by COVERING the box (never
        upscaled): a portrait asked for in a square comes back as tall as its width needs."""
        def size(body):
            out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0",
                                  "-"], input=body, capture_output=True, check=True).stdout
            return tuple(int(n) for n in out.decode().strip().split(","))
        with Served(self.demo) as get:
            actor = next(p for p in self.jget(get, f"/Items/{mock_jf.gid(105)}")["People"] if p["Type"] == "Actor")
            path = f"/Items/{actor['Id']}/Images/Primary?quality=90"
            src = size(get(path)[2])
            self.assertNotEqual(src[0], src[1], "a portrait, not a square")
            fill = size(get(path + "&fillWidth=120&fillHeight=120")[2])
            self.assertEqual(min(fill), 120, (src, fill))
            fit = size(get(path + "&maxWidth=120&maxHeight=120")[2])
            self.assertEqual(max(fit), 120, (src, fit))

    def test_shelves_series_and_people(self):
        with Served(self.demo) as get:
            resume = self.jget(get, "/UserItems/Resume?Limit=12&MediaTypes=Video")["Items"]
            self.assertEqual(resume[0]["Name"], "Sintel")  # the catalog's hero heads the deck
            self.assertTrue(all(r["UserData"]["PlaybackPositionTicks"] > 0 for r in resume))
            show = mock_jf.gid(201)
            seasons = self.jget(get, f"/Shows/{show}/Seasons")["Items"]
            episodes = self.jget(get, f"/Shows/{show}/Episodes?SeasonId={seasons[0]['Id']}")["Items"]
            self.assertEqual([e["IndexNumber"] for e in episodes], [1, 2, 3])
            self.assertTrue(all(e["SeriesId"] == show and e["ParentBackdropItemId"] == show for e in episodes))
            nxt = self.jget(get, f"/Shows/NextUp?SeriesId={show}")["Items"]
            self.assertEqual([e["Name"] for e in nxt], ["Llamigos"])
            tos = self.jget(get, f"/Items/{mock_jf.gid(105)}")
            actor = next(p for p in tos["People"] if p["Type"] == "Actor")
            self.assertIn("PrimaryImageTag", actor)
            self.assertEqual(get(f"/Items/{actor['Id']}/Images/Primary?maxWidth=200&maxHeight=300")[0], 200)
            films = self.jget(get, f"/Items?PersonIds={actor['Id']}&Recursive=true&IncludeItemTypes=Movie,Series")
            self.assertIn("Tears of Steel", [f["Name"] for f in films["Items"]])

    def test_missing_episodes_show_only_while_the_account_asks(self):
        saved = dict(mock_jf.CONFIG)
        try:
            with Served(self.demo) as get:
                show = mock_jf.gid(201)
                season = self.jget(get, f"/Shows/{show}/Seasons")["Items"][0]["Id"]
                numbers = lambda q="": [(e["IndexNumber"], e.get("LocationType")) for e in
                                        self.jget(get, f"/Shows/{show}/Episodes?SeasonId={season}{q}")["Items"]]
                self.assertEqual(numbers(), [(1, None), (2, None), (3, None)])
                mock_jf.CONFIG["DisplayMissingEpisodes"] = True
                self.assertEqual(numbers(), [(1, None), (2, None), (3, None), (4, "Virtual")])
                self.assertEqual(numbers("&IsMissing=false"), [(1, None), (2, None), (3, None)])
                missing = self.jget(get, f"/Items/{mock_jf.gid(2011004)}")
                self.assertEqual((missing["Type"], missing.get("MediaSources")), ("Episode", None))
        finally:
            mock_jf.CONFIG.clear()
            mock_jf.CONFIG.update(saved)

    def test_what_the_litefin_shots_need(self):
        """The person page's biography, the Skip and Up Next segments, a Next Up episode with no
        resume point, and artwork for the My Media and genre tiles (docs/litefin-shots.md)."""
        with Served(self.demo) as get:
            actor = self.jget(get, f"/Items/{mock_jf.gid(70008)}")
            self.assertEqual(actor["Name"], "Derek de Lint")
            self.assertIn("Tears of Steel (2012)", actor["Overview"])
            self.assertTrue(actor["PremiereDate"].startswith("1950-07-16"))
            episode = mock_jf.gid(2011002)
            segs = self.jget(get, f"/MediaSegments/{episode}")["Items"]
            self.assertEqual([s["Type"] for s in segs], ["Intro", "Outro"])
            self.assertTrue(all(s["StartTicks"] < s["EndTicks"] for s in segs))
            self.assertEqual(self.jget(get, f"/MediaSegments/{mock_jf.gid(102)}")["Items"], [])
            nxt = self.jget(get, "/Shows/NextUp?EnableResumable=false&EnableRewatching=false")["Items"]
            self.assertTrue(nxt and all(e["UserData"]["PlaybackPositionTicks"] == 0 for e in nxt))
            for view in self.jget(get, "/UserViews")["Items"]:
                status, ctype, body = get(f"/Items/{view['Id']}/Images/Primary?maxWidth=388&maxHeight=222"
                                          f"&tag={view['ImageTags']['Primary']}")
                self.assertEqual((status, ctype, body[:2]), (200, "image/jpeg", b"\xff\xd8"), view["Name"])
                genres = self.jget(get, f"/Genres?ParentId={view['Id']}")["Items"]
                self.assertTrue(genres, view["Name"])
                tile = next(g for g in genres if "Primary" in g["ImageTags"])
                self.assertEqual(get(f"/Items/{tile['Id']}/Images/Primary?maxWidth=240")[0], 200)
            nosferatu = self.jget(get, f"/Items/{mock_jf.gid(109)}")
            self.assertNotEqual(nosferatu["OriginalTitle"], nosferatu["Name"])
            spring = self.jget(get, f"/Items/{mock_jf.gid(101)}")
            self.assertEqual(spring["OriginalTitle"], spring["Name"])

    def test_sintel_plays_from_its_file(self):
        with Served(self.demo) as get:
            sintel = mock_jf.gid(102)
            status, _, body = get(f"/Items/{sintel}/PlaybackInfo", data=b"{}")
            src = json.loads(body)["MediaSources"][0]
            self.assertEqual(status, 200)
            self.assertTrue(src["SupportsDirectPlay"])
            self.assertIn("Video", [s["Type"] for s in src["MediaStreams"]])
            status, _, body = get(f"/Videos/{sintel}/stream.{src['Container']}?static=true&MediaSourceId={src['Id']}",
                                  headers={"Range": "bytes=0-99"})
            self.assertEqual((status, len(body)), (206, 100))


class PlayerExtras(unittest.TestCase):
    """player-extras slice: Local Intros' route and the report recorder's lines."""

    def test_no_intros_by_default_and_reports_logged_without_titles(self):
        with Served(None) as get:
            status, _, body = get(f"/Items/{mock_jf.MOVIE_ID}/Intros?userId={mock_jf.USER_ID}")
        self.assertEqual((status, json.loads(body)), (200, {"Items": [], "TotalRecordCount": 0}))
        body = json.dumps({"ItemId": "x", "PositionTicks": 10, "PlaySessionId": "p", "Name": "never logged"}).encode()
        self.assertEqual(mock_jf.report_line("/Sessions/Playing/Stopped", body),
                         "mock_jf: report POST /Sessions/Playing/Stopped ItemId=x PositionTicks=10 PlaySessionId=p")
        self.assertIn("ItemId=-", mock_jf.report_line("/Sessions/Playing", b"not json"))


class ExpectHeader(unittest.TestCase):
    """connection-features slice: `--expect-header` reports names, carried or missing, never values."""

    def test_the_report_names_headers_and_never_a_value(self):
        line = mock_jf.header_report("GET", "/Items", {"CF-Access-Client-Id": "secret-id"},
                                     ["CF-Access-Client-Id", "CF-Access-Client-Secret"])
        self.assertEqual(line, "mock_jf: proxy headers GET /Items carried=CF-Access-Client-Id missing=CF-Access-Client-Secret")
        self.assertNotIn("secret-id", line)
        self.assertIn("carried=- missing=X", mock_jf.header_report("POST", "/x", {}, ["X"]))


if __name__ == "__main__":
    if not HAVE_CACHE:
        print("test_mock_jf: the Demo cases are SKIPPED: no derived demo cache "
              f"({mock_pms.demo_cache_dir()}); `make demo-library` builds it", file=sys.stderr)
    unittest.main()
