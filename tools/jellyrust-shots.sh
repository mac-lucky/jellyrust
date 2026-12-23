#!/usr/bin/env bash
# The screenshots JellyRust publishes: the README's and the Homebrew Channel listing's, one 1920x1080
# JPEG each into docs/screenshots/jellyrust/ (or the directory given). .github/workflows/screenshots.yml
# runs it before every release, with nobody looking, so each shot names the event-log lines that prove
# its screen was reached, and the set is replaced only once every shot has succeeded.
#
#   tools/jellyrust-shots.sh [<out dir>]
#
# Needs `make demo-library` and ffmpeg. Triggers and ratingKeys: docs/litefin-shots.md. The simulator is
# `make screenshots-sim`'s, the product's look: `sim-macos` draws an fps counter in the corner.
# SHOT_TRIES (2) is how often one shot is tried, for a screen a slow machine never let come to rest.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/docs/screenshots/jellyrust}
stage=$(mktemp -d "${TMPDIR:-/tmp}/jellyrust-shots.XXXXXX")
trap 'rm -rf "$stage"' EXIT
export LC_ALL=en_US.UTF-8  # the published screenshots are in English
tdir=${SHOT_TDIR:-rust-modules/target-sim-shots}
make -C "$root" screenshots-sim SHOT_TDIR="$tdir"
export SHOT_SIM="$root/$tdir/debug/nativejelly-sim"

# shot <name> <expected log lines> <trigger...>
shot() {
  local name=$1 expect=$2 try
  shift 2
  for try in $(seq "${SHOT_TRIES:-2}"); do
    echo "jellyrust-shots: $name, try $try"
    if SHOT_STRICT=1 SHOT_EXPECT="$expect" "$root/tools/litefin-shot.sh" "$stage/$name.png" "$@"; then
      # tools/screenshots.py `encode`, whole frame: a 2x display's capture comes down to 1920x1080.
      ffmpeg -v error -y -threads 1 -i "$stage/$name.png" -vf scale=1920:1080:flags=lanczos -frames:v 1 \
        -pix_fmt yuvj420p -q:v 2 -bitexact -map_metadata -1 -f mjpeg "$stage/$name.jpg"
      return 0
    fi
  done
  echo "jellyrust-shots: $name failed; no screenshot was replaced" >&2
  return 1
}

shot home $'hubs: landed\nhome: hero pinned at slot 0' heropin=0
shot detail $'coldopen screen=detail\ndetail: sid=0 rk=105' detail=105
shot player $'coldopen screen=player\nsimvideo: first picture decoded\nautopause: Pause accepted' \
  play=102 simvideo clocksink autopause=at=446020
shot library $'coldopen screen=library\nlibhubs: section 0 landed' library=0
shot settings 'overlay=category' settings=cat-layout  # the root's own right-hand side is empty

mkdir -p "$out"
mv "$stage"/*.jpg "$out/"
echo "jellyrust-shots: 5 screenshots written to $out"
