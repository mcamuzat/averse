//! Le petit avion du joueur : déplacement, tir, bombes, vies.

use glam::Vec2;

use super::{HALF_H, HALF_W};

/// Rayon de la zone touchable : un point au centre de l'avion.
pub const HITBOX: f32 = 2.0;
/// Rayon dans lequel un projectile « frôle » l'avion et rapporte des points.
pub const GRAZE: f32 = 16.0;
const SPEED: f32 = 4.5;
const FOCUS_SPEED: f32 = 1.9;
const MARGIN: f32 = 10.0;
pub const START_LIVES: u32 = 3;
pub const START_BOMBS: u32 = 3;
/// Images d'invulnérabilité après une perte de vie.
pub const RESPAWN_GRACE: u32 = 150;
/// Durée d'une bombe, en images.
pub const BOMB_FRAMES: u32 = 150;
const SHOT_INTERVAL: u32 = 4;
const SHOT_SPEED: f32 = 14.0;
/// Assez pour traverser l'écran.
const SHOT_LIFE: u32 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    Bullet,
    /// Laser à tête chercheuse de l'avion.
    Laser,
}

/// Un tir du joueur.
#[derive(Debug, Clone)]
pub struct PlayerShot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub damage: f32,
    pub kind: ShotKind,
    /// Laser à tête chercheuse : la cible qu'il poursuit.
    pub homing: Option<super::Aim>,
    /// Images avant qu'il ne s'éteigne.
    pub life: u32,
}

impl PlayerShot {
    fn bullet(pos: Vec2, degrees: f32, damage: f32) -> Self {
        Self {
            pos,
            vel: Vec2::from_angle((90.0 - degrees).to_radians()) * SHOT_SPEED,
            damage,
            kind: ShotKind::Bullet,
            homing: None,
            life: SHOT_LIFE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    pub pos: Vec2,
    pub lives: u32,
    pub bombs: u32,
    pub cooldown: u32,
    /// Images restantes d'invulnérabilité.
    pub grace: u32,
    /// Images restantes de bombe active.
    pub bomb: u32,
    pub focused: bool,
}

impl Player {
    pub fn new(lives: u32) -> Self {
        Self {
            pos: Self::spawn_point(),
            lives,
            bombs: START_BOMBS,
            cooldown: 0,
            grace: RESPAWN_GRACE,
            bomb: 0,
            focused: false,
        }
    }

    pub fn spawn_point() -> Vec2 {
        Vec2::new(0.0, -HALF_H + 70.0)
    }

    pub fn vulnerable(&self) -> bool {
        self.grace == 0 && self.bomb == 0
    }

    pub fn update(&mut self, axis: Vec2, focus: bool) {
        self.focused = focus;
        let speed = if focus { FOCUS_SPEED } else { SPEED };
        self.pos += axis.clamp_length_max(1.0) * speed;
        let limit = Vec2::new(HALF_W - MARGIN, HALF_H - MARGIN);
        self.pos = self.pos.clamp(-limit, limit);
        self.cooldown = self.cooldown.saturating_sub(1);
        self.grace = self.grace.saturating_sub(1);
        self.bomb = self.bomb.saturating_sub(1);
    }

    /// Rafale vers le haut : large et légère en vitesse normale, serrée et
    /// concentrée en mode lent (les lasers chercheurs du mode lent partent
    /// de la simulation, qui connaît les cibles).
    pub fn fire(&mut self, out: &mut Vec<PlayerShot>) {
        if self.cooldown > 0 {
            return;
        }
        self.cooldown = SHOT_INTERVAL;
        let nose = self.pos + Vec2::new(0.0, 10.0);
        let pattern: &[(f32, f32)] = if self.focused {
            &[(-6.0, 0.0), (-2.0, 0.0), (2.0, 0.0), (6.0, 0.0)]
        } else {
            &[(-5.0, 0.0), (5.0, 0.0), (-9.0, -7.0), (9.0, 7.0)]
        };
        for &(dx, degrees) in pattern {
            out.push(PlayerShot::bullet(nose + Vec2::new(dx, 0.0), degrees, 1.0));
        }
    }

    /// Déclenche une bombe si possible.
    pub fn try_bomb(&mut self) -> bool {
        if self.bombs == 0 || self.bomb > 0 {
            return false;
        }
        self.bombs -= 1;
        self.bomb = BOMB_FRAMES;
        true
    }

    /// Perte d'une vie ; renvoie faux s'il n'en restait plus.
    pub fn lose_life(&mut self) -> bool {
        if self.lives <= 1 {
            self.lives = 0;
            return false;
        }
        self.lives -= 1;
        self.bombs = START_BOMBS;
        self.grace = RESPAWN_GRACE;
        self.pos = Self::spawn_point();
        true
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new(START_LIVES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_is_slower_and_tighter() {
        let (mut a, mut b) = (Player::default(), Player::default());
        a.update(Vec2::X, false);
        b.update(Vec2::X, true);
        assert!(a.pos.x > b.pos.x);
        let (mut wide, mut tight) = (Vec::new(), Vec::new());
        a.fire(&mut wide);
        b.fire(&mut tight);
        let spread = |v: &[PlayerShot]| v.iter().map(|s| s.vel.x.abs()).fold(0.0, f32::max);
        assert!(spread(&wide) > spread(&tight));
    }

    #[test]
    fn bombs_are_limited_and_exclusive() {
        let mut p = Player::default();
        assert!(p.try_bomb());
        assert!(!p.try_bomb(), "une bombe à la fois");
        p.bomb = 0;
        assert!(p.try_bomb());
        p.bomb = 0;
        assert!(p.try_bomb());
        p.bomb = 0;
        assert!(!p.try_bomb(), "trois bombes seulement");
    }

    #[test]
    fn losing_a_life_restores_bombs_and_grace() {
        let mut p = Player {
            bombs: 0,
            grace: 0,
            ..Player::default()
        };
        assert!(p.lose_life());
        assert_eq!((p.lives, p.bombs), (START_LIVES - 1, START_BOMBS));
        assert!(!p.vulnerable());
        assert!(p.lose_life());
        assert!(!p.lose_life(), "plus de vie");
    }
}
