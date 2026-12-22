//! Engraving is a view of the performance. A held key may need several
//! printed heads, but there is still only one strike to play and grade.
use super::{E, Note, Q, S, Song};

#[derive(Debug)]
pub struct Group<'a> {
    pub notes: Vec<&'a Note>, // empty for a rest
    pub start: u32,
    pub len: u32,
    /// Number of beams connecting this stem to each neighbour.
    pub left: u8,
    pub right: u8,
}

impl Group<'_> {
    pub fn flags(&self) -> u8 {
        if self.notes.is_empty() || self.len >= Q {
            0
        } else if self.len >= E {
            1
        } else {
            2
        }
    }

    pub fn dotted(&self) -> bool {
        [3 * S, 3 * E, 3 * Q, 6 * Q].contains(&self.len)
    }
}

impl Song {
    fn beam_beat(&self, t: u32) -> u32 {
        match self.meter {
            [7, 8] => (t / Q).min(2), // 2 + 2 + 3
            _ => t / self.pulse(),
        }
    }

    /// The originals use one voice per hand. Imported polyphonic performances
    /// keep their attack columns, with one common stem per chord.
    pub fn staff<'a>(&'a self, bar: u32, bass: bool) -> Vec<Group<'a>> {
        let start = self.bar() * bar;
        let end = start + self.bar();
        let mut hand = vec![];
        if bar > 0 && !self.edition.measures.is_empty() {
            hand.extend(
                self.at_bar(bar - 1)
                    .iter()
                    .filter(|n| n.bass == bass && n.start + n.len > start),
            );
        }
        hand.extend(self.at_bar(bar).iter().filter(|n| n.bass == bass));
        let mut groups = Vec::new();
        let mut cursor = start;
        let mut emit = |at: u32, until: u32, notes: &[&'a Note]| {
            let mut t = at;
            while t < until {
                let mut len = until - t;
                if !self.edition.measures.is_empty() && !(notes.is_empty() && len == self.bar()) {
                    // In compound time show four eighths as 3+1 or 1+3,
                    // and a whole 9/8 bar as a dotted half tied to a beat.
                    if matches!(self.meter, [6 | 9 | 12, 8]) && len == 4 * E {
                        len = 3 * E - (t - start) % (3 * E);
                    } else if len == 9 * E {
                        len = 6 * E;
                    }
                }
                groups.push(Group {
                    notes: notes.to_vec(),
                    start: t,
                    len,
                    left: 0,
                    right: 0,
                });
                t += len;
            }
        };
        let mut chords = hand.chunk_by(|a, b| a.start == b.start).peekable();
        while let Some(chord) = chords.next() {
            let n = chord[0];
            let t = n.start.max(start);
            emit(cursor, t, &[]);
            let next = chords.peek().map_or(end, |c| c[0].start);
            cursor = (n.start + n.len).min(next);
            emit(t, cursor, chord);
        }
        emit(cursor, end, &[]);
        for i in 1..groups.len() {
            let a = &groups[i - 1];
            let b = &groups[i];
            if self.beam_beat(a.start - start) == self.beam_beat(b.start - start) {
                let beams = a.flags().min(b.flags());
                groups[i - 1].right = beams;
                groups[i].left = beams;
            }
        }
        groups
    }

    /// Mark sustained changes of dynamic and the start of each phrase.
    pub fn dynamic(&self, bar: u32) -> Option<&'static str> {
        let measures = &self.edition.measures;
        let i = bar as usize;
        let m = measures.get(i)?;
        let mark = |v| match v {
            0..=34 => "ppp",
            35..=45 => "pp",
            46..=57 => "p",
            58..=69 => "mp",
            70..=80 => "mf",
            81..=92 => "f",
            _ => "ff",
        };
        let level = mark(m.dynamic);
        if i == 0 || !m.words.is_empty() {
            return Some(level);
        }
        // An isolated accent does not reset the marked dynamic.
        let sustained = |j: usize| {
            j == 0
                || !measures[j].words.is_empty()
                || measures
                    .get(j + 1)
                    .is_none_or(|next| mark(next.dynamic) == mark(measures[j].dynamic))
        };
        let prev = (0..i).rev().find(|&j| sustained(j))?;
        (sustained(i) && level != mark(measures[prev].dynamic)).then_some(level)
    }
}

#[cfg(test)]
mod tests {
    use crate::music::originals;

    #[test]
    fn both_staves_cover_every_bar_exactly_once() {
        for song in originals() {
            let mut strikes = 0;
            for bar in 0..song.bars() {
                for bass in [false, true] {
                    let groups = song.staff(bar, bass);
                    let mut cursor = bar * song.bar();
                    let mut beam = 0;
                    for g in &groups {
                        assert_eq!(g.start, cursor);
                        assert!(g.len > 0);
                        assert_eq!(g.left, beam);
                        beam = g.right;
                        assert!(g.notes.len() <= 5);
                        if let [first, .., last] = &g.notes[..] {
                            assert!(last.key - first.key <= 12);
                        }
                        for n in &g.notes {
                            strikes += usize::from(n.start == g.start);
                            assert!(n.start <= cursor && cursor + g.len <= n.start + n.len);
                            assert!(n.start + n.len <= (n.start / song.bar() + 2) * song.bar());
                            if n.start + n.len > cursor + g.len {
                                let at = cursor + g.len;
                                assert!(
                                    song.staff(at / song.bar(), bass)
                                        .iter()
                                        .any(|next| next.start == at && next.notes.contains(n))
                                );
                            }
                        }
                        cursor += g.len;
                    }
                    assert_eq!(beam, 0);
                    assert_eq!(cursor, (bar + 1) * song.bar());
                }
            }
            assert_eq!(strikes, song.notes.len());
        }
    }
}
