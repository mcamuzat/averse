//! La simulation, indépendante de Bevy : un pas par image (60 par seconde),
//! des entrées en paramètre, un état entièrement lisible pour l'affichage.

pub mod boss;
pub mod enemy;
pub mod patterns;
pub mod player;
pub mod rng;
pub mod ship;
pub mod spell;
pub mod stage;
pub mod terrain;

use glam::Vec2;

use crate::bulletml::{Ctx, Mover, Runner, Shape, Shot, Tint, aim_angle, direction_vec};
use boss::{Boss, BossEvent, Form, PhaseEnd, Scene};
use enemy::{Enemy, Motion, Size};
use player::{GRAZE, HITBOX, Player, PlayerShot, ShotKind};
use rng::Rng;
pub use ship::Ship;
use spell::SpellCard;
use stage::{INTRO_FRAMES, Section, StagePlan, WAVE_FRAMES};
use terrain::SCROLL;

/// Demi-dimensions de l'aire de jeu ; l'origine est au centre.
pub const HALF_W: f32 = 240.0;
pub const HALF_H: f32 = 320.0;
/// Pixels par unité de vitesse BulletML et par image, pour les déplacements
/// des ennemis.
pub const SPEED_SCALE: f32 = 2.0;
/// Même chose pour les projectiles, plus lents pour rester lisibles.
pub const BULLET_SCALE: f32 = 1.5;
pub const BULLET_RADIUS: f32 = 4.0;
/// Au-delà, les nouveaux projectiles sont ignorés (garde-fou).
pub const MAX_BULLETS: usize = 3_000;
const GRAZE_SCORE: u64 = 50;
/// Dégâts par image d'une bombe sur ce qui est à l'écran.
const BOMB_DAMAGE: f32 = 0.35;
/// Durée d'affichage d'un message, en images.
const MESSAGE_FRAMES: u32 = 150;

// Visée automatique, comme le mode « lock » de Parsec47 : en mode lent,
// l'avion verrouille les ennemis devant lui et leur envoie des lasers à
// tête chercheuse.
pub const MAX_LOCKS: usize = 4;
const LOCK_RANGE: f32 = 460.0;
const LASER_INTERVAL: u32 = 10;
const LASER_SPEED: f32 = 11.0;
/// Virage maximal d'un laser, en radians par image.
const LASER_TURN: f32 = 0.2;
const LASER_DAMAGE: f32 = 3.0;
/// Un laser qui tourne autour de sa cible finit par s'éteindre.
const LASER_LIFE: u32 = 150;

/// Ce qu'un laser peut viser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Enemy(u32),
    Boss,
}

/// Une cible verrouillée ; `age` compte les images depuis le verrouillage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lock {
    pub aim: Aim,
    pub age: u32,
}

/// Devant l'avion, dans un cône qui s'ouvre vers le haut. `slack` élargit
/// le cône : une cible déjà verrouillée ne se perd pas au moindre écart.
fn in_front(from: Vec2, to: Vec2, slack: f32) -> bool {
    let d = to - from;
    d.y > -20.0 * slack
        && d.x.abs() <= 30.0 * slack + d.y.max(0.0) * 0.5 * slack
        && d.length() <= LOCK_RANGE * slack
}

/// L'état des commandes pour une image.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    pub axis: Vec2,
    pub fire: bool,
    pub focus: bool,
    /// Fronts montants : vrais pendant une seule image.
    pub bomb: bool,
    pub start: bool,
    pub pause: bool,
    /// Sur l'écran titre : change le réglage de la ligne choisie (−1, 0 ou
    /// +1, flèches gauche et droite)…
    pub menu: i32,
    /// … et passe d'une ligne à l'autre (flèches haut et bas).
    pub row: i32,
}

/// Les lignes de réglage de l'écran titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleRow {
    #[default]
    Ship,
    Difficulty,
    Levels,
}

impl TitleRow {
    pub const ALL: [TitleRow; 3] = [TitleRow::Ship, TitleRow::Difficulty, TitleRow::Levels];

    fn shifted(self, step: i32) -> Self {
        let i = Self::ALL.iter().position(|&r| r == self).expect("recensé") as i32;
        Self::ALL[(i + step).clamp(0, Self::ALL.len() as i32 - 1) as usize]
    }
}

/// D'où viennent les niveaux d'une partie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Levels {
    /// Chaque partie tire ses propres niveaux.
    #[default]
    Random,
    /// Le même numéro donne toujours le même niveau, comme dans rRootage.
    Fixed,
}

impl Levels {
    pub fn label(self) -> &'static str {
        match self {
            Levels::Random => "ALÉATOIRES",
            Levels::Fixed => "FIXES",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Levels::Random => Levels::Fixed,
            Levels::Fixed => Levels::Random,
        }
    }
}

/// Le niveau de difficulté, choisi sur l'écran titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "FACILE",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "DIFFICILE",
        }
    }

    pub fn lives(self) -> u32 {
        match self {
            Difficulty::Easy => 5,
            Difficulty::Normal | Difficulty::Hard => 3,
        }
    }

    /// Décalage du `$rank` BulletML du niveau.
    fn rank_offset(self) -> f32 {
        match self {
            Difficulty::Easy => -0.1,
            Difficulty::Normal => 0.0,
            Difficulty::Hard => 0.25,
        }
    }

    fn bullet_speed(self) -> f32 {
        match self {
            Difficulty::Easy => 0.8,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.15,
        }
    }

    /// Le niveau voisin dans la liste, sans boucler.
    pub fn shifted(self, step: i32) -> Self {
        let i = Self::ALL.iter().position(|&d| d == self).expect("recensé") as i32;
        Self::ALL[(i + step).clamp(0, Self::ALL.len() as i32 - 1) as usize]
    }
}

/// Qui a tiré un projectile ennemi, pour sa couleur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Enemy(Size),
    Boss,
}

#[derive(Debug, Clone)]
pub struct Bullet {
    pub mover: Mover,
    pub runner: Option<Runner>,
    pub source: Source,
    pub grazed: bool,
    pub shape: Shape,
    /// La couleur choisie par le motif ; sinon, la teinte du tireur.
    pub tint: Option<Tint>,
    /// Décalage de la teinte du boss, propre à la tourelle qui a tiré.
    pub hue_shift: f32,
    /// Images depuis le tir : règle les étapes d'un laser.
    pub age: u32,
}

// Un laser, comme dans Touhou : un trait fin qui prévient, puis le rayon
// allumé, puis il s'éteint. Il ne blesse qu'une fois allumé, et sur une
// largeur plus étroite que celle qu'on voit.
pub const LASER_WARN: u32 = 50;
pub const LASER_ON: u32 = 70;
pub const LASER_FADE: u32 = 14;
pub const LASER_LENGTH: f32 = 900.0;
/// Demi-largeur visible du rayon allumé, et demi-largeur qui touche.
pub const LASER_HALF_WIDTH: f32 = 7.0;
const LASER_HIT: f32 = 3.5;

/// Où en est un laser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LaserPhase {
    /// Le trait d'annonce ; avancement de 0 à 1.
    Warning(f32),
    Active,
    /// L'extinction ; avancement de 0 à 1.
    Fading(f32),
}

impl Bullet {
    /// La direction de la course (ou du rayon), en vecteur unitaire.
    pub fn axis(&self) -> Vec2 {
        direction_vec(self.mover.direction)
    }

    /// L'étape d'un laser ; rien pour les autres projectiles.
    pub fn laser_phase(&self) -> Option<LaserPhase> {
        if self.shape != Shape::Laser {
            return None;
        }
        let a = self.age;
        Some(if a < LASER_WARN {
            LaserPhase::Warning(a as f32 / LASER_WARN as f32)
        } else if a < LASER_WARN + LASER_ON {
            LaserPhase::Active
        } else {
            LaserPhase::Fading((a - LASER_WARN - LASER_ON) as f32 / LASER_FADE as f32)
        })
    }

    /// Ce qui touche : un segment et son rayon. Un laser éteint ou qui
    /// prévient seulement ne touche pas.
    pub fn hit_shape(&self) -> Option<(Vec2, Vec2, f32)> {
        let (p, axis) = (self.mover.pos, self.axis());
        let capsule = |half: f32, r: f32| Some((p - axis * half, p + axis * half, r));
        match self.shape {
            Shape::Orb => capsule(0.0, BULLET_RADIUS),
            Shape::Big => capsule(0.0, 8.0),
            Shape::Rice | Shape::Arrow => capsule(4.0, 2.5),
            Shape::Bubble => capsule(0.0, 9.0),
            Shape::Laser => match self.laser_phase() {
                Some(LaserPhase::Active) => Some((p, p + axis * LASER_LENGTH, LASER_HIT)),
                _ => None,
            },
        }
    }

    /// Distance d'un point au bord de ce qui touche (négative dedans).
    fn distance(&self, at: Vec2) -> Option<f32> {
        let (a, b, r) = self.hit_shape()?;
        Some(segment_distance(at, a, b) - r)
    }

    fn expired(&self) -> bool {
        self.shape == Shape::Laser && self.age >= LASER_WARN + LASER_ON + LASER_FADE
    }
}

/// Distance d'un point à un segment.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

#[derive(Debug, Clone)]
pub struct Spark {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: u32,
    pub max_life: u32,
    pub source: Source,
}

/// Un son à jouer. La simulation dit ce qui arrive ; l'audio, hors de
/// `sim`, décide comment cela sonne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Shot,
    EnemyHit,
    BossHit,
    Explosion(Size),
    Graze,
    Lock,
    Laser,
    Bomb,
    PlayerDown,
    Warning,
    PhaseOver,
    BossDown {
        big: bool,
    },
    StageClear,
    /// Une spell card est déclarée.
    SpellCard,
    /// Une spell card capturée : sans perdre de vie ni bomber.
    SpellCaptured,
    ExtraLife,
}

/// Une onde de choc : un anneau de lumière qui s'élargit et s'éteint.
#[derive(Debug, Clone)]
pub struct Blast {
    pub pos: Vec2,
    pub radius: f32,
    pub life: u32,
    pub max_life: u32,
    pub source: Source,
}

impl Blast {
    /// Avancement de l'onde, de 0 (naissance) à 1 (extinction).
    pub fn progress(&self) -> f32 {
        1.0 - self.life as f32 / self.max_life as f32
    }
}

/// Une explosion à venir : la mort d'un boss en enchaîne plusieurs.
#[derive(Debug, Clone)]
struct PendingBlast {
    delay: u32,
    pos: Vec2,
    power: f32,
}

/// Tremblement maximal de l'écran, en pixels.
const MAX_SHAKE: f32 = 14.0;

/// Un message à l'écran ; le texte est composé par l'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Stage(u32),
    Warning,
    PhaseBonus(u64),
    PhaseFailed,
    StageClear(u32),
    ExtraLife,
}

/// La spell card en cours : déclarée, et encore intacte tant que l'avion ne
/// tombe pas et ne bombe pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpellState {
    pub card: SpellCard,
    pub clean: bool,
}

/// Comment une spell card s'est terminée, affiché un moment sous son nom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellOutcome {
    Captured { card: SpellCard, bonus: u64 },
    Failed { card: SpellCard },
}

/// Rayon autour de l'avion qu'une carte de nuit laisse voir, puis rayon où
/// le noir devient complet (un dégradé entre les deux).
pub const NIGHT_SIGHT: f32 = 62.0;
pub const NIGHT_EDGE: f32 = 115.0;
/// Images pour que la nuit tombe, ou se lève.
const NIGHT_FADE: f32 = 50.0;
/// Pixels par image dont le rayon de lumière s'élargit ou se resserre.
const SIGHT_STEP: f32 = 1.5;

/// Durée d'affichage du résultat d'une carte, en images.
pub const SPELL_OUTCOME_FRAMES: u32 = 150;

/// Les paliers de score qui donnent une vie, puis un tous les
/// `EXTEND_EVERY` au-delà du dernier.
/// `EXTEND_EVERY` au-delà du dernier. Mesuré au pilote automatique, qui
/// capture toutes les cartes : environ 330 000 points par niveau.
pub const EXTENDS: [u64; 3] = [300_000, 800_000, 1_500_000];
const EXTEND_EVERY: u64 = 1_000_000;
/// Au-delà, une vie supplémentaire devient une bombe.
pub const MAX_LIVES: u32 = 8;

/// Le score qu'il faut atteindre pour la `k`-ième vie supplémentaire.
pub fn extend_at(k: usize) -> u64 {
    EXTENDS.get(k).copied().unwrap_or_else(|| {
        EXTENDS[EXTENDS.len() - 1] + EXTEND_EVERY * (k + 1 - EXTENDS.len()) as u64
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Title,
    Playing,
    /// Plus de vie : « CONTINUER ? » et un compte à rebours, en images.
    Continue {
        frames: u32,
    },
    Over,
}

/// Durée du compte à rebours des continues : de 9 à 0, une seconde par chiffre.
pub const CONTINUE_FRAMES: u32 = 10 * 60;
/// Images pendant lesquelles le compte à rebours ignore les touches, pour
/// qu'un tir maintenu au moment de la mort ne continue pas par mégarde.
const CONTINUE_GUARD: u32 = 30;

#[derive(Debug, Clone)]
pub struct Game {
    pub mode: Mode,
    pub paused: bool,
    pub player: Player,
    pub plan: StagePlan,
    pub section: usize,
    pub section_frame: u32,
    /// Défilement du décor depuis le début du niveau, en pixels.
    pub scroll: f32,
    pub enemies: Vec<Enemy>,
    pub boss: Option<Boss>,
    /// Ordonnée monde du pont du train, quand un train est venu.
    pub bridge: Option<f32>,
    /// Les cibles verrouillées par la visée automatique.
    pub locks: Vec<Lock>,
    laser_cooldown: u32,
    next_id: u32,
    pub bullets: Vec<Bullet>,
    pub shots: Vec<PlayerShot>,
    pub sparks: Vec<Spark>,
    pub blasts: Vec<Blast>,
    /// Amplitude du tremblement de l'écran, qui retombe d'elle-même.
    pub shake: f32,
    /// Les sons émis par le dernier pas.
    pub sounds: Vec<Sound>,
    pending_blasts: Vec<PendingBlast>,
    pub score: u64,
    pub hi_score: u64,
    pub graze: u32,
    /// Continues utilisés dans la partie en cours.
    pub continues: u32,
    pub message: Option<(Message, u32)>,
    /// La spell card déclarée, s'il y en a une.
    pub spell: Option<SpellState>,
    pub spell_outcome: Option<(SpellOutcome, u32)>,
    /// Vies supplémentaires déjà gagnées sur ce score.
    extends: usize,
    /// L'obscurité, de 0 (jour) à 1 (nuit noire) : celle d'une carte de
    /// nuit, ou celle de la lanterne.
    pub night: f32,
    /// Le rayon net de ce que voit l'avion dans la nuit.
    pub sight: f32,
    pub frame: u64,
    pub difficulty: Difficulty,
    pub levels: Levels,
    pub ship: Ship,
    pub title_row: TitleRow,
    /// Graine des niveaux de la partie en cours (0 en mode fixe).
    pub run_seed: u64,
    rng: Rng,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Self {
            mode: Mode::Title,
            paused: false,
            player: Player::new(Difficulty::default().lives(), Ship::default()),
            plan: StagePlan::generate(1, 0, Ship::default()),
            section: 0,
            section_frame: 0,
            scroll: 0.0,
            enemies: Vec::new(),
            boss: None,
            bridge: None,
            locks: Vec::new(),
            laser_cooldown: 0,
            next_id: 1,
            bullets: Vec::new(),
            shots: Vec::new(),
            sparks: Vec::new(),
            blasts: Vec::new(),
            shake: 0.0,
            sounds: Vec::new(),
            pending_blasts: Vec::new(),
            score: 0,
            hi_score: 0,
            graze: 0,
            continues: 0,
            message: None,
            spell: None,
            spell_outcome: None,
            extends: 0,
            night: 0.0,
            sight: NIGHT_SIGHT,
            frame: 0,
            difficulty: Difficulty::default(),
            levels: Levels::default(),
            ship: Ship::default(),
            title_row: TitleRow::default(),
            run_seed: 0,
            rng: Rng::new(seed),
        }
    }

    /// Commence une partie au niveau donné.
    pub fn start(&mut self, stage: u32) {
        self.player = Player::new(self.difficulty.lives(), self.ship);
        self.run_seed = match self.levels {
            // Jamais 0, réservé au mode fixe.
            Levels::Random => self.rng.next_u64() | 1,
            Levels::Fixed => 0,
        };
        self.score = 0;
        self.extends = 0;
        self.graze = 0;
        self.continues = 0;
        self.paused = false;
        self.mode = Mode::Playing;
        self.enter_stage(stage);
    }

    fn enter_stage(&mut self, number: u32) {
        self.plan = StagePlan::generate(number, self.run_seed, self.ship);
        self.section = 0;
        self.section_frame = 0;
        self.scroll = 0.0;
        self.enemies.clear();
        self.bullets.clear();
        self.boss = None;
        self.bridge = None;
        self.spell = None;
        self.night = self.ship.night();
        self.sight = self.ship.sight(false);
        self.locks.clear();
        self.say(Message::Stage(number));
    }

    fn say(&mut self, message: Message) {
        self.message = Some((message, MESSAGE_FRAMES));
    }

    pub fn step(&mut self, input: &Input) {
        self.frame += 1;
        self.sounds.clear();
        self.update_effects();
        if let Mode::Continue { frames } = self.mode {
            self.step_continue(frames, input);
            return;
        }
        if self.mode != Mode::Playing {
            self.title_row = self.title_row.shifted(input.row);
            if input.menu != 0 {
                match self.title_row {
                    TitleRow::Ship => self.ship = self.ship.shifted(input.menu),
                    TitleRow::Difficulty => self.difficulty = self.difficulty.shifted(input.menu),
                    TitleRow::Levels => self.levels = self.levels.toggled(),
                }
            }
            if input.start {
                self.start(1);
            }
            return;
        }
        if input.pause {
            self.paused = !self.paused;
        }
        if self.paused {
            return;
        }
        if let Some((_, frames)) = &mut self.message {
            *frames -= 1;
            if *frames == 0 {
                self.message = None;
            }
        }
        if let Some((_, frames)) = &mut self.spell_outcome {
            *frames -= 1;
            if *frames == 0 {
                self.spell_outcome = None;
            }
        }

        // Le train arrêté sur son pont arrête le décor.
        if !self.boss.as_ref().is_some_and(Boss::holds_scroll) {
            self.scroll += SCROLL;
        }
        self.player.update(input.axis, input.focus);
        if input.fire {
            let before = self.shots.len();
            self.player.fire(&mut self.shots);
            if self.shots.len() > before {
                self.sounds.push(Sound::Shot);
            }
        }
        if input.bomb && self.player.try_bomb() {
            self.spoil_spell();
            self.clear_bullets();
            self.sounds.push(Sound::Bomb);
            let at = self.player.pos;
            self.explode(at, 5.0, Source::Boss);
        }

        self.advance_section();
        self.update_enemies();
        self.update_boss();
        self.update_locks(input.focus, input.fire);
        self.update_bullets();
        self.update_shots();
        if self.player.bomb > 0 {
            self.bomb_tick();
        }
        self.check_player();
        self.check_extend();
        self.update_night(input.focus);
    }

    /// La nuit tombe à la déclaration d'une carte de nuit et se lève quand
    /// elle se termine ; avec la lanterne, elle ne se lève jamais tout à
    /// fait, et la lumière porte plus loin en mode lent.
    fn update_night(&mut self, focus: bool) {
        let dark = self.spell.is_some_and(|s| s.card.dark());
        let (night, sight) = if dark {
            (1.0, NIGHT_SIGHT)
        } else {
            (self.ship.night(), self.ship.sight(focus))
        };
        let step = 1.0 / NIGHT_FADE;
        self.night += (night - self.night).clamp(-step, step);
        self.sight += (sight - self.sight).clamp(-SIGHT_STEP, SIGHT_STEP);
    }

    /// Une vie de plus à chaque palier de score franchi ; au maximum de
    /// vies, une bombe à la place.
    fn check_extend(&mut self) {
        while self.score >= extend_at(self.extends) {
            self.extends += 1;
            if self.player.lives < MAX_LIVES {
                self.player.lives += 1;
            } else {
                self.player.bombs += 1;
            }
            self.sounds.push(Sound::ExtraLife);
            self.say(Message::ExtraLife);
        }
    }

    /// Vies supplémentaires déjà gagnées : la prochaine vient à
    /// `extend_at(extends)`.
    pub fn extends(&self) -> usize {
        self.extends
    }

    /// L'avion est tombé ou a bombé : la carte en cours ne rapportera rien.
    fn spoil_spell(&mut self) {
        if let Some(spell) = &mut self.spell {
            spell.clean = false;
        }
    }

    /// Le `$rank` effectif : celui du niveau, ajusté par la difficulté.
    pub fn rank(&self) -> f32 {
        (self.plan.rank + self.difficulty.rank_offset()).clamp(0.0, 1.0)
    }

    fn bullet_scale(&self) -> f32 {
        BULLET_SCALE
            * self.plan.speed_boost
            * self.difficulty.bullet_speed()
            * self.ship.bullet_speed()
    }

    // ---------- Déroulement du niveau ----------

    fn advance_section(&mut self) {
        let frame = self.section_frame;
        self.section_frame += 1;
        match &self.plan.sections[self.section] {
            Section::Intro => {
                if frame >= INTRO_FRAMES {
                    self.next_section();
                }
            }
            Section::Waves(waves) => {
                // Plus d'apparitions dans la dernière seconde de la section.
                if frame + 60 < WAVE_FRAMES {
                    let (terrain, scroll) = (&self.plan.terrain, self.scroll);
                    let spawns: Vec<Enemy> = waves
                        .iter()
                        .flat_map(|a| {
                            let since = frame.checked_sub(a.first_delay)?;
                            let in_group = since % a.group_interval.max(1);
                            let member = if a.interval == 0 {
                                (in_group == 0).then_some(0)
                            } else {
                                (in_group % a.interval == 0).then_some(in_group / a.interval)
                            }?;
                            if member >= a.count {
                                return None;
                            }
                            Enemy::spawn(a, terrain, scroll)
                        })
                        .collect();
                    for mut e in spawns {
                        // Les nuées du papillon sont plus fragiles.
                        e.hp *= self.ship.enemy_hp();
                        e.id = self.next_id;
                        self.next_id += 1;
                        self.enemies.push(e);
                    }
                }
                if frame >= WAVE_FRAMES {
                    self.next_section();
                }
            }
            Section::MidBoss | Section::Boss => {
                if frame == 0 {
                    let plan = match self.plan.sections[self.section] {
                        Section::MidBoss => self.plan.mid_boss.clone(),
                        _ => self.plan.boss.clone(),
                    };
                    let boss = Boss::new(plan);
                    // Le pont est planté dans le décor, à la hauteur du train.
                    if boss.plan.form == Form::Train {
                        self.bridge = Some(boss.pos.y + self.scroll);
                    }
                    self.boss = Some(boss);
                    self.say(Message::Warning);
                    self.sounds.push(Sound::Warning);
                }
            }
        }
    }

    fn next_section(&mut self) {
        self.section += 1;
        self.section_frame = 0;
        if self.section >= self.plan.sections.len() {
            let cleared = self.plan.number;
            self.enter_stage(cleared + 1);
            self.say(Message::StageClear(cleared));
            self.sounds.push(Sound::StageClear);
        }
    }

    // ---------- Ennemis et boss ----------

    fn update_enemies(&mut self) {
        let rank = self.rank();
        let Self {
            enemies,
            bullets,
            rng,
            player,
            plan,
            scroll,
            ..
        } = self;
        let (terrain, scroll) = (&plan.terrain, *scroll);
        let mut rand = || rng.unit();
        let mut shots: Vec<(Shot, Source)> = Vec::new();
        let mut fired = Vec::new();
        for e in enemies.iter_mut() {
            e.age += 1;
            e.flash = e.flash.saturating_sub(1);
            let mut ctx = Ctx {
                target: player.pos,
                rank,
                rand: &mut rand,
            };
            match &mut e.motion {
                Motion::Pattern(runner) => {
                    runner.step(&mut e.mover, &mut ctx, &mut Vec::new());
                    e.mover.pos += e.mover.velocity() * SPEED_SCALE;
                }
                Motion::Anchored => e.mover.pos.y -= SCROLL,
                Motion::Lane { lane, speed } => {
                    // Il suit son couloir, et sa proue suit le chenal.
                    let y = e.mover.pos.y - SCROLL - *speed;
                    let next = Vec2::new(terrain.river_x(*lane, y + scroll), y);
                    e.mover.direction = aim_angle(e.mover.pos, next);
                    e.mover.pos = next;
                }
                Motion::Bank { side, inset, speed } => {
                    // Il longe la rive ; là où elle est trop étroite, il file
                    // droit.
                    let y = e.mover.pos.y - SCROLL - *speed;
                    let x = terrain
                        .shore_x(*side, *inset, y + scroll)
                        .unwrap_or(e.mover.pos.x);
                    let next = Vec2::new(x, y);
                    e.mover.direction = aim_angle(e.mover.pos, next);
                    e.mover.pos = next;
                }
            }
            let inside = e.mover.pos.x.abs() < HALF_W && e.mover.pos.y.abs() < HALF_H;
            e.entered |= inside;
            let airborne = e.unit.airborne();
            // On ne tire que depuis l'écran : pas de tir surprise du hors-champ.
            // Ceux d'en bas se taisent aussi une fois dans le bas de l'écran :
            // l'avion les a dépassés, ils ne lui tirent pas dans le dos.
            if !inside || (!airborne && e.mover.pos.y < GROUND_FIRE_FLOOR) {
                continue;
            }
            let heading = e.mover.direction;
            for i in 0..e.guns.len() {
                let at = e.gun_pos(&e.guns[i]);
                let gun = &mut e.guns[i];
                // Les canons d'en bas, et celui de l'hélicoptère, pivotent
                // vers le joueur, sans à-coup.
                gun.facing = if e.unit.tracks_player() {
                    turn_toward(gun.facing, aim_angle(at, player.pos), GUN_TURN)
                } else {
                    heading
                };
                let mut mover = Mover::new(at, gun.facing, 0.0);
                gun.runner.step(&mut mover, &mut ctx, &mut fired);
                shots.extend(
                    fired
                        .drain(..)
                        .map(|shot| (shot, Source::Enemy(e.unit.weight()))),
                );
            }
        }
        enemies.retain(|e| {
            let far = e.mover.pos.x.abs() > HALF_W + 60.0 || e.mover.pos.y.abs() > HALF_H + 60.0;
            !(e.mover.vanished || (e.entered && far) || e.age > 60 * 40)
        });
        add_bullets(bullets, shots);
    }

    fn update_boss(&mut self) {
        let rank = self.rank();
        let Some(boss) = &mut self.boss else {
            return;
        };
        let mut shots = Vec::new();
        let world = boss.pos.y + self.scroll;
        let scene = Scene {
            river: self.plan.terrain.river_x(0.0, world),
            shore: self.plan.terrain.shores(world).0,
            scroll: SCROLL,
        };
        let rng = &mut self.rng;
        let mut rand = || rng.unit();
        let event = boss.update(scene, self.player.pos, rank, &mut rand, &mut shots);
        let declared = boss.active_spell();
        add_bullets(
            &mut self.bullets,
            shots.into_iter().map(|shot| (shot, Source::Boss)).collect(),
        );
        if let Some(event) = event {
            self.on_boss_event(event);
        } else if let (None, Some(card)) = (self.spell, declared) {
            // La carte est déclarée quand l'écran vidé reprend vie.
            self.spell = Some(SpellState { card, clean: true });
            self.spell_outcome = None;
            self.sounds.push(Sound::SpellCard);
        }
    }

    /// La prime d'une spell card : seulement vaincue à temps, sans perdre
    /// de vie ni bomber depuis sa déclaration.
    fn settle_spell(&mut self, end: PhaseEnd) {
        let Some(card) = end.spell else {
            return;
        };
        let clean = self.spell.take().is_some_and(|s| s.clean);
        let outcome = if clean && !end.timed_out {
            let bonus = spell::bonus(self.plan.number, end.time_left);
            self.score += bonus;
            self.sounds.push(Sound::SpellCaptured);
            SpellOutcome::Captured { card, bonus }
        } else {
            SpellOutcome::Failed { card }
        };
        self.spell_outcome = Some((outcome, SPELL_OUTCOME_FRAMES));
    }

    fn on_boss_event(&mut self, event: BossEvent) {
        let stage = u64::from(self.plan.number);
        self.settle_spell(event.end());
        match event {
            BossEvent::PhaseOver(end) => {
                // L'écran se vide entre deux phases, et avant chaque carte.
                self.clear_bullets();
                self.sounds.push(Sound::PhaseOver);
                if let Some(pos) = self.boss.as_ref().map(|b| b.pos) {
                    self.explode(pos, 2.5, Source::Boss);
                }
                // Une carte a sa propre prime, affichée sous son nom.
                if end.spell.is_none() {
                    if end.timed_out {
                        self.say(Message::PhaseFailed);
                    } else {
                        let bonus = 5_000 * stage;
                        self.score += bonus;
                        self.say(Message::PhaseBonus(bonus));
                    }
                }
            }
            BossEvent::Defeated(_) => {
                let boss = self.boss.take().expect("le boss vient de tomber");
                let big = boss.plan.big;
                self.score += if big { 20_000 } else { 8_000 } * stage;
                self.clear_bullets();
                self.sounds.push(Sound::BossDown { big });
                self.explode(boss.pos, if big { 7.0 } else { 5.0 }, Source::Boss);
                for t in &boss.turrets {
                    self.explode(t.mover.pos, 1.5, Source::Boss);
                }
                // Puis le corps se disloque : une chaîne d'explosions.
                let h = boss.plan.half_size;
                let count = if big { 14 } else { 7 };
                for k in 0..count {
                    let offset = Vec2::new(
                        self.rng.range(-1.0, 1.0) * h.x,
                        self.rng.range(-1.0, 1.0) * h.y,
                    );
                    self.pending_blasts.push(PendingBlast {
                        delay: 6 + k * 7,
                        pos: boss.pos + offset,
                        power: self.rng.range(1.5, 3.0),
                    });
                }
                self.next_section();
            }
        }
    }

    // ---------- Projectiles ----------

    fn update_bullets(&mut self) {
        let (rank, scale) = (self.rank(), self.bullet_scale());
        let Self {
            bullets,
            rng,
            player,
            ..
        } = self;
        let mut rand = || rng.unit();
        let mut children: Vec<(Shot, Source)> = Vec::new();
        let mut fired = Vec::new();
        for b in bullets.iter_mut() {
            b.age += 1;
            if let Some(runner) = &mut b.runner {
                let mut ctx = Ctx {
                    target: player.pos,
                    rank,
                    rand: &mut rand,
                };
                runner.step(&mut b.mover, &mut ctx, &mut fired);
                // Les éclats héritent de la couleur de leur parent, sauf
                // s'ils ont la leur.
                children.extend(fired.drain(..).map(|mut shot| {
                    shot.tint = shot.tint.or(b.tint);
                    shot.hue_shift = b.hue_shift;
                    (shot, b.source)
                }));
            }
            // Un laser reste planté là où il est né ; seule sa direction
            // peut tourner.
            if b.shape != Shape::Laser {
                b.mover.pos += b.mover.velocity() * scale;
            }
        }
        bullets.retain(|b| {
            let on_screen = b.shape == Shape::Laser
                || (b.mover.pos.x.abs() < HALF_W + 30.0 && b.mover.pos.y.abs() < HALF_H + 30.0);
            !b.mover.vanished && !b.expired() && on_screen
        });
        add_bullets(bullets, children);
    }

    // ---------- Visée automatique ----------

    /// Où se trouve une cible, si elle existe encore et peut être touchée.
    pub fn aim_pos(&self, aim: Aim) -> Option<Vec2> {
        match aim {
            Aim::Enemy(id) => self
                .enemies
                .iter()
                .find(|e| e.id == id && e.hp > 0.0)
                .map(|e| e.mover.pos),
            Aim::Boss => self.boss.as_ref().filter(|b| !b.entering).map(|b| b.pos),
        }
    }

    /// En mode lent, verrouille jusqu'à `MAX_LOCKS` cibles devant l'avion,
    /// les plus proches d'abord, et tire sur chacune un laser chercheur.
    fn update_locks(&mut self, focus: bool, fire: bool) {
        self.laser_cooldown = self.laser_cooldown.saturating_sub(1);
        if !focus || !self.ship.locks_on() {
            self.locks.clear();
            return;
        }
        let from = self.player.pos;
        let locks = std::mem::take(&mut self.locks);
        self.locks = locks
            .into_iter()
            .filter(|l| self.aim_pos(l.aim).is_some_and(|p| in_front(from, p, 1.6)))
            .map(|l| Lock {
                age: l.age + 1,
                ..l
            })
            .collect();
        let on_screen = |p: Vec2| p.x.abs() < HALF_W && p.y.abs() < HALF_H;
        let mut candidates: Vec<(f32, Aim)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0 && e.id != 0)
            .map(|e| (e.mover.pos, Aim::Enemy(e.id)))
            .chain(self.aim_pos(Aim::Boss).map(|p| (p, Aim::Boss)))
            .filter(|&(p, aim)| {
                on_screen(p) && in_front(from, p, 1.0) && !self.locks.iter().any(|l| l.aim == aim)
            })
            .map(|(p, aim)| (p.distance(from), aim))
            .collect();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let room = MAX_LOCKS.saturating_sub(self.locks.len());
        if room > 0 && !candidates.is_empty() {
            self.sounds.push(Sound::Lock);
        }
        self.locks.extend(
            candidates
                .into_iter()
                .take(room)
                .map(|(_, aim)| Lock { aim, age: 0 }),
        );
        if fire && self.laser_cooldown == 0 && !self.locks.is_empty() {
            self.laser_cooldown = LASER_INTERVAL;
            let n = self.locks.len();
            for (i, lock) in self.locks.iter().enumerate() {
                // Les lasers partent en gerbe, puis s'incurvent vers leur cible.
                let spread = (i as f32 - (n as f32 - 1.0) / 2.0) * 0.5;
                let dir = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - spread);
                self.shots.push(PlayerShot {
                    pos: from + Vec2::new(0.0, 10.0),
                    vel: dir * LASER_SPEED,
                    damage: LASER_DAMAGE,
                    kind: ShotKind::Laser,
                    homing: Some(lock.aim),
                    life: LASER_LIFE,
                });
            }
            self.sounds.push(Sound::Laser);
        }
    }

    fn update_shots(&mut self) {
        let targets: Vec<(Aim, Vec2)> = self
            .shots
            .iter()
            .filter_map(|s| s.homing)
            .filter_map(|aim| self.aim_pos(aim).map(|p| (aim, p)))
            .collect();
        for s in &mut self.shots {
            if let Some(&(_, target)) = s
                .homing
                .and_then(|aim| targets.iter().find(|(a, _)| *a == aim))
            {
                s.vel = steer(s.vel, target - s.pos, LASER_TURN);
            }
            s.pos += s.vel;
            s.life = s.life.saturating_sub(1);
        }
        let Self {
            shots,
            enemies,
            boss,
            sparks,
            rng,
            score,
            ..
        } = self;
        let mut boss_events = Vec::new();
        let (mut enemy_hits, mut boss_hits) = (0, 0);
        shots.retain(|s| {
            if s.life == 0 || s.pos.y > HALF_H + 20.0 || s.pos.x.abs() > HALF_W + 20.0 {
                return false;
            }
            if let Some(e) = enemies
                .iter_mut()
                .find(|e| e.hp > 0.0 && e.mover.pos.distance(s.pos) < e.unit.radius() + 3.0)
            {
                e.hp -= s.damage;
                e.flash = 3;
                enemy_hits += 1;
                return false;
            }
            if let Some(b) = boss.as_mut().filter(|b| b.hit_test(s.pos, 3.0)) {
                *score += 10;
                boss_hits += 1;
                if let Some(event) = b.damage(s.damage) {
                    boss_events.push(event);
                }
                burst(sparks, rng, s.pos, 1, 2.0, 12, Source::Boss);
                return false;
            }
            true
        });
        if enemy_hits > 0 {
            self.sounds.push(Sound::EnemyHit);
        }
        if boss_hits > 0 {
            self.sounds.push(Sound::BossHit);
        }
        self.collect_dead_enemies();
        for event in boss_events {
            if self.boss.is_some() {
                self.on_boss_event(event);
            }
        }
    }

    fn collect_dead_enemies(&mut self) {
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].hp > 0.0 {
                i += 1;
                continue;
            }
            let e = self.enemies.swap_remove(i);
            self.score += e.unit.score();
            let weight = e.unit.weight();
            let power = match weight {
                Size::Small => 1.0,
                Size::Middle => 2.0,
                Size::Large => 3.2,
            };
            self.sounds.push(Sound::Explosion(weight));
            self.explode(e.mover.pos, power, Source::Enemy(weight));
        }
    }

    /// Efface tous les projectiles ennemis, en étincelles.
    fn clear_bullets(&mut self) {
        for b in std::mem::take(&mut self.bullets) {
            burst(
                &mut self.sparks,
                &mut self.rng,
                b.mover.pos,
                1,
                1.5,
                20,
                b.source,
            );
        }
    }

    fn bomb_tick(&mut self) {
        self.clear_bullets();
        for e in &mut self.enemies {
            if e.mover.pos.y < HALF_H {
                e.hp -= BOMB_DAMAGE * 3.0;
            }
        }
        self.collect_dead_enemies();
        let event = self.boss.as_mut().and_then(|b| b.damage(BOMB_DAMAGE));
        if let Some(event) = event {
            self.on_boss_event(event);
        }
    }

    // ---------- Joueur ----------

    fn check_player(&mut self) {
        let at = self.player.pos;
        // Frôler rapporte des points, même invulnérable.
        let mut grazed = false;
        for b in &mut self.bullets {
            if !b.grazed && b.distance(at).is_some_and(|d| d < GRAZE) {
                b.grazed = true;
                grazed = true;
                self.graze += 1;
                self.score += GRAZE_SCORE;
            }
        }
        if grazed {
            self.sounds.push(Sound::Graze);
        }
        if !self.player.vulnerable() {
            return;
        }
        let shot = self
            .bullets
            .iter()
            .any(|b| b.distance(at).is_some_and(|d| d < HITBOX));
        let rammed =
            self.enemies
                .iter()
                .any(|e| e.unit.airborne() && e.mover.pos.distance(at) < e.unit.radius() * 0.7)
                || self.boss.as_ref().is_some_and(|b| {
                    b.plan.form.flies() && b.hit_test(at, -b.plan.half_size.y * 0.3)
                });
        if shot || rammed {
            self.on_player_hit();
        }
    }

    fn on_player_hit(&mut self) {
        self.spoil_spell();
        let at = self.player.pos;
        self.sounds.push(Sound::PlayerDown);
        self.explode(at, 4.0, Source::Boss);
        self.clear_bullets();
        if !self.player.lose_life() {
            // Le record retient le score d'avant le continue.
            self.hi_score = self.hi_score.max(self.score);
            self.mode = Mode::Continue {
                frames: CONTINUE_FRAMES,
            };
        }
    }

    /// Le chiffre affiché par le compte à rebours, de 9 à 0.
    pub fn countdown(&self) -> Option<u32> {
        match self.mode {
            Mode::Continue { frames } => Some(frames.saturating_sub(1) / 60),
            Mode::Title | Mode::Playing | Mode::Over => None,
        }
    }

    /// Un pas du compte à rebours : le tir continue la partie, la bombe
    /// passe directement au chiffre suivant, comme sur les bornes.
    fn step_continue(&mut self, frames: u32, input: &Input) {
        let ready = CONTINUE_FRAMES - frames >= CONTINUE_GUARD;
        if ready && input.start {
            self.continue_game();
            return;
        }
        let frames = if ready && input.bomb {
            frames.saturating_sub(1) / 60 * 60
        } else {
            frames - 1
        };
        self.mode = if frames == 0 {
            Mode::Over
        } else {
            Mode::Continue { frames }
        };
    }

    /// Repart là où l'avion est tombé, avec toutes ses vies. Comme dans
    /// Touhou, le score repart de zéro et son dernier chiffre compte les
    /// continues utilisés.
    fn continue_game(&mut self) {
        self.continues += 1;
        self.player = Player::new(self.difficulty.lives(), self.ship);
        self.score = u64::from(self.continues.min(9));
        // Le score repart de zéro : les paliers de vie aussi.
        self.extends = 0;
        self.mode = Mode::Playing;
    }

    /// Une explosion de puissance donnée (1 : petit ennemi, 7 : grand
    /// boss) : des étincelles, une onde de choc, un tremblement de l'écran.
    fn explode(&mut self, pos: Vec2, power: f32, source: Source) {
        let n = (14.0 * power) as usize;
        burst(
            &mut self.sparks,
            &mut self.rng,
            pos,
            n,
            2.5 + power,
            30 + (8.0 * power) as u32,
            source,
        );
        let life = 18 + (5.0 * power) as u32;
        self.blasts.push(Blast {
            pos,
            radius: 18.0 + 16.0 * power,
            life,
            max_life: life,
            source,
        });
        self.shake = (self.shake + 1.2 * power).min(MAX_SHAKE);
    }

    /// Étincelles, ondes de choc, tremblement et explosions en attente :
    /// tout continue même hors partie, pour finir les explosions en cours.
    fn update_effects(&mut self) {
        for s in &mut self.sparks {
            s.pos += s.vel;
            s.vel *= 0.94;
            s.life -= 1;
        }
        self.sparks.retain(|s| s.life > 0);
        for b in &mut self.blasts {
            b.life -= 1;
        }
        self.blasts.retain(|b| b.life > 0);
        self.shake *= 0.88;
        if self.shake < 0.2 {
            self.shake = 0.0;
        }
        let mut due = Vec::new();
        self.pending_blasts.retain_mut(|p| {
            p.delay = p.delay.saturating_sub(1);
            if p.delay == 0 {
                due.push((p.pos, p.power));
            }
            p.delay > 0
        });
        for (pos, power) in due {
            self.sounds.push(Sound::Explosion(Size::Middle));
            self.explode(pos, power, Source::Boss);
        }
    }
}

/// Tourne la vitesse `vel` vers `toward` d'au plus `max_turn` radians, sans
/// changer sa norme.
fn steer(vel: Vec2, toward: Vec2, max_turn: f32) -> Vec2 {
    if toward == Vec2::ZERO {
        return vel;
    }
    let turn = vel.angle_to(toward).clamp(-max_turn, max_turn);
    Vec2::from_angle(turn).rotate(vel)
}

/// En dessous de cette ordonnée, les ennemis d'en bas ne tirent plus.
const GROUND_FIRE_FLOOR: f32 = -HALF_H * 0.25;

/// Vitesse de rotation des canons d'en bas, en degrés par image.
const GUN_TURN: f32 = 2.5;

/// Tourne l'angle `from` vers `to` (en degrés) d'au plus `step`, par le plus
/// court chemin.
fn turn_toward(from: f32, to: f32, step: f32) -> f32 {
    let delta = (to - from + 540.0).rem_euclid(360.0) - 180.0;
    from + delta.clamp(-step, step)
}

/// Ajoute des projectiles ennemis, dans la limite du garde-fou.
fn add_bullets(bullets: &mut Vec<Bullet>, shots: Vec<(Shot, Source)>) {
    let room = MAX_BULLETS.saturating_sub(bullets.len());
    bullets.extend(shots.into_iter().take(room).map(|(shot, source)| Bullet {
        mover: shot.mover,
        runner: shot.runner,
        source,
        grazed: false,
        shape: shot.shape,
        tint: shot.tint,
        hue_shift: shot.hue_shift,
        age: 0,
    }));
}

fn burst(
    sparks: &mut Vec<Spark>,
    rng: &mut Rng,
    pos: Vec2,
    n: usize,
    speed: f32,
    life: u32,
    source: Source,
) {
    for _ in 0..n {
        let dir = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let life = (life as f32 * rng.range(0.5, 1.0)) as u32 + 1;
        sparks.push(Spark {
            pos,
            vel: dir * speed * rng.range(0.2, 1.0),
            life,
            max_life: life,
            source,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::patterns::Pattern;

    fn playing() -> Game {
        let mut g = Game::new(7);
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        g
    }

    /// Un avion invulnérable qui tire sans arrêt en suivant la cible la plus basse.
    fn autopilot(g: &mut Game, frames: u32) {
        for _ in 0..frames {
            g.player.grace = 10;
            let target = g
                .boss
                .as_ref()
                .map(|b| b.pos)
                .or_else(|| {
                    g.enemies
                        .iter()
                        .map(|e| e.mover.pos)
                        .min_by(|a, b| a.y.total_cmp(&b.y))
                })
                .unwrap_or(Vec2::ZERO);
            let dx = (target.x - g.player.pos.x).clamp(-1.0, 1.0);
            g.step(&Input {
                axis: Vec2::new(dx, 0.0),
                fire: true,
                ..Input::default()
            });
        }
    }

    #[test]
    fn focus_locks_enemies_ahead_and_lasers_home_in() {
        let mut g = playing();
        g.player.pos = Vec2::new(0.0, -250.0);
        let mut ahead = Enemy::flyer(
            Size::Large,
            Vec2::new(80.0, 100.0),
            Pattern::MoveHover,
            Pattern::SmallAimed,
            false,
        );
        ahead.id = 41;
        let mut behind = ahead.clone();
        behind.id = 42;
        behind.mover.pos = Vec2::new(0.0, -300.0);
        g.enemies = vec![ahead, behind];
        let focus_fire = Input {
            focus: true,
            fire: true,
            ..Input::default()
        };
        g.step(&focus_fire);
        assert_eq!(g.locks.len(), 1, "seul celui de devant");
        assert_eq!(g.locks[0].aim, Aim::Enemy(41));
        assert!(g.sounds.contains(&Sound::Lock));
        let lasers = g.shots.iter().filter(|s| s.homing.is_some()).count();
        assert_eq!(lasers, 1);
        let before = g.enemies.iter().find(|e| e.id == 41).map(|e| e.hp);
        for _ in 0..60 {
            g.player.grace = 10;
            g.step(&focus_fire);
        }
        let after = g.enemies.iter().find(|e| e.id == 41).map(|e| e.hp);
        assert!(after < before, "les lasers l'atteignent");
        g.step(&Input::default());
        assert!(g.locks.is_empty(), "lâcher le mode lent libère les cibles");
    }

    #[test]
    fn steering_keeps_speed_and_turns_gradually() {
        let v = steer(Vec2::new(0.0, 10.0), Vec2::new(1.0, 0.0), 0.2);
        assert!((v.length() - 10.0).abs() < 1e-4);
        assert!(v.x > 0.0 && v.y > 9.0);
    }

    #[test]
    fn a_train_boss_stops_the_scenery_on_its_bridge() {
        let mut g = playing();
        let plan = (1..500)
            .map(|seed| {
                boss::BossPlan::generate(&mut Rng::new(seed), 2, true, terrain::Biome::River, &[])
            })
            .find(|p| p.form == Form::Train)
            .expect("un train");
        g.section = stage::BOSS_SECTION;
        g.section_frame = 0;
        g.plan.boss = plan;
        g.step(&Input::default());
        let bridge = g.bridge.expect("un pont");
        for _ in 0..600 {
            g.player.grace = 10;
            g.step(&Input::default());
        }
        let boss = g.boss.as_ref().expect("le train");
        assert!(boss.holds_scroll());
        let train_y = boss.pos.y;
        let scroll = g.scroll;
        g.step(&Input::default());
        assert_eq!(g.scroll, scroll, "le décor s'est arrêté");
        assert!(
            (bridge - g.scroll - train_y).abs() < 1.0,
            "le train est sur son pont"
        );
    }

    #[test]
    fn guns_turn_the_short_way() {
        assert_eq!(turn_toward(350.0, 10.0, 5.0), 355.0);
        assert_eq!(turn_toward(10.0, 350.0, 5.0), 5.0);
        assert_eq!(turn_toward(180.0, 182.0, 5.0), 182.0);
    }

    fn ground_wave(spawn: stage::Spawn, gun: Pattern) -> stage::Appearance {
        stage::Appearance {
            spawn,
            gun,
            count: 1,
            interval: 0,
            group_interval: 1000,
            first_delay: 0,
        }
    }

    #[test]
    fn turrets_ride_the_scrolling_shore_and_cannot_ram() {
        let mut g = playing();
        let mut placed = None;
        // Une berge assez large finit toujours par passer.
        for _ in 0..3000 {
            let a = ground_wave(
                stage::Spawn::Turret {
                    side: terrain::Side::Left,
                    inset: 20.0,
                },
                Pattern::TurretBurst,
            );
            if let Some(e) = Enemy::spawn(&a, &g.plan.terrain, g.scroll) {
                placed = Some(e);
                break;
            }
            g.scroll += 10.0;
        }
        let mut turret = placed.expect("une rive assez large pour une tourelle");
        let x = turret.mover.pos.x;
        turret.mover.pos.y = 0.0;
        g.enemies = vec![turret];
        g.player.pos = Vec2::new(x, 0.0);
        g.player.grace = 0;
        g.step(&Input::default());
        let t = &g.enemies[0];
        assert_eq!(t.mover.pos.x, x, "une tourelle ne quitte pas sa rive");
        assert!(
            (t.mover.pos.y + SCROLL).abs() < 1e-4,
            "elle défile avec le décor"
        );
        assert_eq!(g.player.lives, player::START_LIVES, "on la survole");
    }

    #[test]
    fn ground_units_hold_fire_once_passed() {
        let mut g = playing();
        let a = ground_wave(
            stage::Spawn::Boat {
                hull: enemy::Hull::Skiff,
                lane: 0.0,
                speed: 0.0,
            },
            Pattern::TurretBurst,
        );
        let mut boat = Enemy::spawn(&a, &g.plan.terrain, g.scroll).expect("un bateau");
        boat.mover.pos.y = -HALF_H * 0.6;
        g.enemies = vec![boat];
        g.player.pos = Vec2::new(0.0, -HALF_H + 30.0);
        for _ in 0..200 {
            g.player.grace = 10;
            g.step(&Input::default());
        }
        assert!(g.bullets.is_empty(), "un bateau dépassé ne tire plus");
    }

    #[test]
    fn boats_stay_on_the_river_and_their_guns_track_the_player() {
        let mut g = playing();
        let a = ground_wave(
            stage::Spawn::Boat {
                hull: enemy::Hull::Barge,
                lane: 0.4,
                speed: 0.3,
            },
            Pattern::TurretBurst,
        );
        g.enemies = vec![Enemy::spawn(&a, &g.plan.terrain, g.scroll).expect("un bateau")];
        g.player.pos = Vec2::new(-200.0, -250.0);
        let mut fired = false;
        for _ in 0..400 {
            g.player.grace = 10;
            g.step(&Input::default());
            let Some(boat) = g.enemies.first() else {
                break;
            };
            let (left, right) = g.plan.terrain.shores(boat.mover.pos.y + g.scroll);
            assert!(boat.mover.pos.x > left && boat.mover.pos.x < right);
            fired |= !g.bullets.is_empty();
        }
        assert!(fired, "la barge tire");
        let boat = &g.enemies[0];
        assert_eq!(boat.guns.len(), 2, "canons de proue et de poupe");
        let gun = &boat.guns[0];
        let aim = aim_angle(boat.gun_pos(gun), g.player.pos);
        assert!(turn_toward(gun.facing, aim, 0.0) == gun.facing);
        assert!((turn_toward(gun.facing, aim, 360.0) - gun.facing).abs() < 10.0);
    }

    #[test]
    fn starting_enters_stage_one() {
        let g = playing();
        assert_eq!(g.mode, Mode::Playing);
        assert_eq!(g.plan.number, 1);
        assert_eq!(g.message, Some((Message::Stage(1), MESSAGE_FRAMES)));
    }

    #[test]
    fn a_kill_explodes_with_sound_shockwave_and_shake() {
        let mut g = playing();
        let mut e = Enemy::flyer(
            Size::Large,
            Vec2::new(0.0, 100.0),
            Pattern::MoveHover,
            Pattern::SmallAimed,
            false,
        );
        e.hp = 0.0;
        g.enemies.push(e);
        g.step(&Input::default());
        assert!(g.sounds.contains(&Sound::Explosion(Size::Large)));
        assert_eq!(g.blasts.len(), 1);
        assert!(g.shake > 0.0);
        for _ in 0..200 {
            g.step(&Input::default());
        }
        assert!(g.blasts.is_empty() && g.shake == 0.0, "tout retombe");
    }

    #[test]
    fn a_fallen_boss_breaks_apart_in_a_chain_of_explosions() {
        let mut g = playing();
        let mut boss = Boss::new(g.plan.mid_boss.clone());
        boss.entering = false;
        boss.pos = Vec2::new(0.0, 150.0);
        g.boss = Some(boss);
        g.on_boss_event(BossEvent::Defeated(PhaseEnd {
            timed_out: false,
            spell: None,
            time_left: 0.5,
        }));
        assert!(g.sounds.contains(&Sound::BossDown { big: false }));
        let mut chained = 0;
        for _ in 0..120 {
            g.step(&Input::default());
            chained += g
                .sounds
                .iter()
                .filter(|s| matches!(s, Sound::Explosion(_)))
                .count();
        }
        assert!(chained >= 5, "explosions en chaîne : {chained}");
    }

    fn kill_last_life(g: &mut Game) {
        g.player.lives = 1;
        g.player.grace = 0;
        g.player.bomb = 0;
        g.score = 12_345;
        g.on_player_hit();
    }

    fn wait(g: &mut Game, frames: u32) {
        for _ in 0..frames {
            g.step(&Input::default());
        }
    }

    #[test]
    fn the_last_life_offers_a_continue() {
        let mut g = playing();
        let stage = g.plan.number;
        kill_last_life(&mut g);
        assert_eq!(g.countdown(), Some(9));
        assert_eq!(g.hi_score, 12_345, "le record garde le score d'avant");

        // Un tir trop tôt est ignoré : il était sans doute maintenu.
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert!(matches!(g.mode, Mode::Continue { .. }));

        wait(&mut g, 60);
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!(g.mode, Mode::Playing);
        assert_eq!(g.plan.number, stage, "on repart au même endroit");
        assert_eq!(g.player.lives, g.difficulty.lives());
        assert_eq!((g.score, g.continues), (1, 1));
        assert_eq!(g.hi_score, 12_345);
    }

    #[test]
    fn the_countdown_ends_the_game() {
        let mut g = playing();
        kill_last_life(&mut g);
        wait(&mut g, CONTINUE_FRAMES - 1);
        assert_eq!(g.countdown(), Some(0));
        wait(&mut g, 1);
        assert_eq!(g.mode, Mode::Over);
    }

    #[test]
    fn the_bomb_key_skips_a_second() {
        let mut g = playing();
        kill_last_life(&mut g);
        wait(&mut g, CONTINUE_GUARD);
        let bomb = Input {
            bomb: true,
            ..Input::default()
        };
        g.step(&bomb);
        assert_eq!(g.countdown(), Some(8));
        for _ in 0..8 {
            g.step(&bomb);
        }
        assert_eq!(g.countdown(), Some(0));
        g.step(&bomb);
        assert_eq!(g.mode, Mode::Over);
    }

    #[test]
    fn a_new_game_forgets_the_continues() {
        let mut g = playing();
        g.continues = 3;
        g.mode = Mode::Over;
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!((g.continues, g.score), (0, 0));
    }

    #[test]
    fn levels_are_random_by_default_and_can_be_fixed() {
        let mut g = Game::new(5);
        assert_eq!(g.levels, Levels::Random);
        g.start(1);
        let first = g.plan.clone();
        g.mode = Mode::Over;
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_ne!(g.plan, first, "une nouvelle partie, de nouveaux niveaux");

        g.mode = Mode::Over;
        g.step(&Input {
            row: 2,
            ..Input::default()
        });
        g.step(&Input {
            menu: 1,
            ..Input::default()
        });
        assert_eq!(g.levels, Levels::Fixed);
        g.start(1);
        assert_eq!(g.plan, StagePlan::generate(1, 0, Ship::Plane));
    }

    #[test]
    fn difficulty_is_chosen_on_the_title_screen() {
        let mut g = Game::new(1);
        assert_eq!(g.difficulty, Difficulty::Normal);
        g.step(&Input {
            row: 1,
            ..Input::default()
        });
        g.step(&Input {
            menu: -1,
            ..Input::default()
        });
        assert_eq!(g.difficulty, Difficulty::Easy);
        g.step(&Input {
            menu: -1,
            ..Input::default()
        });
        assert_eq!(g.difficulty, Difficulty::Easy, "pas de bouclage");
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!(g.player.lives, 5);
        assert_eq!(g.rank(), 0.0, "le rang ne descend pas sous zéro");
        // Pendant la partie, le choix est figé.
        g.step(&Input {
            menu: 1,
            ..Input::default()
        });
        assert_eq!(g.difficulty, Difficulty::Easy);
    }

    #[test]
    fn the_ship_is_chosen_first_on_the_title_screen_and_shapes_the_game() {
        let mut g = Game::new(1);
        assert_eq!((g.title_row, g.ship), (TitleRow::Ship, Ship::Plane));
        g.step(&Input {
            menu: -1,
            ..Input::default()
        });
        assert_eq!(g.ship, Ship::Lantern);
        let plane_speed = Game::new(1).bullet_scale();
        g.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!(g.player.ship, Ship::Lantern);
        assert!(
            g.bullet_scale() < plane_speed,
            "la nuit ralentit les projectiles"
        );
        assert!(g.night > 0.8, "la lanterne joue de nuit");
        let sight = g.sight;
        for _ in 0..40 {
            g.player.grace = 10;
            g.step(&Input {
                focus: true,
                ..Input::default()
            });
        }
        assert!(g.sight > sight, "en mode lent, la lumière porte plus loin");
        assert!(g.locks.is_empty(), "seul l'avion verrouille");
    }

    #[test]
    fn harder_difficulties_raise_rank_and_bullet_speed() {
        let mut easy = Game::new(1);
        easy.difficulty = Difficulty::Easy;
        let mut hard = Game::new(1);
        hard.difficulty = Difficulty::Hard;
        assert!(hard.rank() > easy.rank());
        assert!(hard.bullet_scale() > easy.bullet_scale());
    }

    #[test]
    fn waves_spawn_enemies_that_shoot() {
        let mut g = playing();
        let mut seen_enemy = false;
        let mut seen_bullet = false;
        for _ in 0..(INTRO_FRAMES + WAVE_FRAMES) {
            g.player.grace = 10;
            g.step(&Input::default());
            seen_enemy |= !g.enemies.is_empty();
            seen_bullet |= !g.bullets.is_empty();
        }
        assert!(seen_enemy && seen_bullet);
    }

    #[test]
    fn a_bullet_on_the_hitbox_costs_a_life_and_clears_the_screen() {
        let mut g = playing();
        g.player.grace = 0;
        let at = g.player.pos;
        g.bullets.push(Bullet {
            mover: Mover::new(at, 180.0, 0.0),
            runner: None,
            source: Source::Boss,
            grazed: false,
            shape: Shape::Orb,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        });
        g.bullets.push(Bullet {
            mover: Mover::new(at + Vec2::new(0.0, 200.0), 180.0, 0.0),
            runner: None,
            source: Source::Boss,
            grazed: false,
            shape: Shape::Orb,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        });
        g.step(&Input::default());
        assert_eq!(g.player.lives, player::START_LIVES - 1);
        assert!(g.bullets.is_empty());
    }

    fn laser_at(pos: Vec2, direction: f32) -> Bullet {
        Bullet {
            mover: Mover::new(pos, direction, 0.0),
            runner: None,
            source: Source::Boss,
            grazed: true,
            shape: Shape::Laser,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        }
    }

    #[test]
    fn a_laser_warns_before_it_burns_then_goes_out() {
        let mut g = playing();
        g.player.grace = 0;
        let at = g.player.pos;
        // Un rayon vertical qui descend droit sur l'avion, depuis le haut.
        g.bullets.push(laser_at(at + Vec2::new(0.0, 400.0), 180.0));
        for _ in 0..LASER_WARN - 2 {
            g.step(&Input::default());
            g.player.pos = at;
        }
        assert_eq!(
            g.player.lives,
            player::START_LIVES,
            "le trait d'annonce ne blesse pas"
        );
        assert!(matches!(
            g.bullets[0].laser_phase(),
            Some(LaserPhase::Warning(_))
        ));
        for _ in 0..4 {
            g.step(&Input::default());
            g.player.pos = at;
        }
        assert_eq!(
            g.player.lives,
            player::START_LIVES - 1,
            "le rayon allumé blesse"
        );
    }

    #[test]
    fn a_laser_stays_put_hits_only_near_its_line_and_expires() {
        let mut g = playing();
        let start = Vec2::new(0.0, 300.0);
        g.bullets.push(Bullet {
            age: LASER_WARN,
            ..laser_at(start, 180.0)
        });
        let beam = &g.bullets[0];
        assert!(beam.distance(Vec2::new(2.0, -100.0)).unwrap() < 0.0);
        assert!(
            beam.distance(Vec2::new(LASER_HALF_WIDTH, -100.0)).unwrap() > 0.0,
            "il touche moins large qu'on ne le voit"
        );
        g.player.grace = 10_000;
        for _ in 0..LASER_ON + LASER_FADE {
            g.step(&Input::default());
        }
        assert!(
            g.bullets
                .iter()
                .all(|b| b.shape != Shape::Laser || b.mover.pos == start)
        );
        g.step(&Input::default());
        assert!(
            g.bullets.iter().all(|b| b.shape != Shape::Laser),
            "éteint, il disparaît"
        );
    }

    #[test]
    fn long_bullets_hit_along_their_course() {
        let rice = Bullet {
            mover: Mover::new(Vec2::ZERO, 90.0, 1.0),
            runner: None,
            source: Source::Boss,
            grazed: false,
            shape: Shape::Rice,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        };
        // Couché vers la droite : touché sur sa longueur, pas sur sa largeur.
        assert!(rice.distance(Vec2::new(5.0, 0.0)).unwrap() < HITBOX);
        assert!(rice.distance(Vec2::new(0.0, 5.0)).unwrap() > HITBOX);
    }

    #[test]
    fn grazing_scores_once_per_bullet() {
        let mut g = playing();
        let near = g.player.pos + Vec2::new(GRAZE - 2.0, 0.0);
        g.bullets.push(Bullet {
            mover: Mover::new(near, 0.0, 0.0),
            runner: None,
            source: Source::Boss,
            grazed: false,
            shape: Shape::Orb,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        });
        g.step(&Input::default());
        g.step(&Input::default());
        assert_eq!(g.graze, 1);
    }

    #[test]
    fn a_bomb_clears_bullets_and_protects() {
        let mut g = playing();
        g.player.grace = 0;
        let at = g.player.pos;
        g.bullets.push(Bullet {
            mover: Mover::new(at, 180.0, 0.0),
            runner: None,
            source: Source::Boss,
            grazed: false,
            shape: Shape::Orb,
            tint: None,
            hue_shift: 0.0,
            age: 0,
        });
        g.step(&Input {
            bomb: true,
            ..Input::default()
        });
        assert_eq!(g.player.lives, player::START_LIVES);
        assert_eq!(g.player.bombs, player::START_BOMBS - 1);
    }

    #[test]
    fn losing_every_life_asks_to_continue() {
        let mut g = playing();
        g.score = 1234;
        for _ in 0..player::START_LIVES {
            g.player.grace = 0;
            g.player.bomb = 0;
            g.on_player_hit();
        }
        assert_eq!(g.countdown(), Some(9));
        assert_eq!(g.hi_score, 1234);
    }

    /// Un grand boss arrivé, à sa première spell card déclarée.
    fn at_spell_card() -> Game {
        let mut g = playing();
        let plan = boss::BossPlan::generate(&mut Rng::new(5), 1, true, terrain::Biome::River, &[]);
        let mut boss = Boss::new(plan);
        boss.entering = false;
        boss.damage(boss.hp);
        boss.pause = 0;
        g.boss = Some(boss);
        g.message = None;
        g.step(&Input::default());
        assert!(g.sounds.contains(&Sound::SpellCard));
        g
    }

    fn finish_phase(g: &mut Game) {
        let event = g
            .boss
            .as_mut()
            .and_then(|b| b.damage(b.hp))
            .expect("phase vaincue");
        g.on_boss_event(event);
    }

    #[test]
    fn a_spell_card_beaten_cleanly_pays_its_bonus() {
        let mut g = at_spell_card();
        let card = g.spell.expect("carte déclarée").card;
        let before = g.score;
        finish_phase(&mut g);
        let Some((SpellOutcome::Captured { card: got, bonus }, _)) = g.spell_outcome else {
            panic!("carte capturée attendue : {:?}", g.spell_outcome);
        };
        assert_eq!(got, card);
        assert_eq!(g.score, before + bonus);
        assert!(g.spell.is_none());
        assert!(g.bullets.is_empty(), "l'écran se vide entre deux cartes");
    }

    #[test]
    fn bombing_or_dying_during_a_spell_card_loses_its_bonus() {
        let mut g = at_spell_card();
        g.step(&Input {
            bomb: true,
            ..Input::default()
        });
        assert!(!g.spell.expect("toujours déclarée").clean);
        finish_phase(&mut g);
        assert!(matches!(
            g.spell_outcome,
            Some((SpellOutcome::Failed { .. }, _))
        ));

        let mut g = at_spell_card();
        g.on_player_hit();
        let before = g.score;
        finish_phase(&mut g);
        assert!(matches!(
            g.spell_outcome,
            Some((SpellOutcome::Failed { .. }, _))
        ));
        assert_eq!(g.score, before);
    }

    #[test]
    fn a_night_card_darkens_the_screen_until_it_ends() {
        let mut g = playing();
        let plan = boss::BossPlan::generate(&mut Rng::new(5), 1, true, terrain::Biome::River, &[]);
        let mut boss = Boss::new(plan);
        boss.plan.phases[1].spell = Some(SpellCard::ShadowBats);
        boss.entering = false;
        boss.damage(boss.hp);
        boss.pause = 0;
        g.boss = Some(boss);
        for _ in 0..10 {
            g.step(&Input::default());
        }
        assert!(g.night > 0.0 && g.night < 1.0, "la nuit tombe en fondu");
        for _ in 0..60 {
            g.player.grace = 10;
            g.step(&Input::default());
        }
        assert_eq!(g.night, 1.0);
        finish_phase(&mut g);
        for _ in 0..60 {
            g.player.grace = 10;
            g.step(&Input::default());
        }
        assert_eq!(g.night, 0.0, "le jour revient avec la phase suivante");
        assert!(
            SpellCard::ALL
                .iter()
                .filter(|c| c.dark())
                .all(|c| c.owner().is_none())
        );
    }

    #[test]
    fn boss_turrets_have_their_own_shade_and_fragments_inherit_it() {
        let mut g = playing();
        let plan = boss::BossPlan::generate(&mut Rng::new(5), 7, true, terrain::Biome::River, &[]);
        let mut boss = Boss::new(plan);
        boss.entering = false;
        boss.pos.y = HALF_H * 0.5;
        g.boss = Some(boss);
        g.section = g
            .plan
            .sections
            .iter()
            .position(|x| matches!(x, Section::Boss))
            .unwrap();
        g.section_frame = 1;
        for _ in 0..600 {
            g.player.grace = 10;
            g.step(&Input::default());
        }
        let shades: std::collections::HashSet<_> = g
            .bullets
            .iter()
            .map(|b| (b.hue_shift * 100.0) as i32)
            .collect();
        assert!(shades.len() >= 2, "plusieurs nuances : {shades:?}");
    }

    #[test]
    fn score_milestones_give_extra_lives_then_bombs() {
        let mut g = playing();
        let lives = g.player.lives;
        g.score = extend_at(0);
        g.step(&Input::default());
        assert_eq!(g.player.lives, lives + 1);
        assert!(g.sounds.contains(&Sound::ExtraLife));
        assert_eq!(g.message.map(|(m, _)| m), Some(Message::ExtraLife));
        // Un palier ne sert qu'une fois.
        g.step(&Input::default());
        assert_eq!(g.player.lives, lives + 1);
        // Les paliers continuent au-delà de la liste.
        assert!(extend_at(EXTENDS.len()) > EXTENDS[EXTENDS.len() - 1]);
        assert!(extend_at(EXTENDS.len() + 1) > extend_at(EXTENDS.len()));
        // Au maximum de vies, une bombe à la place.
        g.player.lives = MAX_LIVES;
        let bombs = g.player.bombs;
        g.score = extend_at(1);
        g.step(&Input::default());
        assert_eq!((g.player.lives, g.player.bombs), (MAX_LIVES, bombs + 1));
    }

    /// Pour chaque vaisseau, un niveau au pilote automatique : la durée des
    /// boss et la densité moyenne de projectiles. La lanterne s'approche à
    /// portée de flamme.
    #[test]
    #[ignore = "mesure : cargo test -- --ignored --nocapture"]
    fn measure_ships() {
        for ship in Ship::ALL {
            for number in [1, 5] {
                let mut g = Game::new(7);
                g.levels = Levels::Fixed;
                g.ship = ship;
                g.start(number);
                let mut frames = [0u32; stage::SECTIONS];
                let mut bullets = [0usize; stage::SECTIONS];
                while g.plan.number == number && g.frame < 60 * 60 * 12 {
                    g.player.grace = 10;
                    let target = g
                        .boss
                        .as_ref()
                        .map(|b| b.pos)
                        .or_else(|| {
                            g.enemies
                                .iter()
                                .filter(|e| e.mover.pos.y < HALF_H)
                                .map(|e| e.mover.pos)
                                .min_by(|a, b| a.y.total_cmp(&b.y))
                        })
                        .unwrap_or(Vec2::new(0.0, 200.0));
                    let dx = (target.x - g.player.pos.x).clamp(-1.0, 1.0);
                    let dy = if ship == Ship::Lantern {
                        ((target.y - 100.0 - g.player.pos.y) / 5.0).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    let section = g.section;
                    g.step(&Input {
                        axis: Vec2::new(dx, dy),
                        fire: true,
                        ..Input::default()
                    });
                    frames[section] += 1;
                    bullets[section] += g.bullets.len();
                }
                let secs = |s: usize| frames[s] as f32 / 60.0;
                let density: Vec<usize> = (1..stage::SECTIONS)
                    .filter(|&s| s != stage::MID_BOSS_SECTION && s != stage::BOSS_SECTION)
                    .map(|s| bullets[s] / frames[s].max(1) as usize)
                    .collect();
                println!(
                    "{:<9} niv {number} : intermédiaire {:>5.1} s, grand boss {:>5.1} s, projectiles {density:?}, score {}",
                    ship.label(),
                    secs(stage::MID_BOSS_SECTION),
                    secs(stage::BOSS_SECTION),
                    g.score
                );
            }
        }
    }

    #[test]
    #[ignore = "mesure : cargo test -- --ignored --nocapture"]
    fn measure_scores_and_spell_density() {
        let mut g = playing();
        for _ in 0..200 {
            autopilot(&mut g, 1000);
            if g.plan.number == 4 {
                break;
            }
            if g.message.is_some_and(|(m, f)| {
                matches!(m, Message::StageClear(_)) && f == MESSAGE_FRAMES - 1
            }) {
                println!("fin du niveau {} : score {}", g.plan.number - 1, g.score);
            }
        }
        println!("score au niveau {} : {}", g.plan.number, g.score);
        for card in SpellCard::ALL {
            let mut g = playing();
            let form = card.owner().unwrap_or(Form::Saucer);
            let mut plan =
                boss::BossPlan::generate(&mut Rng::new(3), 1, true, terrain::Biome::River, &[]);
            plan.form = form;
            plan.phases[1].spell = Some(card);
            let mut b = Boss::new(plan);
            b.entering = false;
            b.damage(b.hp);
            b.pause = 0;
            g.boss = Some(b);
            let mut total = 0;
            for _ in 0..1200 {
                g.player.grace = 10;
                g.step(&Input::default());
                if let Some(b) = &mut g.boss {
                    b.hp = 1e9;
                }
                total += g.bullets.len();
            }
            println!("{:<40} {:>5}", card.name(), total / 1200);
        }
    }

    #[test]
    fn a_full_stage_reaches_both_bosses_then_the_next_stage() {
        let mut g = playing();
        let mut saw_mid_boss = false;
        let mut saw_boss = false;
        for _ in 0..40 {
            autopilot(&mut g, 1000);
            if let Some(b) = &g.boss {
                saw_mid_boss |= !b.plan.big;
                saw_boss |= b.plan.big;
            }
            if g.plan.number == 2 {
                break;
            }
        }
        assert!(saw_mid_boss && saw_boss, "les deux boss doivent apparaître");
        assert_eq!(g.plan.number, 2, "le niveau 1 doit pouvoir être terminé");
    }
}
