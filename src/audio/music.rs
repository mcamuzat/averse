//! La musique, composée à la volée à partir d'une graine : chaque niveau a
//! son morceau (tempo, tonalité, grille d'accords, arpège, basse, mélodie),
//! le boss en a un plus nerveux. Le même niveau en mode fixe garde la même
//! musique.
//!
//! Le pas de séquenceur est la double-croche ; une mesure en compte seize.

use super::voice::{Tone, Wave, midi};
use crate::sim::rng::Rng;

/// Ce que la musique doit jouer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Silence,
    Title,
    Stage(u64),
    Boss { seed: u64, big: bool },
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Stage,
    Boss,
    Over,
}

const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const HARMONIC: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

/// Grilles de quatre accords, en degrés de la gamme.
const CALM: [[i32; 4]; 4] = [[0, 5, 2, 6], [0, 3, 5, 4], [0, 6, 5, 6], [0, 2, 5, 3]];
const TENSE: [[i32; 4]; 4] = [[0, 0, 5, 4], [0, 1, 0, 6], [0, 5, 1, 4], [0, 3, 1, 4]];

/// Arpèges : indices dans les quatre notes de l'accord.
const ARPS: [[usize; 8]; 4] = [
    [0, 1, 2, 3, 2, 1, 0, 1],
    [0, 2, 1, 3, 0, 2, 1, 3],
    [0, 1, 2, 0, 1, 2, 3, 2],
    [3, 2, 1, 0, 3, 2, 1, 0],
];

/// Rythmes de basse sur seize doubles-croches (bit i : pas i).
const BASS: [u16; 4] = [
    0b0100_0100_0100_0100, // contretemps, façon trance
    0b1110_1110_1110_1110, // roulement entre les grosses caisses
    0b0101_0101_0101_0101, // croches
    0b1011_0110_1011_0101, // syncopé
];

#[derive(Debug, Clone)]
struct Song {
    style: Style,
    bpm: f32,
    root: i32,
    scale: [i32; 7],
    chords: [i32; 4],
    arp: [usize; 8],
    bass: u16,
    /// Seize croches : un degré, ou un silence.
    melody: [Option<i32>; 16],
}

fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> T {
    items[((rng.unit() * items.len() as f32) as usize).min(items.len() - 1)]
}

impl Song {
    fn new(cue: Cue) -> Option<Self> {
        let (style, seed) = match cue {
            Cue::Silence => return None,
            Cue::Title => (Style::Title, 3),
            Cue::Over => (Style::Over, 5),
            Cue::Stage(seed) => (Style::Stage, seed),
            Cue::Boss { seed, big } => (Style::Boss, seed ^ (0xb055 + u64::from(big))),
        };
        let mut rng = Rng::new(seed);
        let tense = style == Style::Boss;
        let scale = if tense {
            pick(&mut rng, &[HARMONIC, PHRYGIAN])
        } else {
            pick(&mut rng, &[MINOR, DORIAN, MINOR])
        };
        let chords = if tense {
            pick(&mut rng, &TENSE)
        } else {
            pick(&mut rng, &CALM)
        };
        let bpm = match style {
            Style::Title => 96.0,
            Style::Over => 70.0,
            Style::Stage => 138.0 + (rng.unit() * 12.0).floor(),
            Style::Boss => 152.0 + (rng.unit() * 12.0).floor(),
        };
        // Mélodie : une marche sur la gamme, qui revient souvent à l'accord.
        let mut degree = pick(&mut rng, &[0, 2, 4]);
        let mut melody = [None; 16];
        for (i, slot) in melody.iter_mut().enumerate() {
            let rest = i % 4 != 0 && rng.unit() < 0.3;
            if !rest {
                degree = (degree + pick(&mut rng, &[-2, -1, -1, 1, 1, 2, 3])).clamp(-2, 9);
                *slot = Some(degree);
            }
        }
        Some(Self {
            style,
            bpm,
            root: 40 + (rng.unit() * 8.0) as i32,
            scale,
            chords,
            arp: pick(&mut rng, &ARPS),
            bass: pick(&mut rng, &BASS),
            melody,
        })
    }

    fn step_seconds(&self) -> f32 {
        60.0 / self.bpm / 4.0
    }

    /// La note MIDI d'un degré de la gamme (au-delà de 7 : octave suivante).
    fn note(&self, degree: i32) -> i32 {
        self.root + 12 * degree.div_euclid(7) + self.scale[degree.rem_euclid(7) as usize]
    }

    fn chord(&self, bar: u64) -> [i32; 4] {
        let bars_per_chord = if self.style == Style::Title || self.style == Style::Over {
            2
        } else {
            1
        };
        let d = self.chords[((bar / bars_per_chord) % 4) as usize];
        [d, d + 2, d + 4, d + 7]
    }

    /// Les notes d'un pas du séquenceur.
    fn play(&self, step: u64, out: &mut Vec<Tone>) {
        let bar = step / 16;
        let s = (step % 16) as u32;
        let on = |bits: u16| bits & (1 << s) != 0;
        let chord = self.chord(bar);
        let len = self.step_seconds();
        let style = self.style;
        // Sur seize mesures : deux d'introduction, deux de pause à la fin.
        let cycle = bar % 16;
        let drums = match style {
            Style::Stage => (2..14).contains(&cycle),
            Style::Boss => cycle != 15,
            Style::Title | Style::Over => false,
        };

        if drums {
            if s.is_multiple_of(4) {
                out.push(kick(0.9));
            }
            if s == 4 || s == 12 || (style == Style::Boss && cycle % 4 == 3 && s >= 13) {
                out.push(snare());
            }
            let hat = match style {
                Style::Boss => true,
                _ => s % 4 == 2,
            };
            if hat {
                let gain = if s % 4 == 2 { 0.13 } else { 0.06 };
                out.push(
                    Tone::new(Wave::Noise, 15_000.0, 0.018, gain)
                        .filter(10_000.0, 8_000.0, 0.0)
                        .pan(0.25),
                );
            }
        }
        if style == Style::Title && s == 0 && bar.is_multiple_of(2) {
            out.push(kick(0.4));
        }

        // Basse.
        let bass_on = match style {
            Style::Stage | Style::Boss => cycle >= 2 && on(self.bass),
            Style::Title | Style::Over => s == 0 && bar.is_multiple_of(2),
        };
        if bass_on {
            let octave = if style == Style::Boss && s % 2 == 1 {
                12
            } else {
                0
            };
            let decay = if matches!(style, Style::Title | Style::Over) {
                0.8
            } else {
                0.09
            };
            out.push(
                Tone::new(Wave::Saw, midi(self.note(chord[0]) + octave), decay, 0.34)
                    .filter(1_100.0, 180.0, 0.5)
                    .length(decay * 4.0),
            );
        }

        // Arpège : doubles-croches en jeu, croches sur les écrans calmes.
        let arp_on = match style {
            Style::Stage | Style::Boss => true,
            Style::Title | Style::Over => s.is_multiple_of(2),
        };
        if arp_on {
            let i = self.arp[(s % 8) as usize];
            let up = if style == Style::Boss { 24 } else { 12 };
            let freq = midi(self.note(chord[i]) + up);
            let pan = if s.is_multiple_of(2) { -0.35 } else { 0.35 };
            let tone = match style {
                Style::Boss => {
                    Tone::new(Wave::Saw, freq, 0.07, 0.075).filter(4_500.0, 1_200.0, 0.5)
                }
                Style::Stage => {
                    Tone::new(Wave::Square, freq, 0.07, 0.08).filter(3_000.0, 900.0, 0.3)
                }
                Style::Title => Tone::new(Wave::Triangle, freq, 0.25, 0.1),
                Style::Over => Tone::new(Wave::Sine, freq * 0.5, 0.4, 0.09),
            };
            out.push(tone.pan(pan));
        }

        // Nappe, à chaque changement d'accord.
        let chord_bars = if matches!(style, Style::Title | Style::Over) {
            2
        } else {
            1
        };
        if s == 0 && bar.is_multiple_of(chord_bars) {
            let hold = len * 16.0 * chord_bars as f32;
            for (k, &d) in chord[..3].iter().enumerate() {
                out.push(
                    Tone::new(Wave::Saw, midi(self.note(d) + 12), hold * 0.8, 0.045)
                        .filter(900.0, 600.0, 0.2)
                        .attack(hold * 0.2)
                        .length(hold * 1.1)
                        .pan(k as f32 * 0.5 - 0.5),
                );
            }
        }

        // Mélodie, avec un écho de trois doubles-croches.
        let lead = match style {
            Style::Stage => (6..14).contains(&cycle),
            Style::Boss => cycle >= 2,
            Style::Title | Style::Over => false,
        };
        if lead && s.is_multiple_of(2) {
            let i = ((bar % 2) * 8 + u64::from(s / 2)) as usize;
            if let Some(d) = self.melody[i] {
                let freq = midi(self.note(d) + 24);
                let wave = if style == Style::Boss {
                    Wave::Saw
                } else {
                    Wave::Square
                };
                let tone = Tone::new(wave, freq, 0.16, 0.085)
                    .filter(4_000.0, 1_500.0, 0.3)
                    .length(len * 2.5);
                out.push(tone.pan(0.1));
                out.push(
                    Tone {
                        gain: tone.gain * 0.35,
                        ..tone
                    }
                    .pan(-0.5)
                    .delay(len * 3.0),
                );
            }
        }
    }
}

fn kick(gain: f32) -> Tone {
    Tone::new(Wave::Sine, 160.0, 0.12, gain)
        .glide(45.0, 0.06)
        .length(0.35)
}

fn snare() -> Tone {
    Tone::new(Wave::Noise, 9_000.0, 0.07, 0.32).filter(6_000.0, 2_500.0, 0.1)
}

/// Le séquenceur.
#[derive(Debug, Clone)]
pub struct Music {
    cue: Cue,
    song: Option<Song>,
    step: u64,
    /// Temps restant avant le prochain pas.
    wait: f32,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            cue: Cue::Silence,
            song: None,
            step: 0,
            wait: 0.0,
        }
    }
}

impl Music {
    /// Change de morceau ; le même signal ne recommence pas le morceau.
    pub fn set(&mut self, cue: Cue) {
        if cue != self.cue {
            self.cue = cue;
            self.song = Song::new(cue);
            self.step = 0;
            self.wait = 0.0;
        }
    }

    /// Avance d'un échantillon ; ajoute les notes du pas qui tombe.
    pub fn tick(&mut self, dt: f32, out: &mut Vec<Tone>) {
        let Some(song) = &self.song else {
            return;
        };
        self.wait -= dt;
        if self.wait <= 0.0 {
            song.play(self.step, out);
            self.step += 1;
            self.wait += song.step_seconds();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(cue: Cue, steps: u64) -> Vec<Tone> {
        let song = Song::new(cue).expect("un morceau");
        let mut out = Vec::new();
        for s in 0..steps {
            song.play(s, &mut out);
        }
        out
    }

    #[test]
    fn each_stage_has_its_own_song_and_keeps_it() {
        let a = Song::new(Cue::Stage(1)).unwrap();
        let b = Song::new(Cue::Stage(1)).unwrap();
        assert_eq!((a.bpm, a.root, a.chords), (b.bpm, b.root, b.chords));
        let differs = (2..20).any(|seed| {
            let c = Song::new(Cue::Stage(seed)).unwrap();
            (c.bpm, c.root, c.chords, c.bass) != (a.bpm, a.root, a.chords, a.bass)
        });
        assert!(differs);
    }

    #[test]
    fn the_boss_song_is_faster_than_the_stage_song() {
        for seed in 0..20 {
            let stage = Song::new(Cue::Stage(seed)).unwrap();
            let boss = Song::new(Cue::Boss { seed, big: true }).unwrap();
            assert!(boss.bpm > stage.bpm);
        }
    }

    #[test]
    fn songs_are_busy_but_bounded() {
        // Seize mesures.
        for cue in [
            Cue::Title,
            Cue::Stage(9),
            Cue::Boss {
                seed: 9,
                big: false,
            },
            Cue::Over,
        ] {
            let n = notes(cue, 256).len();
            assert!(n > 40, "{cue:?} : {n} notes");
            assert!(n < 2_000, "{cue:?} : {n} notes");
        }
    }

    #[test]
    fn silence_plays_nothing() {
        let mut m = Music::default();
        m.set(Cue::Silence);
        let mut out = Vec::new();
        for _ in 0..48_000 {
            m.tick(1.0 / 48_000.0, &mut out);
        }
        assert!(out.is_empty());
    }
}
