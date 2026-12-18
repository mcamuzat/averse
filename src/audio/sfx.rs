//! Les bruitages : chaque `Sound` de la simulation devient quelques voix.

use super::voice::{Tone, Wave};
use crate::sim::Sound;
use crate::sim::enemy::Size;
use crate::sim::rng::Rng;

/// Délai minimal entre deux occurrences d'un même son, en secondes : le tir
/// continu ou une pluie d'impacts ne doivent pas saturer le mélange.
pub fn cooldown(sound: Sound) -> f32 {
    match sound {
        Sound::Shot => 0.075,
        Sound::EnemyHit | Sound::BossHit => 0.06,
        Sound::Graze => 0.05,
        Sound::Lock => 0.05,
        Sound::Laser => 0.1,
        Sound::Ray => 0.05,
        Sound::Reflect => 0.06,
        Sound::Explosion(Size::Small) => 0.03,
        Sound::Explosion(_) => 0.02,
        _ => 0.0,
    }
}

/// Une détonation : un grondement de bruit qui s'assombrit, et un « boum »
/// grave qui plonge. `power` va de 1 (petit ennemi) à 7 (grand boss).
fn explosion(power: f32, pan: f32, out: &mut Vec<Tone>) {
    let length = 0.35 + 0.22 * power;
    out.push(
        Tone::new(
            Wave::Noise,
            5_000.0,
            0.08 + 0.07 * power,
            0.3 + 0.04 * power,
        )
        .glide(300.0, length)
        .filter(4_000.0, 150.0, 0.2)
        .length(length)
        .pan(pan),
    );
    out.push(
        Tone::new(Wave::Sine, 130.0, 0.08 + 0.06 * power, 0.45 + 0.05 * power)
            .glide(32.0, 0.1 + 0.08 * power)
            .length(length),
    );
}

pub fn tones(sound: Sound, rng: &mut Rng, out: &mut Vec<Tone>) {
    let pan = rng.range(-0.4, 0.4);
    match sound {
        Sound::Shot => out.push(
            Tone::new(Wave::Square, 1_300.0, 0.025, 0.035)
                .glide(650.0, 0.04)
                .filter(5_000.0, 2_000.0, 0.0)
                .length(0.06),
        ),
        Sound::EnemyHit => out.push(
            Tone::new(Wave::Noise, 9_000.0, 0.02, 0.07)
                .filter(6_000.0, 2_000.0, 0.0)
                .pan(pan),
        ),
        Sound::BossHit => {
            out.push(
                Tone::new(Wave::Square, 240.0, 0.03, 0.05)
                    .glide(170.0, 0.04)
                    .filter(2_500.0, 800.0, 0.3),
            );
        }
        Sound::Explosion(size) => {
            let power = match size {
                Size::Small => 1.0,
                Size::Middle => 2.0,
                Size::Large => 3.2,
            };
            explosion(power, pan, out);
        }
        Sound::Graze => out.push(Tone::new(Wave::Sine, 2_600.0, 0.03, 0.05).pan(pan)),
        // Deux bips montants : une cible verrouillée.
        Sound::Lock => {
            out.push(Tone::new(Wave::Square, 1_800.0, 0.03, 0.03).filter(4_000.0, 2_000.0, 0.0));
            out.push(
                Tone::new(Wave::Square, 2_400.0, 0.03, 0.03)
                    .filter(4_000.0, 2_000.0, 0.0)
                    .delay(0.04),
            );
        }
        Sound::Laser => out.push(
            Tone::new(Wave::Saw, 900.0, 0.05, 0.03)
                .glide(1_800.0, 0.05)
                .filter(3_000.0, 1_500.0, 0.0)
                .length(0.07),
        ),
        Sound::Bomb => {
            // Un souffle qui monte, puis l'onde.
            out.push(
                Tone::new(Wave::Noise, 400.0, 0.5, 0.35)
                    .glide(12_000.0, 0.6)
                    .filter(400.0, 8_000.0, 0.4)
                    .length(1.2),
            );
            explosion(4.0, 0.0, out);
        }
        Sound::PlayerDown => {
            out.push(
                Tone::new(Wave::Saw, 900.0, 0.45, 0.25)
                    .glide(50.0, 0.8)
                    .filter(4_000.0, 300.0, 0.6)
                    .length(1.0),
            );
            explosion(3.5, 0.0, out);
        }
        Sound::Warning => {
            // Sirène à deux tons, trois fois.
            for k in 0..6 {
                let freq = if k % 2 == 0 { 880.0 } else { 660.0 };
                out.push(
                    Tone::new(Wave::Square, freq, 0.25, 0.07)
                        .filter(3_000.0, 2_000.0, 0.2)
                        .attack(0.02)
                        .length(0.24)
                        .delay(k as f32 * 0.25),
                );
            }
        }
        Sound::PhaseOver => {
            for (k, freq) in [660.0, 880.0, 1_100.0, 1_320.0].into_iter().enumerate() {
                out.push(
                    Tone::new(Wave::Triangle, freq, 0.3, 0.12)
                        .pan(k as f32 * 0.3 - 0.45)
                        .delay(k as f32 * 0.06),
                );
            }
            explosion(2.5, 0.0, out);
        }
        Sound::BossDown { big } => {
            let power = if big { 7.0 } else { 5.0 };
            explosion(power, 0.0, out);
            // Le corps qui s'effondre : un grondement long et grave.
            out.push(
                Tone::new(Wave::Noise, 900.0, 1.2, 0.3)
                    .glide(60.0, 2.5)
                    .filter(1_500.0, 80.0, 0.3)
                    .length(3.0),
            );
            out.push(
                Tone::new(Wave::Saw, 180.0, 0.9, 0.18)
                    .glide(35.0, 1.6)
                    .filter(1_200.0, 120.0, 0.6)
                    .length(2.0),
            );
        }
        // La déclaration d'une carte : un souffle qui monte et un accord
        // grave et tenu.
        Sound::SpellCard => {
            out.push(
                Tone::new(Wave::Noise, 800.0, 0.6, 0.12)
                    .glide(6_000.0, 0.6)
                    .filter(3_000.0, 600.0, 0.4)
                    .attack(0.3)
                    .length(0.7),
            );
            for (k, freq) in [220.0, 330.0, 440.0].into_iter().enumerate() {
                out.push(
                    Tone::new(Wave::Saw, freq, 0.9, 0.06)
                        .filter(1_800.0, 400.0, 0.3)
                        .attack(0.05)
                        .pan(k as f32 * 0.4 - 0.4)
                        .length(1.0),
                );
            }
        }
        // Carte capturée : un arpège rapide et brillant.
        Sound::Ray => out.push(
            // Un claquement sec et aigu qui file.
            Tone::new(Wave::Saw, 3_200.0, 0.12, 0.09)
                .glide(400.0, 0.12)
                .filter(9_000.0, 1_000.0, 0.3)
                .length(0.15)
                .pan(pan),
        ),
        // L'onde du miroir : un tintement de verre qui remonte.
        Sound::Reflect => out.push(
            Tone::new(Wave::Sine, 1_400.0, 0.12, 0.1)
                .glide(2_600.0, 0.1)
                .length(0.14)
                .pan(pan),
        ),
        Sound::Dilation => {
            // Le temps se distend : un souffle qui s'étouffe, et une note
            // grave qui plonge et s'étire.
            out.push(
                Tone::new(Wave::Noise, 6_000.0, 0.25, 0.25)
                    .glide(200.0, 0.5)
                    .filter(6_000.0, 200.0, 0.3)
                    .length(0.7),
            );
            out.push(
                Tone::new(Wave::Sine, 520.0, 0.6, 0.3)
                    .glide(90.0, 0.9)
                    .attack(0.03)
                    .length(1.2),
            );
        }
        Sound::SpellCaptured => {
            for (k, freq) in [784.0, 988.0, 1_175.0, 1_568.0, 1_976.0, 2_349.0]
                .into_iter()
                .enumerate()
            {
                out.push(
                    Tone::new(Wave::Triangle, freq, 0.25, 0.1)
                        .pan(k as f32 * 0.16 - 0.4)
                        .delay(k as f32 * 0.05),
                );
            }
        }
        // Vie supplémentaire : trois notes franches, la dernière tenue.
        Sound::ExtraLife => {
            for (k, freq) in [1_047.0, 1_319.0, 2_093.0].into_iter().enumerate() {
                out.push(
                    Tone::new(Wave::Square, freq, if k == 2 { 0.5 } else { 0.1 }, 0.08)
                        .filter(4_000.0, 2_000.0, 0.2)
                        .delay(k as f32 * 0.1),
                );
            }
        }
        Sound::StageClear => {
            for (k, freq) in [523.0, 659.0, 784.0, 1_047.0, 1_319.0]
                .into_iter()
                .enumerate()
            {
                out.push(
                    Tone::new(Wave::Square, freq, 0.35, 0.07)
                        .filter(3_500.0, 1_500.0, 0.2)
                        .delay(k as f32 * 0.1),
                );
            }
        }
    }
}
