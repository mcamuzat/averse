//! Le petit avion du joueur : déplacement, tir, bombes, vies.

use glam::Vec2;

use super::ship::Ship;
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
// La flamme de la lanterne : courte, dense, et qui fait mal.
const FLAME_INTERVAL: u32 = 3;
const FLAME_SPEED: f32 = 7.0;
const FLAME_LIFE: u32 = 16;
const FLAME_FOCUS_LIFE: u32 = 22;
const FLAME_DAMAGE: f32 = 1.1;
/// Vitesse à laquelle les escortes du papillon rejoignent leur place.
const ESCORT_EASE: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    Bullet,
    /// Laser à tête chercheuse de l'avion.
    Laser,
    /// Langue de feu de la lanterne, qui s'éteint vite.
    Flame,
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
    pub ship: Ship,
    /// Les escortes du papillon, en coordonnées de l'aire de jeu.
    pub escorts: Option<[Vec2; 2]>,
    /// Salves tirées, pour faire onduler la flamme.
    volley: u32,
}

impl Player {
    pub fn new(lives: u32, ship: Ship) -> Self {
        let pos = Self::spawn_point();
        Self {
            pos,
            lives,
            bombs: START_BOMBS,
            cooldown: 0,
            grace: RESPAWN_GRACE,
            bomb: 0,
            focused: false,
            ship,
            escorts: ship.escort_offsets(false).map(|o| o.map(|d| pos + d)),
            volley: 0,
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
        // Les escortes suivent avec un peu de retard, et se resserrent en
        // mode lent.
        if let (Some(escorts), Some(offsets)) = (&mut self.escorts, self.ship.escort_offsets(focus))
        {
            for (e, d) in escorts.iter_mut().zip(offsets) {
                *e += (self.pos + d - *e) * ESCORT_EASE;
            }
        }
        self.cooldown = self.cooldown.saturating_sub(1);
        self.grace = self.grace.saturating_sub(1);
        self.bomb = self.bomb.saturating_sub(1);
    }

    /// Tire, selon le vaisseau.
    pub fn fire(&mut self, out: &mut Vec<PlayerShot>) {
        if self.cooldown > 0 {
            return;
        }
        self.volley = self.volley.wrapping_add(1);
        match self.ship {
            Ship::Plane => self.fire_plane(out),
            Ship::Butterfly => self.fire_butterfly(out),
            Ship::Lantern => self.fire_flame(out),
        }
    }

    /// Rafale vers le haut : large et légère en vitesse normale, serrée et
    /// concentrée en mode lent.
    fn fire_plane(&mut self, out: &mut Vec<PlayerShot>) {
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

    /// Le papillon tire droit, et chaque escorte aussi : en mode normal,
    /// trois colonnes qui balaient large ; en mode lent, les escortes
    /// visent un point devant lui et tout converge.
    fn fire_butterfly(&mut self, out: &mut Vec<PlayerShot>) {
        self.cooldown = SHOT_INTERVAL;
        let nose = self.pos + Vec2::new(0.0, 10.0);
        let dxs: &[f32] = if self.focused {
            &[-5.0, -1.7, 1.7, 5.0]
        } else {
            &[-4.0, 0.0, 4.0]
        };
        for &dx in dxs {
            out.push(PlayerShot::bullet(nose + Vec2::new(dx, 0.0), 0.0, 1.0));
        }
        let focus_point = self.pos + Vec2::new(0.0, 160.0);
        for e in self.escorts.into_iter().flatten() {
            let degrees = if self.focused {
                let d = focus_point - e;
                90.0 - d.y.atan2(d.x).to_degrees()
            } else {
                0.0
            };
            out.push(PlayerShot::bullet(e + Vec2::new(0.0, 6.0), degrees, 1.2));
        }
    }

    /// Une langue de feu qui ondule et s'éteint vite : plus large en mode
    /// normal, plus longue et serrée en mode lent.
    fn fire_flame(&mut self, out: &mut Vec<PlayerShot>) {
        self.cooldown = FLAME_INTERVAL;
        let (spread, life) = if self.focused {
            (8.0, FLAME_FOCUS_LIFE)
        } else {
            (22.0, FLAME_LIFE)
        };
        let sway = (self.volley as f32 * 0.7).sin() * 0.35;
        for k in [-1.5, -0.5, 0.5, 1.5] {
            let degrees = (k / 1.5 + sway) * spread;
            out.push(PlayerShot {
                pos: self.pos + Vec2::new(k * 2.0, 8.0),
                vel: Vec2::from_angle((90.0 - degrees).to_radians()) * FLAME_SPEED,
                damage: FLAME_DAMAGE,
                kind: ShotKind::Flame,
                homing: None,
                life,
            });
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
        self.escorts = self
            .ship
            .escort_offsets(false)
            .map(|o| o.map(|d| self.pos + d));
        true
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new(START_LIVES, Ship::Plane)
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

    fn ship(ship: Ship) -> Player {
        Player {
            grace: 0,
            ..Player::new(START_LIVES, ship)
        }
    }

    #[test]
    fn butterfly_escorts_spread_then_close_in_when_focused() {
        let mut p = ship(Ship::Butterfly);
        for _ in 0..40 {
            p.update(Vec2::ZERO, false);
        }
        let gap = |p: &Player| p.escorts.map(|[a, b]| a.distance(b)).unwrap();
        let wide = gap(&p);
        for _ in 0..40 {
            p.update(Vec2::ZERO, true);
        }
        assert!(gap(&p) < wide / 2.0);
        let mut shots = Vec::new();
        p.fire(&mut shots);
        assert_eq!(shots.len(), 6);
        // Les tirs des escortes convergent vers l'axe du papillon.
        let left = shots.iter().find(|s| s.pos.x < p.pos.x - 8.0).unwrap();
        assert!(left.vel.x > 0.0);
        assert!(ship(Ship::Plane).escorts.is_none());
    }

    #[test]
    fn the_lantern_flame_is_short_and_reaches_farther_when_focused() {
        let mut p = ship(Ship::Lantern);
        let mut wide = Vec::new();
        p.fire(&mut wide);
        assert!(wide.iter().all(|s| s.kind == ShotKind::Flame));
        p.cooldown = 0;
        p.focused = true;
        let mut tight = Vec::new();
        p.fire(&mut tight);
        let reach = |v: &[PlayerShot]| v[0].vel.length() * v[0].life as f32;
        assert!(
            reach(&wide) < 130.0,
            "une flamme, pas un tir à travers l'écran"
        );
        assert!(reach(&tight) > reach(&wide));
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
