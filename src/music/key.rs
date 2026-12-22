use serde::{Deserialize, Serialize};

/// The circle of fifths, shared by the practice staff, MusicXML and MIDI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySignature {
    pub fifths: i8,
    pub minor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spelling {
    /// C = 0 through B = 6.
    pub step: usize,
    pub alter: i8,
    pub octave: i32,
}

impl Spelling {
    pub fn letter(self) -> char {
        b"CDEFGAB"[self.step] as char
    }
    pub fn position(self) -> i32 {
        self.octave * 7 + self.step as i32
    }
    pub fn name(self) -> String {
        let accidental = match self.alter {
            -1 => "b",
            1 => "#",
            _ => "",
        };
        format!("{}{accidental}{}", self.letter(), self.octave)
    }
}

impl KeySignature {
    pub fn new(fifths: i8, minor: bool) -> Self {
        Self {
            fifths: fifths.clamp(-7, 7),
            minor,
        }
    }

    pub fn name(self) -> &'static str {
        const MAJOR: [&str; 15] = [
            "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
        ];
        const MINOR: [&str; 15] = [
            "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m",
            "D#m", "A#m",
        ];
        let index = (self.fifths.clamp(-7, 7) + 7) as usize;
        if self.minor {
            MINOR[index]
        } else {
            MAJOR[index]
        }
    }

    pub fn alter(self, step: usize) -> i8 {
        // F C G D A E B, read from the other end for flats.
        let order = [2, 4, 6, 1, 3, 5, 7][step];
        if self.fifths >= order {
            1
        } else if self.fifths <= order - 8 {
            -1
        } else {
            0
        }
    }

    pub fn label(self) -> String {
        let tonic = self.name().trim_end_matches('m');
        if self.minor {
            format!("{tonic} minor")
        } else {
            format!("{tonic} major")
        }
    }

    pub fn spell(self, key: u8) -> Spelling {
        const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        let pitch = i32::from(key);
        let class = pitch % 12;
        let make = |step, alter: i8| Spelling {
            step,
            alter,
            octave: (pitch - i32::from(alter)) / 12 - 1,
        };
        for (step, base) in NATURAL.iter().enumerate() {
            let alter = self.alter(step);
            if (base + i32::from(alter)).rem_euclid(12) == class {
                return make(step, alter);
            }
        }
        if let Some(step) = NATURAL.iter().position(|&p| p == class) {
            return make(step, 0);
        }
        // Spell the raised seventh as a leading tone, even in D and G minor.
        let leading = self.minor && (8 + 7 * i32::from(self.fifths)).rem_euclid(12) == class;
        let flat =
            !leading && (self.fifths < 0 || (self.fifths == 0 && matches!(class, 3 | 8 | 10)));
        let step = NATURAL.partition_point(|&p| p < class);
        if flat {
            make(step, -1)
        } else {
            make(step - 1, 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spelling_preserves_pitch_and_leading_tones() {
        for fifths in -7..=7 {
            for minor in [false, true] {
                let key = KeySignature::new(fifths, minor);
                for n in 21..=108 {
                    let p = key.spell(n);
                    assert_eq!(
                        crate::music::pitch(
                            &p.letter().to_string(),
                            p.octave as i16,
                            p.alter as i16
                        ),
                        Some(n)
                    );
                }
            }
        }
        assert_eq!(KeySignature::new(-2, true).spell(66).name(), "F#4");
        assert_eq!(KeySignature::new(-1, true).spell(61).name(), "C#4");
        assert_eq!(KeySignature::new(-2, false).spell(70).name(), "Bb4");
    }
}
