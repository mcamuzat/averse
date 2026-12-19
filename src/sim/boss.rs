//! Les boss, générés à la manière de rRootage : un corps dont la taille
//! grandit avec le niveau, des groupes de tourelles symétriques (la tourelle
//! de gauche tire en miroir de celle de droite), et plusieurs phases dont
//! chacune tire au hasard les attaques de chaque tourelle.
//!
//! Le corps prend l'une de huit formes : une machine volante assemblée au
//! hasard (`Frame`), un grand
//! navire qui remonte la rivière, un train arrêté sur un pont (chaque wagon
//! est une phase, la locomotive la dernière), et, selon le décor, un crabe
//! géant qui arpente la plage, un dragon ou une araignée géante au château,
//! un aigle au-dessus du canyon, un serpent dans la forêt, qui fonce sur
//! l'avion.
//!
//! Comme dans Touhou, les phases alternent : une attaque tirée au hasard
//! par les tourelles, puis une spell card écrite à la main (`spell`).

use std::collections::VecDeque;
use std::sync::Arc;

use glam::Vec2;

use super::hybrid::{HYBRID_CHANCE, Motif, breed};
use super::patterns::Pattern;
use super::rng::Rng;
use super::spell::SpellCard;
use super::terrain::{Biome, Channel};
use super::{HALF_H, HALF_W};
use crate::bulletml::{Ctx, Mover, Runner, Shot};

/// Hauteur de repos du boss.
const HOME_Y: f32 = HALF_H * 0.5;
const ENTRY_SPEED: f32 = 2.0;
/// Pause entre deux phases, en images, pendant laquelle le boss ne tire pas.
pub const PHASE_PAUSE: u32 = 70;

#[derive(Debug, Clone, PartialEq)]
pub struct PhasePlan {
    /// Une attaque par groupe de tourelles (la paire gauche/droite).
    pub attacks: Vec<Motif>,
    /// Tourelle centrale, à l'avant du corps.
    pub center: Option<Pattern>,
    /// Une spell card remplace les attaques des tourelles.
    pub spell: Option<SpellCard>,
    /// Points de vie de la phase.
    pub hp: f32,
    /// Délai avant que la phase ne se termine d'elle-même, sans prime.
    pub frames: u32,
    /// Les assistants de la phase, postés autour de l'écran.
    pub helpers: Vec<HelperPlan>,
}

/// Le poste d'un assistant : où il se tient à l'écran, et comment ses
/// motifs sont orientés pour tirer vers l'intérieur (voir
/// [`Runner::turned`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post {
    pub at: Vec2,
    pub mirror: bool,
    pub turn: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HelperPlan {
    pub post: Post,
    pub attack: Pattern,
}

/// Un assistant du boss : un satellite indestructible, que les tirs de
/// l'avion traversent. Il sort du boss au début d'une phase, gagne son
/// poste sur un bord ou au milieu de l'écran, et tire de là : les tirs du
/// boss ne viennent plus seulement du haut.
#[derive(Debug, Clone)]
pub struct Helper {
    pub pos: Vec2,
    pub post: Post,
    pub runner: Runner,
}

impl Helper {
    /// Arrivé à son poste.
    pub fn posted(&self) -> bool {
        self.pos.distance(self.post.at) < 1.0
    }
}

/// Vitesse d'un assistant qui rejoint son poste, par image.
const HELPER_SPEED: f32 = 5.0;
/// Un assistant ne tire pas sur un avion plus près que cela de lui.
pub const HELPER_SAFE_DISTANCE: f32 = 80.0;

/// Les attaques des assistants : légères, aucune à lasers.
const HELPER_ATTACKS: [Pattern; 8] = [
    Pattern::TurretBurst,
    Pattern::TurretSpread,
    Pattern::SmallTrio,
    Pattern::MiddleStream,
    Pattern::MiddleRing,
    Pattern::BossNeedle,
    Pattern::BossSine,
    Pattern::BossHook,
];

/// Une paire d'assistants symétriques : sur les côtés (tirant vers
/// l'intérieur), dans les coins du bas (tirant vers le haut), ou à
/// mi-hauteur (tirant vers le bas).
fn helper_pair(rng: &mut Rng) -> Vec<HelperPlan> {
    let attack = pick(rng, &HELPER_ATTACKS);
    let roll = rng.unit();
    let posts = if roll < 0.45 {
        let y = rng.range(-0.15, 0.45) * HALF_H;
        [
            Post {
                at: Vec2::new(-HALF_W + 18.0, y),
                mirror: false,
                turn: -90.0,
            },
            Post {
                at: Vec2::new(HALF_W - 18.0, y),
                mirror: true,
                turn: 90.0,
            },
        ]
    } else if roll < 0.75 {
        let at = Vec2::new(HALF_W - 26.0, -HALF_H + 26.0);
        [
            Post {
                at: Vec2::new(-at.x, at.y),
                mirror: true,
                turn: 180.0,
            },
            Post {
                at,
                mirror: false,
                turn: 180.0,
            },
        ]
    } else {
        let at = Vec2::new(
            rng.range(0.35, 0.65) * HALF_W,
            rng.range(-0.05, 0.2) * HALF_H,
        );
        [
            Post {
                at: Vec2::new(-at.x, at.y),
                mirror: false,
                turn: 0.0,
            },
            Post {
                at,
                mirror: true,
                turn: 0.0,
            },
        ]
    };
    posts
        .into_iter()
        .map(|post| HelperPlan { post, attack })
        .collect()
}

/// Les phases d'attaque qui ont des assistants : celles du grand boss à
/// partir de la deuxième dès le niveau 2, et toutes dès le niveau 6 ; la
/// dernière du boss intermédiaire à partir du niveau 4.
fn has_helpers(stage: u32, big: bool, phase: usize, attack_count: usize) -> bool {
    if big {
        (stage >= 2 && phase >= 1) || stage >= 6
    } else {
        stage >= 4 && phase + 1 == attack_count
    }
}

/// La forme du corps d'un boss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Une machine volante, assemblée au hasard comme les boss de
    /// rRootage : un noyau polygonal, des ailes et des bras symétriques
    /// (`Frame`).
    Machine,
    /// Un grand navire sur la rivière, qu'on survole.
    Ship,
    /// Un train sur un pont : le décor s'arrête, un wagon par phase.
    Train,
    /// Un crabe géant, qui marche de côté le long de la plage ; ses pinces
    /// portent la première paire de tourelles.
    Crab,
    /// Une araignée géante, qui arpente la cour du château.
    Spider,
    /// Un dragon, qui vole en traînant son long corps derrière lui.
    Dragon,
    /// Un aigle, qui plane en huit au-dessus du canyon ; ses ailes portent
    /// les tourelles.
    Eagle,
    /// Un serpent dressé, capuchon ouvert, dont le corps suit le chemin de
    /// la tête ; de temps en temps, il se ramasse et fonce sur l'avion.
    Snake,
    /// Une grue en papier, au Japon, qui plane en larges courbes ; ses
    /// ailes portent les tourelles.
    Crane,
    /// Un grand éventail plié, au Japon, qui s'ouvre vers le bas et se
    /// balance ; les tourelles sont sur son bord.
    Fan,
    /// Une chauve-souris géante, dans la jungle mexicaine, au vol
    /// heurté ; ses ailes portent les tourelles.
    Bat,
    /// Un sphinx couché dans le désert égyptien, la tête vers l'avion ;
    /// ses yeux lancent des rayons.
    Sphinx,
}

/// L'éventail s'ouvre vers le bas depuis un pivot en haut du corps, d'un
/// demi-angle `FAN_OPEN` (en radians) de part et d'autre de la verticale.
pub const FAN_OPEN: f32 = 1.0;

/// Un point de l'éventail, relatif au centre du boss : à l'angle `angle`
/// de la verticale, à la fraction `reach` du rayon.
pub fn fan_point(half: Vec2, angle: f32, reach: f32) -> Vec2 {
    let pivot = Vec2::new(0.0, 0.8 * half.y);
    pivot + Vec2::new(angle.sin(), -angle.cos()) * 1.7 * half.y * reach
}

impl Form {
    /// Ceux qui peuvent percuter l'avion : ceux qui volent, et le serpent
    /// qui se jette sur lui.
    pub fn rams(self) -> bool {
        matches!(
            self,
            Form::Machine
                | Form::Dragon
                | Form::Eagle
                | Form::Snake
                | Form::Crane
                | Form::Fan
                | Form::Bat
        )
    }

    /// Ceux dont le corps suit le chemin de la tête.
    fn trails(self) -> bool {
        matches!(self, Form::Dragon | Form::Snake)
    }
}

impl Form {
    /// L'attaque signature d'un monstre, tirée de sa gueule à chaque phase :
    /// des bulles pour le crabe, une toile pour l'araignée, du feu pour le
    /// dragon, des plumes pour l'aigle, du venin pour le serpent.
    pub fn signature(self) -> Option<Pattern> {
        match self {
            Form::Crab => Some(Pattern::BossBubbles),
            Form::Spider => Some(Pattern::BossWeb),
            Form::Dragon => Some(Pattern::BossFlame),
            Form::Eagle => Some(Pattern::BossFeathers),
            Form::Snake => Some(Pattern::BossVenom),
            Form::Crane => Some(Pattern::BossCraneWings),
            Form::Fan => Some(Pattern::BossFanGust),
            Form::Bat => Some(Pattern::BossEcho),
            Form::Sphinx => Some(Pattern::BossSphinxGaze),
            Form::Machine | Form::Ship | Form::Train => None,
        }
    }

    /// Où est la tourelle centrale, en demi-tailles du corps : la gueule des
    /// monstres, l'avant des autres.
    pub fn mouth(self) -> Vec2 {
        Vec2::new(
            0.0,
            match self {
                Form::Crab => -0.9,
                Form::Spider => -0.95,
                Form::Dragon => -1.3,
                Form::Eagle => -0.95,
                Form::Snake => -1.0,
                Form::Crane => -1.2,
                Form::Fan => -0.85,
                Form::Bat => -0.7,
                Form::Sphinx => -1.0,
                Form::Machine | Form::Ship | Form::Train => -0.6,
            },
        )
    }
}

/// Positions retenues pour le corps du dragon et du serpent, une par image.
pub const TRAIL: usize = 240;

/// Repos du serpent entre deux ruées, en images.
const LUNGE_REST: u32 = 260;
/// Vitesse de la ruée, puis du retour, en unités par image.
const STRIKE_SPEED: f32 = 7.5;
const RETURN_SPEED: f32 = 3.0;

/// La ruée du serpent : il se ramasse en visant l'avion, fonce vers le
/// point visé, puis revient à sa place. Les autres boss restent au repos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lunge {
    /// Il ondule ; la prochaine ruée dans `wait` images.
    Rest { wait: u32 },
    /// Il se ramasse en visant `at` ; il part dans `left` images.
    Coil { at: Vec2, left: u32 },
    /// Il fonce vers `at`.
    Strike { at: Vec2 },
    /// Il revient à sa place.
    Return,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BossPlan {
    pub big: bool,
    pub form: Form,
    /// Demi-axes de l'ellipse du corps.
    pub half_size: Vec2,
    /// Position des tourelles du côté droit ; le côté gauche est symétrique.
    pub turrets: Vec<Vec2>,
    pub phases: Vec<PhasePlan>,
    /// Teinte du corps, dans [0, 1).
    pub hue: f32,
    /// L'ossature d'une machine ; aucune pour les autres formes.
    pub frame: Option<Frame>,
}

/// L'ossature d'une machine, tirée au hasard à la manière de rRootage (le
/// principe seulement) : un noyau polygonal qui tourne, une quille au
/// milieu, des ailes, et un bras jusqu'à chaque tourelle, au bout duquel
/// elle repose dans une nacelle. Les plaques sont celles du côté droit, en
/// coordonnées relatives au centre ; le côté gauche est leur miroir.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Nombre de côtés du noyau.
    pub core_sides: usize,
    pub core_radius: f32,
    /// Des quadrilatères : deux coins à la base, deux à la pointe, dans
    /// l'ordre du contour. Le pli va du milieu de la base à celui de la
    /// pointe.
    pub plates: Vec<[Vec2; 4]>,
}

impl Frame {
    fn generate(rng: &mut Rng, half: Vec2, turrets: &[Vec2]) -> Self {
        let core_sides = [5, 6, 8][((rng.unit() * 3.0) as usize).min(2)];
        let core_radius = half.y * rng.range(0.42, 0.58);
        // Tout reste à peu près dans l'ellipse du corps, qui sert aux
        // collisions.
        let fit = |p: Vec2| {
            Vec2::new(
                p.x.clamp(0.0, half.x * 1.05),
                p.y.clamp(-half.y * 1.15, half.y * 1.15),
            )
        };
        let plate = |base: Vec2, tip: Vec2, base_w: f32, tip_w: f32| {
            let side = (tip - base).normalize_or(Vec2::X).perp();
            [
                fit(base - side * base_w * 0.5),
                fit(tip - side * tip_w * 0.5),
                fit(tip + side * tip_w * 0.5),
                fit(base + side * base_w * 0.5),
            ]
        };
        let mut plates = Vec::new();
        // La quille : collée à l'axe, avec son miroir elle fait un long
        // hexagone de haut en bas.
        let keel_w = half.x * rng.range(0.3, 0.5);
        plates.push([
            Vec2::new(0.0, half.y * rng.range(0.85, 1.1)),
            Vec2::new(keel_w, half.y * rng.range(0.3, 0.6)),
            Vec2::new(keel_w, -half.y * rng.range(0.4, 0.7)),
            Vec2::new(0.0, -half.y * rng.range(0.9, 1.15)),
        ]);
        // Les ailes, du noyau vers l'extérieur : balayées vers l'arrière,
        // tendues sur le côté ou dressées vers l'avant.
        let wings = 2 + usize::from(rng.unit() < 0.5);
        for _ in 0..wings {
            let dir = Vec2::from_angle(rng.range(-0.8, 0.9));
            let base = dir * core_radius * 0.5;
            let tip = base
                + dir * half.x * rng.range(0.55, 1.0)
                + dir.perp() * half.y * rng.range(-0.35, 0.35);
            let base_w = half.y * rng.range(0.4, 0.75);
            plates.push(plate(base, tip, base_w, base_w * rng.range(0.3, 1.0)));
        }
        // Un bras jusqu'à chaque tourelle, et sa nacelle.
        for &t in turrets {
            let dir = t.normalize_or(Vec2::X);
            plates.push(plate(dir * core_radius * 0.6, t, 8.0, 5.0));
            let pod = 9.0;
            plates.push(plate(t - dir * pod, t + dir * pod, pod * 1.2, pod * 0.5));
        }
        Self {
            core_sides,
            core_radius,
            plates,
        }
    }

    /// Toutes les plaques, chacune suivie de son miroir à gauche : dans
    /// l'ordre où les dessiner, des plus profondes aux nacelles.
    pub fn both_sides(&self) -> impl Iterator<Item = [Vec2; 4]> + '_ {
        let mirror = |p: Vec2| Vec2::new(-p.x, p.y);
        self.plates
            .iter()
            .flat_map(move |&q| [q, [mirror(q[3]), mirror(q[2]), mirror(q[1]), mirror(q[0])]])
    }
}

fn pick(rng: &mut Rng, items: &[Pattern]) -> Pattern {
    items[((rng.unit() * items.len() as f32) as usize).min(items.len() - 1)]
}

impl BossPlan {
    /// `taken` : les cartes déjà données dans le niveau, que ce boss ne
    /// recevra pas.
    pub fn generate(
        rng: &mut Rng,
        stage: u32,
        big: bool,
        biome: Biome,
        taken: &[SpellCard],
    ) -> Self {
        let growth = stage.saturating_sub(1) as f32;
        // De temps en temps, un navire s'il y a de l'eau ; pour un grand boss,
        // parfois un train. La plage et le château ont leurs propres monstres.
        let roll = rng.unit();
        let water = biome.channel() == Channel::Water;
        let form = match (big, biome) {
            (true, Biome::Beach) => Form::Crab,
            (true, Biome::Canyon) if roll < 0.5 => Form::Eagle,
            (true, Biome::Forest) if roll < 0.5 => Form::Snake,
            (true, Biome::Castle) if roll < 0.5 => Form::Dragon,
            (true, Biome::Castle) => Form::Spider,
            (true, Biome::Japan) if roll < 0.4 => Form::Crane,
            (true, Biome::Japan) if roll < 0.8 => Form::Fan,
            (true, Biome::Jungle) if roll < 0.55 => Form::Bat,
            (true, Biome::Egypt) if roll < 0.6 => Form::Sphinx,
            (true, _) if roll < 0.4 => Form::Machine,
            (true, _) if roll < 0.7 && water => Form::Ship,
            (true, _) if roll < 0.7 => Form::Machine,
            (true, _) => Form::Train,
            (false, _) if roll < 0.65 || !water => Form::Machine,
            (false, _) => Form::Ship,
        };
        // Un supplément de taille qui croît avec le niveau, plafonné.
        let extra = rng.unit() * (growth * 6.0).min(30.0);
        let half_size = match (form, big) {
            (Form::Machine, true) => Vec2::new(
                85.0 + rng.unit() * (growth * 8.0).min(60.0),
                42.0 + rng.unit() * (growth * 5.0).min(35.0),
            ),
            (Form::Machine, false) => Vec2::new(55.0 + rng.unit() * 10.0, 28.0 + rng.unit() * 6.0),
            (Form::Ship, true) => Vec2::new(
                46.0 + rng.unit() * 10.0,
                105.0 + rng.unit() * (growth * 6.0).min(30.0),
            ),
            (Form::Ship, false) => Vec2::new(34.0 + rng.unit() * 6.0, 72.0 + rng.unit() * 10.0),
            (Form::Train, _) => Vec2::new(70.0 + rng.unit() * 10.0, 22.0 + rng.unit() * 4.0),
            (Form::Crab, _) => Vec2::new(78.0 + extra, 46.0 + extra * 0.5),
            (Form::Spider, _) => Vec2::new(46.0 + extra * 0.5, 54.0 + extra * 0.5),
            (Form::Dragon, _) => Vec2::new(46.0 + extra * 0.5, 38.0 + extra * 0.3),
            (Form::Eagle, _) => Vec2::new(44.0 + extra * 0.4, 36.0 + extra * 0.3),
            // La tête et son capuchon ; le corps suit derrière.
            (Form::Snake, _) => Vec2::new(30.0 + extra * 0.3, 32.0 + extra * 0.3),
            (Form::Crane, _) => Vec2::new(40.0 + extra * 0.4, 34.0 + extra * 0.3),
            // Assez large pour l'éventail grand ouvert.
            (Form::Fan, _) => Vec2::new(58.0 + extra * 0.4, 40.0 + extra * 0.3),
            (Form::Bat, _) => Vec2::new(34.0 + extra * 0.4, 30.0 + extra * 0.3),
            // Couché tout en long, la tête en bas.
            (Form::Sphinx, _) => Vec2::new(44.0 + extra * 0.4, 62.0 + extra * 0.4),
        };
        let groups = if big {
            // Un monstre crache déjà son attaque signature : une paire de
            // tourelles de moins.
            let monster = usize::from(form.signature().is_some());
            2 + (stage / 2).min(2) as usize - monster
        } else {
            // Le boss intermédiaire commence avec une paire de tourelles et
            // en gagne une au niveau 3, puis au niveau 6.
            1 + (stage / 3).min(2) as usize
        };
        // Comme dans rRootage : les groupes s'échelonnent de haut en bas, à
        // une distance de l'axe tirée au hasard.
        let turrets: Vec<Vec2> = (0..groups)
            .map(|i| {
                let k = (i as f32 + 1.0) / (groups as f32 + 1.0);
                match form {
                    // Un wagon est long et plat : ses tourelles s'alignent
                    // sur sa longueur.
                    Form::Train => Vec2::new(
                        (0.15 + 0.75 * k) * half_size.x,
                        rng.range(-0.4, 0.4) * half_size.y,
                    ),
                    // Sur un navire, elles restent sur le pont.
                    Form::Ship => Vec2::new(
                        rng.range(0.3, 0.65) * half_size.x,
                        (2.0 * k - 1.0) * half_size.y * 0.75,
                    ),
                    Form::Machine => Vec2::new(
                        rng.range(0.35, 1.0) * half_size.x,
                        -half_size.y + k * 2.0 * half_size.y,
                    ),
                    // La première paire au bout des pinces, à l'avant ; les
                    // autres sur la carapace.
                    Form::Crab if i == 0 => Vec2::new(1.25 * half_size.x, -1.05 * half_size.y),
                    Form::Crab => Vec2::new(
                        rng.range(0.3, 0.7) * half_size.x,
                        (1.4 * k - 0.6) * half_size.y,
                    ),
                    // Sur le dos de l'abdomen, en arrière de la tête.
                    Form::Spider => Vec2::new(
                        rng.range(0.25, 0.6) * half_size.x,
                        (1.1 * k - 0.15) * half_size.y,
                    ),
                    // Le long des ailes, de l'épaule vers la pointe.
                    Form::Dragon => Vec2::new((0.9 + 1.1 * k) * half_size.x, 0.15 * half_size.y),
                    Form::Eagle => Vec2::new((0.8 + 1.2 * k) * half_size.x, -0.1 * half_size.y),
                    // Sur le bord du capuchon, de haut en bas.
                    Form::Snake => Vec2::new(
                        rng.range(0.75, 0.95) * half_size.x,
                        (0.9 * k - 0.4) * half_size.y,
                    ),
                    Form::Crane => Vec2::new((0.8 + 1.2 * k) * half_size.x, -0.05 * half_size.y),
                    Form::Bat => Vec2::new((0.7 + 1.2 * k) * half_size.x, 0.0),
                    // Sur le bord de l'éventail, du milieu vers l'extérieur.
                    Form::Fan => fan_point(half_size, (0.3 + 0.6 * k) * FAN_OPEN, 0.9),
                    // Sur le dos et les pattes avant.
                    Form::Sphinx => Vec2::new(
                        rng.range(0.25, 0.45) * half_size.x,
                        (1.6 * k - 0.9) * half_size.y,
                    ),
                }
            })
            .collect();
        // Chaque phase d'attaque est suivie d'une spell card : l'ordre de
        // Touhou, attaque puis carte, et la dernière phase est une carte.
        // Le nombre de phases grandit avec le niveau.
        let attack_count = attack_phases(stage, big);
        let spells = SpellCard::deal(rng, form, attack_count, taken);
        // Le combat s'allonge surtout par le nombre de phases : la vie de
        // chacune grandit peu (au pilote automatique, niveau 9 : environ
        // 1 min 15 pour le boss intermédiaire, 2 min 30 pour le grand).
        let attack_hp = if big {
            700.0 * (1.0 + 0.08 * growth)
        } else {
            420.0 * (1.0 + 0.05 * growth)
        };
        let mut phases = Vec::new();
        for phase in 0..attack_count {
            phases.push(PhasePlan {
                attacks: {
                    // Une seule attaque à lasers par phase ; la gueule d'un
                    // monstre compte.
                    let mut lasers = form.signature().is_some_and(Pattern::fires_lasers);
                    (0..groups)
                        .map(|_| {
                            let pool: Vec<Pattern> = Pattern::BOSS
                                .into_iter()
                                .filter(|p| !(lasers && p.fires_lasers()))
                                .collect();
                            // Parfois un hybride, né de deux attaques sans
                            // lasers, d'une graine à part : un seul tirage.
                            if rng.unit() < HYBRID_CHANCE {
                                let parents: Vec<Pattern> =
                                    pool.iter().copied().filter(|p| !p.fires_lasers()).collect();
                                if let Some(h) = breed(&mut Rng::new(rng.next_u64()), &parents) {
                                    return Motif::Hybrid(Arc::new(h));
                                }
                            }
                            let attack = pick(rng, &pool);
                            lasers |= attack.fires_lasers();
                            Motif::Pattern(attack)
                        })
                        .collect()
                },
                // Un monstre crache son attaque signature à chaque phase ;
                // pour les autres, la dernière phase d'un grand boss ajoute
                // une tourelle centrale.
                center: form.signature().or_else(|| {
                    (big && phase == attack_count - 1).then(|| {
                        pick(
                            rng,
                            &[Pattern::LargeSpiral, Pattern::BossCross, Pattern::BossFan],
                        )
                    })
                }),
                spell: None,
                helpers: {
                    let mut helpers_rng = Rng::new(rng.next_u64());
                    if has_helpers(stage, big, phase, attack_count) {
                        helper_pair(&mut helpers_rng)
                    } else {
                        Vec::new()
                    }
                },
                hp: attack_hp,
                frames: if big { 40 * 60 } else { 25 * 60 },
            });
            if let Some(card) = spells.get(phase) {
                phases.push(PhasePlan {
                    attacks: Vec::new(),
                    center: None,
                    spell: Some(*card),
                    helpers: Vec::new(),
                    // Une carte demande d'esquiver plus que de tirer : un
                    // peu moins de vie, un peu plus de temps.
                    hp: attack_hp * 0.8,
                    frames: if big { 45 * 60 } else { 35 * 60 },
                });
            }
        }
        let hue = match form {
            // Les monstres ont leur couleur : crabe rouge, araignée
            // violette, dragon vert, rouge ou doré, aigle brun, serpent
            // vert, turquoise ou pourpre.
            Form::Crab => 0.02,
            Form::Spider => 0.78,
            Form::Dragon => [0.33, 0.0, 0.12][(rng.unit() * 3.0) as usize % 3],
            Form::Eagle => 0.07,
            Form::Snake => [0.28, 0.47, 0.85][(rng.unit() * 3.0) as usize % 3],
            // La grue blanche à tête rouge ; l'éventail rouge, bleu ou
            // pourpre ; la chauve-souris violette ; le sphinx doré.
            Form::Crane => 0.98,
            Form::Fan => [0.0, 0.6, 0.85][(rng.unit() * 3.0) as usize % 3],
            Form::Bat => 0.75,
            Form::Sphinx => 0.11,
            Form::Machine | Form::Ship | Form::Train => rng.unit(),
        };
        // L'ossature est tirée en dernier, d'une graine à part : un seul
        // tirage, quel que soit le nombre de plaques.
        let frame = (form == Form::Machine)
            .then(|| Frame::generate(&mut Rng::new(rng.next_u64()), half_size, &turrets));
        Self {
            big,
            form,
            half_size,
            turrets,
            phases,
            hue,
            frame,
        }
    }
}

impl BossPlan {
    /// Les spell cards du boss, dans l'ordre.
    pub fn spells(&self) -> Vec<SpellCard> {
        self.phases.iter().filter_map(|p| p.spell).collect()
    }
}

/// Combien de phases d'attaque (chacune suivie d'une carte) : le grand boss
/// en a 2 aux niveaux 1-2, 3 aux niveaux 3-4, puis 4 ; le boss
/// intermédiaire 1 aux niveaux 1-3, puis 2.
pub fn attack_phases(stage: u32, big: bool) -> usize {
    if big {
        (2 + stage.saturating_sub(1) / 2).min(4) as usize
    } else {
        (1 + stage / 4).min(2) as usize
    }
}

/// Où le crabe se tient : à mi-chemin entre la ligne d'eau et le milieu de
/// l'écran.
fn crab_home(scene: Scene) -> f32 {
    scene.shore * 0.5
}

/// Demi-largeur du pont du train, dans le sens de la rivière.
pub const BRIDGE_HALF: f32 = 34.0;

/// Écart entre les centres de deux voitures du train.
pub fn car_pitch(half_size: Vec2) -> f32 {
    2.0 * half_size.x + 14.0
}

/// L'état d'une voiture du train.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Car {
    /// Déjà vaincue : une épave traînée par le train.
    Wrecked,
    /// La voiture de la phase en cours, seule touchable.
    Active,
    /// Pas encore son tour.
    Waiting,
}

/// Ce que le décor dit au boss : où passe le milieu du chenal à sa hauteur,
/// où est la rive gauche (la plage du crabe), et de combien le décor défile.
#[derive(Debug, Clone, Copy)]
pub struct Scene {
    pub river: f32,
    pub shore: f32,
    pub scroll: f32,
}

#[derive(Debug, Clone)]
pub struct Turret {
    pub offset: Vec2,
    /// Décalage de teinte de ses projectiles : chaque attaque d'une phase
    /// a sa nuance.
    pub hue_shift: f32,
    pub mover: Mover,
    pub runner: Runner,
}

/// Comment une phase s'est terminée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseEnd {
    /// Laissée filer jusqu'au bout du temps, plutôt que vaincue.
    pub timed_out: bool,
    /// La spell card qui vient de se terminer, s'il y en avait une.
    pub spell: Option<SpellCard>,
    /// Ce qui restait du temps, de 1 à 0.
    pub time_left: f32,
}

/// Ce qui vient d'arriver au boss.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BossEvent {
    /// Une phase est terminée, une autre commence.
    PhaseOver(PhaseEnd),
    /// La dernière phase est terminée.
    Defeated(PhaseEnd),
}

impl BossEvent {
    pub fn end(self) -> PhaseEnd {
        match self {
            BossEvent::PhaseOver(end) | BossEvent::Defeated(end) => end,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Boss {
    pub plan: BossPlan,
    pub pos: Vec2,
    pub phase: usize,
    pub hp: f32,
    pub phase_frames: u32,
    pub pause: u32,
    pub entering: bool,
    pub time: u32,
    pub flash: u32,
    pub turrets: Vec<Turret>,
    /// Les dernières positions, de la plus récente à la plus ancienne : le
    /// corps du dragon et celui du serpent les suivent.
    pub trail: VecDeque<Vec2>,
    /// La ruée du serpent.
    pub lunge: Lunge,
    /// Les assistants de la phase en cours.
    pub helpers: Vec<Helper>,
}

impl Boss {
    pub fn new(plan: BossPlan) -> Self {
        let mut boss = Self {
            pos: Vec2::new(0.0, HALF_H + plan.half_size.y + 40.0),
            phase: 0,
            hp: 0.0,
            phase_frames: 0,
            pause: 0,
            entering: true,
            time: 0,
            flash: 0,
            turrets: Vec::new(),
            trail: VecDeque::with_capacity(TRAIL + 1),
            lunge: Lunge::Rest { wait: LUNGE_REST },
            helpers: Vec::new(),
            plan,
        };
        boss.arm_phase();
        boss
    }

    fn arm_phase(&mut self) {
        // Une phase qui s'achève interrompt la ruée : le serpent rentre.
        if matches!(self.lunge, Lunge::Coil { .. } | Lunge::Strike { .. }) {
            self.lunge = Lunge::Return;
        }
        // Le train avance d'une voiture : la suivante, à gauche, vient au
        // centre en douceur.
        if self.plan.form == Form::Train && self.phase > 0 {
            self.pos.x -= car_pitch(self.plan.half_size);
        }
        let phase = &self.plan.phases[self.phase];
        // Les assistants de la phase sortent du boss.
        self.helpers = phase
            .helpers
            .iter()
            .map(|h| Helper {
                pos: self.pos,
                post: h.post,
                runner: Runner::turned(h.attack.program(), h.post.mirror, h.post.turn),
            })
            .collect();
        self.hp = phase.hp;
        self.phase_frames = phase.frames;
        let mut turrets = Vec::new();
        // Les paires se suivent sur le cercle des teintes ; la tourelle
        // centrale prend la teinte opposée à celle du boss.
        let pair_shift = |k: usize| k as f32 * 0.2;
        if let Some(card) = phase.spell {
            let (_, pattern) = card.gun();
            let pair = self.plan.turrets.first().copied().unwrap_or(Vec2::ZERO);
            for (at, mirror) in card.turrets(self.plan.form, pair / self.plan.half_size) {
                let offset = at * self.plan.half_size;
                turrets.push(Turret {
                    offset,
                    hue_shift: 0.0,
                    mover: Mover::new(self.pos + offset, 180.0, 0.0),
                    runner: Runner::new(pattern.program(), mirror),
                });
            }
            self.turrets = turrets;
            return;
        }
        for (k, (offset, attack)) in self.plan.turrets.iter().zip(&phase.attacks).enumerate() {
            for (offset, mirror) in [(*offset, false), (Vec2::new(-offset.x, offset.y), true)] {
                turrets.push(Turret {
                    offset,
                    hue_shift: pair_shift(k),
                    mover: Mover::new(self.pos + offset, 180.0, 0.0),
                    runner: Runner::new(attack.program(), mirror),
                });
            }
        }
        if let Some(center) = phase.center {
            let offset = self.plan.form.mouth() * self.plan.half_size;
            turrets.push(Turret {
                offset,
                hue_shift: 0.5,
                mover: Mover::new(self.pos + offset, 180.0, 0.0),
                runner: Runner::new(center.program(), false),
            });
        }
        self.turrets = turrets;
    }

    /// Passe directement à la phase donnée (outil de développement).
    pub fn skip_to_phase(&mut self, phase: usize) {
        self.phase = phase.min(self.plan.phases.len() - 1);
        self.arm_phase();
    }

    /// Points de vie pleins de la phase en cours.
    pub fn max_hp(&self) -> f32 {
        self.current().map_or(1.0, |p| p.hp)
    }

    /// La phase en cours ; aucune une fois le boss abattu.
    fn current(&self) -> Option<&PhasePlan> {
        self.plan.phases.get(self.phase)
    }

    /// La spell card de la phase en cours, une fois déclarée : après
    /// l'entrée et la pause qui vide l'écran.
    pub fn active_spell(&self) -> Option<SpellCard> {
        if self.entering || self.pause > 0 {
            return None;
        }
        self.current().and_then(|p| p.spell)
    }

    /// Ce qui reste du temps de la phase, de 1 (début) à 0.
    pub fn time_left(&self) -> f32 {
        self.current()
            .map_or(0.0, |p| self.phase_frames as f32 / p.frames as f32)
    }

    pub fn phases_left(&self) -> usize {
        self.plan.phases.len() - self.phase
    }

    /// Le train arrêté sur son pont arrête aussi le décor.
    pub fn holds_scroll(&self) -> bool {
        self.plan.form == Form::Train && !self.entering
    }

    /// Les voitures du train, de la tête (à droite) à la locomotive (à
    /// gauche, la dernière phase) : centre et état.
    pub fn cars(&self) -> Vec<(Vec2, Car)> {
        let pitch = car_pitch(self.plan.half_size);
        (0..self.plan.phases.len())
            .map(|k| {
                let shift = (self.phase as f32 - k as f32) * pitch;
                let state = match k.cmp(&self.phase) {
                    std::cmp::Ordering::Less => Car::Wrecked,
                    std::cmp::Ordering::Equal => Car::Active,
                    std::cmp::Ordering::Greater => Car::Waiting,
                };
                (self.pos + Vec2::new(shift, 0.0), state)
            })
            .collect()
    }

    /// Avance d'une image ; renvoie l'expiration de la phase si elle arrive.
    pub fn update(
        &mut self,
        scene: Scene,
        target: Vec2,
        rank: f32,
        rand: &mut dyn FnMut() -> f32,
        out: &mut Vec<Shot>,
    ) -> Option<BossEvent> {
        self.time += 1;
        self.flash = self.flash.saturating_sub(1);
        let form = self.plan.form;
        // Immobile, le serpent ne laisse pas de trace : son corps ne se
        // tasse pas derrière la tête.
        if form.trails() && !matches!(self.lunge, Lunge::Coil { .. }) {
            self.trail.push_front(self.pos);
            self.trail.truncate(TRAIL);
        }
        if self.entering {
            // Le pont du train fait partie du décor : il descend avec lui.
            self.pos.y -= match form {
                Form::Train => scene.scroll,
                Form::Machine
                | Form::Ship
                | Form::Crab
                | Form::Spider
                | Form::Dragon
                | Form::Eagle
                | Form::Snake
                | Form::Crane
                | Form::Fan
                | Form::Bat
                | Form::Sphinx => ENTRY_SPEED,
            };
            match form {
                Form::Ship => self.pos.x = scene.river,
                Form::Crab => self.pos.x = crab_home(scene),
                Form::Machine
                | Form::Train
                | Form::Spider
                | Form::Dragon
                | Form::Eagle
                | Form::Snake
                | Form::Crane
                | Form::Fan
                | Form::Bat
                | Form::Sphinx => {}
            }
            if self.pos.y <= HOME_Y {
                self.pos.y = HOME_Y;
                self.entering = false;
            }
            return None;
        }
        let t = self.time as f32;
        match form {
            Form::Machine => {
                let sway = HALF_W - self.plan.half_size.x - 20.0;
                self.pos.x = (t * 0.01).sin() * sway.max(0.0) * 0.6;
                self.pos.y = HOME_Y + (t * 0.023).sin() * 18.0;
            }
            Form::Ship => {
                // Il remonte le courant au milieu de la rivière, en louvoyant.
                let target_x = scene.river + (t * 0.008).sin() * 18.0;
                self.pos.x += (target_x - self.pos.x) * 0.05;
                self.pos.y = HOME_Y + (t * 0.017).sin() * 10.0;
            }
            Form::Train => {
                // Sur ses rails : il ne bouge qu'en long.
                let target_x = (t * 0.012).sin() * 40.0;
                self.pos.x += (target_x - self.pos.x) * 0.04;
            }
            Form::Crab => {
                // De côté, vite, le long de la ligne d'eau.
                let target_x = crab_home(scene) + (t * 0.018).sin() * 45.0;
                self.pos.x += (target_x - self.pos.x) * 0.08;
                self.pos.y = HOME_Y + (t * 0.009).sin() * 8.0;
            }
            Form::Spider => {
                let target_x = (t * 0.006).sin() * 60.0;
                self.pos.x += (target_x - self.pos.x) * 0.05;
                self.pos.y = HOME_Y + (t * 0.011).sin() * 22.0;
            }
            Form::Dragon => {
                // Il ondule plus vite et plus large que la machine.
                let sway = HALF_W - self.plan.half_size.x * 2.0;
                let target = Vec2::new(
                    (t * 0.011).sin() * sway.max(0.0) * 0.7,
                    HOME_Y + (t * 0.029).sin() * 26.0,
                );
                self.pos += (target - self.pos) * 0.1;
            }
            Form::Eagle => {
                // Il plane en huit : l'aller-retour en largeur, deux
                // boucles en hauteur.
                let sway = HALF_W - self.plan.half_size.x * 2.4;
                let target = Vec2::new(
                    (t * 0.009).sin() * sway.max(0.0) * 0.8,
                    HOME_Y + (t * 0.018).sin() * 35.0,
                );
                self.pos += (target - self.pos) * 0.08;
            }
            Form::Snake => {
                let sway = HALF_W - self.plan.half_size.x * 2.5;
                let home = Vec2::new(
                    (t * 0.012).sin() * sway.max(0.0) * 0.7,
                    HOME_Y + (t * 0.031).sin() * 30.0,
                );
                self.lunge_step(home, target, rank);
            }
            Form::Crane => {
                // Elle plane en larges courbes, sans hâte.
                let sway = HALF_W - self.plan.half_size.x * 2.4;
                let goal = Vec2::new(
                    (t * 0.007).sin() * sway.max(0.0) * 0.85,
                    HOME_Y + (t * 0.014).sin() * 28.0,
                );
                self.pos += (goal - self.pos) * 0.05;
            }
            Form::Fan => {
                // Il se balance d'un côté à l'autre.
                let goal = Vec2::new((t * 0.01).sin() * 55.0, HOME_Y + (t * 0.02).sin() * 10.0);
                self.pos += (goal - self.pos) * 0.06;
            }
            Form::Bat => {
                // Un vol heurté : deux oscillations mêlées, vite rattrapées.
                let sway = HALF_W - self.plan.half_size.x * 2.5;
                let goal = Vec2::new(
                    (t * 0.021).sin() * sway.max(0.0) * 0.6 + (t * 0.053).sin() * 22.0,
                    HOME_Y + (t * 0.037).sin() * 28.0 + (t * 0.09).sin() * 8.0,
                );
                self.pos += (goal - self.pos) * 0.12;
            }
            Form::Sphinx => {
                // Il ne bouge presque pas : une pierre qui respire.
                let goal = Vec2::new((t * 0.004).sin() * 30.0, HOME_Y + (t * 0.008).sin() * 6.0);
                self.pos += (goal - self.pos) * 0.03;
            }
        }
        for turret in &mut self.turrets {
            turret.mover.pos = self.pos + turret.offset;
        }
        for helper in &mut self.helpers {
            helper.pos += (helper.post.at - helper.pos).clamp_length_max(HELPER_SPEED);
        }
        if self.pause > 0 {
            self.pause -= 1;
            return None;
        }
        // Le serpent se tait pendant sa ruée, de l'annonce jusqu'à son
        // retour : sinon il tirerait à bout portant sur l'avion qu'il vient
        // de rejoindre. Ses programmes reprennent où ils en étaient.
        if matches!(self.lunge, Lunge::Rest { .. }) {
            // Postés, les assistants tirent, sauf sur un avion tout près.
            for helper in &mut self.helpers {
                if !helper.posted() || helper.pos.distance(target) < HELPER_SAFE_DISTANCE {
                    continue;
                }
                let mut ctx = Ctx {
                    target,
                    rank,
                    rand: &mut *rand,
                };
                let first = out.len();
                let mut mover = Mover::new(helper.pos, 180.0 + helper.post.turn, 0.0);
                helper.runner.step(&mut mover, &mut ctx, out);
                for shot in &mut out[first..] {
                    shot.hue_shift = 0.35;
                }
            }
            for turret in &mut self.turrets {
                let mut ctx = Ctx {
                    target,
                    rank,
                    rand: &mut *rand,
                };
                let first = out.len();
                turret.runner.step(&mut turret.mover, &mut ctx, out);
                for shot in &mut out[first..] {
                    shot.hue_shift = turret.hue_shift;
                }
            }
        }
        self.phase_frames = self.phase_frames.saturating_sub(1);
        (self.phase_frames == 0).then(|| self.next_phase(true))
    }

    /// La ruée du serpent, une image. Il ne fonce que pendant une phase
    /// d'attaque : une spell card se joue sur place.
    fn lunge_step(&mut self, home: Vec2, target: Vec2, rank: f32) {
        let free = self.pause == 0 && self.current().is_some_and(|p| p.spell.is_none());
        self.lunge = match self.lunge {
            Lunge::Rest { wait } => {
                self.pos += (home - self.pos) * 0.08;
                match (free, wait) {
                    (true, 0) => Lunge::Coil {
                        // Pas jusqu'au bord : il reste un peu de place
                        // derrière l'avion.
                        at: Vec2::new(
                            target.x.clamp(-HALF_W + 30.0, HALF_W - 30.0),
                            target.y.max(-HALF_H * 0.8),
                        ),
                        left: (60.0 - 25.0 * rank) as u32,
                    },
                    (true, _) => Lunge::Rest { wait: wait - 1 },
                    (false, _) => Lunge::Rest { wait },
                }
            }
            // Il s'immobilise (le dessin le fait trembler) : l'annonce de
            // la ruée.
            Lunge::Coil { at, left } => match left {
                0 => Lunge::Strike { at },
                _ => Lunge::Coil { at, left: left - 1 },
            },
            Lunge::Strike { at } => {
                let to = at - self.pos;
                if to.length() <= STRIKE_SPEED {
                    self.pos = at;
                    Lunge::Return
                } else {
                    self.pos += to.normalize() * STRIKE_SPEED;
                    Lunge::Strike { at }
                }
            }
            Lunge::Return => {
                self.pos += (home - self.pos).clamp_length_max(RETURN_SPEED);
                if self.pos.distance(home) < 6.0 {
                    Lunge::Rest { wait: LUNGE_REST }
                } else {
                    Lunge::Return
                }
            }
        };
    }

    /// Le tremblement de la tête du serpent quand il se ramasse, à ajouter
    /// à sa position pour le dessin.
    pub fn coil_shake(&self) -> Vec2 {
        match self.lunge {
            Lunge::Coil { .. } => Vec2::new((self.time as f32 * 1.9).sin() * 2.5, 0.0),
            _ => Vec2::ZERO,
        }
    }

    /// Le corps du serpent : `count` points espacés de `gap` le long du
    /// chemin de sa tête, de la tête vers la queue. Faute de chemin assez
    /// long, la queue repart tout droit vers le haut.
    pub fn body(&self, count: usize, gap: f32) -> Vec<Vec2> {
        let mut points = Vec::with_capacity(count);
        let mut prev = self.pos;
        let mut need = gap;
        for &p in &self.trail {
            let mut step = p - prev;
            let mut len = step.length();
            while len >= need && points.len() < count {
                prev += step * (need / len);
                points.push(prev);
                step = p - prev;
                len = step.length();
                need = gap;
            }
            if points.len() == count {
                return points;
            }
            need -= len;
            prev = p;
        }
        while points.len() < count {
            let last = points.last().copied().unwrap_or(self.pos);
            points.push(last + Vec2::new(0.0, gap));
        }
        points
    }

    /// Le corps est une ellipse ; intouchable pendant l'entrée et les pauses.
    pub fn hit_test(&self, p: Vec2, r: f32) -> bool {
        if self.entering {
            return false;
        }
        let d = p - self.pos;
        let h = self.plan.half_size + r;
        (d.x / h.x).powi(2) + (d.y / h.y).powi(2) <= 1.0
    }

    pub fn damage(&mut self, amount: f32) -> Option<BossEvent> {
        // Abattu, il ne reçoit plus rien, même d'un tir parti à la même image.
        if self.entering || self.pause > 0 || self.current().is_none() {
            return None;
        }
        self.hp -= amount;
        self.flash = 3;
        (self.hp <= 0.0).then(|| self.next_phase(false))
    }

    fn next_phase(&mut self, timed_out: bool) -> BossEvent {
        let end = PhaseEnd {
            timed_out,
            spell: self.plan.phases[self.phase].spell,
            time_left: self.time_left(),
        };
        self.phase += 1;
        if self.phase >= self.plan.phases.len() {
            return BossEvent::Defeated(end);
        }
        self.arm_phase();
        self.pause = PHASE_PAUSE;
        BossEvent::PhaseOver(end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: Scene = Scene {
        river: 0.0,
        shore: -100.0,
        scroll: 0.8,
    };

    fn plan(stage: u32, big: bool) -> BossPlan {
        BossPlan::generate(
            &mut Rng::new(u64::from(stage) * 31),
            stage,
            big,
            Biome::River,
            &[],
        )
    }

    fn plans(biome: Biome, big: bool) -> impl Iterator<Item = BossPlan> {
        (1..500).map(move |seed| BossPlan::generate(&mut Rng::new(seed), 3, big, biome, &[]))
    }

    #[test]
    fn helpers_take_their_posts_and_fire_inward_but_spare_a_close_plane() {
        let plan = plan_of(Form::Machine, true);
        assert!(
            plan.phases[0].helpers.is_empty(),
            "pas à la première phase au niveau 3"
        );
        let phase = plan
            .phases
            .iter()
            .position(|p| !p.helpers.is_empty())
            .expect("une phase avec assistants");
        let mut boss = Boss::new(plan);
        boss.entering = false;
        boss.pos = Vec2::new(0.0, HOME_Y);
        boss.phase = phase;
        boss.arm_phase();
        assert_eq!(boss.helpers.len(), 2);
        let mut rand = || 0.5;
        let mut out = Vec::new();
        // Loin des assistants : au centre, en haut.
        let target = Vec2::new(0.0, 250.0);
        for _ in 0..300 {
            boss.update(SCENE, target, 0.5, &mut rand, &mut out);
        }
        assert!(boss.helpers.iter().all(Helper::posted));
        let posts: Vec<Vec2> = boss.helpers.iter().map(|h| h.pos).collect();
        assert!(
            out.iter()
                .any(|s| posts.iter().any(|p| s.mover.pos.distance(*p) < 1.0)),
            "ils tirent depuis leur poste"
        );
        // Un avion tout près d'eux : ils se taisent.
        out.clear();
        let near = posts[0] + Vec2::new(10.0, 10.0);
        for _ in 0..200 {
            boss.update(SCENE, near, 0.5, &mut rand, &mut out);
        }
        assert!(
            !out.iter().any(|s| s.mover.pos.distance(posts[0]) < 1.0),
            "pas à bout portant"
        );
        // Une spell card les renvoie.
        let spell = boss
            .plan
            .phases
            .iter()
            .position(|p| p.spell.is_some())
            .unwrap();
        boss.phase = spell;
        boss.arm_phase();
        assert!(boss.helpers.is_empty());
    }

    fn plan_of(form: Form, big: bool) -> BossPlan {
        let biome = match form {
            Form::Crab => Biome::Beach,
            Form::Spider | Form::Dragon => Biome::Castle,
            Form::Eagle => Biome::Canyon,
            Form::Snake => Biome::Forest,
            Form::Crane | Form::Fan => Biome::Japan,
            Form::Bat => Biome::Jungle,
            Form::Sphinx => Biome::Egypt,
            Form::Machine | Form::Ship | Form::Train => Biome::River,
        };
        plans(biome, big)
            .find(|p| p.form == form)
            .expect("toutes les formes finissent par sortir")
    }

    #[test]
    fn machines_are_assembled_at_random_and_carry_their_turrets() {
        let machines: Vec<BossPlan> = plans(Biome::River, true)
            .filter(|p| p.form == Form::Machine)
            .take(20)
            .collect();
        assert!(plans(Biome::River, true).all(|p| p.frame.is_some() == (p.form == Form::Machine)));
        for plan in &machines {
            let frame = plan.frame.as_ref().expect("une ossature");
            let h = plan.half_size;
            for q in frame.both_sides() {
                for p in q {
                    assert!(
                        p.x.abs() <= h.x * 1.06 && p.y.abs() <= h.y * 1.16,
                        "{p} hors de {h}"
                    );
                }
            }
            // Chaque tourelle repose au bout d'un bras.
            for &t in &plan.turrets {
                let reached = frame
                    .plates
                    .iter()
                    .any(|q| q[1].lerp(q[2], 0.5).distance(t) < 1.0);
                assert!(reached, "tourelle {t} sans bras");
            }
        }
        // Pas deux fois la même.
        let shapes: std::collections::HashSet<String> =
            machines.iter().map(|p| format!("{:?}", p.frame)).collect();
        assert_eq!(shapes.len(), machines.len());
    }

    #[test]
    fn japan_jungle_and_egypt_have_their_own_monsters() {
        let forms = |biome| plans(biome, true).map(|p| p.form).collect::<Vec<_>>();
        let japan = forms(Biome::Japan);
        assert!(japan.contains(&Form::Crane) && japan.contains(&Form::Fan));
        assert!(forms(Biome::Jungle).contains(&Form::Bat));
        assert!(forms(Biome::Egypt).contains(&Form::Sphinx));
        // Ailleurs, jamais.
        for biome in [Biome::River, Biome::Castle, Biome::Forest, Biome::Canyon] {
            assert!(
                forms(biome)
                    .iter()
                    .all(|f| !matches!(f, Form::Crane | Form::Fan | Form::Bat | Form::Sphinx))
            );
        }
        for form in [Form::Crane, Form::Fan, Form::Bat, Form::Sphinx] {
            let plan = plan_of(form, true);
            assert!(form.signature().is_some(), "{form:?}");
            // Leurs deux cartes d'abord.
            let own = plan
                .spells()
                .iter()
                .filter(|c| c.owner() == Some(form))
                .count();
            assert_eq!(own, 2, "{form:?}");
        }
        // Le sphinx est posé au sol ; les autres volent et percutent.
        assert!(!Form::Sphinx.rams());
        assert!(Form::Crane.rams() && Form::Fan.rams() && Form::Bat.rams());
        // Les tourelles de l'éventail sont sur son bord.
        let fan = plan_of(Form::Fan, true);
        for &t in &fan.turrets {
            let from_pivot = t - Vec2::new(0.0, 0.8 * fan.half_size.y);
            assert!((from_pivot.length() - 1.7 * fan.half_size.y * 0.9).abs() < 0.5);
        }
    }

    #[test]
    fn every_form_shows_up_and_trains_are_big_bosses_only() {
        for form in [Form::Machine, Form::Ship, Form::Train] {
            plan_of(form, true);
        }
        plan_of(Form::Ship, false);
        assert!(plans(Biome::River, false).all(|p| p.form != Form::Train));
    }

    #[test]
    fn the_beach_boss_is_a_giant_crab_and_the_castle_has_its_monsters() {
        assert!(plans(Biome::Beach, true).all(|p| p.form == Form::Crab));
        assert!(plans(Biome::Castle, true).all(|p| matches!(p.form, Form::Dragon | Form::Spider)));
        plan_of(Form::Dragon, true);
        plan_of(Form::Spider, true);
        // Les monstres ne volent pas tous : le crabe et l'araignée ne
        // percutent pas.
        assert!(Form::Dragon.rams());
        assert!(!Form::Crab.rams() && !Form::Spider.rams());
    }

    #[test]
    fn an_eagle_over_the_canyon_and_a_snake_in_the_forest() {
        let eagle = plan_of(Form::Eagle, true);
        let snake = plan_of(Form::Snake, true);
        assert!(Form::Eagle.rams() && Form::Snake.rams());
        // Pas partout, ni en boss intermédiaire.
        for biome in [Biome::River, Biome::Village, Biome::Ice] {
            assert!(plans(biome, true).all(|p| !matches!(p.form, Form::Eagle | Form::Snake)));
        }
        for biome in [Biome::Canyon, Biome::Forest] {
            assert!(plans(biome, false).all(|p| !matches!(p.form, Form::Eagle | Form::Snake)));
            // Et pas toujours : la machine et le train y viennent aussi.
            assert!(plans(biome, true).any(|p| p.form == Form::Machine));
        }
        // Leurs cartes d'abord.
        for plan in [&eagle, &snake] {
            assert!(
                plan.spells()
                    .iter()
                    .take(2)
                    .all(|c| c.owner() == Some(plan.form))
            );
        }
        // Les tourelles de l'aigle sont sur ses ailes, hors du corps.
        assert!(eagle.turrets.iter().all(|t| t.x > eagle.half_size.x * 0.7));
    }

    /// Un serpent prêt à se battre, sorti de son entrée.
    fn snake() -> Boss {
        let mut boss = Boss::new(plan_of(Form::Snake, true));
        let mut out = Vec::new();
        let mut rand = || 0.5;
        while boss.entering {
            boss.update(SCENE, Vec2::ZERO, 0.3, &mut rand, &mut out);
        }
        boss
    }

    #[test]
    fn the_snake_coils_then_strikes_at_the_plane_and_comes_back() {
        let mut boss = snake();
        let mut out = Vec::new();
        let mut rand = || 0.5;
        let plane = Vec2::new(60.0, -250.0);
        let mut coiled = None;
        let mut nearest = f32::MAX;
        for _ in 0..1200 {
            let fired = out.len();
            boss.update(SCENE, plane, 0.3, &mut rand, &mut out);
            if let Lunge::Coil { at, .. } = boss.lunge {
                coiled = Some(at);
            }
            if !matches!(boss.lunge, Lunge::Rest { .. }) {
                assert_eq!(out.len(), fired, "il ne tire pas pendant sa ruée");
            }
            nearest = nearest.min(boss.pos.distance(plane));
            if coiled.is_some() && matches!(boss.lunge, Lunge::Rest { .. }) {
                break;
            }
        }
        assert_eq!(coiled, Some(plane), "il vise l'avion");
        assert!(nearest < 1.0, "il va jusqu'à lui : {nearest}");
        assert!(boss.pos.y > HOME_Y - 60.0, "puis il revient à sa place");
    }

    #[test]
    fn the_snake_keeps_still_during_a_spell_card() {
        let mut boss = snake();
        boss.damage(boss.hp);
        boss.pause = 0;
        assert!(boss.active_spell().is_some());
        let mut out = Vec::new();
        let mut rand = || 0.5;
        for _ in 0..1200 {
            boss.update(SCENE, Vec2::new(0.0, -250.0), 0.3, &mut rand, &mut out);
            assert!(matches!(boss.lunge, Lunge::Rest { .. }));
        }
    }

    #[test]
    fn a_phase_won_mid_strike_sends_the_snake_home() {
        let mut boss = snake();
        boss.lunge = Lunge::Strike {
            at: Vec2::new(0.0, -250.0),
        };
        boss.damage(boss.hp);
        assert_eq!(boss.lunge, Lunge::Return);
    }

    #[test]
    fn the_snake_body_follows_the_path_of_its_head() {
        let mut boss = snake();
        let mut out = Vec::new();
        let mut rand = || 0.5;
        for _ in 0..300 {
            boss.update(SCENE, Vec2::new(0.0, -250.0), 0.3, &mut rand, &mut out);
        }
        let body = boss.body(16, 12.0);
        assert_eq!(body.len(), 16);
        // Des anneaux régulièrement espacés, le premier à `gap` de la tête.
        assert!((body[0].distance(boss.pos) - 12.0).abs() < 0.5);
        for pair in body.windows(2) {
            assert!(pair[0].distance(pair[1]) <= 12.0 + 0.5);
        }
        // Sans chemin, la queue pend tout droit derrière la tête.
        boss.trail.clear();
        let body = boss.body(4, 10.0);
        assert_eq!(body[3], boss.pos + Vec2::new(0.0, 40.0));
    }

    #[test]
    fn no_ship_without_water() {
        for biome in [Biome::Forest, Biome::Village, Biome::Canyon, Biome::Castle] {
            for big in [false, true] {
                assert!(plans(biome, big).all(|p| p.form != Form::Ship), "{biome:?}");
            }
        }
    }

    #[test]
    fn each_monster_spits_its_signature_attack_every_phase() {
        for (form, attack) in [
            (Form::Crab, Pattern::BossBubbles),
            (Form::Spider, Pattern::BossWeb),
            (Form::Dragon, Pattern::BossFlame),
        ] {
            let plan = plan_of(form, true);
            assert!(
                plan.phases
                    .iter()
                    .filter(|p| p.spell.is_none())
                    .all(|p| p.center == Some(attack)),
                "{form:?}"
            );
        }
        // Les autres boss ne les reçoivent jamais.
        for p in plans(Biome::River, true) {
            for phase in &p.phases {
                for a in phase
                    .attacks
                    .iter()
                    .filter_map(Motif::pattern)
                    .chain(phase.center)
                {
                    assert!(!matches!(
                        a,
                        Pattern::BossBubbles | Pattern::BossWeb | Pattern::BossFlame
                    ));
                }
            }
        }
    }

    #[test]
    fn a_phase_never_stacks_two_laser_attacks() {
        for biome in [Biome::River, Biome::Castle, Biome::Beach] {
            for p in plans(biome, true) {
                for phase in &p.phases {
                    let lasers = phase
                        .attacks
                        .iter()
                        .filter_map(Motif::pattern)
                        .chain(phase.center)
                        .filter(|a| a.fires_lasers())
                        .count();
                    assert!(lasers <= 1, "{biome:?} : {lasers} attaques à lasers");
                }
            }
        }
    }

    #[test]
    fn the_crab_holds_its_claws_out_front() {
        let plan = plan_of(Form::Crab, true);
        let claw = plan.turrets[0];
        assert!(claw.x > plan.half_size.x && claw.y < -plan.half_size.y);
    }

    #[test]
    fn the_crab_walks_the_waterline_and_the_dragon_drags_its_body() {
        let mut out = Vec::new();
        let mut rand = || 0.5;
        let mut crab = Boss::new(plan_of(Form::Crab, true));
        for _ in 0..900 {
            crab.update(SCENE, Vec2::ZERO, 0.3, &mut rand, &mut out);
        }
        assert!(!crab.entering);
        assert!((crab.pos.x - crab_home(SCENE)).abs() < 60.0);

        let mut dragon = Boss::new(plan_of(Form::Dragon, true));
        for _ in 0..900 {
            dragon.update(SCENE, Vec2::ZERO, 0.3, &mut rand, &mut out);
        }
        assert_eq!(dragon.trail.len(), TRAIL);
        assert_ne!(dragon.trail[0], dragon.trail[TRAIL - 1], "le corps ondule");
        assert!(crab.trail.is_empty(), "seul le dragon garde sa trace");
    }

    #[test]
    fn a_train_brings_one_car_per_phase_and_holds_the_scroll() {
        let mut boss = Boss::new(plan_of(Form::Train, true));
        let mut out = Vec::new();
        let mut rand = || 0.5;
        assert!(!boss.holds_scroll(), "le décor défile pendant l'arrivée");
        while boss.entering {
            boss.update(SCENE, Vec2::ZERO, 0.3, &mut rand, &mut out);
        }
        assert!(boss.holds_scroll());
        let cars = boss.cars();
        assert_eq!(cars.len(), boss.plan.phases.len());
        assert_eq!(cars[0].1, Car::Active);
        // Une phase vaincue : la voiture suivante vient au centre.
        let first = cars[0].0;
        boss.damage(boss.hp);
        let cars = boss.cars();
        assert_eq!(cars[0].1, Car::Wrecked);
        assert_eq!(cars[1].1, Car::Active);
        assert_eq!(cars[0].0, first, "l'épave ne bouge pas encore");
        assert!(boss.hit_test(cars[1].0, 1.0));
        assert!(!boss.hit_test(cars[0].0, 1.0), "seule la voiture active");
    }

    #[test]
    fn a_ship_follows_the_river() {
        let mut boss = Boss::new(plan_of(Form::Ship, false));
        let mut out = Vec::new();
        let mut rand = || 0.5;
        let scene = Scene {
            river: 60.0,
            shore: -100.0,
            scroll: 0.8,
        };
        for _ in 0..600 {
            boss.update(scene, Vec2::ZERO, 0.3, &mut rand, &mut out);
        }
        assert!((boss.pos.x - 60.0).abs() < 25.0);
        assert!(!boss.plan.form.rams());
    }

    #[test]
    fn bosses_grow_with_the_stage() {
        let early = plan(1, true);
        let late = plan(9, true);
        assert!(late.turrets.len() > early.turrets.len());
        assert!(late.phases[0].hp > early.phases[0].hp);
        assert_eq!(early.phases.len(), 4);
        assert_eq!(plan(1, false).phases.len(), 2);
        // Plus de phases et plus de tourelles à mesure qu'on avance, pour
        // les deux boss.
        assert_eq!(late.phases.len(), 8);
        let (mid_early, mid_late) = (plan(1, false), plan(9, false));
        assert_eq!(mid_late.phases.len(), 4);
        assert_eq!(mid_early.turrets.len(), 1);
        assert_eq!(mid_late.turrets.len(), 3);
        for stage in 1..12 {
            for big in [false, true] {
                assert!(attack_phases(stage + 1, big) >= attack_phases(stage, big));
            }
        }
        // Chaque phase d'attaque a sa carte, même quand elles sont
        // nombreuses : toutes différentes dans le niveau.
        for stage in 1..12 {
            let mut rng = Rng::new(u64::from(stage));
            let mid = BossPlan::generate(&mut rng, stage, false, Biome::River, &[]);
            let big = BossPlan::generate(&mut rng, stage, true, Biome::River, &mid.spells());
            for p in [&mid, &big] {
                assert!(
                    p.phases.last().is_some_and(|ph| ph.spell.is_some()),
                    "{stage}"
                );
            }
            let all: std::collections::HashSet<_> =
                mid.spells().into_iter().chain(big.spells()).collect();
            assert_eq!(all.len(), mid.spells().len() + big.spells().len());
        }
    }

    #[test]
    fn turrets_are_mirrored_pairs() {
        let boss = Boss::new(plan(5, true));
        let pairs = boss.plan.turrets.len();
        assert_eq!(boss.turrets.len(), pairs * 2);
        for pair in boss.turrets.chunks(2) {
            assert_eq!(pair[0].offset.x, -pair[1].offset.x);
            assert_eq!(pair[0].offset.y, pair[1].offset.y);
        }
    }

    #[test]
    fn a_boss_enters_then_fires_and_loses_its_phases() {
        let mut boss = Boss::new(plan(2, true));
        let mut out = Vec::new();
        let mut rand = || 0.5;
        assert!(
            !boss.hit_test(boss.pos, 1.0),
            "intouchable pendant l'entrée"
        );
        for _ in 0..400 {
            boss.update(SCENE, Vec2::new(0.0, -250.0), 0.3, &mut rand, &mut out);
        }
        assert!(!boss.entering && !out.is_empty());
        // Attaque, carte, attaque, carte : chaque phase vaincue dit si
        // c'était une carte, et la dernière abat le boss.
        let cards = boss.plan.spells();
        assert_eq!(cards.len(), 2);
        let mut ends = Vec::new();
        while let Some(event) = boss.damage(boss.hp) {
            ends.push(event);
            assert_eq!(boss.damage(10.0), None, "pause entre deux phases");
            boss.pause = 0;
            if matches!(event, BossEvent::Defeated(_)) {
                break;
            }
        }
        let spells: Vec<_> = ends.iter().map(|e| e.end().spell).collect();
        assert_eq!(spells, [None, Some(cards[0]), None, Some(cards[1])]);
        assert!(ends.iter().all(|e| !e.end().timed_out));
        assert!(matches!(ends[3], BossEvent::Defeated(_)));
    }

    #[test]
    fn a_spell_card_fires_from_its_own_guns_once_declared() {
        let mut boss = Boss::new(plan_of(Form::Crab, true));
        boss.entering = false;
        boss.damage(boss.hp);
        let card = boss.plan.phases[1]
            .spell
            .expect("la deuxième phase est une carte");
        assert_eq!(boss.active_spell(), None, "pas pendant la pause");
        boss.pause = 0;
        assert_eq!(boss.active_spell(), Some(card));
        assert_eq!(card.owner(), Some(Form::Crab));
        let expected = match card.gun().0 {
            crate::sim::spell::Site::Mouth => 1,
            crate::sim::spell::Site::Pair => 2,
        };
        assert_eq!(boss.turrets.len(), expected);
        let mut out = Vec::new();
        let mut rand = || 0.5;
        for _ in 0..200 {
            boss.update(SCENE, Vec2::new(0.0, -250.0), 0.3, &mut rand, &mut out);
        }
        assert!(!out.is_empty(), "la carte tire");
    }

    #[test]
    fn a_phase_left_alone_times_out() {
        let mut boss = Boss::new(plan(1, false));
        boss.entering = false;
        boss.phase = 1;
        boss.phase_frames = 2;
        let card = boss.plan.phases[1].spell;
        assert!(card.is_some(), "le boss intermédiaire finit sur une carte");
        let mut out = Vec::new();
        let mut rand = || 0.5;
        assert_eq!(
            boss.update(SCENE, Vec2::ZERO, 0.1, &mut rand, &mut out),
            None
        );
        assert_eq!(
            boss.update(SCENE, Vec2::ZERO, 0.1, &mut rand, &mut out),
            Some(BossEvent::Defeated(PhaseEnd {
                timed_out: true,
                spell: card,
                time_left: 0.0,
            }))
        );
    }
}
