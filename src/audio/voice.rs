//! Une voix de synthèse : un oscillateur, une enveloppe, un filtre passe-bas
//! résonant, des glissements de hauteur et de filtre. Musique et bruitages
//! sont faits des mêmes voix.

use crate::sim::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
    /// Bruit tenu à la fréquence de l'oscillateur : grave, il gronde ;
    /// aigu, il souffle.
    Noise,
}

/// La description d'une note ou d'un bruitage. Les durées sont en secondes.
#[derive(Debug, Clone, Copy)]
pub struct Tone {
    pub wave: Wave,
    pub freq: f32,
    /// Hauteur atteinte au bout de `sweep` secondes (glissement exponentiel).
    pub freq_end: f32,
    pub sweep: f32,
    pub attack: f32,
    /// Constante de temps de la décroissance exponentielle.
    pub decay: f32,
    /// Durée totale, après quoi la voix s'éteint.
    pub length: f32,
    pub gain: f32,
    /// Coupure du filtre, glissant de `cutoff` à `cutoff_end` sur `length`.
    pub cutoff: f32,
    pub cutoff_end: f32,
    /// Résonance du filtre, de 0 (aucune) à 0.9 (sifflante).
    pub resonance: f32,
    /// −1 (gauche) à 1 (droite).
    pub pan: f32,
    /// Attente avant que la voix ne commence.
    pub delay: f32,
}

impl Tone {
    /// Une note simple : hauteur fixe, filtre ouvert, au centre.
    pub fn new(wave: Wave, freq: f32, decay: f32, gain: f32) -> Self {
        Self {
            wave,
            freq,
            freq_end: freq,
            sweep: 0.0,
            attack: 0.002,
            decay,
            length: decay * 6.0,
            gain,
            cutoff: 12_000.0,
            cutoff_end: 12_000.0,
            resonance: 0.0,
            pan: 0.0,
            delay: 0.0,
        }
    }

    pub fn glide(self, to: f32, over: f32) -> Self {
        Self {
            freq_end: to,
            sweep: over,
            ..self
        }
    }

    pub fn filter(self, from: f32, to: f32, resonance: f32) -> Self {
        Self {
            cutoff: from,
            cutoff_end: to,
            resonance,
            ..self
        }
    }

    pub fn length(self, length: f32) -> Self {
        Self { length, ..self }
    }

    pub fn attack(self, attack: f32) -> Self {
        Self { attack, ..self }
    }

    pub fn pan(self, pan: f32) -> Self {
        Self { pan, ..self }
    }

    pub fn delay(self, delay: f32) -> Self {
        Self { delay, ..self }
    }
}

/// Fréquence d'une note MIDI (69 = la 440 Hz).
pub fn midi(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

#[derive(Debug, Clone)]
pub struct Voice {
    tone: Tone,
    t: f32,
    phase: f32,
    noise: f32,
    low: f32,
    band: f32,
    rng: Rng,
}

impl Voice {
    pub fn new(tone: Tone, seed: u64) -> Self {
        Self {
            tone,
            t: -tone.delay,
            phase: 0.0,
            noise: 0.0,
            low: 0.0,
            band: 0.0,
            rng: Rng::new(seed),
        }
    }

    pub fn finished(&self) -> bool {
        self.t >= self.tone.length
    }

    /// L'échantillon suivant, en stéréo.
    pub fn next(&mut self, dt: f32, sample_rate: f32) -> (f32, f32) {
        let t = self.t;
        self.t += dt;
        if t < 0.0 {
            return (0.0, 0.0);
        }
        let tone = &self.tone;
        let freq = if tone.sweep > 0.0 {
            let k = (t / tone.sweep).min(1.0);
            tone.freq * (tone.freq_end / tone.freq).powf(k)
        } else {
            tone.freq
        };
        self.phase += freq * dt;
        let wrapped = self.phase >= 1.0;
        self.phase = self.phase.fract();
        let p = self.phase;
        let raw = match tone.wave {
            Wave::Sine => (p * std::f32::consts::TAU).sin(),
            Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
            Wave::Saw => 2.0 * p - 1.0,
            Wave::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Noise => {
                if wrapped || t == 0.0 {
                    self.noise = self.rng.range(-1.0, 1.0);
                }
                self.noise
            }
        };

        // Filtre à variable d'état de Chamberlin, suréchantillonné deux fois
        // pour rester stable jusqu'au quart de la fréquence d'échantillonnage.
        let k = (t / tone.length).min(1.0);
        let cutoff =
            (tone.cutoff * (tone.cutoff_end / tone.cutoff).powf(k)).clamp(30.0, sample_rate / 4.0);
        let f = 2.0 * (std::f32::consts::PI * cutoff / (2.0 * sample_rate)).sin();
        let damping = 2.0 * (1.0 - tone.resonance.clamp(0.0, 0.9));
        for _ in 0..2 {
            self.low += f * self.band;
            let high = raw - self.low - damping * self.band;
            self.band += f * high;
        }

        let envelope = (t / tone.attack.max(1e-4)).min(1.0) * (-t / tone.decay).exp();
        let out = self.low * envelope * tone.gain;
        let right = 0.5 + 0.5 * tone.pan.clamp(-1.0, 1.0);
        (out * (1.0 - right).sqrt() * 1.41, out * right.sqrt() * 1.41)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_sounds_then_ends() {
        let mut v = Voice::new(Tone::new(Wave::Saw, 220.0, 0.05, 0.5), 1);
        let dt = 1.0 / 48_000.0;
        let mut peak: f32 = 0.0;
        while !v.finished() {
            let (l, r) = v.next(dt, 48_000.0);
            assert!(l.is_finite() && r.is_finite());
            peak = peak.max(l.abs());
        }
        assert!(peak > 0.05, "la voix doit s'entendre : {peak}");
    }

    #[test]
    fn a_delayed_voice_starts_silent() {
        let mut v = Voice::new(Tone::new(Wave::Square, 440.0, 0.1, 0.5).delay(0.01), 1);
        for _ in 0..400 {
            assert_eq!(v.next(1.0 / 48_000.0, 48_000.0), (0.0, 0.0));
        }
    }

    #[test]
    fn midi_notes_follow_the_tuning() {
        assert!((midi(69) - 440.0).abs() < 1e-3);
        assert!((midi(57) - 220.0).abs() < 1e-3);
    }
}
