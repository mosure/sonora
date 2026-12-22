//! Read-only stereo samples. All decompression happens before the audio callback.
use crate::voice::stretch_cents;
#[cfg(feature = "samples")]
use std::io::Cursor;
use std::sync::Arc;

#[derive(Default)]
pub struct Bank {
    pub(crate) samples: Vec<Sample>,
}
pub(crate) struct Sample {
    pub data: Vec<[i16; 2]>,
    pub gain: f32,
    pub corr: f32,
}

// Tuning offsets (cents) of the thirty source groups, A0 to C8. Measured
// from the four recorded layers at each anchor. For the lowest notes,
// estimate from the strong lower partials when the fundamental is weak. C8 balances its
// 90-cent attack peak and the 99.5-cent peak later in the sustain.
const ANCHOR_CENTS: [f32; 30] = [
    -26.5, -25.5, -17.4, -11.6, -8.6, -11.1, -10.9, -5.4, -5.7, -4.1, -1.8, -7.0, 0.7, -1.8, 1.1,
    -2.9, 1.5, 3., 3.3, 4.9, 7.4, 9.2, 10.6, 13.9, 9.7, 20.3, 19.5, 26.6, 38.3, 95.0,
];

#[cfg(feature = "samples")]
pub fn decode_ogg(bytes: &[u8]) -> Result<Vec<[i16; 2]>, String> {
    use lewton::inside_ogg::OggStreamReader;
    let mut ogg = OggStreamReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if ogg.ident_hdr.audio_channels != 2 || ogg.ident_hdr.audio_sample_rate != 32000 {
        return Err("Expected a stereo, 32 kHz bank".into());
    }
    let mut data = Vec::with_capacity(355_000);
    while let Some(packet) = ogg.read_dec_packet_itl().map_err(|e| e.to_string())? {
        data.extend_from_slice(packet.as_chunks::<2>().0);
    }
    data.shrink_to_fit();
    Ok(data)
}

impl Bank {
    pub fn model_only() -> Arc<Self> {
        Arc::new(Self::default())
    }
    pub fn ready(&self) -> bool {
        self.samples.len() == 120
    }

    #[cfg(feature = "samples")]
    pub fn decode(bytes: &[u8]) -> Result<Arc<Self>, String> {
        let mut bytes = bytes.strip_prefix(b"SGP1").ok_or("Unknown sample bank")?;
        let mut samples = Vec::with_capacity(120);
        for _ in 0..120 {
            let (header, rest) = bytes.split_at_checked(12).ok_or("Missing sample header")?;
            let gain = f32::from_le_bytes(header[..4].try_into().unwrap());
            let corr = f32::from_le_bytes(header[4..8].try_into().unwrap());
            let len = u32::from_le_bytes(header[8..].try_into().unwrap()) as usize;
            let (ogg, tail) = rest.split_at_checked(len).ok_or("Truncated sample")?;
            samples.push(Sample {
                data: decode_ogg(ogg)?,
                gain,
                corr,
            });
            bytes = tail;
        }
        Ok(Arc::new(Self { samples }))
    }
}

/// One read head drives two adjacent velocity layers. The correlation term
/// prevents a jump in power when attacks from two recordings add coherently.
#[derive(Default)]
pub(crate) struct Head {
    index: usize,
    gain: [f32; 2],
    pos: f64,
    step: f64,
}

impl Head {
    pub fn new(bank: &Bank, key: u8, v: f32, rate: f32) -> Self {
        if !bank.ready() {
            return Self::default();
        }
        let group = (key as usize - 21 + 1) / 3;
        let layer = (v * 3.).clamp(0., 3.);
        let lo = (layer as usize).min(2);
        let index = group * 4 + lo;
        let (a, b) = (&bank.samples[index], &bank.samples[index + 1]);
        let y = layer - lo as f32;
        let x = 1. - y;
        let norm = (x * x + y * y + 2. * x * y * b.corr.clamp(-0.5, 1.)).sqrt() * 32768.;
        let delta = key as f64 - (21 + group * 3) as f64
            + ((stretch_cents(key) - ANCHOR_CENTS[group]) / 100.) as f64;
        Self {
            index,
            pos: 0.,
            step: 32000. / rate as f64 * (delta / 12.).exp2(),
            gain: [x * a.gain / norm, y * b.gain / norm],
        }
    }

    pub fn read(&mut self, bank: &Bank, bend: f32) -> [f32; 2] {
        if self.step == 0. {
            return [0.; 2];
        }
        let p = self.pos as usize;
        let t = (self.pos - p as f64) as f32;
        self.pos += self.step * bend as f64;
        let mut frame = [0.; 2];
        for (offset, gain) in self.gain.into_iter().enumerate() {
            if let Some(w) = bank.samples[self.index + offset].data.get(p..p + 4) {
                for (i, out) in frame.iter_mut().enumerate() {
                    let (a, b, c, d) = (
                        w[0][i] as f32,
                        w[1][i] as f32,
                        w[2][i] as f32,
                        w[3][i] as f32,
                    );
                    // Four-point Hermite interpolation.
                    *out += gain
                        * (b + 0.5
                            * t
                            * ((c - a)
                                + t * ((2. * a - 5. * b + 4. * c - d)
                                    + t * (3. * (b - c) + d - a))));
                }
            }
        }
        frame
    }
}
