# Evaluating Sonora

The tests below exercise the same Rust engine used by CPAL, the AudioWorklet and the offline renderer. The [listening sample](../output/audio/sonora-preview.mp3) moves through Concert Grand, Felt Upright, Studio Grand and Nocturne. [First Light](../output/audio/first-light.mp3) is a complete performance. All metrics use uncompressed signal data before MP3 encoding.

![Concert Grand response and comparison with recordings at 30 pitches](response.svg)

## Touch, tone and onset

The [velocity sweep](../engine/examples/sweep.rs) renders all 88 notes at all 127 nonzero MIDI velocities, once for each of the eight factory patches. It creates a fresh piano per strike, at 48 kHz stereo, with pedal up. The measurement window covers the first 250 ms from note-on. RMS averages the squared samples across both channels. The step is the change in RMS in decibels between successive velocities on one key. Onset is the first sample on either channel to reach 4% of that strike’s peak amplitude.

**89,408 strikes and 88,704 increasing steps.** Every velocity increase raised RMS. The largest isolated strike reached about 0.547 of full scale. These figures describe the engine. Input scanning, device buffering, the operating system and the playback hardware contribute additional latency.

| Patch | Smallest step | Largest step | Peak amplitude | Latest onset |
| --- | ---: | ---: | ---: | ---: |
| Concert Grand | 0.061 dB | 1.492 dB | 0.533 | 6.46 ms |
| Felt Upright | 0.039 dB | 1.405 dB | 0.374 | 8.98 ms |
| Studio Grand | 0.077 dB | 1.138 dB | 0.547 | 7.23 ms |
| Salon Piano | 0.033 dB | 1.415 dB | 0.404 | 6.69 ms |
| Glass Grand | 0.059 dB | 1.589 dB | 0.437 | 3.58 ms |
| Nocturne | 0.081 dB | 1.260 dB | 0.462 | 8.10 ms |
| Honky Tonk | 0.042 dB | 1.416 dB | 0.351 | 3.15 ms |
| Una Corda | 0.079 dB | 1.743 dB | 0.405 | 6.17 ms |

[Run summary](summary.csv) · [Analysis script](../scripts/evaluate.py)

## Comparison with an acoustic instrument

The bank uses layers 3, 7, 11 and 15 of [Alexander Holm’s Salamander Grand Piano](../assets/sounds/CREDITS.md). Layer 9 was kept out of the bank. The comparison uses its 30 pitches from A0 to C8 and Concert Grand strikes at MIDI velocity 59. Windows begin at each take’s own 4% onset. This is a development check on the same recorded instrument. The results informed tuning and voicing, so a blind test on a different piano would be a stronger test of generalization.

| Measurement | Median | Worst case |
| --- | ---: | ---: |
| Spectral similarity, where 1 is identical band proportions | 0.9899 | 0.9357 |
| Absolute difference in decay | 0.77 dB | 5.12 dB |
| Absolute pitch difference from the reference partial | 2.01 cents | 65.05 cents |

- The spectral comparison applies a Hann window to the first 500 ms, averages power across channels and takes the square root of the power in each third-octave band. The score is the cosine similarity of the resulting vectors. It is insensitive to overall gain and does not measure phase or perceived realism.
- Decay compares mean power at 700–900 ms with mean power in the first 200 ms. The largest mismatch is C8, where the render falls off faster than the recording.
- Pitch uses the strongest of the first four reference partials and compares the peak in the corresponding band of the render. C8 is also the pitch outlier. Its recorded reference peak is 4,433.5 Hz. Sonora deliberately brings the treble onto a continuous stretch curve, reaching 4,270 Hz in this render. In separate checks of the two layers at C8, the recorded layer measured 4,277 Hz and the modal layer 4,266 Hz. A4 is anchored at 440 Hz.

See [per-pitch readings](acoustic.csv). A high similarity score alone cannot establish that an instrument sounds natural. Listen for uneven attacks on repeated soft notes, beats during long unisons, and changes in timbre across registers.

## Damping, discontinuities and stereo

The [signal tests](../engine/tests/signals.rs) check stereo placement and mono fold-down, hammer attack, simulated string beating, sympathetic coupling, pitch bend, expression, body and room responses, key releases, half pedal, sostenuto, repedaling, retriggers, stolen voices and emergency fades. A separate [allocation counter](../engine/tests/realtime.rs) checks that performance events and rendering allocate no heap memory after setup.

- C3’s spectral centroid over 500 ms rose from 183.46 Hz at velocity 23 to 230.41 Hz at 118. At velocity 127, the worst fraction of summed-channel spectral power above 14 kHz across 88 keys was about 0.0031%. High-frequency energy can expose some artifacts. It cannot rule out all audible harshness.
- With the room, body and sympathetic resonances disabled, C4 at velocity 89 measured 0.000009 RMS after release, 0.000282 with half pedal and 0.021880 with full pedal. The measurement window begins about 354 ms after note-off.
- At 32, 44.1, 48 and 96 kHz the stress test strikes all keys at velocity 127 under sustain while changing presets and gain. It requires finite samples below 0.981 amplitude and at most 64 active voices. Other tests examine transitions at the instant of retrigger, panic and voice theft. Adjacent sample differences are also recorded by the sweep. A naturally bright high note can have a large sample difference without a click.
- An offline release-build probe on a Core i9-12900K measured 28.0, 56.2, 114.8 and 175.3 ms per second of stereo audio at 8, 16, 32 and 64 voices respectively. These are single-run throughput figures. Real-time performance and buffer underruns depend on the device and workload.

## Application checks

Linux desktop testing used a private X11 display, software Vulkan, two virtual PulseAudio sinks and ALSA MIDI ports emulating a Launchkey 61 MK2 and InControl. Checks covered live note recognition, sustain, control changes, MIDI Learn, presets, page navigation, pad light messages and clearing them on exit, disconnect and reconnect, preference persistence, output selection, buffer changes and recovery after the device returned. An actual underrun reported by the virtual driver with 128 frames requested activated the on-screen warning. A 14-second stereo monitor capture of a short exercise peaked at 0.257 with RMS 0.0178 left and 0.0166 right. No physical Launchkey, hardware audio interface or external speakers were measured. All three controller generations still need physical verification.

On the Linux release, separate virtual MK2, MK3 and MK4 ports sent C3 and E4 together, then a preset pad, the first knob, the first fader and the master fader. The three score areas matched pixel for pixel after the chord. The saved sound settings matched the transmitted values. The control receivers recorded the expected light updates, clearing on exit, and DAW entry and exit on MK3 and MK4.

The [Chromium smoke test](../tests/web-smoke.cjs) runs the actual Bevy WASM build and Web Audio processor with simulated Web MIDI ports. It checks the waveform for non-silent output, MK2 controls and lights, the MK3 and MK4 fader ranges and DAW mode handshake, persistence, manual device selection, hot-plug behavior, MusicXML import, touch navigation, cancellation and removal of an imported score. Additional browser checks used Chromium Web MIDI with virtual ALSA ports. Other browsers and real mobile hardware remain unverified.

The [computer keyboard test](../tests/web-chords.cjs) sends four keys 2 ms apart and records the sample deadlines passed to the synthesizer inside Chromium’s AudioWorklet. It also exercises startup, overlapping releases, repeated strikes, modifiers, octave changes, sustain and loss of focus. A key delivered after its deadline plays immediately. The test reports any resulting spread in samples. It measures software scheduling and excludes physical keyboard scanning and speaker latency.

The [audio tests](../engine/tests/signals.rs) compare a four-note chord arriving in separate 128-frame blocks with a simultaneous strike at the scheduled frame. The stereo output must match sample for sample at 44.1, 48 and 96 kHz with both the sample bank and the standalone string model.

## Playing the collection

The 16 [original scores](../src/music/repertoire/) contain 729 measures, 6,698 note attacks and 89 named passages. The [notation checks](../src/music/notation.rs) cover both staves of every measure, including rests, ties and chords. The [practice tests](../src/music/practice.rs) play every target with both hands, left alone and right alone. They check that no new strike overlaps a held note on the same key. [Interface tests](../tests/interface.rs) cover the compact keyboard range, key hit regions, controls and automatic page changes as the layout switches between portrait and landscape.

The [exporter](../examples/songbook.rs) compares the checked-in files with fresh exports and reads every MIDI and MusicXML score back through the importer. It checks notes, durations, velocities, hands, title, tempo, meter and key, then separately checks the MIDI tempo track, markers and pedal changes in both hand tracks. The 16 XML files also passed the [MusicXML 4.0 schema](https://github.com/w3c/musicxml/tree/v4.0/schema) check. The [print edition](../output/pdf/sonora-songbook.pdf) has 43 pages, 16 linked titles and a return link on each score page.

During playback the engine schedules notes and damper changes up to 2.5 seconds in advance relative to one audio frame. Tempo changes replace future events. [Engine tests](../engine/tests/signals.rs) compare batches delivered across different audio blocks with a single batch at 44.1, 48 and 96 kHz. Both must render identical stereo samples. They also move a tempo edit one block before, exactly on and one block after a chord, checking for missed or repeated strikes. The practice tests compare every scheduled event with the offline performance under irregular UI frame times and again with the metronome enabled. After a stall longer than the queue the player resumes from the current chord.

The [library browser test](../tests/web-library.cjs) deliberately blocks the main thread for one second while the actual AudioWorklet records the opening of *Where the River Turns*. It checks the fundamental of each treble entry before and after its scheduled onset. It also switches auditions, recovers the practice position, verifies the PDF download, jumps to bar 63 on a phone layout and taps all five notes of the chord. The simulated Linux Launchkey MK2 input also played that chord with CC64. The native practice view accepted all five pitches and advanced to C♯3.

The complete recording archive contains 16 stereo MP3s at 48 kHz. With the release renderer and FFmpeg, decoding all tracks produced 33:27 of audio including three seconds of decay per piece. The [listening edition](../scripts/preview.sh) uses one fixed gain per track to keep the dynamics within each performance intact. FFmpeg's `ebur128=peak=true` measured integrated loudness from −24.4 to −21.0 LUFS across the finished tracks, with a maximum true peak of −3.4 dBTP. The [sampler](../output/audio/sonora-preview.mp3) contains *Postcard from June* on Concert Grand, *The Quiet Between* on Felt Upright, *Cinders* on Studio Grand and *Where the River Turns* on Nocturne.

## Reproduce

Run from the repository root. The first group works with the included recordings and needs no separate sound downloads.

```sh
cargo test --locked --workspace --all-targets
cargo test --locked -p piano-engine --no-default-features
cargo test --locked -p piano-engine --features samples --test signals -- --nocapture
cargo run --locked --release -p piano-engine --features samples --example probe -- target/phrase.wav
cargo run --locked --release -p piano-engine --features samples --example sweep -- --all
```

The sweep writes CSVs and short reference renders under `target/measurements/`. Omit `--all` to restrict it to Concert Grand. For the independent recording files, install Python 3, NumPy, FFmpeg and curl. Run `python3 scripts/evaluate.py`. It downloads the 30 comparison FLACs from a fixed revision into `target/flac/`. Pass an existing FLAC cache directory as the first argument to work offline. The script writes `acoustic.csv` and `response.svg` next to the sweep and checks the velocity, headroom and onset bounds.

For the browser, follow the [build instructions](../README.md#browser), leave the local server running and use Node.js with Playwright and Chromium in a second terminal.

```sh
node tests/web-smoke.cjs http://localhost:8080/
node tests/web-chords.cjs http://localhost:8080/
node tests/web-library.cjs http://localhost:8080/
```

Set `CHROMIUM_PATH` to use an existing Chromium binary. Each test creates an isolated browser profile and sends no messages to a physical controller.
