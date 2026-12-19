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

use std::sync::Arc;

use glam::Vec2;

use super::boss::BossPlan;
use super::enemy::{Hull, Size, Unit};
use super::hybrid::{FLIGHT_HYBRID_CHANCE, Motif, breed_flight};
use super::patterns::Pattern;
use super::rng::Rng;
use super::terrain::{Biome, Channel, Side, Terrain};
use super::{HALF_H, HALF_W};

pub const SECTIONS: usize = 10;
pub const MID_BOSS_SECTION: usize = 4;
pub const BOSS_SECTION: usize = 9;
/// Durée d'une section de vagues, en images.
pub const WAVE_FRAMES: u32 = 600;
pub const INTRO_FRAMES: u32 = 150;

/// Le bord par où entre un volant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Left,
    Right,
    Bottom,
}

/// Par où entre un volant : un bord, et la place le long de ce bord
/// (l'abscisse en haut et en bas, l'ordonnée sur les côtés).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub edge: Edge,
    pub at: f32,
}

/// Ceux qui n'entrent pas par le haut attendent un peu hors de l'écran,
/// annoncés par un chevron sur le bord : on ne les voit pas arriver
/// autrement.
pub const SIDE_ENTRY_WARNING: u32 = 50;

impl Entry {
    pub fn top(x: f32) -> Self {
        Self {
            edge: Edge::Top,
            at: x,
        }
    }

    /// Où il apparaît, juste hors de l'écran.
    pub fn start(self) -> Vec2 {
        const OUT: f32 = 24.0;
        match self.edge {
            Edge::Top => Vec2::new(self.at, HALF_H + OUT),
            Edge::Bottom => Vec2::new(self.at, -HALF_H - OUT),
            Edge::Left => Vec2::new(-HALF_W - OUT, self.at),
            Edge::Right => Vec2::new(HALF_W + OUT, self.at),
        }
    }

    /// L'orientation de ses motifs : ce qui, écrit pour entrer par le
    /// haut, descend, entre ici vers l'intérieur de l'écran. Renvoie le
    /// miroir et la rotation, en degrés dans le sens horaire. Le miroir
    /// rend symétriques ceux de droite et ceux de gauche.
    pub fn orientation(self) -> (bool, f32) {
        match self.edge {
            Edge::Top => (self.at > 0.0, 0.0),
            Edge::Left => (false, -90.0),
            Edge::Right => (true, 90.0),
            Edge::Bottom => (self.at < 0.0, 180.0),
        }
    }

    /// Son cap d'entrée, vers l'intérieur.
    pub fn heading(self) -> f32 {
        180.0 + self.orientation().1
    }

    /// Images d'attente, annoncé, avant d'entrer.
    pub fn warning(self) -> u32 {
        match self.edge {
            Edge::Top => 0,
            Edge::Left | Edge::Right | Edge::Bottom => SIDE_ENTRY_WARNING,
        }
    }
}

/// D'où vient un ennemi, et comment il bouge.
#[derive(Debug, Clone, PartialEq)]
pub enum Spawn {
    /// En vol, entré par un bord.
    Flyer {
        size: Size,
        movement: Motif,
        entry: Entry,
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
    pub fn unit(&self) -> Unit {
        match *self {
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
/// (0 en mode fixe).
pub fn stage_seed(number: u32, run: u64) -> u64 {
    (u64::from(number) * 10_007 + 4_391) ^ run.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

impl StagePlan {
    pub fn generate(number: u32, run: u64) -> Self {
        let mut rng = Rng::new(stage_seed(number, run));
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
                s => Section::Waves(waves(&mut rng, biome, s, s == rush, number)),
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
fn waves(rng: &mut Rng, biome: Biome, section: usize, rush: bool, stage: u32) -> Vec<Appearance> {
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
    let mut out: Vec<Appearance> = air.map(|size| flyer(rng, size, section, stage)).collect();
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

/// Par où entre un groupe de volants : le plus souvent par le haut, mais
/// aussi par les côtés, de plus en plus au fil des niveaux (un groupe sur
/// dix au niveau 1, un sur trois à partir du niveau 6), et, à partir du
/// niveau 2, par le bas (les petits seulement). Les moyens ne passent par
/// les côtés qu'à partir du niveau 3, et les gros entrent toujours par le
/// haut. Les côtés
/// restent dans le haut de l'écran, le bas près des bords : loin de
/// l'avion.
fn entry(rng: &mut Rng, size: Size, section: usize, stage: u32) -> Entry {
    let x = rng.range(-1.0, 1.0) * (HALF_W - 50.0);
    // Les moyens, plus coriaces, ne viennent des côtés qu'à partir du
    // niveau 3 ; seuls les petits viennent d'en bas.
    if size == Size::Large || section < 2 || (size == Size::Middle && stage < 3) {
        return Entry::top(x);
    }
    let side = (0.05 + 0.025 * stage as f32).min(0.18);
    let bottom = if stage >= 2 && size == Size::Small {
        0.12
    } else {
        0.0
    };
    let roll = rng.unit();
    let side_y = rng.range(0.1, 0.75) * HALF_H;
    if roll < side {
        Entry {
            edge: Edge::Left,
            at: side_y,
        }
    } else if roll < 2.0 * side {
        Entry {
            edge: Edge::Right,
            at: side_y,
        }
    } else if roll < 2.0 * side + bottom {
        Entry {
            edge: Edge::Bottom,
            at: x.signum() * rng.range(0.5, 0.85) * HALF_W,
        }
    } else {
        Entry::top(x)
    }
}

/// Un groupe de volants : sa trajectoire est parfois un hybride de deux
/// trajectoires de son gabarit.
fn flyer(rng: &mut Rng, size: Size, section: usize, stage: u32) -> Appearance {
    let movement = if rng.unit() < FLIGHT_HYBRID_CHANCE {
        breed_flight(&mut Rng::new(rng.next_u64()), size.moves())
            .map(|h| Motif::Hybrid(Arc::new(h)))
    } else {
        None
    }
    .unwrap_or_else(|| Motif::Pattern(pick(rng, size.moves())));
    let gun = pick(rng, size.guns());
    let entry = entry(rng, size, section, stage);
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
    Appearance {
        spawn: Spawn::Flyer {
            size,
            movement,
            entry,
        },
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
    fn flyers_enter_from_every_side_but_the_bottom_waits_for_stage_two() {
        let edges = |number: u32| -> Vec<(Size, Edge)> {
            (0..20)
                .flat_map(|run| StagePlan::generate(number, run).sections)
                .flat_map(|s| match s {
                    Section::Waves(w) => w,
                    _ => Vec::new(),
                })
                .filter_map(|a| match a.spawn {
                    Spawn::Flyer { size, entry, .. } => Some((size, entry.edge)),
                    _ => None,
                })
                .collect()
        };
        let first = edges(1);
        assert!(!first.iter().any(|(_, e)| *e == Edge::Bottom));
        let later = edges(4);
        for edge in [Edge::Top, Edge::Left, Edge::Right, Edge::Bottom] {
            assert!(later.iter().any(|(_, e)| *e == edge), "{edge:?}");
        }
        assert!(
            later
                .iter()
                .filter(|(s, _)| *s == Size::Large)
                .all(|(_, e)| *e == Edge::Top)
        );
    }

    #[test]
    fn an_entry_turns_its_patterns_toward_the_screen() {
        for (edge, at) in [
            (Edge::Top, 50.0),
            (Edge::Left, 100.0),
            (Edge::Right, 100.0),
            (Edge::Bottom, -150.0),
        ] {
            let entry = Entry { edge, at };
            let inward = crate::bulletml::direction_vec(entry.heading());
            // Le cap d'entrée pointe vers le centre de l'écran.
            assert!(inward.dot(-entry.start()) > 0.0, "{edge:?}");
        }
    }

    #[test]
    fn the_same_stage_is_always_the_same() {
        assert_eq!(StagePlan::generate(3, 0), StagePlan::generate(3, 0));
        assert_ne!(StagePlan::generate(3, 0), StagePlan::generate(4, 0));
    }

    #[test]
    fn each_run_seed_gives_other_stages() {
        assert_eq!(StagePlan::generate(2, 77), StagePlan::generate(2, 77));
        assert_ne!(StagePlan::generate(2, 77), StagePlan::generate(2, 78));
        assert_ne!(StagePlan::generate(2, 77), StagePlan::generate(2, 0));
    }

    #[test]
    fn a_stage_follows_the_parsec_structure() {
        let plan = StagePlan::generate(1, 0);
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
            .map(|run| StagePlan::generate(3, run))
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
    fn difficulty_rises_then_keeps_speeding_up() {
        let ranks: Vec<f32> = (1..=12).map(|n| StagePlan::generate(n, 0).rank).collect();
        assert!(ranks.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(ranks[0], 0.0);
        assert_eq!(ranks[11], 1.0);
        assert!(StagePlan::generate(14, 0).speed_boost > StagePlan::generate(10, 0).speed_boost);
    }
}
