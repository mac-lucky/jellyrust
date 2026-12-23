"""tools/litefin-shot.sh with nobody watching: SHOT_STRICT and SHOT_EXPECT must turn a wrong screen
into a failure, because screenshots.yml publishes whatever the script calls a success.

No simulator and no demo library: SHOT_SIM and a `python3` on PATH are stand-ins that play their side
of the script's contract (the event log, the remote FIFO, the frame) with a log each case chooses.
"""
import os
import pathlib
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent

# The remote is opened before the log exists, so the script's `shot` always has a reader.
FAKE_SIM = r"""#!/bin/sh
sim=$NJ_RUNTIME_DIR
mkfifo "$sim/nativejelly-remote"
exec 3<> "$sim/nativejelly-remote"
printf '%s\nloop=1 fps=0 idle\n' "$FAKE_LOG" > "$sim/nativejelly-events.log"
read -r _ <&3
echo frame > "$sim/frame-1.png"
echo 'shot: wrote 1920x1080' >> "$sim/nativejelly-events.log"
"""
FAKE_PYTHON = """#!/bin/sh
echo 'mock_jf: serving on http://127.0.0.1:9'
exec sleep 60
"""


class UnwatchedRun(unittest.TestCase):
    def run_shot(self, log, **knobs):
        """`(exit status, whether a PNG was left, stderr)` of one run whose simulator logs `log`."""
        with tempfile.TemporaryDirectory() as d:
            tmp = pathlib.Path(d)
            (tmp / "bin").mkdir()
            for name, text in (("sim", FAKE_SIM), ("python3", FAKE_PYTHON)):
                (tmp / "bin" / name).write_text(text)
                (tmp / "bin" / name).chmod(0o755)
            env = {k: v for k, v in os.environ.items() if not k.startswith("SHOT_") and k != "KEEP"}
            env.update(PATH=f"{tmp / 'bin'}:{env['PATH']}", TMPDIR=d, FAKE_LOG=log, SHOT_SIM=str(tmp / "bin" / "sim"),
                       SHOT_QUIET_S="0", SHOT_AFTER_S="0", SHOT_TIMEOUT_S="20", **knobs)
            png = tmp / "out.png"
            r = subprocess.run(["bash", str(ROOT / "tools" / "litefin-shot.sh"), str(png), "library=0"],
                               env=env, capture_output=True, text=True, timeout=60)
            return r.returncode, png.exists(), r.stderr

    def test_the_screen_asked_for_passes(self):
        code, png, err = self.run_shot("coldopen screen=library ms=3", SHOT_STRICT="1",
                                       SHOT_EXPECT="coldopen screen=library\nshot: wrote")
        self.assertEqual((code, png), (0, True), err)

    def test_a_missing_expected_line_fails_and_leaves_no_png(self):
        code, png, err = self.run_shot("coldopen screen=home ms=3", SHOT_EXPECT="coldopen screen=library")
        self.assertEqual((code, png), (1, False), err)
        self.assertIn("not in the event log: coldopen screen=library", err)

    def test_a_refused_trigger_fails_only_a_strict_run(self):
        for line in ("BADTRIGGER library=x: not a library number", "libgrid: gave up; focus never reached 0,2"):
            with self.subTest(line=line):
                self.assertEqual(self.run_shot(line, SHOT_STRICT="1")[:2], (1, False))
                self.assertEqual(self.run_shot(line)[:2], (0, True))

    def test_an_image_the_server_lacks_is_not_a_refusal(self):
        # What the app logs for a film without a logo, on every demo run.
        line = "posters: art fetch FAILED on server 0 - no usable response - refused/timed-out connect"
        code, png, err = self.run_shot(line, SHOT_STRICT="1")
        self.assertEqual((code, png), (0, True), err)


if __name__ == "__main__":
    unittest.main()
