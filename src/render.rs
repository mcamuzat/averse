//! Dessin vectoriel aux gizmos, par-dessus le décor de papier (`paper`) :
//! petit avion, ennemis, boss et projectiles. Rien n'est dessiné hors de l'aire de jeu, pour ne pas
//! déborder sur le panneau d'informations.

use std::f32::consts::TAU;

use bevy::prelude::*;

use averse::bulletml::direction_vec;
use averse::bulletml::{Shape, Tint};
use averse::sim::boss::{Boss, Form, Lunge};
use averse::sim::enemy::{Enemy, Size, Unit};
use averse::sim::player::{BOMB_FRAMES, Craft, GRAZE, HITBOX, MIRROR_FRAMES, ShotKind};
use averse::sim::{
    BULLET_RADIUS, Blast, Bullet, DANGER_RADIUS, DILATED_SPEED, DILATION_FRAMES, Dilation, Game,
    HALF_H, HALF_W, LASER_HALF_WIDTH, LASER_LENGTH, LaserPhase, Mode, RAY_WARN, Source,
};

pub const BACKGROUND: Color = Color::srgb(0.02, 0.02, 0.05);
const FRAME: Color = Color::srgb(0.3, 0.35, 0.5);
const PLANE: Color = Color::srgb(0.45, 0.95, 1.0);
/// L'argent du miroir, un peu rosé.
const MIRROR: Color = Color::srgb(0.95, 0.85, 1.0);
const SHOT: Color = Color::srgb(0.7, 1.0, 0.9);
const LOCK: Color = Color::srgb(0.4, 1.0, 0.75);

fn inside(p: Vec2, margin: f32) -> bool {
    p.x.abs() < HALF_W + margin && p.y.abs() < HALF_H + margin
}

/// Une couleur choisie par un motif.
fn tint_color(tint: Tint) -> Color {
    let (r, g, b) = match tint {
        Tint::Red => (1.0, 0.25, 0.25),
        Tint::Orange => (1.0, 0.55, 0.15),
        Tint::Yellow => (1.0, 0.9, 0.2),
        Tint::Green => (0.35, 1.0, 0.35),
        Tint::Cyan => (0.25, 0.95, 1.0),
        Tint::Blue => (0.3, 0.45, 1.0),
        Tint::Purple => (0.7, 0.35, 1.0),
        Tint::Pink => (1.0, 0.4, 0.8),
        Tint::White => (0.9, 0.92, 1.0),
    };
    Color::srgb(r, g, b)
}

/// La couleur d'un projectile : celle de son motif s'il en a une ; sinon,
/// pour un boss, sa teinte décalée selon la tourelle et selon la forme,
/// pour que les couches d'une attaque se distinguent.
fn bullet_color(b: &Bullet, boss_hue: f32) -> Color {
    if let Some(tint) = b.tint {
        return tint_color(tint);
    }
    let shape_shift = match b.shape {
        Shape::Orb | Shape::Laser => 0.0,
        Shape::Rice => 0.1,
        Shape::Arrow => -0.1,
        Shape::Big => 0.45,
        Shape::Bubble => 0.55,
        Shape::Pellet => 0.2,
        Shape::Star => 0.3,
        Shape::Kunai => -0.2,
        Shape::Ray => 0.0,
    };
    match b.source {
        Source::Boss => {
            let hue = (boss_hue + b.hue_shift + shape_shift).rem_euclid(1.0);
            Color::hsl(hue * 360.0, 0.9, 0.62)
        }
        // Les ennemis gardent la couleur de leur taille, nuancée selon la
        // forme : moins de rotation que chez les boss, pour rester
        // reconnaissables.
        Source::Enemy(_) => Color::from(
            Hsla::from(source_color(b.source, boss_hue)).rotate_hue(shape_shift * 120.0),
        ),
    }
}

fn source_color(source: Source, boss_hue: f32) -> Color {
    match source {
        Source::Enemy(Size::Small) => Color::srgb(1.0, 0.55, 0.3),
        Source::Enemy(Size::Middle) => Color::srgb(1.0, 0.35, 0.6),
        Source::Enemy(Size::Large) => Color::srgb(0.75, 0.45, 1.0),
        Source::Boss => Color::hsl(boss_hue * 360.0, 0.9, 0.62),
    }
}

pub fn draw_scene(gizmos: &mut Gizmos, game: &Game) {
    let t = game.frame as f32;
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        Vec2::new(HALF_W, HALF_H) * 2.0 + 4.0,
        FRAME,
    );

    let hue = game.boss.as_ref().map_or(0.0, |b| b.plan.hue);
    for e in &game.enemies {
        if inside(e.mover.pos, 0.0) {
            draw_enemy(gizmos, e);
            if e.avenger {
                draw_avenger_mark(gizmos, e.mover.pos, t);
            }
        }
    }
    if let Some(boss) = &game.boss {
        if game.spell.is_some() {
            draw_spell_circle(gizmos, boss, t);
        }
        draw_boss(gizmos, boss, t);
        draw_helpers(gizmos, boss, t);
    }
    for s in &game.sparks {
        if inside(s.pos, -2.0) {
            let fade = s.life as f32 / s.max_life as f32;
            // Les étincelles jeunes brillent, puis refroidissent.
            let color = glow(source_color(s.source, hue), 1.0 + 1.5 * fade).with_alpha(fade);
            gizmos.line_2d(s.pos, s.pos - s.vel * 2.0, color);
        }
    }
    for b in &game.blasts {
        draw_blast(gizmos, b, hue);
    }
    if game.mode == Mode::Playing {
        draw_player(gizmos, game);
    }
    draw_dilation(gizmos, game, t);
    draw_locks(gizmos, game, t);
    for s in &game.shots {
        if !inside(s.pos, -4.0) {
            continue;
        }
        match s.kind {
            // Laser chercheur : un trait lumineux qui laisse une traîne.
            ShotKind::Laser => gizmos.line_2d(s.pos, s.pos - s.vel * 2.2, glow(LOCK, 2.2)),
            ShotKind::Bullet => gizmos.line_2d(s.pos, s.pos - s.vel * 0.8, SHOT.with_alpha(0.7)),
            // Renvoyé par le miroir : une perle argentée et sa traîne.
            ShotKind::Reflected => {
                gizmos.line_2d(
                    s.pos,
                    s.pos - s.vel * 1.2,
                    glow(MIRROR, 1.6).with_alpha(0.6),
                );
                gizmos
                    .circle_2d(s.pos, 2.5, glow(MIRROR, 2.0))
                    .resolution(8);
            }
        }
    }
    // Les lasers d'abord : les projectiles restent lisibles par-dessus.
    for b in game.bullets.iter().filter(|b| b.shape == Shape::Laser) {
        draw_laser(gizmos, b, bullet_color(b, hue), t);
    }
    for b in game.bullets.iter().filter(|b| b.shape != Shape::Laser) {
        if inside(b.mover.pos, -BULLET_RADIUS) {
            draw_bullet(gizmos, b, bullet_color(b, hue));
        }
    }
}

/// Un projectile, selon sa forme : un contour coloré et un cœur blanc.
fn draw_bullet(gizmos: &mut Gizmos, b: &Bullet, color: Color) {
    let p = b.mover.pos;
    let axis = b.axis();
    let core = glow(Color::WHITE, 1.8);
    match b.shape {
        Shape::Orb => {
            gizmos
                .circle_2d(p, BULLET_RADIUS, glow(color, 1.3))
                .resolution(10);
            gizmos.circle_2d(p, BULLET_RADIUS * 0.4, core).resolution(6);
        }
        Shape::Big => {
            gizmos.circle_2d(p, 8.0, glow(color, 1.3)).resolution(16);
            gizmos
                .circle_2d(p, 6.0, glow(color, 0.9).with_alpha(0.6))
                .resolution(14);
            gizmos.circle_2d(p, 3.0, core).resolution(8);
        }
        Shape::Rice => {
            let rot = Rot2::radians(axis.to_angle());
            gizmos
                .ellipse_2d(
                    Isometry2d::new(p, rot),
                    Vec2::new(6.5, 3.0),
                    glow(color, 1.3),
                )
                .resolution(12);
            gizmos.line_2d(p - axis * 3.0, p + axis * 3.0, core);
        }
        Shape::Arrow => {
            let side = axis.perp();
            let (tip, back) = (p + axis * 7.0, p - axis * 5.0);
            let wing = |s: f32| back + side * 3.5 * s;
            gizmos.linestrip_2d(
                [tip, wing(1.0), back + axis * 2.0, wing(-1.0), tip],
                glow(color, 1.4),
            );
            gizmos.line_2d(p - axis * 2.0, p + axis * 4.0, core);
        }
        Shape::Bubble => {
            gizmos
                .circle_2d(p, 9.0, glow(color, 1.2).with_alpha(0.8))
                .resolution(18);
            gizmos
                .circle_2d(p, 7.5, color.with_alpha(0.25))
                .resolution(16);
            // Un reflet, en haut à gauche.
            gizmos
                .circle_2d(p + Vec2::new(-3.0, 3.0), 1.8, core)
                .resolution(6);
        }
        Shape::Pellet => {
            gizmos.circle_2d(p, 2.4, glow(color, 1.6)).resolution(8);
            gizmos.circle_2d(p, 0.9, core).resolution(4);
        }
        Shape::Star => {
            // Elle tourne sur elle-même, quelle que soit sa course.
            let spin = b.age as f32 * 0.15;
            let points: Vec<Vec2> = (0..=10)
                .map(|k| {
                    let r = if k % 2 == 0 { 5.5 } else { 2.4 };
                    p + Vec2::from_angle(spin + k as f32 * TAU / 10.0) * r
                })
                .collect();
            gizmos.linestrip_2d(points, glow(color, 1.5));
            gizmos.circle_2d(p, 1.3, core).resolution(5);
        }
        Shape::Kunai => {
            // Une lame en losange allongé, puis le manche et son anneau.
            let side = axis.perp();
            let (tip, guard) = (p + axis * 8.0, p - axis * 1.0);
            gizmos.linestrip_2d(
                [
                    tip,
                    p + axis * 2.0 + side * 2.2,
                    guard,
                    p + axis * 2.0 - side * 2.2,
                    tip,
                ],
                glow(color, 1.5),
            );
            gizmos.line_2d(guard, p - axis * 5.0, glow(color, 1.0));
            gizmos
                .circle_2d(p - axis * 6.5, 1.5, glow(color, 1.0))
                .resolution(6);
            gizmos.line_2d(p, p + axis * 5.0, core);
        }
        Shape::Ray => draw_ray(gizmos, b, color),
        Shape::Laser => {}
    }
}

/// La marque d'un ennemi qui se vengera : un petit losange rouge qui bat.
fn draw_avenger_mark(gizmos: &mut Gizmos, at: Vec2, t: f32) {
    let beat = 0.6 + 0.4 * (t * 0.2).sin();
    let red = glow(Color::srgb(1.0, 0.2, 0.25), 1.5 + 1.5 * beat);
    polygon(gizmos, at, 3.0 + beat, 4, 0.0, red);
}

/// Un rayon du mode sniper. D'abord sa cible, rouge, qui se resserre sur
/// le point visé et clignote juste avant le coup, reliée au canon par un
/// trait ténu ; puis le coup lui-même, une traînée éclatante.
fn draw_ray(gizmos: &mut Gizmos, b: &Bullet, color: Color) {
    let (p, axis) = (b.mover.pos, b.axis());
    if b.age >= RAY_WARN {
        gizmos.line_2d(p - axis * 40.0, p, glow(color, 3.0));
        gizmos.line_2d(p - axis * 14.0, p, glow(Color::WHITE, 3.0));
        return;
    }
    let Some(mark) = b.mark else {
        return;
    };
    let k = b.age as f32 / RAY_WARN as f32;
    let red = Color::srgb(1.0, 0.25, 0.2);
    gizmos.line_2d(p, mark, red.with_alpha(0.1 + 0.25 * k));
    gizmos
        .circle_2d(p, 1.5 + 3.0 * k, glow(color, 1.5 + 2.0 * k))
        .resolution(8);
    let r = 18.0 - 11.0 * k;
    // Le dernier quart, elle clignote : le coup va partir.
    let blink = k > 0.75 && (b.age / 3).is_multiple_of(2);
    let ring = if blink {
        glow(Color::WHITE, 2.5)
    } else {
        glow(red, 1.6)
    };
    gizmos.circle_2d(mark, r, ring).resolution(20);
    // Quatre crans qui tournent en se resserrant.
    for q in 0..4 {
        let d = Vec2::from_angle(k * 1.5 + q as f32 * TAU / 4.0);
        gizmos.line_2d(mark + d * (r + 2.0), mark + d * (r + 7.0), ring);
    }
    gizmos.circle_2d(mark, 1.2, ring).resolution(6);
}

/// Un laser, comme dans Touhou : un trait fin qui palpite pour prévenir,
/// puis un rayon épais au cœur blanc, puis il s'amincit et s'éteint.
fn draw_laser(gizmos: &mut Gizmos, b: &Bullet, color: Color, t: f32) {
    let Some(phase) = b.laser_phase() else {
        return;
    };
    let axis = b.axis();
    let side = axis.perp();
    // Rogné au cadre, pour ne pas déborder sur le panneau.
    let Some((from, to)) = clip_segment(b.mover.pos, b.mover.pos + axis * LASER_LENGTH, 0.0) else {
        return;
    };
    let born_inside = from == b.mover.pos;
    let (half, light) = match phase {
        LaserPhase::Warning(k) => {
            let pulse = 0.5 + 0.5 * (t * 0.5).sin();
            gizmos.line_2d(
                from,
                to,
                glow(color, 0.8 + 0.6 * k).with_alpha(0.3 + 0.3 * pulse),
            );
            return;
        }
        LaserPhase::Active => (LASER_HALF_WIDTH, 1.0),
        LaserPhase::Fading(k) => (LASER_HALF_WIDTH * (1.0 - k), 1.0 - k),
    };
    // Des traits parallèles pour l'épaisseur, plus clairs vers le cœur.
    let strands = (half / 1.2).ceil() as i32;
    for i in -strands..=strands {
        let k = i as f32 / strands.max(1) as f32;
        let offset = side * k * half;
        let strength = (1.0 - k.abs()) * 0.9 * light + 0.35;
        let Some((a, b)) = clip_segment(from + offset, to + offset, 0.0) else {
            continue;
        };
        gizmos.line_2d(a, b, glow(color, strength).with_alpha(0.55 + 0.45 * light));
    }
    gizmos.line_2d(from, to, glow(Color::WHITE, 1.6 * light));
    if born_inside {
        gizmos
            .circle_2d(from, half + 2.0, glow(color, 1.5 * light))
            .resolution(12);
    }
}

/// Rogne un segment à l'aire de jeu (Liang-Barsky), élargie de `margin`.
fn clip_segment(a: Vec2, b: Vec2, margin: f32) -> Option<(Vec2, Vec2)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    let limits = [
        (-d.x, a.x + HALF_W + margin),
        (d.x, HALF_W + margin - a.x),
        (-d.y, a.y + HALF_H + margin),
        (d.y, HALF_H + margin - a.y),
    ];
    for (p, q) in limits {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((a + d * t0, a + d * t1))
}

/// Les cibles verrouillées : un viseur carré qui se resserre sur elles en
/// tournant, puis reste accroché.
fn draw_locks(gizmos: &mut Gizmos, game: &Game, t: f32) {
    for lock in &game.locks {
        let Some(at) = game.aim_pos(lock.aim) else {
            continue;
        };
        let k = (lock.age as f32 / 10.0).min(1.0);
        let r = 40.0 - 22.0 * k;
        let spin = t * 0.06 + (1.0 - k) * 2.0;
        polygon(gizmos, at, r, 4, spin, glow(LOCK, 1.2 + k));
        polygon(gizmos, at, r * 0.55, 4, -spin, LOCK.with_alpha(0.5 * k));
    }
}

/// Une onde de choc : un éclair blanc au centre, puis deux anneaux de
/// lumière qui s'élargissent en ralentissant et s'éteignent.
fn draw_blast(gizmos: &mut Gizmos, blast: &Blast, hue: f32) {
    let k = blast.progress();
    let color = source_color(blast.source, hue);
    let spread = 1.0 - (1.0 - k).powi(3);
    let fade = 1.0 - k;
    if k < 0.25 {
        let flash = 1.0 - k / 0.25;
        gizmos
            .circle_2d(
                blast.pos,
                blast.radius * 0.35 * (0.5 + k * 2.0),
                glow(Color::WHITE, 4.0 * flash),
            )
            .resolution(24);
    }
    gizmos
        .circle_2d(
            blast.pos,
            blast.radius * spread,
            glow(color, 3.0 * fade).with_alpha(fade),
        )
        .resolution(40);
    gizmos
        .circle_2d(
            blast.pos,
            blast.radius * spread * 0.7,
            glow(color, 1.5 * fade).with_alpha(fade * 0.6),
        )
        .resolution(32);
}

/// Faux quand l'avion clignote, juste après une vie perdue.
pub fn player_shown(game: &Game) -> bool {
    game.player.grace == 0 || (game.frame / 4) % 2 == 1
}

/// L'avion lui-même est en papier (`paper`) ; ici, le point blanc, seule
/// partie touchable, et ce qui l'entoure.
/// Le temps qui se distend : le cadre bleuit, un anneau se referme sur
/// l'avion puis reste autour de lui, à la distance du danger.
fn draw_dilation(gizmos: &mut Gizmos, game: &Game, t: f32) {
    let k = ((1.0 - game.speed) / (1.0 - DILATED_SPEED)).clamp(0.0, 1.0);
    if k < 0.02 {
        return;
    }
    let blue = Color::srgb(0.45, 0.75, 1.0);
    let breath = 0.8 + 0.2 * (t * 0.1).sin();
    for inset in [0.0, 3.0, 6.0] {
        gizmos.rect_2d(
            Isometry2d::IDENTITY,
            Vec2::new(HALF_W, HALF_H) * 2.0 - inset * 2.0,
            glow(blue, 1.6).with_alpha(k * breath * (1.0 - inset / 9.0)),
        );
    }
    let c = game.player.pos;
    // L'anneau se referme pendant les premières images du ralenti.
    let closing = match game.dilation {
        Dilation::On { left } => (left as f32 - (DILATION_FRAMES - 12) as f32).max(0.0) / 12.0,
        Dilation::Ready | Dilation::Recharging { .. } => 0.0,
    };
    let r = DANGER_RADIUS * (1.0 + closing * 3.0);
    gizmos
        .circle_2d(c, r, glow(blue, 1.4).with_alpha(0.5 * k))
        .resolution(40);
    gizmos
        .circle_2d(c, r * 0.6, blue.with_alpha(0.2 * k))
        .resolution(32);
}

fn draw_player(gizmos: &mut Gizmos, game: &Game) {
    let p = &game.player;
    let c = p.pos;
    // En mode lent, la zone touchable et le rayon de frôlement sont montrés.
    let dot = if p.focused { HITBOX + 1.5 } else { HITBOX };
    // Un liseré sombre détache le point blanc de l'avion, blanc lui aussi.
    gizmos
        .circle_2d(c, dot + 1.5, Color::srgb(0.05, 0.08, 0.16))
        .resolution(10);
    gizmos.circle_2d(c, dot, Color::WHITE).resolution(8);
    if p.focused {
        gizmos
            .circle_2d(c, GRAZE, PLANE.with_alpha(0.25))
            .resolution(24);
    }
    if p.craft == Craft::Mirror {
        draw_mirror(gizmos, game);
        return;
    }
    if p.bomb > 0 {
        let k = 1.0 - p.bomb as f32 / BOMB_FRAMES as f32;
        for ring in 0..3 {
            let r = (k * 3.0 + ring as f32 * 0.4).fract() * HALF_H * 1.4;
            gizmos
                .circle_2d(c, r, PLANE.with_alpha(0.5 * (1.0 - k)))
                .resolution(48);
        }
    }
}

/// Le miroir : sa charge en arc autour de l'avion, qui bat quand elle est
/// pleine ; pendant l'onde, une bulle autour de l'avion et le front de
/// l'onde qui balaie l'écran.
fn draw_mirror(gizmos: &mut Gizmos, game: &Game) {
    let p = &game.player;
    let c = p.pos;
    let t = game.frame as f32;
    if let Some(radius) = game.mirror_radius() {
        let fade = p.bomb as f32 / MIRROR_FRAMES as f32;
        gizmos
            .circle_2d(c, 22.0, glow(MIRROR, 1.8).with_alpha(0.4 + 0.5 * fade))
            .resolution(24);
        if radius < MIRROR_REACH_SHOWN {
            for (k, hue) in [(0.0, 190.0), (6.0, 280.0), (12.0, 330.0)] {
                gizmos
                    .circle_2d(
                        c,
                        (radius - k).max(0.0),
                        glow(Color::hsl(hue, 0.8, 0.75), 1.6).with_alpha(0.8),
                    )
                    .resolution(64);
            }
        }
        return;
    }
    let r = 20.0;
    if p.charge >= 1.0 {
        let beat = 0.6 + 0.4 * (t * 0.15).sin();
        gizmos
            .circle_2d(c, r, glow(MIRROR, 1.6).with_alpha(beat))
            .resolution(24);
    } else if p.charge > 0.0 {
        gizmos
            .arc_2d(
                Isometry2d::from_translation(c),
                p.charge * TAU,
                r,
                MIRROR.with_alpha(0.45),
            )
            .resolution(24);
    }
}

/// Au-delà, l'onde est sortie de l'écran.
const MIRROR_REACH_SHOWN: f32 = 2.0 * (HALF_W + HALF_H);

/// Un volant qui va entrer par un côté ou par le bas : un chevron
/// clignotant sur le bord, pointé vers l'intérieur.
fn draw_entry_warning(gizmos: &mut Gizmos, e: &Enemy) {
    if (e.hold / 5).is_multiple_of(2) {
        return;
    }
    let inward = direction_vec(e.mover.direction);
    let edge = e.mover.pos.clamp(
        Vec2::new(-HALF_W, -HALF_H) + 10.0,
        Vec2::new(HALF_W, HALF_H) - 10.0,
    );
    let side = inward.perp() * 7.0;
    let tip = edge + inward * 6.0;
    let color = glow(Color::srgb(1.0, 0.45, 0.35), 1.8);
    gizmos.line_2d(tip - inward * 8.0 + side, tip, color);
    gizmos.line_2d(tip - inward * 8.0 - side, tip, color);
}

/// Les ennemis d'en bas sont pliés dans le décor (`paper`) ; il ne reste
/// ici que leurs canons, et le sillage des bateaux.
fn draw_ground(gizmos: &mut Gizmos, e: &Enemy) {
    let barrel = if e.flash > 0 {
        Color::WHITE
    } else {
        Color::srgb(0.85, 0.5, 0.4)
    };
    for gun in &e.guns {
        let at = e.gun_pos(gun);
        let reach = match e.unit {
            Unit::Turret | Unit::Tank => 14.0,
            _ => 9.0,
        };
        gizmos.line_2d(at, at + direction_vec(gun.facing) * reach, barrel);
    }
    if let Unit::Boat(hull) = e.unit {
        let length = hull.half_size().y;
        let forward = direction_vec(e.mover.direction);
        let stern = e.mover.pos - forward * length;
        let wake = Color::srgb(0.45, 0.6, 0.75).with_alpha(0.35);
        for side in [-1.0, 1.0] {
            let spread = forward.perp() * side * length * 0.6;
            gizmos.line_2d(stern, stern - forward * length * 1.2 + spread, wake);
        }
    }
}

/// Les ennemis volants sont tout en papier ; ceux d'en bas gardent ici
/// leurs canons et leur sillage.
fn draw_enemy(gizmos: &mut Gizmos, e: &Enemy) {
    if e.hold > 0 {
        draw_entry_warning(gizmos, e);
        return;
    }
    if !e.unit.airborne() {
        draw_ground(gizmos, e);
    }
    if e.unit == Unit::Helicopter {
        // Le disque flou du rotor.
        gizmos
            .circle_2d(
                e.mover.pos,
                19.0,
                Color::srgb(0.8, 0.85, 0.8).with_alpha(0.18),
            )
            .resolution(24);
    }
}

/// Le boss, façon rRootage : son corps de papier plié (`paper`) est cerclé
/// de lumière, son cœur pulse, et ses tourelles brillent au bout de leurs
/// bras. La barre de vie de la phase est en haut.
/// Les assistants du boss : un hexagone blindé à double contour, qui
/// tourne, et un cœur blanc ; un fil de lumière les relie au boss tant
/// qu'ils gagnent leur poste.
fn draw_helpers(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    let color = Color::hsl(boss.plan.hue * 360.0, 0.7, 0.6);
    for h in &boss.helpers {
        if !h.posted() {
            gizmos.line_2d(boss.pos, h.pos, color.with_alpha(0.25));
        }
        let spin = t * 0.04;
        polygon(gizmos, h.pos, 11.0, 6, spin, glow(color, 1.8));
        polygon(
            gizmos,
            h.pos,
            7.5,
            6,
            -spin,
            glow(color, 1.2).with_alpha(0.8),
        );
        gizmos
            .circle_2d(h.pos, 2.5 + 0.8 * (t * 0.2).sin(), Color::WHITE)
            .resolution(8);
    }
}

fn draw_boss(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    let hue = boss.plan.hue * 360.0;
    let base = Color::hsl(hue, 0.75, 0.55);
    let accent = Color::hsl((hue + 40.0) % 360.0, 0.9, 0.65);
    // Touché, le boss s'illumine ; entre deux phases, il respire.
    let pulse = 0.5 + 0.5 * (t * 0.08).sin();
    let breathing = if boss.pause > 0 { 1.0 + pulse } else { 1.0 };
    let (edge, light) = if boss.flash > 0 {
        (glow(Color::WHITE, 5.0), 5.0)
    } else {
        (glow(base, 1.6 * breathing), 1.0)
    };
    let c = boss.pos;
    let h = boss.plan.half_size;
    let form = boss.plan.form;
    if form == Form::Ship {
        // Le sillage, derrière la poupe : le navire remonte le courant.
        let stern = c - Vec2::new(0.0, h.y);
        let wake = Color::srgb(0.45, 0.6, 0.75).with_alpha(0.35);
        for side in [-1.0, 1.0] {
            for k in [0.6, 1.0] {
                let end = stern + Vec2::new(side * h.x * k, -h.y * 0.5 * k);
                gizmos.line_2d(stern + Vec2::new(side * h.x * 0.2, 0.0), end, wake);
            }
        }
    }
    if form == Form::Machine {
        draw_machine_glow(gizmos, boss, t, edge, accent, light);
    }
    draw_monster_eyes(gizmos, boss, t);

    for turret in &boss.turrets {
        let at = turret.mover.pos;
        let spin = t * 0.05 * turret.offset.x.signum();
        // Les tourelles d'une spell card ne sont pas au bout des bras : un
        // fil de lumière les relie au noyau.
        if form == Form::Machine && boss.active_spell().is_some() {
            gizmos.line_2d(c, at, glow(base, 1.2).with_alpha(0.5));
        }
        polygon(gizmos, at, 9.0, 4, spin, glow(accent, 3.0 * light));
        polygon(
            gizmos,
            at,
            13.0 + pulse * 3.0,
            4,
            -spin,
            glow(accent, 1.5).with_alpha(0.5),
        );
        gizmos
            .circle_2d(at, 2.5, glow(Color::WHITE, 5.0))
            .resolution(8);
    }
    draw_life_bar(gizmos, boss, base, accent);
}

/// Le cercle d'une spell card, comme dans Touhou : deux anneaux qui
/// tournent en sens contraire autour du boss et se resserrent à mesure que
/// le temps de la carte s'écoule.
fn draw_spell_circle(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    let hue = boss.plan.hue * 360.0;
    let color = glow(Color::hsl(hue, 0.8, 0.7), 1.6);
    let reach = boss.plan.half_size.max_element() * 1.3 + 20.0;
    let radius = 24.0 + reach * boss.time_left();
    for (ring, spin, sides) in [(1.0, 0.01, 12), (0.82, -0.015, 8)] {
        let r = radius * ring;
        let turn = t * spin;
        let points: Vec<Vec2> = (0..=sides)
            .map(|k| {
                let a = turn + k as f32 / sides as f32 * std::f32::consts::TAU;
                boss.pos + Vec2::from_angle(a) * r
            })
            .collect();
        gizmos.linestrip_2d(points, color.with_alpha(0.55));
        gizmos
            .circle_2d(boss.pos, r, color.with_alpha(0.25))
            .resolution(48);
    }
}

/// Les yeux des monstres brillent ; le dragon couve du feu dans sa gueule.
fn draw_monster_eyes(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    let (c, h) = (boss.pos, boss.plan.half_size);
    // La chauve-souris a les yeux rouges, le sphinx des yeux de lumière
    // bleue, d'où partent ses rayons.
    let eye = match boss.plan.form {
        Form::Bat => glow(Color::srgb(1.0, 0.15, 0.15), 4.0),
        Form::Sphinx => glow(Color::srgb(0.4, 0.8, 1.0), 4.0),
        _ => glow(Color::srgb(1.0, 0.85, 0.3), 3.0),
    };
    let eyes: Vec<Vec2> = match boss.plan.form {
        Form::Crab => vec![Vec2::new(-0.22, -1.05), Vec2::new(0.22, -1.05)],
        Form::Spider => (0..8)
            .map(|k| {
                let row = (k / 4) as f32;
                Vec2::new((k % 4) as f32 * 0.12 - 0.18, -0.85 + row * 0.12)
            })
            .collect(),
        Form::Dragon => vec![Vec2::new(-0.14, -0.8), Vec2::new(0.14, -0.8)],
        Form::Eagle => vec![Vec2::new(-0.1, -0.65), Vec2::new(0.1, -0.65)],
        Form::Snake => vec![Vec2::new(-0.2, -0.7), Vec2::new(0.2, -0.7)],
        Form::Crane => vec![Vec2::new(-0.05, -1.12), Vec2::new(0.05, -1.12)],
        Form::Bat => vec![Vec2::new(-0.12, -0.62), Vec2::new(0.12, -0.62)],
        Form::Sphinx => vec![Vec2::new(-0.1, -0.88), Vec2::new(0.1, -0.88)],
        Form::Fan | Form::Machine | Form::Ship | Form::Train => return,
    };
    // Le serpent qui se ramasse tremble, et ses yeux flamboient.
    let (c, eye) = match boss.lunge {
        Lunge::Coil { .. } => (c + boss.coil_shake(), glow(Color::srgb(1.0, 0.3, 0.2), 6.0)),
        _ => (c, eye),
    };
    for e in eyes {
        gizmos.circle_2d(c + e * h, 1.6, eye).resolution(6);
    }
    draw_lunge_warning(gizmos, boss, t);
    if boss.plan.form == Form::Dragon {
        let mouth = c + Vec2::new(0.0, -1.3 * h.y);
        let flicker = 0.6 + 0.4 * (t * 0.3).sin();
        gizmos
            .circle_2d(
                mouth,
                3.0 + 2.0 * flicker,
                glow(Color::srgb(1.0, 0.5, 0.1), 3.0 * flicker),
            )
            .resolution(10);
    }
}

/// Avant de foncer, le serpent montre où il va : un trait rouge qui
/// clignote de sa tête au point visé, et un cercle qui se resserre dessus.
fn draw_lunge_warning(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    let Lunge::Coil { at, left } = boss.lunge else {
        return;
    };
    let blink = 0.5 + 0.5 * (t * 0.5).sin();
    let red = glow(Color::srgb(1.0, 0.25, 0.2), 2.0);
    gizmos.line_2d(boss.pos, at, red.with_alpha(0.25 + 0.35 * blink));
    gizmos
        .circle_2d(at, 10.0 + left as f32 * 0.6, red.with_alpha(0.6))
        .resolution(24);
}

/// Le liseré de la machine, comme les contours lumineux des boss de
/// rRootage : chaque plaque cernée de lumière, et un noyau à deux polygones
/// qui tournent en sens contraire, d'où partent des ondes.
fn draw_machine_glow(
    gizmos: &mut Gizmos,
    boss: &Boss,
    t: f32,
    edge: Color,
    accent: Color,
    light: f32,
) {
    let Some(frame) = &boss.plan.frame else {
        return;
    };
    let c = boss.pos;
    for q in frame.both_sides() {
        gizmos.linestrip_2d([q[0], q[1], q[2], q[3], q[0]].map(|p| c + p), edge);
    }
    let (sides, r) = (frame.core_sides as u32, frame.core_radius);
    let turn = t * 0.006;
    polygon(gizmos, c, r, sides, turn, edge);
    polygon(
        gizmos,
        c,
        r * 0.55,
        sides,
        -turn * 2.0,
        glow(accent, 3.0 * light),
    );
    gizmos
        .circle_2d(c, r * 0.22, glow(Color::WHITE, 4.0))
        .resolution(12);
    for ring in 0..2 {
        let k = (t * 0.015 + ring as f32 * 0.5).fract();
        polygon(
            gizmos,
            c,
            r * (0.3 + k * 0.9),
            sides,
            turn,
            glow(accent, 2.5).with_alpha(1.0 - k),
        );
    }
}

/// Barre de vie de la phase, et un losange par phase restante.
fn draw_life_bar(gizmos: &mut Gizmos, boss: &Boss, base: Color, accent: Color) {
    if !boss.entering {
        // Barre de vie de la phase, et un losange par phase restante.
        let top = HALF_H - 10.0;
        let left = -HALF_W + 10.0;
        // La barre laisse la place d'un losange par phase.
        let width = 2.0 * HALF_W - 34.0 - boss.plan.phases.len() as f32 * 10.0;
        let ratio = (boss.hp / boss.max_hp()).clamp(0.0, 1.0);
        gizmos.line_2d(
            Vec2::new(left, top),
            Vec2::new(left + width, top),
            base.with_alpha(0.3),
        );
        gizmos.line_2d(
            Vec2::new(left, top),
            Vec2::new(left + width * ratio, top),
            glow(accent, 2.0),
        );
        for k in 0..boss.phases_left() {
            polygon(
                gizmos,
                Vec2::new(left + width + 14.0 + k as f32 * 10.0, top),
                4.0,
                4,
                0.0,
                glow(accent, 2.0),
            );
        }
    }
}

/// Une couleur poussée au-delà de 1 : le halo de la caméra la fait rayonner.
fn glow(color: Color, strength: f32) -> Color {
    let c = color.to_linear();
    Color::linear_rgba(
        c.red * strength,
        c.green * strength,
        c.blue * strength,
        c.alpha,
    )
}

/// Polygone régulier, premier sommet à l'angle `rotation`.
fn polygon(
    gizmos: &mut Gizmos,
    center: Vec2,
    radius: f32,
    sides: u32,
    rotation: f32,
    color: Color,
) {
    let points = (0..=sides)
        .map(|i| center + Vec2::from_angle(rotation + i as f32 * TAU / sides as f32) * radius);
    gizmos.linestrip_2d(points, color);
}
