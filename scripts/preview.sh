#!/usr/bin/env bash
# Render the listening examples, optionally a portable album with all scores.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/toolchain.sh
case "${1:-}" in
    ""|--collection) ;;
    *) echo "Usage: $0 [--collection]" >&2; exit 1 ;;
esac
cargo build --locked --release --example render
build="${CARGO_TARGET_DIR:-target}"
render="$build/release/examples/render"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p output/audio "$tmp/album"
encode=(-codec:a libmp3lame -q:a 2 -metadata "artist=Sonora Originals" -metadata "album=Sonora" \
        -metadata "comment=Samples adapted from Salamander Grand Piano v3 by Alexander Holm, CC BY 3.0 https://creativecommons.org/licenses/by/3.0/")

# In the same stable order as the book and the numbered score files.
presets=(1 2 4 4 2 3 1 5 6 6 6 2 4 6 2 3)
# Fixed gain for the listening edition only. Leave room between the intimate
# pieces and the loudest finales, and preserve each performance's full range.
gain_db=(6 8 9 7 5 3 2.5 2 2 4 6 10 8 8 5 1.5)
for score in src/music/repertoire/*.piano; do
    name=$(basename "$score" .piano)
    id=$((10#${name%%-*}))
    if [[ ${1:-} != --collection && $id != 1 && $id != 9 && $id != 10 && $id != 11 && $id != 16 ]]; then
        continue
    fi
    read -r header < "$score"
    "$render" "$id" "${presets[id-1]}" "$tmp/$id.wav"
    ffmpeg -nostdin -v error -y -i "$tmp/$id.wav" -af "volume=${gain_db[id-1]}dB" "${encode[@]}" \
        -metadata "track=$id/${#presets[@]}" -metadata "title=${header%% |*}" "$tmp/album/$name.mp3"
    case "$id" in
        1|9|10|11) cp "$tmp/album/$name.mp3" "output/audio/${name#*-}.mp3" ;;
    esac
done

# Postcard 1–4, Quiet 9–12, Cinders 15–18, River 63–70. Start each
# excerpt just before the downbeat and let the last notes taper at the cut.
"$render" 11 1 "$tmp/concert.wav"
"$render" 10 2 "$tmp/felt.wav"
ffmpeg -nostdin -v error -y -i "$tmp/concert.wav" -i "$tmp/felt.wav" -i "$tmp/16.wav" -i "$tmp/9.wav" \
    -filter_complex '
        [0:a]atrim=end=12.40976,volume=6dB,afade=t=out:st=11.45:d=0.95[a];
        [1:a]atrim=start=22.03:end=31.71316,asetpts=PTS-STARTPTS,volume=5dB,afade=t=in:d=0.018,afade=t=out:st=8.8:d=0.88[b];
        [2:a]atrim=start=34.605:end=44.1,asetpts=PTS-STARTPTS,afade=t=in:d=0.018,afade=t=out:st=8.85:d=0.64[c];
        [3:a]atrim=start=154.48:end=173.2,asetpts=PTS-STARTPTS,afade=t=in:d=0.018,afade=t=out:st=17.32:d=1.39[d];
        [a][b][c][d]concat=n=4:v=0:a=1[music]' -map '[music]' "${encode[@]}" \
    -metadata "title=Sonora · Four piano colors" output/audio/sonora-preview.mp3

if [[ ${1:-} == --collection ]]; then
    mkdir -p "$build/packages"
    python3 - "$tmp/album" "$build/packages/sonora-collection.zip" <<'PY'
from pathlib import Path
import sys
from zipfile import ZipFile, ZIP_DEFLATED

tracks = sorted(Path(sys.argv[1]).glob("*.mp3"))
with ZipFile(sys.argv[2], "w", compression=ZIP_DEFLATED) as album:
    for track in tracks:
        album.write(track, "Sonora/Recordings/" + track.name)
        for extension in (".mid", ".musicxml"):
            score = Path("scores") / (track.stem + extension)
            album.write(score, "Sonora/Scores/" + score.name)
    album.write("output/pdf/sonora-songbook.pdf", "Sonora/Sonora.pdf")
    for name in ("CREDITS.md", "LICENSE.txt"):
        album.write("assets/sounds/" + name, "Sonora/Credits/" + name)
print(f"{sys.argv[2]}    {len(tracks)} recordings")
PY
fi
