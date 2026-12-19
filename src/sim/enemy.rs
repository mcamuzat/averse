//! Les ennemis des vagues. Ceux qui volent ont une trajectoire et un tir,
//! chacun décrit par un motif BulletML, comme dans Parsec47 ; l'hélicoptère,
//! lui, tourne son canon vers le joueur. Ceux d'en bas suivent le décor :
//! les tourelles sont plantées sur les rives, les bateaux descendent l'eau,
//! les tanks roulent sur la route ou le long des rives, et leurs canons
//! pivotent vers le joueur.

use glam::Vec2;

use super::hybrid::Motif;
use super::patterns::Pattern;
use super::stage::{Appearance, Entry, Spawn, Track};
use super::terrain::{Side, Terrain};
use crate::bulletml::{Mover, Runner, direction_vec};

/// Gabarit d'un ennemi volant ; sert aussi de « poids » aux autres pour le
/// son, la couleur et la force des explosions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    Small,
    Middle,
    Large,
}

impl Size {
    pub fn hp(self) -> f32 {
        match self {
            Size::Small => 3.0,
            Size::Middle => 28.0,
            Size::Large => 110.0,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Size::Small => 9.0,
            Size::Middle => 16.0,
            Size::Large => 26.0,
        }
    }

    pub fn score(self) -> u64 {
        match self {
            Size::Small => 100,
            Size::Middle => 1_000,
            Size::Large => 3_000,
        }
    }

    pub fn moves(self) -> &'static [Pattern] {
        match self {
            Size::Small => &[
                Pattern::MoveDive,
                Pattern::MoveSwoop,
                Pattern::MoveZigzag,
                Pattern::MoveLoop,
                Pattern::MoveWeave,
            ],
            Size::Middle => &[
                Pattern::MoveHover,
                Pattern::MoveDive,
                Pattern::MoveStrafe,
                Pattern::MoveOrbit,
            ],
            Size::Large => &[Pattern::MoveHover, Pattern::MoveOrbit],
        }
    }

    pub fn guns(self) -> &'static [Pattern] {
        match self {
            // Les petits : grains de riz, flèches, étoiles, et parfois une
            // grosse boule, lente et large.
            Size::Small => &[
                Pattern::SmallAimed,
                Pattern::SmallTrio,
                Pattern::SmallHeavy,
                Pattern::SmallTwin,
            ],
            Size::Middle => &[
                Pattern::MiddleRing,
                Pattern::MiddleStream,
                Pattern::TurretSpread,
            ],
            Size::Large => &[
                Pattern::LargeSpiral,
                Pattern::MiddleRing,
                Pattern::BossLattice,
            ],
        }
    }
}

/// Coque d'un bateau.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hull {
    /// Petit bateau de papier, un seul canon.
    Skiff,
    /// Grande barge, un canon à l'avant et un à l'arrière.
    Barge,
}

impl Hull {
    /// Demi-longueur et demi-largeur de la coque.
    pub fn half_size(self) -> Vec2 {
        match self {
            Hull::Skiff => Vec2::new(10.0, 18.0),
            Hull::Barge => Vec2::new(14.0, 30.0),
        }
    }
}

/// Ce qu'est un ennemi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    Flyer(Size),
    /// Un hélicoptère, qui vole sur place et vise.
    Helicopter,
    Boat(Hull),
    Turret,
    /// Un tank, sur la route ou sur une rive.
    Tank,
}

impl Unit {
    /// Le fusil à rayon du mode sniper : un coup pour les petits, deux
    /// pour les moyens, trois en éventail pour les gros ; un coup pour les
    /// unités au sol et les hélicoptères.
    pub fn raygun(self) -> Pattern {
        match self {
            Unit::Flyer(Size::Middle) => Pattern::SniperDouble,
            Unit::Flyer(Size::Large) | Unit::Boat(Hull::Barge) => Pattern::SniperFan,
            Unit::Flyer(Size::Small)
            | Unit::Helicopter
            | Unit::Boat(Hull::Skiff)
            | Unit::Turret
            | Unit::Tank => Pattern::SniperSingle,
        }
    }

    pub fn hp(self) -> f32 {
        match self {
            Unit::Flyer(size) => size.hp(),
            Unit::Helicopter => 22.0,
            Unit::Boat(Hull::Skiff) => 10.0,
            Unit::Boat(Hull::Barge) => 70.0,
            Unit::Turret => 14.0,
            Unit::Tank => 16.0,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Unit::Flyer(size) => size.radius(),
            Unit::Helicopter => 13.0,
            Unit::Boat(Hull::Skiff) => 12.0,
            Unit::Boat(Hull::Barge) => 22.0,
            Unit::Turret | Unit::Tank => 12.0,
        }
    }

    pub fn score(self) -> u64 {
        match self {
            Unit::Flyer(size) => size.score(),
            Unit::Helicopter => 800,
            Unit::Boat(Hull::Skiff) => 300,
            Unit::Boat(Hull::Barge) => 2_500,
            Unit::Turret => 500,
            Unit::Tank => 600,
        }
    }

    /// Le gabarit équivalent, pour le son, la couleur et l'explosion.
    pub fn weight(self) -> Size {
        match self {
            Unit::Flyer(size) => size,
            Unit::Boat(Hull::Skiff) => Size::Small,
            Unit::Turret | Unit::Tank | Unit::Helicopter => Size::Middle,
            Unit::Boat(Hull::Barge) => Size::Large,
        }
    }

    /// Seuls les ennemis volants peuvent percuter l'avion ; les autres sont
    /// en bas, sur l'eau ou sur la terre.
    pub fn airborne(self) -> bool {
        matches!(self, Unit::Flyer(_) | Unit::Helicopter)
    }

    /// Les canons qui pivotent vers le joueur : tous, sauf ceux des volants
    /// en papier, qui tirent dans l'axe de leur vol.
    pub fn tracks_player(self) -> bool {
        !matches!(self, Unit::Flyer(_))
    }

    /// Les tirs possibles des ennemis qui visent.
    pub fn ground_guns(self) -> &'static [Pattern] {
        match self {
            Unit::Flyer(size) => size.guns(),
            Unit::Helicopter => &[
                Pattern::SmallAimed,
                Pattern::TurretBurst,
                Pattern::SmallTrio,
            ],
            Unit::Tank => &[
                Pattern::TurretBurst,
                Pattern::SmallAimed,
                Pattern::TurretSpread,
            ],
            Unit::Boat(Hull::Skiff) => &[
                Pattern::SmallAimed,
                Pattern::TurretBurst,
                Pattern::BoatBroadside,
            ],
            Unit::Boat(Hull::Barge) => &[Pattern::BoatBroadside, Pattern::TurretSpread],
            Unit::Turret => &[
                Pattern::TurretBurst,
                Pattern::TurretSpread,
                Pattern::SmallTrio,
            ],
        }
    }

    /// Emplacement des canons, dans le repère de l'ennemi : x vers sa
    /// droite, y vers l'avant.
    pub fn mounts(self) -> &'static [Vec2] {
        const CENTER: [Vec2; 1] = [Vec2::ZERO];
        const BOW_AND_STERN: [Vec2; 2] = [Vec2::new(0.0, 13.0), Vec2::new(0.0, -13.0)];
        match self {
            Unit::Boat(Hull::Barge) => &BOW_AND_STERN,
            Unit::Flyer(_)
            | Unit::Helicopter
            | Unit::Boat(Hull::Skiff)
            | Unit::Turret
            | Unit::Tank => &CENTER,
        }
    }
}

/// Comment un ennemi se déplace.
#[derive(Debug, Clone)]
pub enum Motion {
    /// Trajectoire BulletML (ennemis volants).
    Pattern(Runner),
    /// Fixé au décor, qui défile.
    Anchored,
    /// Dans un couloir du chenal (le courant pour un bateau, la route pour
    /// un tank) : `lane` de −1 (berge gauche) à 1 (berge droite), `speed` en
    /// plus du défilement.
    Lane { lane: f32, speed: f32 },
    /// Sur une rive, à `inset` pixels du bord, `speed` en plus du défilement.
    Bank { side: Side, inset: f32, speed: f32 },
}

/// Un canon : son emplacement, l'angle vers lequel il pointe, son tir.
#[derive(Debug, Clone)]
pub struct Gun {
    pub offset: Vec2,
    /// Direction BulletML, en degrés (0 vers le haut, 180 vers le bas).
    pub facing: f32,
    pub runner: Runner,
}

#[derive(Debug, Clone)]
pub struct Enemy {
    /// Identifiant unique dans le niveau, pour le verrouillage.
    pub id: u32,
    pub unit: Unit,
    /// Position et cap (vers le bas pour ceux qui entrent par le haut).
    pub mover: Mover,
    pub hp: f32,
    pub flash: u32,
    pub age: u32,
    /// Vrai une fois entré dans l'aire de jeu : il peut ensuite en sortir.
    pub entered: bool,
    pub motion: Motion,
    pub guns: Vec<Gun>,
    /// Abattu, il tire un dernier coup droit sur l'avion.
    pub avenger: bool,
    raygun: bool,
    /// Images à attendre, annoncé sur le bord, avant d'entrer.
    pub hold: u32,
    /// Miroir et rotation de ses motifs (voir [`Entry::orientation`]).
    mirror: bool,
    turn: f32,
}

impl Enemy {
    fn with(unit: Unit, pos: Vec2, motion: Motion, gun: Pattern, mirror: bool) -> Self {
        Self::oriented(unit, pos, motion, gun, (mirror, 0.0))
    }

    /// Un ennemi dont les canons tirent orientés : `(miroir, rotation)`.
    fn oriented(
        unit: Unit,
        pos: Vec2,
        motion: Motion,
        gun: Pattern,
        (mirror, turn): (bool, f32),
    ) -> Self {
        let guns = unit
            .mounts()
            .iter()
            .enumerate()
            .map(|(i, &offset)| Gun {
                offset,
                facing: 180.0,
                // Deux canons sur une coque : le second tire en miroir.
                runner: Runner::turned(gun.program(), mirror ^ (i % 2 == 1), turn),
            })
            .collect();
        Self {
            id: 0,
            unit,
            // Tournés vers le bas, ou vers l'intérieur de l'écran.
            mover: Mover::new(pos, 180.0 + turn, 0.0),
            hp: unit.hp(),
            flash: 0,
            age: 0,
            entered: false,
            motion,
            guns,
            avenger: false,
            raygun: false,
            hold: 0,
            mirror,
            turn,
        }
    }

    /// Un ennemi volant, mené par une trajectoire BulletML.
    pub fn flyer(size: Size, pos: Vec2, movement: Pattern, gun: Pattern, mirror: bool) -> Self {
        let motion = Motion::Pattern(Runner::new(movement.program(), mirror));
        Self::with(Unit::Flyer(size), pos, motion, gun, mirror)
    }

    /// Un volant qui entre par un bord ; sa trajectoire et son tir sont
    /// tournés vers l'intérieur de l'écran.
    pub fn entering(size: Size, entry: Entry, movement: &Motif, gun: Pattern) -> Self {
        let (mirror, turn) = entry.orientation();
        let motion = Motion::Pattern(Runner::turned(movement.program(), mirror, turn));
        let mut e = Self::oriented(
            Unit::Flyer(size),
            entry.start(),
            motion,
            gun,
            (mirror, turn),
        );
        e.hold = entry.warning();
        e
    }

    /// L'ennemi d'une apparition, en haut de l'écran. `scroll` situe l'écran
    /// dans le décor. Une tourelle qui tomberait dans l'eau n'apparaît pas.
    pub fn spawn(a: &Appearance, terrain: &Terrain, scroll: f32) -> Option<Self> {
        let y = super::HALF_H + 24.0;
        let world = y + scroll;
        Some(match &a.spawn {
            Spawn::Flyer {
                size,
                movement,
                entry,
            } => Self::entering(*size, *entry, movement, a.gun),
            &Spawn::Helicopter { movement, x } => Self::with(
                Unit::Helicopter,
                Vec2::new(x, y),
                Motion::Pattern(Runner::new(movement.program(), x > 0.0)),
                a.gun,
                x > 0.0,
            ),
            &Spawn::Boat { hull, lane, speed } => Self::with(
                Unit::Boat(hull),
                Vec2::new(terrain.river_x(lane, world), y),
                Motion::Lane { lane, speed },
                a.gun,
                lane > 0.0,
            ),
            &Spawn::Tank {
                track: Track::Lane(lane),
                speed,
            } => Self::with(
                Unit::Tank,
                Vec2::new(terrain.river_x(lane, world), y),
                Motion::Lane { lane, speed },
                a.gun,
                lane > 0.0,
            ),
            &Spawn::Tank {
                track: Track::Bank { side, inset },
                speed,
            } => Self::with(
                Unit::Tank,
                Vec2::new(terrain.shore_x(side, inset, world)?, y),
                Motion::Bank { side, inset, speed },
                a.gun,
                side == Side::Right,
            ),
            &Spawn::Turret { side, inset } => Self::with(
                Unit::Turret,
                Vec2::new(terrain.shore_x(side, inset, world)?, y),
                Motion::Anchored,
                a.gun,
                side == Side::Right,
            ),
        })
    }

    /// En mode sniper, ses canons tirent au fusil à rayon.
    pub fn take_raygun(&mut self) {
        self.raygun = true;
        let pattern = self.unit.raygun();
        for (i, gun) in self.guns.iter_mut().enumerate() {
            gun.runner = Runner::turned(pattern.program(), self.mirror ^ (i % 2 == 1), self.turn);
        }
    }

    /// Tire-t-il au fusil à rayon ?
    pub fn uses_raygun(&self) -> bool {
        self.raygun
    }

    /// Position d'un canon à l'écran.
    pub fn gun_pos(&self, gun: &Gun) -> Vec2 {
        let forward = direction_vec(self.mover.direction);
        // La droite de l'ennemi : l'avant tourné d'un quart de tour horaire.
        let right = Vec2::new(forward.y, -forward.x);
        self.mover.pos + right * gun.offset.x + forward * gun.offset.y
    }
}
