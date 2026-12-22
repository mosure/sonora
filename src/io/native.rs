use super::*;
use crate::{control, music::import};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, traits::*};
use crossbeam_queue::ArrayQueue;
use midir::{MidiInput, MidiInputConnection, MidiInputPort, MidiOutput, MidiOutputConnection};
use piano_engine::{Bank, Engine, Event, PANIC, Patch};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
};

#[derive(Clone)]
struct Bus {
    audio: Arc<ArrayQueue<Event>>,
    midi: Arc<ArrayQueue<(Midi, Instant)>>,
    wave: Arc<ArrayQueue<f32>>,
    overflow: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    first_block: Arc<AtomicUsize>,
    underrun: Arc<AtomicBool>,
}
impl Default for Bus {
    fn default() -> Self {
        Self {
            audio: Arc::new(ArrayQueue::new(2048)),
            midi: Arc::new(ArrayQueue::new(2048)),
            wave: Arc::new(ArrayQueue::new(SCOPE * 4)),
            overflow: Arc::default(),
            failed: Arc::default(),
            first_block: Arc::default(),
            underrun: Arc::default(),
        }
    }
}
impl Bus {
    fn send(&self, e: Event) {
        if self.audio.push(e).is_err() {
            self.overflow.store(true, Ordering::Relaxed);
        }
    }
    fn receive(&self, m: Midi) {
        // Don't wait for a render frame to hear a key or a pedal.
        let received = Instant::now();
        if let Midi::Live(e) = m {
            self.send(e);
        }
        if self.midi.push((m, received)).is_err() {
            self.overflow.store(true, Ordering::Relaxed);
        }
    }
}

struct Surface {
    output: MidiOutputConnection,
    daw: bool,
    previous: Option<[u8; 16]>,
}
impl Surface {
    fn display(&mut self, colors: [u8; 16]) {
        for (i, msg) in control::lights(self.daw, colors).iter().enumerate() {
            if self.previous.is_none_or(|last| last[i] != colors[i]) {
                let _ = self.output.send(msg);
            }
        }
        self.previous = Some(colors);
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        self.display([0; 16]);
        if self.daw {
            let _ = self.output.send(&[0x9f, 12, 0]);
        }
    }
}

pub struct Backend {
    pub devices: Devices,
    bank: Arc<Bank>,
    audio: Option<Stream>,
    outputs: Vec<Device>,
    selected: usize,
    buffer_frames: u32,
    bus: Bus,
    inputs: Vec<MidiInputConnection<()>>,
    surface: Option<Surface>,
    names: Vec<String>,
    source: usize,
    port_changes: mpsc::Receiver<Vec<String>>,
    files: mpsc::Receiver<Input>,
    sender: mpsc::Sender<Input>,
}
fn describe(device: &Device) -> String {
    device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| "Audio device".to_string())
}

fn input_ports(scan: &MidiInput) -> (Vec<MidiInputPort>, Vec<String>) {
    scan.ports()
        .into_iter()
        .filter_map(|port| {
            let name = scan.port_name(&port).ok()?;
            // Some ALSA clients publish their sending port as an input.
            (!name.contains("Sonora DAW") && !name.contains("Sonora surface"))
                .then_some((port, name))
        })
        .unzip()
}

fn auto_sources(names: &[String]) -> Vec<&str> {
    let has_launchkey = names.iter().any(|s| s.to_lowercase().contains("launchkey"));
    let mut sources = names
        .iter()
        .map(String::as_str)
        .filter(|s| {
            let n = s.to_lowercase();
            if has_launchkey {
                n.contains("launchkey")
            } else {
                !n.contains("through") && !n.contains("pipewire") && !n.contains("thru")
            }
        })
        .collect::<Vec<_>>();
    sources.sort_unstable();
    sources
}

fn watch_ports() -> mpsc::Receiver<Vec<String>> {
    let (tx, rx) = mpsc::sync_channel(1);
    // Enumeration can block in an OS MIDI driver. Keep it off both the
    // callback thread and the Bevy update schedule.
    std::thread::spawn(move || {
        let Ok(scan) = MidiInput::new("Sonora device monitor") else {
            return;
        };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            if tx.send(input_ports(&scan).1).is_err() {
                break;
            }
        }
    });
    rx
}

impl Backend {
    pub fn new(patch: Patch, buffer_frames: u32) -> Self {
        let bank =
            Bank::decode(include_bytes!("../../assets/sounds/grand.bank")).unwrap_or_else(|e| {
                eprintln!("Using string model: {e}");
                Bank::model_only()
            });
        let (sender, files) = mpsc::channel();
        let mut backend = Self {
            devices: Devices::default(),
            bank,
            audio: None,
            outputs: vec![],
            selected: 0,
            buffer_frames,
            bus: Bus::default(),
            inputs: vec![],
            surface: None,
            names: vec![],
            source: 0,
            files,
            sender,
            port_changes: watch_ports(),
        };
        backend.refresh(patch);
        backend
    }
    pub fn refresh(&mut self, patch: Patch) {
        let host = cpal::default_host();
        self.outputs = host
            .output_devices()
            .map(|it| it.collect())
            .unwrap_or_default();
        self.selected = 0;
        self.start(host.default_output_device(), patch);
        self.source = 0;
        self.connect();
    }
    pub fn output(&mut self, direction: i8, patch: Patch) {
        let size = self.outputs.len() + 1;
        self.selected =
            (self.selected as isize + direction as isize).rem_euclid(size as isize) as usize;
        let device = if self.selected == 0 {
            cpal::default_host().default_output_device()
        } else {
            Some(self.outputs[self.selected - 1].clone())
        };
        self.start(device, patch);
    }
    pub fn change_buffer(&mut self, frames: u32, patch: Patch) {
        self.buffer_frames = frames;
        self.output(0, patch);
    }
    fn start(&mut self, device: Option<Device>, patch: Patch) {
        self.audio.take();
        self.devices.active = false;
        self.devices.underrun = false;
        self.bus.first_block.store(0, Ordering::Relaxed);
        self.bus.underrun.store(false, Ordering::Relaxed);
        while self.bus.audio.pop().is_some() {}
        self.bus.failed.store(false, Ordering::Relaxed);
        let Some(device) = device else {
            self.devices.output = "No audio output".into();
            self.devices.audio = "Check system audio and refresh".into();
            return;
        };
        self.devices.output = if self.selected == 0 {
            format!("Default · {}", describe(&device))
        } else {
            describe(&device)
        };
        match open(
            &device,
            self.bank.clone(),
            patch,
            self.bus.clone(),
            self.buffer_frames,
        ) {
            Ok((stream, description)) => {
                self.audio = Some(stream);
                self.devices.active = true;
                self.devices.audio = description;
            }
            Err(message) => {
                eprintln!("Audio device {}: {message}", self.devices.output);
                self.devices.audio = format!("Unavailable · {message}");
            }
        }
    }
    pub fn midi(&mut self, direction: i8) {
        self.source = (self.source as isize + direction as isize)
            .rem_euclid(self.names.len() as isize + 2) as usize;
        self.connect();
    }
    pub fn pads(&mut self, colors: [u8; 16]) {
        if let Some(surface) = &mut self.surface
            && surface.previous != Some(colors)
        {
            surface.display(colors);
        }
    }
    fn connect(&mut self) {
        self.surface.take();
        self.inputs.clear();
        while self.bus.midi.pop().is_some() {}
        self.devices.connected = false;
        self.devices.surface = control::Port::Performance;
        self.devices.pad_output = false;
        let Ok(scan) = MidiInput::new("Sonora scan") else {
            self.devices.midi = "MIDI unavailable".into();
            return;
        };
        let (ports, names) = input_ports(&scan);
        self.names = names;
        if self.source > ports.len() + 1 {
            self.source = 0;
        }
        if self.source == ports.len() + 1 {
            self.devices.midi = "MIDI off".into();
            return;
        }
        let sources = auto_sources(&self.names);
        let mut first = None;
        let mut surface_port = control::Port::Performance;
        for (index, (port, name)) in ports.iter().zip(&self.names).enumerate() {
            if self.source == 0 {
                if !sources.contains(&name.as_str()) {
                    continue;
                }
            } else if index + 1 != self.source {
                continue;
            }
            let kind = control::port_kind(name);
            let bus = self.bus.clone();
            if let Ok(input) = MidiInput::new("Sonora piano")
                && let Ok(conn) = input.connect(
                    port,
                    "Sonora",
                    move |_, data, _| {
                        if let Some(m) = control::decode(data, kind) {
                            bus.receive(m);
                        }
                    },
                    (),
                )
            {
                self.inputs.push(conn);
                if kind != control::Port::Performance {
                    surface_port = kind;
                }
                if first.is_none() || kind == control::Port::Performance {
                    first = Some(name.clone());
                }
            }
        }
        self.devices.surface = surface_port;
        if surface_port != control::Port::Performance
            && let Ok(output) = MidiOutput::new("Sonora surface")
        {
            for port in output.ports() {
                if control::port_kind(&output.port_name(&port).unwrap_or_default()) == surface_port
                {
                    if let Ok(mut conn) = output.connect(&port, "Sonora DAW") {
                        if self.devices.surface.daw() {
                            let _ = conn.send(&[0x9f, 12, 127]);
                        }
                        self.surface = Some(Surface {
                            output: conn,
                            daw: self.devices.surface.daw(),
                            previous: None,
                        });
                        self.devices.pad_output = true;
                    }
                    break;
                }
            }
        }
        self.devices.connected = !self.inputs.is_empty();
        self.devices.midi = match first {
            Some(s) if self.source == 0 => format!("Auto · {s}"),
            Some(s) => s,
            None if self.source > 0 => "Connection failed".into(),
            None => "Auto · No MIDI device".into(),
        };
    }
    pub fn send(&self, e: Event) {
        if self.audio.is_some() {
            self.bus.send(e);
        }
    }
    pub fn poll(&mut self, inputs: &mut Vec<Input>, wave: &mut Wave) -> bool {
        // Show the first buffer the driver actually supplied. Some platforms
        // accept a fixed-size request but deliver a different block size.
        let block = self.bus.first_block.swap(0, Ordering::Relaxed);
        if block > 0 && self.devices.active {
            self.devices.audio.push_str(&format!("  ·  {block} frames"));
        }
        if self.devices.active
            && !self.devices.underrun
            && self.bus.underrun.load(Ordering::Relaxed)
        {
            self.devices.underrun = true;
            inputs.push(Input::Notice(
                "Audio underrun. Try a larger buffer in Audio & MIDI.".into(),
            ));
        }
        if self.bus.failed.swap(false, Ordering::Relaxed) {
            self.devices.active = false;
            self.devices.underrun = false;
            self.devices.audio = "Stream lost · Refresh outputs".into();
        }
        while let Some((m, at)) = self.bus.midi.pop() {
            inputs.push(Input::Midi(m, at));
        }
        if let Ok(names) = self.port_changes.try_recv()
            && names != self.names
        {
            if self.source == 0
                && self.devices.connected
                && auto_sources(&self.names) == auto_sources(&names)
            {
                // An unrelated driver appeared. Don't interrupt held keys or
                // leave and re-enter DAW mode while the player is performing.
                self.names = names;
            } else if self.source == 0 {
                // In Auto, a newly attached Launchkey takes precedence. If
                // an old source disappeared it may never send its note-offs.
                if self.devices.connected {
                    inputs.push(Input::Midi(
                        Midi::Action(control::Action::Panic),
                        Instant::now(),
                    ));
                }
                self.connect();
            } else {
                let selected = self.names.get(self.source - 1);
                if let Some(index) = names.iter().position(|n| Some(n) == selected) {
                    self.source = index + 1;
                } else {
                    self.source = names.len() + 1;
                    if selected.is_some() {
                        inputs.push(Input::Midi(
                            Midi::Action(control::Action::Panic),
                            Instant::now(),
                        ));
                        self.inputs.clear();
                        while self.bus.midi.pop().is_some() {}
                        self.surface.take();
                        self.devices.connected = false;
                        self.devices.pad_output = false;
                        self.devices.surface = control::Port::Performance;
                        self.devices.midi = "Disconnected · Choose a MIDI device".into();
                    }
                }
                self.names = names;
            }
        }
        inputs.extend(self.files.try_iter());
        let count = self.bus.wave.len().min(SCOPE * 4);
        if count == 0 {
            return false;
        }
        let n = count.min(SCOPE);
        wave.rotate_left(n);
        for _ in n..count {
            let _ = self.bus.wave.pop();
        }
        for slot in &mut wave[SCOPE - n..] {
            *slot = self.bus.wave.pop().unwrap_or(0.);
        }
        true
    }
    pub fn import(&self) {
        let tx = self.sender.clone();
        std::thread::spawn(move || {
            if let Some(file) = rfd::FileDialog::new()
                .add_filter("Piano scores", &["mid", "midi", "xml", "mxl", "musicxml"])
                .pick_file()
            {
                let result = load_path(file);
                let _ = tx.send(Input::Import(result));
            }
        });
    }
    pub fn songbook(&self) {
        let tx = self.sender.clone();
        std::thread::spawn(move || {
            if let Some(file) = rfd::FileDialog::new()
                .set_file_name("sonora-songbook.pdf")
                .add_filter("PDF", &["pdf"])
                .save_file()
            {
                let book = include_bytes!("../../output/pdf/sonora-songbook.pdf");
                let message = match std::fs::write(file, book) {
                    Ok(()) => "Songbook saved".into(),
                    Err(e) => format!("Could not save the songbook. {e}"),
                };
                let _ = tx.send(Input::Notice(message));
            }
        });
    }
}

pub fn load_path(file: PathBuf) -> Result<Song, String> {
    if std::fs::metadata(&file).map_err(|e| e.to_string())?.len() > import::MAX_BYTES as u64 {
        return Err("Score exceeds 8 MiB".into());
    }
    import::load(
        &file.file_name().unwrap_or_default().to_string_lossy(),
        &std::fs::read(&file).map_err(|e| e.to_string())?,
    )
}

fn open(
    device: &Device,
    bank: Arc<Bank>,
    patch: Patch,
    bus: Bus,
    buffer_frames: u32,
) -> Result<(Stream, String), String> {
    let fmt = device.default_output_config().map_err(|e| e.to_string())?;
    let mut config: StreamConfig = fmt.config();
    let rate = config.sample_rate;
    if !(16000..=384000).contains(&rate) {
        return Err("Unsupported sample rate".into());
    }
    let channels = config.channels;
    let create = |config: &StreamConfig| {
        let mut engine = Engine::new(rate, bank.clone());
        engine.set_patch(patch);
        match fmt.sample_format() {
            SampleFormat::F32 => stream::<f32>(device, config, engine, bus.clone()),
            SampleFormat::F64 => stream::<f64>(device, config, engine, bus.clone()),
            SampleFormat::I16 => stream::<i16>(device, config, engine, bus.clone()),
            SampleFormat::I24 => stream::<cpal::I24>(device, config, engine, bus.clone()),
            SampleFormat::I32 => stream::<i32>(device, config, engine, bus.clone()),
            SampleFormat::U16 => stream::<u16>(device, config, engine, bus.clone()),
            SampleFormat::U32 => stream::<u32>(device, config, engine, bus.clone()),
            _ => Err("Unsupported sample format".into()),
        }
    };
    if buffer_frames > 0 {
        let frames = match fmt.buffer_size() {
            cpal::SupportedBufferSize::Range { min, max } => buffer_frames.clamp(*min, *max),
            cpal::SupportedBufferSize::Unknown => buffer_frames,
        };
        config.buffer_size = cpal::BufferSize::Fixed(frames);
    }
    let stream = create(&config).or_else(|_| {
        config.buffer_size = cpal::BufferSize::Default;
        create(&config)
    })?;
    stream.play().map_err(|e| e.to_string())?;
    let layout = if channels == 1 { "Mono" } else { "Stereo" };
    Ok((stream, format!("CPAL  ·  {rate} Hz  ·  {layout}")))
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    mut synth: Engine,
    bus: Bus,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let mut sub = 0;
    let fail = bus.failed.clone();
    let underrun = bus.underrun.clone();
    let mut first = true;
    device
        .build_output_stream(
            config,
            move |buffer: &mut [T], _| {
                if first && !buffer.is_empty() {
                    bus.first_block
                        .store(buffer.len() / channels, Ordering::Relaxed);
                    first = false;
                }
                if bus.overflow.swap(false, Ordering::Relaxed) {
                    while bus.audio.pop().is_some() {}
                    synth.send(Event::new(PANIC, 0, 0.));
                }
                while let Some(event) = bus.audio.pop() {
                    synth.send(event);
                }
                for frame in buffer.chunks_exact_mut(channels) {
                    let [left, right] = synth.next_frame();
                    let mono = (left + right) * 0.5;
                    if channels == 1 {
                        frame[0] = T::from_sample(mono);
                    } else {
                        frame[0] = T::from_sample(left);
                        frame[1] = T::from_sample(right);
                        for ch in &mut frame[2..] {
                            *ch = T::from_sample(0.);
                        }
                    }
                    if sub == 0 {
                        bus.wave.force_push(mono);
                    }
                    sub = (sub + 1) % 4;
                }
            },
            move |e| {
                if matches!(e, cpal::StreamError::BufferUnderrun) {
                    underrun.store(true, Ordering::Relaxed);
                } else {
                    fail.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

fn store_path() -> Option<PathBuf> {
    let dir = directories::ProjectDirs::from("org", "Sonora", "Sonora")?;
    Some(dir.data_local_dir().join("piano.json"))
}
pub fn read_store() -> Option<String> {
    std::fs::read_to_string(store_path()?).ok()
}
pub fn write_store(value: &str) -> bool {
    let Some(path) = store_path() else {
        return false;
    };
    let temp = path.with_extension("tmp");
    std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&temp, value))
        .and_then(|_| std::fs::rename(temp, path))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_prefers_the_launchkey_pair_across_driver_changes() {
        let mut ports = vec![
            "Other keyboard".to_owned(),
            "MIDI Through".into(),
            "PipeWire".into(),
        ];
        assert_eq!(auto_sources(&ports), ["Other keyboard"]);
        ports.extend([
            "Launchkey 61 MK2".to_owned(),
            "Launchkey 61 MK2 InControl".to_owned(),
        ]);
        let mut changed = ports.clone();
        changed.reverse();
        changed.push("Interface".into());
        assert_eq!(
            auto_sources(&ports),
            ["Launchkey 61 MK2", "Launchkey 61 MK2 InControl"]
        );
        assert_eq!(auto_sources(&ports), auto_sources(&changed));
        changed.remove(1);
        assert_ne!(auto_sources(&ports), auto_sources(&changed));
    }
}
