//! Le son, synthétisé de bout en bout : aucun fichier, aucune bibliothèque
//! audio. `Synth` produit des échantillons stéréo ; c'est au programme de
//! les envoyer à la carte son.

pub mod code;
pub mod music;
pub mod sfx;
pub mod voice;

use std::collections::HashMap;

use crate::sim::Sound;
use crate::sim::rng::Rng;
use music::{Cue, Music};
use voice::{Tone, Voice};

/// Au-delà, les voix les plus anciennes sont coupées.
const MAX_VOICES: usize = 96;
const MUSIC_GAIN: f32 = 0.55;
const SFX_GAIN: f32 = 0.8;

pub struct Synth {
    sample_rate: f32,
    music: Music,
    music_voices: Vec<Voice>,
    sfx_voices: Vec<Voice>,
    /// Dernier déclenchement de chaque son limité, en échantillons.
    last_played: HashMap<Sound, u64>,
    /// Échantillons rendus depuis le début. Un compteur entier : une horloge
    /// en `f32` cesse d'avancer au bout de quelques minutes, quand le pas
    /// d'un échantillon devient plus petit que sa précision, et tous les sons
    /// limités se taisent alors pour de bon.
    clock: u64,
    /// Volume de la musique, qui glisse vers sa cible.
    music_level: f32,
    music_target: f32,
    /// Enveloppe du compresseur qui évite la saturation.
    level: f32,
    rng: Rng,
    pending: Vec<Tone>,
}

impl Synth {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            music: Music::default(),
            music_voices: Vec::new(),
            sfx_voices: Vec::new(),
            last_played: HashMap::new(),
            clock: 0,
            music_level: 1.0,
            music_target: 1.0,
            level: 0.0,
            rng: Rng::new(0x5eed),
            pending: Vec::new(),
        }
    }

    pub fn cue(&mut self, cue: Cue) {
        self.music.set(cue);
    }

    /// Musique pleine (1), atténuée (pause) ou coupée (0).
    pub fn set_music_volume(&mut self, volume: f32) {
        self.music_target = volume.clamp(0.0, 1.0);
    }

    pub fn play(&mut self, sound: Sound) {
        let wait = sfx::cooldown(sound);
        if wait > 0.0 {
            let wait = (wait * self.sample_rate) as u64;
            if let Some(&last) = self.last_played.get(&sound)
                && self.clock - last < wait
            {
                return;
            }
            self.last_played.insert(sound, self.clock);
        }
        let mut tones = Vec::new();
        sfx::tones(sound, &mut self.rng, &mut tones);
        for tone in tones {
            let seed = self.rng.next_u64();
            push_voice(&mut self.sfx_voices, Voice::new(tone, seed));
        }
    }

    /// Remplit `out` d'échantillons stéréo entrelacés, dans [−1, 1].
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.sample_rate;
        for frame in out.as_chunks_mut::<2>().0 {
            self.clock += 1;
            self.music.tick(dt, &mut self.pending);
            for tone in self.pending.drain(..) {
                let seed = self.rng.next_u64();
                push_voice(&mut self.music_voices, Voice::new(tone, seed));
            }
            self.music_level += (self.music_target - self.music_level) * 0.0005;

            let (mut ml, mut mr) = (0.0, 0.0);
            for v in &mut self.music_voices {
                let (l, r) = v.next(dt, self.sample_rate);
                ml += l;
                mr += r;
            }
            let (mut sl, mut sr) = (0.0, 0.0);
            for v in &mut self.sfx_voices {
                let (l, r) = v.next(dt, self.sample_rate);
                sl += l;
                sr += r;
            }
            let music = MUSIC_GAIN * self.music_level;
            let left = ml * music + sl * SFX_GAIN;
            let right = mr * music + sr * SFX_GAIN;

            // Compresseur lent, puis écrêtage doux.
            let peak = left.abs().max(right.abs());
            let speed = if peak > self.level { 0.01 } else { 0.0001 };
            self.level += (peak - self.level) * speed;
            let gain = if self.level > 0.8 {
                0.8 / self.level
            } else {
                1.0
            };
            frame[0] = (left * gain).tanh();
            frame[1] = (right * gain).tanh();
        }
        self.music_voices.retain(|v| !v.finished());
        self.sfx_voices.retain(|v| !v.finished());
    }
}

fn push_voice(voices: &mut Vec<Voice>, voice: Voice) {
    if voices.len() >= MAX_VOICES {
        voices.remove(0);
    }
    voices.push(voice);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::enemy::Size;

    fn energy(synth: &mut Synth, seconds: f32) -> f32 {
        let mut buf = vec![0.0; (48_000.0 * seconds) as usize * 2];
        synth.render(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32
    }

    #[test]
    fn music_and_sounds_make_noise_within_bounds() {
        let mut synth = Synth::new(48_000.0);
        assert_eq!(energy(&mut synth, 0.2), 0.0, "silence au départ");
        synth.cue(Cue::Boss { seed: 4, big: true });
        assert!(energy(&mut synth, 2.0) > 1e-4);
        for _ in 0..30 {
            synth.play(Sound::BossDown { big: true });
            synth.play(Sound::Explosion(Size::Large));
        }
        assert!(energy(&mut synth, 1.0) > 1e-3);
    }

    #[test]
    fn rapid_fire_is_rate_limited() {
        let mut synth = Synth::new(48_000.0);
        for _ in 0..50 {
            synth.play(Sound::Shot);
        }
        assert_eq!(synth.sfx_voices.len(), 1);
    }

    #[test]
    fn rate_limited_sounds_still_play_after_an_hour() {
        let mut synth = Synth::new(48_000.0);
        synth.clock = 48_000 * 3_600;
        synth.play(Sound::Explosion(Size::Small));
        assert_eq!(synth.sfx_voices.len(), 2);
        synth.sfx_voices.clear();
        let mut buf = vec![0.0; 48_000 / 10 * 2];
        synth.render(&mut buf);
        synth.play(Sound::Explosion(Size::Small));
        assert_eq!(synth.sfx_voices.len(), 2, "0,1 s plus tard, il rejoue");
    }

    #[test]
    fn the_music_can_be_muted() {
        let mut synth = Synth::new(48_000.0);
        synth.cue(Cue::Stage(2));
        synth.set_music_volume(0.0);
        synth.music_level = 0.0;
        assert!(energy(&mut synth, 1.0) < 1e-9);
    }
}
