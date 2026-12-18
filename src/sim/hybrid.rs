//! Les motifs hybrides : à la manière de Bulletsmorph, une attaque de boss
//! peut naître de deux attaques de la bibliothèque, l'une recevant un
//! sous-arbre de l'autre ([`crate::bulletml::morph`]).
//!
//! Bulletsmorph ne trie pas ses enfants, et ses auteurs préviennent que des
//! motifs impossibles finissent par apparaître. Ici, chaque hybride est
//! d'abord joué à blanc quelques secondes : il n'est retenu que s'il tire
//! encore au bout de ce temps, et sans dépasser la densité de ses parents.

use std::sync::{Arc, LazyLock};

use glam::Vec2;

use super::patterns::Pattern;
use super::rng::Rng;
use super::{BULLET_SCALE, HALF_H, HALF_W};
use crate::bulletml::morph::{Kind, graft};
use crate::bulletml::{Ctx, Mover, Program, Runner, Shape, Shot};

/// Une attaque de tourelle : un motif de la bibliothèque ou un hybride.
#[derive(Debug, Clone, PartialEq)]
pub enum Attack {
    Pattern(Pattern),
    Hybrid(Arc<Hybrid>),
}

impl Attack {
    pub fn program(&self) -> Arc<Program> {
        match self {
            Attack::Pattern(p) => p.program(),
            Attack::Hybrid(h) => Arc::clone(&h.program),
        }
    }

    pub fn fires_lasers(&self) -> bool {
        match self {
            Attack::Pattern(p) => p.fires_lasers(),
            // Les parents d'un hybride ne tirent jamais de lasers.
            Attack::Hybrid(_) => false,
        }
    }

    /// Le motif de la bibliothèque, si ce n'est pas un hybride.
    pub fn pattern(&self) -> Option<Pattern> {
        match self {
            Attack::Pattern(p) => Some(*p),
            Attack::Hybrid(_) => None,
        }
    }
}

/// Un motif né d'une greffe.
#[derive(Debug, Clone, PartialEq)]
pub struct Hybrid {
    /// Le receveur, puis le donneur.
    pub parents: [Pattern; 2],
    pub program: Arc<Program>,
}

/// Probabilité qu'une attaque de tourelle soit un hybride.
pub const HYBRID_CHANCE: f32 = 0.35;

/// Combien de greffes essayer avant de renoncer.
const ATTEMPTS: usize = 8;

/// Durée de l'essai à blanc, en images.
const TRIAL_FRAMES: usize = 360;

/// Dernière partie de l'essai, où l'hybride doit encore tirer.
const LATE_FRAMES: usize = 120;

/// Densité permise, relative au plus dense des deux parents.
const DENSITY_MARGIN: f32 = 1.25;

/// Ce qu'un essai à blanc mesure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    /// Projectiles tirés en tout, éclats compris.
    pub fired: usize,
    /// Projectiles tirés pendant la dernière partie de l'essai.
    pub late: usize,
    /// Projectiles à l'écran, en moyenne et au plus.
    pub mean: f32,
    pub peak: usize,
}

/// Joue un motif à blanc, depuis une tourelle en haut de l'écran qui vise
/// un avion immobile en bas, à difficulté moyenne et avec un aléa fixe.
pub fn profile(program: &Arc<Program>) -> Profile {
    let mut rng = Rng::new(0x5eed);
    let mut rand = || rng.unit();
    let target = Vec2::new(0.0, -HALF_H * 0.75);
    let mut gun = Mover::new(Vec2::new(HALF_W * 0.3, HALF_H * 0.5), 180.0, 0.0);
    let mut runner = Runner::new(Arc::clone(program), false);
    let mut live: Vec<Shot> = Vec::new();
    let mut fired = Vec::new();
    let (mut total, mut late, mut sum, mut peak) = (0, 0, 0usize, 0);
    for frame in 0..TRIAL_FRAMES {
        let mut ctx = Ctx {
            target,
            rank: 0.5,
            rand: &mut rand,
        };
        runner.step(&mut gun, &mut ctx, &mut fired);
        for shot in &mut live {
            if let Some(r) = &mut shot.runner {
                r.step(&mut shot.mover, &mut ctx, &mut fired);
            }
            if shot.shape != Shape::Laser {
                shot.mover.pos += shot.mover.velocity() * BULLET_SCALE;
            }
        }
        live.retain(|s| {
            !s.mover.vanished
                && s.mover.pos.x.abs() < HALF_W + 30.0
                && s.mover.pos.y.abs() < HALF_H + 30.0
        });
        total += fired.len();
        if frame >= TRIAL_FRAMES - LATE_FRAMES {
            late += fired.len();
        }
        live.append(&mut fired);
        sum += live.len();
        peak = peak.max(live.len());
    }
    Profile {
        fired: total,
        late,
        mean: sum as f32 / TRIAL_FRAMES as f32,
        peak,
    }
}

/// Le profil d'une attaque de boss, mesuré une seule fois.
fn library_profile(p: Pattern) -> Profile {
    static PROFILES: LazyLock<Vec<Profile>> = LazyLock::new(|| {
        Pattern::BOSS
            .iter()
            .map(|p| profile(&p.program()))
            .collect()
    });
    let k = Pattern::BOSS
        .iter()
        .position(|&q| q == p)
        .expect("les parents sont des attaques de boss");
    PROFILES[k]
}

/// L'hybride est-il jouable, et vraiment différent de ses parents ?
fn acceptable(child: Profile, parents: [Profile; 2]) -> bool {
    let densest = parents[0].mean.max(parents[1].mean);
    let peak = parents[0].peak.max(parents[1].peak);
    child.late > 0
        && child.fired >= 30
        && child.mean >= 8.0
        && child.mean <= densest * DENSITY_MARGIN
        && child.peak as f32 <= peak as f32 * DENSITY_MARGIN
        && parents.iter().all(|p| *p != child)
}

/// Fait naître un hybride de deux parents tirés dans `pool` (qui ne doit
/// pas contenir d'attaques à lasers). Rien si aucun essai n'est jouable.
pub fn breed(rng: &mut Rng, pool: &[Pattern]) -> Option<Hybrid> {
    if pool.len() < 2 {
        return None;
    }
    let pick = |rng: &mut Rng, n: usize| ((rng.unit() * n as f32) as usize).min(n - 1);
    for _ in 0..ATTEMPTS {
        let a = pool[pick(rng, pool.len())];
        let b = pool[pick(rng, pool.len())];
        if a == b {
            continue;
        }
        // Changer le projectile donne les hybrides les plus lisibles : la
        // volée de l'un, les balles de l'autre.
        let roll = rng.unit();
        let kind = if roll < 0.5 {
            Kind::Bullet
        } else if roll < 0.85 {
            Kind::Action
        } else {
            Kind::Fire
        };
        let mut rand = || rng.unit();
        let Some(child) = graft(&a.program(), &b.program(), kind, &mut rand) else {
            continue;
        };
        let program = Arc::new(child);
        if acceptable(profile(&program), [library_profile(a), library_profile(b)]) {
            return Some(Hybrid {
                parents: [a, b],
                program,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Vec<Pattern> {
        Pattern::BOSS
            .into_iter()
            .filter(|p| !p.fires_lasers())
            .collect()
    }

    #[test]
    fn hybrids_are_born_playable() {
        let pool = pool();
        let mut born = 0;
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            let Some(h) = breed(&mut rng, &pool) else {
                continue;
            };
            born += 1;
            let p = profile(&h.program);
            assert!(p.late > 0, "{:?} se tait", h.parents);
            let densest = library_profile(h.parents[0])
                .mean
                .max(library_profile(h.parents[1]).mean);
            assert!(p.mean <= densest * DENSITY_MARGIN, "{:?}", h.parents);
        }
        // La plupart des tirages aboutissent.
        assert!(born >= 30, "seulement {born} hybrides sur 40");
    }

    #[test]
    fn the_same_seed_breeds_the_same_hybrid() {
        let pool = pool();
        let a = breed(&mut Rng::new(7), &pool);
        let b = breed(&mut Rng::new(7), &pool);
        assert_eq!(a, b);
    }

    #[test]
    #[ignore = "mesure, à lancer à la main"]
    fn measure_hybrids() {
        let pool = pool();
        let (mut born, mut tries) = (0, 0);
        for seed in 0..200 {
            tries += 1;
            if let Some(h) = breed(&mut Rng::new(seed), &pool) {
                born += 1;
                let p = profile(&h.program);
                println!(
                    "{:?} <- {:?} : moyenne {:.0}, pic {}, tirés {}",
                    h.parents[0], h.parents[1], p.mean, p.peak, p.fired
                );
            }
        }
        println!("{born} hybrides sur {tries}");
        for p in Pattern::BOSS {
            let q = library_profile(p);
            println!("{p:?} : moyenne {:.0}, pic {}", q.mean, q.peak);
        }
        let start = std::time::Instant::now();
        for seed in 0..50 {
            let _ = breed(&mut Rng::new(seed), &pool);
        }
        println!("{:?} par hybride", start.elapsed() / 50);
    }
}
