//! Le plan d'un niveau, tiré d'une graine. En mode fixe, la graine ne dépend
//! que du numéro du niveau : le même numéro donne toujours les mêmes vagues
//! et les mêmes boss. En mode aléatoire, une graine propre à la partie s'y
//! mêle, et chaque partie a ses propres niveaux.
//!
//! Comme dans Parsec47, un niveau compte dix sections : une introduction,
//! des vagues, un boss intermédiaire à la section 4, encore des vagues
//! (dont une ruée d'ennemis moyens), puis le grand boss à la section 9.
//!
//! Chaque niveau tire aussi son décor, qui décide de ce qui vient d'en bas
//! (bateaux sur l'eau, tanks sur la route) et parfois du grand boss : un
//! crabe géant sur la plage, un dragon ou une araignée géante au château.

use super::HALF_W;
use super::boss::BossPlan;
use super::enemy::{Hull, Size, Unit};
use super::patterns::Pattern;
use super::rng::Rng;
use super::ship::Ship;
use super::terrain::{Biome, Channel, Side, Terrain};

pub const SECTIONS: usize = 10;
pub const MID_BOSS_SECTION: usize = 4;
pub const BOSS_SECTION: usize = 9;
/// Durée d'une section de vagues, en images.
pub const WAVE_FRAMES: u32 = 600;
pub const INTRO_FRAMES: u32 = 150;

/// D'où vient un ennemi, et comment il bouge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spawn {
    /// En vol, entré en haut de l'écran à l'abscisse `x`.
    Flyer {
        size: Size,
        movement: Pattern,
        x: f32,
    },
    /// Un hélicoptère, entré en haut de l'écran à l'abscisse `x`.
    Helicopter { movement: Pattern, x: f32 },
    /// Sur l'eau, dans le couloir `lane` (de −1 à 1), plus rapide que le
    /// courant de `speed`.
    Boat { hull: Hull, lane: f32, speed: f32 },
    /// Sur une rive, à `inset` pixels du bord.
    Turret { side: Side, inset: f32 },
    /// Un tank, plus rapide que le défilement de `speed`.
    Tank { track: Track, speed: f32 },
}

/// Par où roule un tank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Track {
    /// Sur la route, dans le couloir donné (de −1 à 1).
    Lane(f32),
    /// Le long d'une rive, à `inset` pixels du bord.
    Bank { side: Side, inset: f32 },
}

impl Spawn {
    pub fn unit(self) -> Unit {
        match self {
            Spawn::Flyer { size, .. } => Unit::Flyer(size),
            Spawn::Helicopter { .. } => Unit::Helicopter,
            Spawn::Boat { hull, .. } => Unit::Boat(hull),
            Spawn::Turret { .. } => Unit::Turret,
            Spawn::Tank { .. } => Unit::Tank,
        }
    }
}

/// Un flot d'ennemis identiques dans une section.
#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    pub spawn: Spawn,
    pub gun: Pattern,
    /// Ennemis par groupe, et images entre deux d'entre eux.
    pub count: u32,
    pub interval: u32,
    /// Images entre deux groupes, et avant le premier.
    pub group_interval: u32,
    pub first_delay: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Section {
    Intro,
    Waves(Vec<Appearance>),
    MidBoss,
    Boss,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StagePlan {
    pub number: u32,
    /// Difficulté BulletML, dans [0, 1].
    pub rank: f32,
    /// Au-delà du rang 1, les projectiles accélèrent encore.
    pub speed_boost: f32,
    pub sections: Vec<Section>,
    pub mid_boss: BossPlan,
    pub boss: BossPlan,
    pub terrain: Terrain,
}

/// La graine d'un niveau : son numéro, mêlé à la graine de la partie
/// (0 en mode fixe) et au vaisseau, qui a ses propres niveaux.
pub fn stage_seed(number: u32, run: u64, ship: Ship) -> u64 {
    (u64::from(number) * 10_007 + 4_391) ^ run.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ship.salt()
}

impl StagePlan {
    pub fn generate(number: u32, run: u64, ship: Ship) -> Self {
        let mut rng = Rng::new(stage_seed(number, run, ship));
        let biome = pick(&mut rng, &Biome::ALL);
        let terrain = Terrain::new(rng.next_u64(), biome);
        // Le niveau 1 part de zéro ; le rang 1 est atteint au niveau 11.
        let raw_rank = 0.1 * (number.saturating_sub(1)) as f32;
        let rank = raw_rank.min(1.0);
        let speed_boost = 1.0 + (raw_rank - 1.0).max(0.0) * 0.25;
        // La ruée d'ennemis moyens tombe dans la seconde moitié du niveau.
        let rush = 5 + (rng.unit() * 4.0) as usize;
        let sections = (0..SECTIONS)
            .map(|s| match s {
                0 => Section::Intro,
                MID_BOSS_SECTION => Section::MidBoss,
                BOSS_SECTION => Section::Boss,
                s => Section::Waves(waves(&mut rng, biome, s, s == rush, ship)),
            })
            .collect();
        let mid_boss = BossPlan::generate(&mut rng, number, false, biome, &[]);
        // Le grand boss ne rejoue pas la carte du boss intermédiaire.
        let boss = BossPlan::generate(&mut rng, number, true, biome, &mid_boss.spells());
        Self {
            number,
            rank,
            speed_boost,
            sections,
            mid_boss,
            boss,
            terrain,
        }
    }
}

fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> T {
    items[((rng.unit() * items.len() as f32) as usize).min(items.len() - 1)]
}

/// Les apparitions d'une section : de plus en plus d'ennemis lourds au fil
/// du niveau, en l'air comme en bas. La ruée n'a que des ennemis moyens.
fn waves(rng: &mut Rng, biome: Biome, section: usize, rush: bool, ship: Ship) -> Vec<Appearance> {
    // Une section paire sur deux, à partir de la troisième, un hélicoptère
    // prend la place d'un groupe de petits volants.
    let helicopter = !rush && section >= 3 && section.is_multiple_of(2);
    let (small, middle, large) = if rush {
        (0, 3, 0)
    } else {
        (
            1 + section / 3 - usize::from(helicopter),
            section / 3,
            usize::from(section >= 7),
        )
    };
    let air = std::iter::repeat_n(Size::Small, small)
        .chain(std::iter::repeat_n(Size::Middle, middle))
        .chain(std::iter::repeat_n(Size::Large, large));
    let mut out: Vec<Appearance> = air.map(|size| flyer(rng, size, ship)).collect();
    if rush {
        return out;
    }
    if helicopter {
        out.push(helicopter_group(rng));
    }
    // En bas, de quoi animer le décor sans noyer l'écran : une paire de
    // tourelles par section, des bateaux (ou des tanks sur la route) une
    // section sur deux, et une barge (ou un second convoi) de temps en temps
    // vers la fin. Sur l'eau, des tanks longent aussi les rives.
    if section >= 2 {
        out.push(turret(rng, biome));
    }
    match biome.channel() {
        Channel::Water => {
            if section % 2 == 1 {
                out.push(boat(rng, Hull::Skiff));
            }
            if section >= 6 && rng.unit() < 0.4 {
                out.push(boat(rng, Hull::Barge));
            }
            if section >= 4 && section.is_multiple_of(2) {
                out.push(bank_tanks(rng, biome));
            }
        }
        Channel::Road => {
            if section % 2 == 1 {
                out.push(convoy(rng));
            }
            if section >= 6 && rng.unit() < 0.4 {
                out.push(convoy(rng));
            }
        }
    }
    out
}

/// Un ou deux hélicoptères qui viennent se poster et visent.
fn helicopter_group(rng: &mut Rng) -> Appearance {
    let unit = Unit::Helicopter;
    Appearance {
        spawn: Spawn::Helicopter {
            movement: Pattern::MoveHover,
            x: rng.range(-1.0, 1.0) * (HALF_W - 70.0),
        },
        gun: pick(rng, unit.ground_guns()),
        count: 1 + (rng.unit() * 2.0) as u32,
        interval: 70,
        group_interval: 360 + (rng.unit() * 120.0) as u32,
        first_delay: (rng.unit() * 140.0) as u32,
    }
}

/// Une file de tanks sur la route.
fn convoy(rng: &mut Rng) -> Appearance {
    Appearance {
        spawn: Spawn::Tank {
            track: Track::Lane(rng.range(-0.4, 0.4)),
            speed: rng.range(0.1, 0.5),
        },
        gun: pick(rng, Unit::Tank.ground_guns()),
        count: 2 + (rng.unit() * 2.0) as u32,
        interval: 45,
        group_interval: 300 + (rng.unit() * 100.0) as u32,
        first_delay: (rng.unit() * 160.0) as u32,
    }
}

/// Deux tanks qui longent une rive. La plage n'a de rive qu'à gauche.
fn bank_tanks(rng: &mut Rng, biome: Biome) -> Appearance {
    Appearance {
        spawn: Spawn::Tank {
            track: Track::Bank {
                side: side(rng, biome),
                inset: rng.range(16.0, 30.0),
            },
            speed: rng.range(0.05, 0.3),
        },
        gun: pick(rng, Unit::Tank.ground_guns()),
        count: 2,
        interval: 55,
        group_interval: 340 + (rng.unit() * 100.0) as u32,
        first_delay: (rng.unit() * 160.0) as u32,
    }
}

/// Une rive au hasard, parmi celles qui existent.
fn side(rng: &mut Rng, biome: Biome) -> Side {
    if biome == Biome::Beach || rng.unit() < 0.5 {
        Side::Left
    } else {
        Side::Right
    }
}

/// Un groupe de volants ; le papillon en croise de plus nombreux.
fn flyer(rng: &mut Rng, size: Size, ship: Ship) -> Appearance {
    let movement = pick(rng, size.moves());
    let gun = pick(rng, size.guns());
    let x = rng.range(-1.0, 1.0) * (HALF_W - 50.0);
    let (count, interval, group_interval) = match size {
        Size::Small => (
            3 + (rng.unit() * 3.0) as u32,
            14 + (rng.unit() * 6.0) as u32,
            150 + (rng.unit() * 60.0) as u32,
        ),
        Size::Middle => (
            1 + (rng.unit() * 2.0) as u32,
            50,
            200 + (rng.unit() * 120.0) as u32,
        ),
        Size::Large => (1, 0, 400),
    };
    let count = match size {
        Size::Small | Size::Middle => count + ship.crowd(),
        Size::Large => count,
    };
    Appearance {
        spawn: Spawn::Flyer { size, movement, x },
        gun,
        count,
        interval,
        group_interval,
        first_delay: (rng.unit() * 120.0) as u32,
    }
}

/// Une paire de tourelles plantées l'une derrière l'autre sur une rive.
fn turret(rng: &mut Rng, biome: Biome) -> Appearance {
    let side = side(rng, biome);
    Appearance {
        spawn: Spawn::Turret {
            side,
            inset: rng.range(16.0, 40.0),
        },
        gun: pick(rng, Unit::Turret.ground_guns()),
        count: 2,
        interval: 50,
        group_interval: 300 + (rng.unit() * 120.0) as u32,
        first_delay: (rng.unit() * 150.0) as u32,
    }
}

fn boat(rng: &mut Rng, hull: Hull) -> Appearance {
    let unit = Unit::Boat(hull);
    let (count, interval, group_interval, speed) = match hull {
        Hull::Skiff => (
            2,
            40,
            260 + (rng.unit() * 100.0) as u32,
            rng.range(0.2, 0.7),
        ),
        Hull::Barge => (1, 0, 520, rng.range(0.05, 0.25)),
    };
    Appearance {
        spawn: Spawn::Boat {
            hull,
            lane: rng.range(-0.55, 0.55),
            speed,
        },
        gun: pick(rng, unit.ground_guns()),
        count,
        interval,
        group_interval,
        first_delay: (rng.unit() * 160.0) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_stage_is_always_the_same() {
        assert_eq!(
            StagePlan::generate(3, 0, Ship::Plane),
            StagePlan::generate(3, 0, Ship::Plane)
        );
        assert_ne!(
            StagePlan::generate(3, 0, Ship::Plane),
            StagePlan::generate(4, 0, Ship::Plane)
        );
    }

    #[test]
    fn each_run_seed_gives_other_stages() {
        assert_eq!(
            StagePlan::generate(2, 77, Ship::Plane),
            StagePlan::generate(2, 77, Ship::Plane)
        );
        assert_ne!(
            StagePlan::generate(2, 77, Ship::Plane),
            StagePlan::generate(2, 78, Ship::Plane)
        );
        assert_ne!(
            StagePlan::generate(2, 77, Ship::Plane),
            StagePlan::generate(2, 0, Ship::Plane)
        );
    }

    #[test]
    fn a_stage_follows_the_parsec_structure() {
        let plan = StagePlan::generate(1, 0, Ship::Plane);
        assert_eq!(plan.sections.len(), SECTIONS);
        assert_eq!(plan.sections[0], Section::Intro);
        assert_eq!(plan.sections[MID_BOSS_SECTION], Section::MidBoss);
        assert_eq!(plan.sections[BOSS_SECTION], Section::Boss);
        let rushes = plan
            .sections
            .iter()
            .filter(|s| {
                matches!(s, Section::Waves(w)
                    if w.iter().all(|a| a.spawn.unit() == Unit::Flyer(Size::Middle)))
            })
            .count();
        assert_eq!(rushes, 1, "une seule ruée d'ennemis moyens");
    }

    fn units(plan: &StagePlan) -> Vec<Unit> {
        plan.sections
            .iter()
            .filter_map(|s| match s {
                Section::Waves(w) => Some(w),
                _ => None,
            })
            .flatten()
            .map(|a| a.spawn.unit())
            .collect()
    }

    /// Un plan de niveau dans le décor donné.
    fn plan_in(biome: Biome) -> StagePlan {
        (1..500)
            .map(|run| StagePlan::generate(3, run, Ship::Plane))
            .find(|p| p.terrain.biome == biome)
            .expect("tous les décors finissent par sortir")
    }

    #[test]
    fn boats_sail_the_water_and_tanks_drive_the_roads() {
        for biome in Biome::ALL {
            let units = units(&plan_in(biome));
            assert!(units.contains(&Unit::Turret));
            assert!(units.contains(&Unit::Helicopter));
            assert!(units.contains(&Unit::Tank), "{biome:?}");
            let boats = units.iter().any(|u| matches!(u, Unit::Boat(_)));
            assert_eq!(boats, biome.channel() == Channel::Water, "{biome:?}");
        }
    }

    #[test]
    fn the_beach_never_puts_anything_on_its_missing_right_shore() {
        let plan = plan_in(Biome::Beach);
        for s in &plan.sections {
            if let Section::Waves(w) = s {
                for a in w {
                    match a.spawn {
                        Spawn::Turret { side, .. }
                        | Spawn::Tank {
                            track: Track::Bank { side, .. },
                            ..
                        } => assert_eq!(side, Side::Left),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn each_ship_crosses_its_own_stages_and_the_butterfly_meets_crowds() {
        let plane = StagePlan::generate(3, 0, Ship::Plane);
        let butterfly = StagePlan::generate(3, 0, Ship::Butterfly);
        assert_ne!(plane, butterfly);
        assert_eq!(butterfly, StagePlan::generate(3, 0, Ship::Butterfly));
        let smallest_group = |plan: &StagePlan| {
            plan.sections
                .iter()
                .filter_map(|s| match s {
                    Section::Waves(w) => Some(w),
                    _ => None,
                })
                .flatten()
                .filter(|a| {
                    matches!(
                        a.spawn,
                        Spawn::Flyer {
                            size: Size::Small,
                            ..
                        }
                    )
                })
                .map(|a| a.count)
                .min()
                .unwrap()
        };
        assert!(smallest_group(&butterfly) >= 5);
        assert!(smallest_group(&plane) < 5);
    }

    #[test]
    fn difficulty_rises_then_keeps_speeding_up() {
        let ranks: Vec<f32> = (1..=12)
            .map(|n| StagePlan::generate(n, 0, Ship::Plane).rank)
            .collect();
        assert!(ranks.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(ranks[0], 0.0);
        assert_eq!(ranks[11], 1.0);
        assert!(
            StagePlan::generate(14, 0, Ship::Plane).speed_boost
                > StagePlan::generate(10, 0, Ship::Plane).speed_boost
        );
    }
}
