"""Rebuild the stereo sample bank. Needs Python 3, NumPy, ffmpeg and curl.

Source: Salamander Grand Piano v3 by Alexander Holm (CC BY 3.0).
See assets/sounds/CREDITS.md for the license and processing details.
"""
import concurrent.futures
import pathlib
import struct
import subprocess
import sys
from urllib.parse import quote

import numpy as np

SOURCE = "https://raw.githubusercontent.com/sfzinstruments/SalamanderGrandPiano/3382bf9496bba2486f5ab0de55a264d1dfc38404/Samples/"
OUT = pathlib.Path(__file__).resolve().parents[1] / "assets/sounds/grand.bank"
CACHE = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "target/flac")
RATE = 32000
CACHE.mkdir(exist_ok=True, parents=True)


def ffmpeg(*args, data=None):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-threads", "1", *args, "-"], input=data)


def source_note(note, vel):
    name = f"{['C', 'D#', 'F#', 'A'][note % 12 // 3]}{note // 12 - 1}v{vel}.flac"
    path = CACHE / name
    if not path.exists():
        subprocess.run(["curl", "-fsSL", "--retry", "3", SOURCE + quote(name), "-o", path], check=True)
    return path


def layer(note, vel, prev):
    path = source_note(note, vel)
    secs = np.interp(note, [21, 60, 90, 108], [11, 8, 4, 3])
    raw = ffmpeg("-i", str(path), "-t", str(secs), "-ar", str(RATE), "-f", "f32le")
    x = np.frombuffer(raw, dtype="<f4").reshape(-1, 2).astype(np.float64)
    x -= x.mean(axis=0)
    # Align hammer arrivals. Search a small additional time window to avoid
    # opposite phase during continuous interpolation across velocity layers.
    energy = np.abs(x).max(axis=1)
    start = max(0, int(np.argmax(energy > .055 * energy.max())) - 150)
    corr = 0.
    if prev is not None:
        ref = prev[:9600]
        lo, hi = max(0, start - 130), start + 110
        cand = x[lo:hi+len(ref)]
        dots = sum(np.correlate(cand[:, c], ref[:, c], "valid") for c in range(2))
        start = lo + int(np.argmax(dots))
        corr = dots.max() / np.sqrt(np.sum(ref**2) * np.sum(x[start:start+len(ref)]**2))
    x = x[start:]
    # Equalise mic gains. The engine places the microphones across the
    # keyboard; retain their original phase and transient differences.
    x /= np.sqrt((x[:9600]**2).mean(axis=0))
    gain = min(.1, .90 / abs(x).max())
    x *= gain
    x[:88] *= np.sin(np.linspace(0, np.pi / 2, 88))[:, None] ** 2
    end = min(len(x) // 3, RATE * 2)
    x[-end:] *= np.cos(np.linspace(0, np.pi / 2, end))[:, None] ** 2
    encoded = ffmpeg("-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-",
                     "-c:a", "libvorbis", "-q:a", "5.5", "-fflags", "+bitexact",
                     "-f", "ogg", data=x.astype("<f4").tobytes())
    return x, struct.pack("<ffI", .1 / gain, corr, len(encoded)) + encoded


def pitch(note):
    prev, result = None, bytearray()
    for velocity in (3, 7, 11, 15):
        prev, data = layer(note, velocity, prev)
        result.extend(data)
    return result


if __name__ == "__main__":
    with concurrent.futures.ThreadPoolExecutor(4) as pool, OUT.open("wb") as dest:
        dest.write(b"SGP1")
        for chunk in pool.map(pitch, range(21, 109, 3)):
            dest.write(chunk)
    print(OUT, OUT.stat().st_size, "bytes")
