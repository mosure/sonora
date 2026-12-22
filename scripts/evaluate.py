#!/usr/bin/env python3
"""Assess a release sweep using 30 held-out velocity layer 9 recordings.

Run the samples-enabled engine sweep first. An optional directory argument
points to the FLAC cache. Missing FLACs are fetched from the same fixed
revision as the bank. The analysis needs NumPy, ffmpeg and curl.
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import csv

import numpy as np

from make_bank import ffmpeg, source_note

OUTPUT = Path("target/measurements")
RATE = 48000
KEYS = np.arange(21, 109, 3)
EDGES = 27.5 * 2.0 ** (np.arange(-1, 29) / 3)


def read(path):
    pcm = ffmpeg("-i", str(path), "-t", "2", "-ar", str(RATE), "-f", "f32le")
    stereo = np.frombuffer(pcm, dtype="<f4").reshape(-1, 2).astype(float)
    amp = np.max(np.abs(stereo), axis=1)
    # Compare windows relative to each take's own hammer onset.
    return stereo[np.argmax(amp > amp[:RATE//4].max() * 0.04):]


def spectrum(x):
    n = RATE//2
    power = abs(np.fft.rfft(x[:n] * np.hanning(n)[:, None], n=4*RATE, axis=0))**2
    power = power.mean(axis=1)
    freq = np.arange(len(power))/4
    bands = np.sqrt(np.histogram(freq, bins=EDGES, weights=power)[0])
    return bands / np.linalg.norm(bands), freq, power


def feature(x):
    def level(start, end):
        return np.mean(x[round(start*RATE):round(end*RATE)]**2)
    return 10*np.log10(max(level(0.7, 0.9), 1e-20)/level(0, 0.2))


def measure(k):
    ref = read(source_note(int(k), 9))
    render = read(OUTPUT/f"key-{k}.wav")
    a, freq, actual = spectrum(render)
    b, _, expected = spectrum(ref)
    center = 440.0 * 2**((k-69)/12)
    # Compare the dominant reference partial with the same local peak
    # on the synth. The fundamental can be weak in the low bass.
    partials = []
    for h in [1,2,3,4]:
        near = np.abs(freq/(center*h)-1) < 0.065
        def peak(power):
            j = np.flatnonzero(near)[np.argmax(power[near])]
            return freq[j], power[j]
        f0, energy = peak(expected)
        f1, _ = peak(actual)
        partials.append((energy, h, f0, f1))
    _, h, f0, f1 = max(partials)
    return (int(k), float(a @ b), h, f0, f1, 1200*np.log2(f1/f0), feature(ref), feature(render))


def draw_response(grid, m):
    """Produce two measured curves as accessible, dependency-free SVG."""
    accent, green, white = "#ff9966", "#74d9ad", "#f5f4f1"
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1120 380" width="1120" height="380" role="img">',
        '<title>Sonora Concert Grand, stereo at 48 kHz</title>',
        '<desc>RMS rises smoothly with velocity. Upper notes lose more level than bass notes after 0.8 seconds in both recordings and renders.</desc>',
        '<rect width="1120" height="380" rx="16" fill="#171a1f"/>',
        '<g font-family="Inter,DejaVu Sans,sans-serif" font-size="13" fill="#bfc4cd">',
    ]

    def label(x, y, word, anchor="start", style=""):
        parts.append(f'<text x="{x}" y="{y}" text-anchor="{anchor}" {style}>{word}</text>')

    def axes(x, title, units, ticks, names):
        label(x-32, 42, title, style='font-size="20" font-weight="bold" fill="#f5f4f1"')
        label(x-32, 66, units)
        for y in ticks:
            row = 290-192*(y-ticks[0])/(ticks[-1]-ticks[0])
            parts.append(f'<path d="M{x} {row}h458" stroke="#363b43"/>')
            label(x-12, row+4, str(y).replace("-", "−"), "end")
        for i, word in enumerate(names):
            label(x+458*i/(len(names)-1), 313, word, "middle")

    def series(x, values, lo, hi, legend_x, color, name, points=False):
        xy = [(x+458*i/(len(values)-1), 290-192*(v-lo)/(hi-lo)) for i,v in enumerate(values)]
        path = " ".join(f"{a:.1f},{b:.1f}" for a,b in xy)
        parts.append(f'<polyline points="{path}" stroke="{color}" stroke-width="2.1" fill="none" stroke-linejoin="round"/>')
        if points:
            for a,b in xy:
                parts.append(f'<circle cx="{a:.1f}" cy="{b:.1f}" r="3" fill="{color}"/>')
        parts.append(f'<path d="M{legend_x} 348h18" stroke="{color}" stroke-width="3"/>')
        label(legend_x+26, 353, name)

    axes(68, "Touch response", "First 250 ms · stereo RMS in dBFS by MIDI velocity",
         [-65,-55,-45,-35,-25,-15], [1,22,43,64,85,106,127])
    axes(628, "Decay across the keyboard", "Level change at 0.8 s · dB relative to the first 200 ms",
         [-36,-27,-18,-9,0], ["A0", "D3", "G5", "C8"])
    for key,x,color,name in [(21,68,green,"A0"),(60,170,accent,"C4"),(108,272,white,"C8")]:
        series(68, 20*np.log10(grid[key-21,:,2]), -65, -15, x, color, name)
    series(628, m[:,6], -36, 0, 628, green, "Acoustic reference", True)
    series(628, m[:,7], -36, 0, 846, accent, "Sonora", True)
    parts.append("</g></svg>")
    (OUTPUT/"response.svg").write_text("\n".join(parts)+"\n", encoding="utf-8")


def analyze():
    velocity = np.loadtxt(OUTPUT/"velocity.csv", delimiter=",", skiprows=1).reshape(88,127,6)
    delta = np.diff(20*np.log10(velocity[:,:,2]), axis=1)
    with ThreadPoolExecutor(4) as pool:
        data = list(pool.map(measure, KEYS))
    with (OUTPUT/"acoustic.csv").open("w", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(["key","cosine","partial","source_hz","render_hz","error_cents","source_decay_db","render_decay_db"])
        writer.writerows(data)
    m = np.asarray(data)
    print("Key-velocity grid", velocity.shape[:2])
    print(f"Velocity steps    {delta.min():.4f} to {delta.max():.4f} dB, {(delta<=0).sum()} non-increasing")
    print(f"Peak level        {velocity[:,:,3].max():.5f} amplitude")
    print(f"Slowest onset     {velocity[:,:,4].max():.3f} ms")
    print(f"Max sample delta  {velocity[:,:,5].max():.5f}")
    for label,values in [("Band similarity",m[:,1]),("Absolute cents",abs(m[:,5])),
                         ("Decay difference",abs(m[:,6]-m[:,7]))]:
        low,mid,high = np.percentile(values, [0, 50, 100])
        print(f"{label:18}min {low:.4f}, median {mid:.4f}, max {high:.4f}")
    return velocity, m


if __name__ == "__main__":
    grid, measurements = analyze()
    draw_response(grid, measurements)
    with (OUTPUT/"summary.csv").open() as handle:
        for row in csv.DictReader(handle):
            assert int(row["non_increasing"]) == 0, row
            assert 0 < float(row["min_step_db"]) <= float(row["max_step_db"]) < 3.0, row
            assert float(row["peak"]) < 0.98 and float(row["latest_onset_ms"]) < 12, row
    assert np.all(np.diff(grid[:,:,2], axis=1) > 0)
    assert grid[:,:,3].max()<0.98 and grid[:,:,4].max()<10.
