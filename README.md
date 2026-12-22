# Sonora

A Bevy piano for desktop and the browser. Play with a Novation Launchkey 61, another MIDI keyboard, a computer keyboard, or the on-screen keys. The score follows your playing, and the Studio lets you shape the instrument while you play.

[Play Sonora in your browser](https://mosure.github.io/sonora/)

![Sonora recognizing the five-note chord at bar 63 of Where the River Turns from a virtual Launchkey 61](docs/sonora.png)

[50-second sampler](output/audio/sonora-preview.mp3) · [Hear First Light](output/audio/first-light.mp3) · [Printable songbook](output/pdf/sonora-songbook.pdf) · [MIDI and MusicXML](scores/) · [Audio evaluation](docs/validation.md)

Full performances on the Nocturne preset · [Where the River Turns](output/audio/where-the-river-turns.mp3) · [The Quiet Between](output/audio/the-quiet-between.mp3) · [Postcard from June](output/audio/postcard-from-june.mp3)

## Play a first phrase

Run `./scripts/run.sh` on Linux or macOS, or `cargo run --release --locked --bin piano` with a working Rust toolchain. The recordings, fonts and instrument portraits are embedded. The first build compiles Bevy. Subsequent starts decode the piano bank before opening the window.

1. Connect the Launchkey. On an MK2, keep **InControl off** for Basic Mapping. The MIDI badge lights up when an input connects. Open the gear to choose an output and input.
2. **First Light** starts on C3 and E4. Play both keys, or press **Z** and **D** on a US keyboard. The next melody notes are **G4**, **A4**, then **G4**. Press **G**, **H**, **G**. You can also click the highlighted keys.
3. **Enter** plays or pauses a demonstration. Use **Home** to start over. Try **Library → Paper Boats** for a gentle start with just the right hand. **Studio** lets you play without scoring on desktop.
4. **F1** opens the controls guide. **Esc** closes a dialog, cancels MIDI Learn, or fades all sound and clears sustained keys.

Tested with Rust 1.98, Bevy 0.20.1 and the locked dependencies. Linux builds need a C toolchain, pkg-config and development headers for ALSA, Wayland, X11 and xkbcommon. See [Bevy’s Linux setup](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md). Use the release build for playing. The small launch scripts also handle systems where a broken Cargo wrapper hides an existing stable rustup toolchain.

### Audio buffers on desktop

In **Audio & MIDI**, choose an output, then use **Buffer** to request 64, 128, 256, 512 or 1,024 frames, or **Auto** for the driver default. Start at 256. A smaller buffer can reduce latency. If you hear gaps or see an underrun warning, try 512 or 1,024. The number next to the sample rate shows the first block the driver delivered. Drivers may adjust the request or vary the block size. Sonora falls back to the driver default if it rejects a fixed size.

Changing the output or buffer stops ringing notes and restarts the stream. The buffer preference survives restarts. The device starts on the system default each time.

## Browser

To run the web app locally, install the WASM target and matching toolchain, then build and serve the site.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
./scripts/web.sh
./scripts/serve.sh
```

Open [localhost:8080](http://localhost:8080/). The serve script uses the existing `dist/` directory if present. Run `scripts/web.sh` again after source changes. The local Python 3 server compresses the WASM and generated JavaScript on demand. To host elsewhere, serve all of `dist/` over HTTPS with the `application/wasm` MIME type for WASM files and enable HTTP compression.

Click or touch the app once to enable audio. Open the MIDI badge or gear, then select **Connect MIDI** and allow access. Sonora requests standard MIDI without SysEx. [Web MIDI requires a secure context and browser support](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/requestMIDIAccess). WebGL 2 and AudioWorklet are required. Chromium was tested. The on-screen piano and computer keys work without MIDI permission. Browser output selection uses [AudioContext.setSinkId](https://developer.mozilla.org/en-US/docs/Web/API/AudioContext/setSinkId) when available. If the browser exposes only its default device, change the system output.

## Launchkey 61

The default follows the [MK2 programming reference](https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/novation/downloads/10535/launchkey-mk2-programmers-reference-guide.pdf) and [MK2 user guide](https://fael-downloads-prod.focusrite.com/customer/prod/s3fs-public/novation/downloads/10577/launchkey-mk2-ug-en_0.pdf). **Auto** prioritizes Launchkey ports, including a separate InControl interface when the driver identifies it. The MK2 stays in Basic Mapping. Keep its piano keys on a channel other than 10. Notes 36–51 on channel 10 are reserved for pads.

| MK2 surface | Default assignment, left to right |
| --- | --- |
| Knobs 1–8, CC 21–28 | Reverb, resonance, tone, sensitivity, dynamic range, inharmonicity, detune, hammer hardness |
| Faders 1–8, CC 41–48 | Soundboard, board size, decay, damping, string choir, escapement, stereo width, model blend |
| Master, CC 7 | Volume |
| Fader buttons 1–8, CC 51–58 | Select a piano preset |
| Button 9, CC 59 | Silence all |
| Upper pads | Select Concert Grand, Felt Upright, Studio Grand, Salon Piano, Glass Grand, Nocturne, Honky Tonk or Una Corda |
| Lower pads | Restart, listen, metronome, tap tempo, previous page, next page, hands, silence all |
| Track left / right | Previous / next score |
| Round pads | Raise / lower tempo |
| Rewind / fast-forward | Previous / next page |
| Stop / play / loop / record | Restart, listen, loop, metronome |
| Pitch wheel | Bend up to two semitones either way |
| CC 64 / 66 / 67 / 11 | Sustain with partial travel, sostenuto, soft pedal, expression |

**MIDI Learn** works with other controllers. In Studio, click the CC number on a control and move a knob or fader. Assigning a CC already in use swaps the assignments. A learned CC takes priority over a transport shortcut. Pedal, expression and all-notes-off messages keep their dedicated roles. **Restore MIDI map** restores the defaults. Drag dials vertically, use the scroll wheel or double-click to return a dial to the current preset. The master volume survives preset changes.

If a matching control output is available, pad lights show the active preset, playback, metronome downbeat, page availability and hand mode. Toggle **Pad lights** in Audio & MIDI. Sonora clears the lights on a normal exit. On native systems, Auto checks for changes roughly every 1.5 seconds. Use **Refresh devices** to rescan outputs and return to the system default and Auto.

The [MK3](https://fael-downloads-prod.focusrite.com/customer/prod/downloads/launchkey_mk3_programmer_s_reference_guide_v1_en.pdf) and [MK4](https://fael-downloads-prod.focusrite.com/customer/prod/downloads/launchkey_mk4_programmer_s_reference_guide_v2_en.pdf) profiles use Auto to pair performance and recognized DAW ports. Sonora enters DAW mode on the DAW output and leaves it on normal exit. Both generations use absolute knobs CC 21–28 and fader buttons CC 37–45 on channel 16. Faders use **CC 53–61 on MK3** and **CC 5–13 on MK4**. Use the Session or DAW pad layout. On MK4, select Mixer, Plugin or Sends for absolute encoders. Sonora ignores relative Transport turns. Each generation has its own MIDI Learn assignments. Choose only the performance input if a separate DAW is controlling that interface. Port naming differs by driver. The profiles were exercised with virtual ports and simulated messages. Physical keyboards still need hands-on verification.

## Practice

| Control | Behavior |
| --- | --- |
| Wait for notes | Orange marks the next target. Play chord tones together or one at a time. Each pitch counts once. An extra note stays visible alongside the expected notes and does not advance the target. |
| In time | Turn off **Wait for notes**. The first matching strike starts the clock. The feedback line shows the timing offset. Each MIDI strike is timed separately, even if several arrive within one display frame. Missed notes advance automatically. |
| Hands | Cycle both, right and left. The unused part fades. Playback starts at the first bar containing the selected hand. |
| Score | Select a note to jump there. Pages turn with the playhead or your next target. Arrows move by page. The repeat button loops the piece. |
| Feedback | Correct notes turn green, corrected groups turn amber and misses turn red. Accuracy is accepted strikes divided by accepted strikes, extra or early strikes, and omitted pitches. It scores pitch attacks, not note lengths or fingering. |
| Tempo | Adjust from 30 to 240 BPM with the plus and minus controls or Up and Down. Tap the BPM number twice to set a pulse. In 6/8, 9/8 and 12/8, tap a dotted quarter. BPM is always measured in quarters per minute. Listening follows the written tempo changes. Timed grading and metronome playback use a steady pulse. The metronome button or `\` toggles the click. The gear offers level and downbeat accent. |
| Piano | Choose 61 or 88 keys on a wide screen. The compact touch layout covers four octaves and extends the top end when an original reaches higher. Tap lower on a key for a firmer strike. Drag across keys for a glissando. |
| Waveform | An idle preview shows a modeled arpeggio. **Live** shows the most recent downmixed audio output, scaled to fit. The output itself remains stereo on a stereo device. |

Computer keys follow the physical US layout. **A S D F G H J K L ; '** play white keys C4–F5. **W E T Y U O P** play the intervening black keys. **Z X C V B N M** play C3–B3, and **1–7** play C2–B2. Hold **Shift** for a stronger strike or **Space** for sustain. The bracket keys shift the computer octave. The lower row also extends through comma, period and slash.

Try **A + D + G** for a C major chord. In the browser, computer keys go straight to the audio processor. It schedules the first strike 12 ms ahead so nearby notes can start on the same sample. The window stays anchored to the first key. Repeated pitches start a new group, and practice scoring uses the original key times. MIDI, playback and on-screen keys bypass this delay.

## Music

**Library** opens with three longer works. Press the round play button to listen with the current piano while keeping your practice position. Press it again to stop. **Enter** or the Launchkey Play control previews the selected piece if visible, or the first piece on the page. Choose a title to study the score. **Songbook PDF** saves the complete print edition, with a linked index and a playing suggestion for each piece.

In **Practice**, select the orange phrase under the title. Choose a passage name to practice from that bar, or its play button to hear it in context. Try these entrances on the Nocturne preset.

- **Where the River Turns** opens with a broken figure in F♯ minor. At bar 19 the left hand takes the tune. Compare the silence at *Suspend the pulse* (45) with the octave return at *Full voice* (63).
- **The Quiet Between** opens with G and D in the bass. The voice enters alone above them. Listen to the falling second and rising fifth at *Let it flow* (9), then hear the same gesture after the bass disappears at *As an echo* (65).
- **Postcard from June** hangs the last eighth of its opening phrase over the bar line. Try *The left hand sings* (36) on its own, then listen for the change from B to B♭ at *Still* (58–59).

The sixteen Sonora originals span 729 measures. The numbers below match the [print edition](output/pdf/sonora-songbook.pdf), exported files and offline renderer. Timing in the library includes the written breathing room at the marked tempo.

| No. | Piece | Level | Key | Time | Length | Focus |
| --- | --- | --- | --- | --- | --- | --- |
| 01 | First Light | Easy | C | 4/4 | 1:51 | A descending bass and a melody tied across the bar |
| 02 | Paper Boats | Beginner | C | 4/4 | 1:25 | A right-hand song that becomes a duet |
| 03 | A Small Orbit | Beginner | G | 3/4 | 1:07 | A round with staggered entrances |
| 04 | The Old Pier | Easy | D minor | 3/4 | 1:19 | A waltz that slips into D major |
| 05 | Driftwood | Intermediate | A minor | 6/8 | 1:40 | Changing harmony over an open fifth |
| 06 | Night Train | Intermediate | D minor | 7/8 | 1:34 | Two, two, three with a gradually thinning pulse |
| 07 | An Ember Rises | Advanced | C minor | 4/4 | 2:10 | Variations above a six-note chromatic descent |
| 08 | Beyond the Sound | Advanced | E | 3/4 | 1:39 | Cascades passed between hands |
| 09 | Where the River Turns | Advanced | F♯ minor | 12/8 | 3:26 | Two against three and a melody in octaves |
| 10 | The Quiet Between | Intermediate | G minor | 6/8 | 3:23 | Suspensions, pedal changes and a bare reprise |
| 11 | Postcard from June | Intermediate | D | 4/4 | 3:24 | Anticipations and an answering bass tune |
| 12 | Winter Window | Beginner | E minor | 3/4 | 1:31 | Long notes and short answers |
| 13 | Barefoot | Easy | F | 5/4 | 1:32 | A dance that reverses its grouping from 3+2 to 2+3 |
| 14 | A Letter Unsent | Easy | A♭ | 4/4 | 2:35 | A low cantilena with high bell notes |
| 15 | Half a Moon | Intermediate | A minor | 9/8 | 1:45 | Accented melody notes within a rippling figure |
| 16 | Cinders | Advanced | B minor | 4/4 | 2:15 | Sixteenths over a 3+3+2 bass and a B major close |

The brackets under the bass staff show where to sustain and refresh the pedal. On playback Sonora catches each harmony just after the attack and clears the pedal before a change. When you play, use your own sustain pedal or the space bar. A tie continues a held note across the bar or page without asking you to strike it again.

Use **Library → Import score** or drop a local `.mid`, `.midi`, `.musicxml`, `.xml` or `.mxl` file on the app. The **My scores** filter collects imports. The × next to an import removes the library copy after confirmation. Original files stay on disk.

Imports use a single tempo and meter, a range of A0–C8, and a maximum of 8 MiB per file or unpacked MusicXML score and 60,000 notes. Metrical MIDI is quantized to sixteenths, omits channel 10 and skips leading empty bars. Named left/right tracks preserve their hands. Other MIDI uses a middle-C split. Partwise UTF-8 MusicXML supports staff numbers, voices, backups, rests, chords and ties. The app renders a practice timeline. Complex ornaments, repeats, changing meter, enharmonic spelling and full polyphonic engraving can differ from the source. Use the [songbook](output/pdf/sonora-songbook.pdf) for print.

The selected instrument, parameter values, last score, imported notes, CC assignments, pad lighting, click settings and keyboard range are saved locally. Native storage uses the platform’s Sonora local data directory, typically `~/.local/share/sonora/piano.json` on Linux. The browser uses `localStorage` under `sonora.v1`. A storage warning means the current session still works but changes may be lost on close. Keep your source files. Sonora has no upload service.

## Sound and implementation

- [The piano engine](engine/src/lib.rs) combines four velocity layers at 30 recorded pitches with up to 32 modal partials per voice. It shares 64 voices across live and demonstration playback. Two-stage decay, partial stretching, string beating, sympathetic resonance, a resonant soundboard and a stereo feedback-delay room give the sound its shape.
- Bass sits to the player’s left and treble to the right. Stereo width at zero folds to mono. Tone, hammer, sensitivity, dynamic range, escapement, string count, detune, inharmonicity and model blend affect new strikes. Soundboard, width, room and master controls can affect ringing notes. Model blend at 100% uses the synthesized strings alone. The presets are variations of the shared instrument, with one recorded grand as their acoustic source.
- [Native audio](src/io/native.rs) uses CPAL, MIDI via midir and bounded queues. Incoming keys and pedals reach the audio engine independently of Bevy drawing. [Browser audio](web/worklet.js) runs the same Rust engine in a dedicated AudioWorklet. A worker decodes the samples. The model can play alone if decoding fails.
- [Bevy UI](src/main.rs) uses Bevy nodes, images, button widgets and picking. Cached font outlines and tiny-skia draw the score, keys, dials and trace on independent surfaces. The live scope can update without redrawing the instrument or the score.

### Rebuild and verify

Use `./scripts/package.sh` to build both editions and write archives under `target/packages/`. This needs Python 3, the desktop toolchain and the browser prerequisites above. A desktop archive includes the executable, original scores, printable songbook, controller guide and notices. The web archive includes the same music plus the static site in `dist/` and a local server. After extracting the web archive, run `python3 scripts/serve.py` from the `sonora-web` folder.

```sh
cargo test --locked --workspace --all-targets
cargo test --locked -p piano-engine --no-default-features
cargo run --locked --release --example render -- 1 1 first-light.wav
cargo run --locked --example songbook
```

The renderer accepts a library number or local score path, a preset number and an output WAV path. Both indices start at 1. Run `scripts/preview.sh` to rebuild the listening examples with FFmpeg. Add `--collection` to build `target/packages/sonora-collection.zip` with all 16 stereo recordings, the book, individual MIDI and MusicXML scores, and credits. To re-engrave the printable collection, run `python3 scripts/songbook.py` after the songbook export. It uses Verovio, Inkscape, ReportLab and pypdf. [Validation notes](docs/validation.md) cover the browser test, the complete velocity sweep and the acoustic comparison.

### GitHub Pages

The [Pages workflow](.github/workflows/pages.yml) runs on pushes to `main` and can be run manually from [Actions](https://github.com/mosure/sonora/actions/workflows/pages.yml). It builds both WASM modules with `scripts/web.sh`, adds dependency notices, checks the files and publishes `dist/`. For a fork, select **GitHub Actions** in **Settings → Pages → Build and deployment**. If you update `wasm-bindgen`, update the workflow's CLI version and release checksum together.

### Credits

The included sample bank and listening examples use recordings from [Salamander Grand Piano v3](https://archive.org/details/SalamanderGrandPianoV3) by Alexander Holm under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). See [source, modifications and license](assets/sounds/CREDITS.md). The fonts [Bravura](assets/fonts/Bravura-OFL.txt), [Inter](assets/fonts/Inter-OFL.txt) and [Lora](assets/fonts/Lora-OFL.txt) use the SIL Open Font License. The [instrument portraits](assets/art/README.md) were generated for this app.
