#!/usr/bin/env bash
# Render one complete piece and three contrasting excerpts for a listening check.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/toolchain.sh
cargo build --locked --release --example render
render="${CARGO_TARGET_DIR:-target}/release/examples/render"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p output/audio
"$render" 1 1 "$tmp/first.wav"
"$render" 5 2 "$tmp/driftwood.wav"
"$render" 7 3 "$tmp/ember.wav"
"$render" 8 6 "$tmp/sound.wav"

encode=(-codec:a libmp3lame -q:a 1 -metadata "artist=Sonora Originals" -metadata "comment=Samples adapted from Salamander Grand Piano v3 by Alexander Holm, CC BY 3.0 https://creativecommons.org/licenses/by/3.0/")
ffmpeg -nostdin -v error -y -i "$tmp/first.wav" "${encode[@]}" \
    -metadata "title=First Light · Concert Grand" output/audio/first-light.mp3
# Cuts are on bar boundaries. Only the joins have short fades. No mastering.
ffmpeg -nostdin -v error -y -i "$tmp/first.wav" -i "$tmp/driftwood.wav" -i "$tmp/ember.wav" -i "$tmp/sound.wav" \
    -filter_complex '
        [0:a]atrim=end=11.42857,afade=t=out:st=11:d=0.42[a];
        [1:a]atrim=end=8,afade=t=out:st=7.55:d=0.45[b];
        [2:a]atrim=start=24.82759:end=33.10345,asetpts=PTS-STARTPTS,afade=t=in:d=0.003,afade=t=out:st=7.9:d=0.37[c];
        [3:a]atrim=start=32.72727,asetpts=PTS-STARTPTS,afade=t=in:d=0.003[d];
        [a][b][c][d]concat=n=4:v=0:a=1[music]' -map '[music]' "${encode[@]}" \
    -metadata "title=Sonora · Four piano colors" output/audio/sonora-preview.mp3
