//! Tout ce qui est en papier plié : le décor (rivière, forêt, village,
//! canyon, banquise, plage ou château), les bateaux, tanks et tourelles,
//! mais aussi l'avion de papier du joueur, les ennemis volants (grues,
//! moulinets, étoiles, hélicoptères) et le corps des boss, en facettes
//! pleines sous les traits lumineux des gizmos.
//!
//! Tout tient dans un seul maillage reconstruit à chaque image. Chaque
//! facette est éclairée selon son orientation, par une lumière fixe venue
//! du haut à gauche : c'est ce contraste entre faces qui fait le pli.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use averse::bulletml::direction_vec;
use averse::sim::boss::{BRIDGE_HALF, Boss, Car, Form};
use averse::sim::enemy::{Enemy, Hull, Size, Unit};
use averse::sim::terrain::{Biome, Terrain};
use averse::sim::{HALF_H, HALF_W, Mode, Ship};

/// Lumière : d'où vient le jour, dans le plan de l'écran.
const LIGHT: Vec2 = Vec2::new(-0.6, 0.8);
/// Taille des facettes de l'eau, et pas des rives.
const WATER_CELL: f32 = 48.0;
const SHORE_STEP: f32 = 24.0;

const WATER: Vec3 = Vec3::new(0.07, 0.12, 0.21);
const LAND: Vec3 = Vec3::new(0.24, 0.19, 0.13);
const FOAM: Vec3 = Vec3::new(0.16, 0.24, 0.33);
const PINE: Vec3 = Vec3::new(0.12, 0.22, 0.16);
const BOAT: Vec3 = Vec3::new(0.74, 0.71, 0.64);
const TURRET: Vec3 = Vec3::new(0.55, 0.2, 0.17);
const PLANE: Vec3 = Vec3::new(0.86, 0.92, 0.96);
const BUTTERFLY: Vec3 = Vec3::new(0.95, 0.78, 0.35);
const LANTERN: Vec3 = Vec3::new(1.0, 0.45, 0.22);
const CRANE: Vec3 = Vec3::new(0.86, 0.5, 0.3);
const PINWHEEL: Vec3 = Vec3::new(0.82, 0.36, 0.55);
const STAR: Vec3 = Vec3::new(0.58, 0.42, 0.86);
const LEAF: Vec3 = Vec3::new(0.2, 0.36, 0.17);
const ROOFS: [Vec3; 4] = [
    Vec3::new(0.62, 0.28, 0.2),
    Vec3::new(0.34, 0.36, 0.44),
    Vec3::new(0.5, 0.33, 0.22),
    Vec3::new(0.66, 0.42, 0.24),
];
const STONE: Vec3 = Vec3::new(0.55, 0.54, 0.52);
const SNOW: Vec3 = Vec3::new(0.86, 0.92, 0.97);
const PALM: Vec3 = Vec3::new(0.22, 0.48, 0.24);
const PARASOLS: [Vec3; 3] = [
    Vec3::new(0.85, 0.25, 0.25),
    Vec3::new(0.95, 0.75, 0.25),
    Vec3::new(0.25, 0.5, 0.85),
];
const HELI: Vec3 = Vec3::new(0.88, 0.72, 0.3);
const TANK: Vec3 = Vec3::new(0.46, 0.45, 0.3);
const DARK: Vec3 = Vec3::new(0.16, 0.16, 0.15);
const BEAK: Vec3 = Vec3::new(0.95, 0.75, 0.2);
const TONGUE: Vec3 = Vec3::new(0.8, 0.15, 0.2);

/// Les couleurs d'un décor : le chenal, son ondulation (nulle sur une
/// route), la terre des rives et la lisière entre les deux.
struct Palette {
    channel: Vec3,
    ripple: f32,
    land: Vec3,
    edge: Vec3,
    /// Largeur de la lisière, côté chenal.
    edge_width: f32,
}

fn palette(biome: Biome) -> Palette {
    match biome {
        Biome::River => Palette {
            channel: WATER,
            ripple: 0.06,
            land: LAND,
            edge: FOAM,
            edge_width: 5.0,
        },
        Biome::Forest => Palette {
            channel: Vec3::new(0.4, 0.31, 0.2),
            ripple: 0.0,
            land: Vec3::new(0.12, 0.2, 0.11),
            edge: Vec3::new(0.3, 0.24, 0.15),
            edge_width: 4.0,
        },
        Biome::Village => Palette {
            channel: Vec3::new(0.26, 0.26, 0.28),
            ripple: 0.0,
            land: Vec3::new(0.27, 0.4, 0.21),
            edge: Vec3::new(0.58, 0.57, 0.54),
            edge_width: 7.0,
        },
        Biome::Canyon => Palette {
            channel: Vec3::new(0.5, 0.33, 0.2),
            ripple: 0.0,
            land: Vec3::new(0.66, 0.34, 0.2),
            edge: Vec3::new(0.27, 0.14, 0.09),
            edge_width: 9.0,
        },
        Biome::Ice => Palette {
            channel: Vec3::new(0.05, 0.13, 0.22),
            ripple: 0.05,
            land: Vec3::new(0.74, 0.83, 0.9),
            edge: Vec3::new(0.45, 0.62, 0.76),
            edge_width: 6.0,
        },
        Biome::Beach => Palette {
            channel: Vec3::new(0.07, 0.33, 0.46),
            ripple: 0.07,
            land: Vec3::new(0.86, 0.76, 0.52),
            edge: Vec3::new(0.24, 0.62, 0.66),
            edge_width: 20.0,
        },
        Biome::Castle => Palette {
            channel: Vec3::new(0.38, 0.35, 0.32),
            ripple: 0.0,
            land: Vec3::new(0.2, 0.29, 0.17),
            edge: STONE,
            edge_width: 12.0,
        },
    }
}

#[derive(Resource)]
pub struct Paper(Handle<Mesh>);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let mesh = meshes.add(Facets::default().into_mesh());
    commands.spawn((
        Mesh2d(mesh.clone()),
        MeshMaterial2d(materials.add(ColorMaterial::default())),
        // Le maillage change à chaque image : sa boîte d'origine ne vaut rien.
        NoFrustumCulling,
        Transform::from_xyz(0.0, 0.0, -10.0),
    ));
    commands.insert_resource(Paper(mesh));
}

pub fn paint(sim: Res<crate::Sim>, paper: Res<Paper>, mut meshes: ResMut<Assets<Mesh>>) {
    let game = &sim.0;
    let mut f = Facets::default();
    let t = game.frame as f32;
    let terrain = &game.plan.terrain;
    let colors = palette(terrain.biome);
    channel(&mut f, &colors, terrain.biome, game.scroll, t);
    shores(&mut f, &colors, terrain, game.scroll, t);
    road_marks(&mut f, terrain, game.scroll);
    // Du plus bas au plus haut : le sol, ce qui roule ou flotte, puis ce
    // qui vole.
    if let Some(world) = game.bridge {
        bridge(&mut f, world - game.scroll);
    }
    for e in game.enemies.iter().filter(|e| !e.unit.airborne()) {
        enemy(&mut f, e);
    }
    if let Some(boss) = &game.boss {
        boss_body(&mut f, boss, t);
    }
    for e in game.enemies.iter().filter(|e| e.unit.airborne()) {
        enemy(&mut f, e);
    }
    if game.mode == Mode::Playing && crate::render::player_shown(game) {
        let p = &game.player;
        match p.ship {
            Ship::Plane => plane(&mut f, p.pos),
            Ship::Butterfly => {
                butterfly(&mut f, p.pos, 1.25, t);
                for (k, e) in p.escorts.into_iter().flatten().enumerate() {
                    butterfly(&mut f, e, 0.75, t + 7.0 + k as f32 * 3.0);
                }
            }
            Ship::Lantern => lantern(&mut f, p.pos, t),
        }
    }
    if let Some(mut mesh) = meshes.get_mut(&paper.0) {
        *mesh = f.into_mesh();
    }
}

/// Triangles colorés, découpés au cadre de l'aire de jeu.
#[derive(Default)]
struct Facets {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Facets {
    fn into_mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }

    /// Un polygone convexe d'une seule couleur (en sRGB), rogné au cadre.
    fn poly(&mut self, points: &[Vec2], rgb: Vec3) {
        let clipped = clip(points);
        if clipped.len() < 3 {
            return;
        }
        let rgb = rgb.clamp(Vec3::ZERO, Vec3::ONE);
        let color = Color::srgb(rgb.x, rgb.y, rgb.z).to_linear().to_f32_array();
        for i in 1..clipped.len() - 1 {
            for p in [clipped[0], clipped[i], clipped[i + 1]] {
                self.positions.push([p.x, p.y, 0.0]);
                self.colors.push(color);
            }
        }
    }

    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, rgb: Vec3) {
        self.poly(&[a, b, c], rgb);
    }
}

/// Découpe de Sutherland-Hodgman d'un polygone convexe par l'aire de jeu.
fn clip(points: &[Vec2]) -> Vec<Vec2> {
    // Chaque bord : un axe (0 = x, 1 = y), un signe, une limite.
    const EDGES: [(usize, f32, f32); 4] = [
        (0, -1.0, HALF_W),
        (0, 1.0, HALF_W),
        (1, -1.0, HALF_H),
        (1, 1.0, HALF_H),
    ];
    let mut poly = points.to_vec();
    for (axis, sign, limit) in EDGES {
        if poly.is_empty() {
            break;
        }
        let inside = |p: Vec2| sign * p[axis] <= limit;
        let mut out = Vec::with_capacity(poly.len() + 2);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                let t = (sign * limit - a[axis]) / (b[axis] - a[axis]);
                out.push(a + (b - a) * t);
            }
        }
        poly = out;
    }
    poly
}

/// Pseudo-aléa fixe dans [0, 1), attaché à deux entiers.
fn hash(i: i32, j: i32) -> f32 {
    let x = (i as u32).wrapping_mul(0x9e37_79b1) ^ (j as u32).wrapping_mul(0x85eb_ca77);
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 12)) as f32 / u32::MAX as f32
}

/// Éclairement d'une facette dont la pente regarde vers `normal`.
fn shade(normal: Vec2) -> f32 {
    0.82 + 0.3 * normal.normalize_or_zero().dot(LIGHT)
}

/// Le chenal : un pavage de triangles irréguliers, attaché au décor. Sur
/// l'eau, les teintes ondulent doucement ; sur la banquise, des plaques de
/// glace dérivent.
fn channel(f: &mut Facets, colors: &Palette, biome: Biome, scroll: f32, t: f32) {
    let row0 = ((scroll - HALF_H) / WATER_CELL).floor() as i32 - 1;
    let rows = (2.0 * HALF_H / WATER_CELL) as i32 + 3;
    let col0 = (-HALF_W / WATER_CELL).floor() as i32 - 1;
    let cols = (2.0 * HALF_W / WATER_CELL) as i32 + 3;
    // Les sommets sont décalés au hasard, mais pareil pour leurs voisins.
    let vertex = |i: i32, j: i32| {
        let jitter = Vec2::new(hash(i, j) - 0.5, hash(j, i + 77) - 0.5) * WATER_CELL * 0.6;
        Vec2::new(i as f32, j as f32) * WATER_CELL + jitter - Vec2::new(0.0, scroll)
    };
    for j in row0..row0 + rows {
        for i in col0..col0 + cols {
            let (a, b) = (vertex(i, j), vertex(i + 1, j));
            let (c, d) = (vertex(i + 1, j + 1), vertex(i, j + 1));
            for (k, tri) in [[a, b, c], [a, c, d]].into_iter().enumerate() {
                let seed = hash(i * 2 + k as i32, j);
                let ripple = (t * 0.02 + seed * TAU).sin() * colors.ripple;
                // Une route est moins contrastée que l'eau.
                let spread = if colors.ripple > 0.0 { 0.3 } else { 0.16 };
                let light = 1.0 - spread / 2.0 + seed * spread + ripple;
                f.tri(tri[0], tri[1], tri[2], colors.channel * light);
            }
        }
    }
    if biome == Biome::Ice {
        floes(f, scroll, t);
    }
}

/// Des plaques de glace qui dérivent lentement sur l'eau sombre.
fn floes(f: &mut Facets, scroll: f32, t: f32) {
    const CELL: f32 = 70.0;
    let row0 = ((scroll - HALF_H) / CELL).floor() as i32 - 1;
    for j in row0..row0 + (2.0 * HALF_H / CELL) as i32 + 3 {
        for i in -4..4 {
            if hash(i + 40, j) > 0.35 {
                continue;
            }
            let drift = (t * 0.004 + hash(i, j + 3) * TAU).sin() * 8.0;
            let c = Vec2::new(
                (i as f32 + hash(i, j + 9)) * CELL + drift,
                (j as f32 + hash(j, i)) * CELL - scroll,
            );
            let r = 7.0 + 12.0 * hash(i + 5, j);
            cone(f, c, r, 6, hash(i, j) * TAU, SNOW * 0.95);
        }
    }
}

/// Les marques de la route : la ligne blanche du village.
fn road_marks(f: &mut Facets, terrain: &Terrain, scroll: f32) {
    if terrain.biome != Biome::Village {
        return;
    }
    const DASH: f32 = 40.0;
    let k0 = ((scroll - HALF_H) / DASH).floor() as i32 - 1;
    for k in k0..k0 + (2.0 * HALF_H / DASH) as i32 + 3 {
        let (y0, y1) = (k as f32 * DASH, k as f32 * DASH + DASH * 0.5);
        let (x0, x1) = (terrain.river_x(0.0, y0), terrain.river_x(0.0, y1));
        f.poly(
            &[
                Vec2::new(x0 - 1.5, y0 - scroll),
                Vec2::new(x0 + 1.5, y0 - scroll),
                Vec2::new(x1 + 1.5, y1 - scroll),
                Vec2::new(x1 - 1.5, y1 - scroll),
            ],
            Vec3::splat(0.8),
        );
    }
}

/// Les deux rives : de la terre pliée en arête, une lisière (écume, bord de
/// route, pied de falaise, rempart), et ce qui pousse ou se bâtit dessus.
fn shores(f: &mut Facets, colors: &Palette, terrain: &Terrain, scroll: f32, t: f32) {
    let k0 = ((scroll - HALF_H) / SHORE_STEP).floor() as i32 - 1;
    let steps = (2.0 * HALF_H / SHORE_STEP) as i32 + 3;
    let world = |k: i32| k as f32 * SHORE_STEP;
    for k in k0..k0 + steps {
        let (y0, y1) = (world(k), world(k + 1));
        let (l0, r0) = terrain.shores(y0);
        let (l1, r1) = terrain.shores(y1);
        let (s0, s1) = (y0 - scroll, y1 - scroll);
        for (side, edge0, edge1, outer, toward_water) in
            [(1, l0, l1, -HALF_W, 1.0), (2, r0, r1, HALF_W, -1.0)]
        {
            let width = (edge0 - outer).abs().max((edge1 - outer).abs());
            if width < 1.0 {
                continue;
            }
            // L'arête du pli zigzague d'un nœud à l'autre : les faces
            // voisines n'ont pas la même pente, donc pas la même lumière.
            let fold = |k: i32, edge: f32| outer + (edge - outer) * (0.4 + 0.35 * hash(k, side));
            let (ridge0, ridge1) = (fold(k, edge0), fold(k + 1, edge1));
            let crease = Vec2::new(ridge1 - ridge0, SHORE_STEP).normalize();
            // Normale de la face du fond, tournée à l'opposé de l'eau.
            let away = crease.perp() * -crease.perp().x.signum() * toward_water;
            let back = shade(away + Vec2::new(-0.4 * toward_water, 0.0));
            let front = shade(-away);
            let p = |x: f32, y: f32| Vec2::new(x, y);
            let land = colors.land;
            creased(
                f,
                [p(outer, s0), p(ridge0, s0), p(ridge1, s1), p(outer, s1)],
                land * back,
                k,
            );
            creased(
                f,
                [p(ridge0, s0), p(edge0, s0), p(edge1, s1), p(ridge1, s1)],
                land * front,
                k + 1,
            );
            // Lisière, côté chenal.
            let rim = colors.edge_width * toward_water;
            f.poly(
                &[
                    p(edge0, s0),
                    p(edge0 + rim, s0),
                    p(edge1 + rim, s1),
                    p(edge1, s1),
                ],
                colors.edge * (0.9 + 0.2 * hash(k, 9)),
            );
            let bank = Bank {
                k,
                side,
                outer,
                edge: edge0,
                ridge: ridge0,
                width,
                toward: toward_water,
                y: s0,
            };
            decorate(f, terrain.biome, colors, &bank, t);
        }
    }
}

/// Un pas de rive, vu par ce qui s'y pose.
struct Bank {
    k: i32,
    side: i32,
    /// Bord de l'aire de jeu, bord du chenal, arête du pli.
    outer: f32,
    edge: f32,
    ridge: f32,
    width: f32,
    /// +1 si le chenal est à droite, −1 s'il est à gauche.
    toward: f32,
    /// Ordonnée à l'écran.
    y: f32,
}

impl Bank {
    /// Un point de la rive, à `depth` pixels du bord de l'aire de jeu.
    fn at(&self, depth: f32, dy: f32) -> Vec2 {
        Vec2::new(self.outer + depth * self.toward, self.y + dy)
    }

    /// Le hasard fixe de ce pas de rive.
    fn hash(&self, salt: i32) -> f32 {
        hash(self.k, self.side * 101 + salt)
    }
}

/// Ce qui pousse ou se bâtit sur la rive, selon le décor.
fn decorate(f: &mut Facets, biome: Biome, colors: &Palette, b: &Bank, t: f32) {
    match biome {
        Biome::River => {
            // Un sapin de temps en temps, sur l'arête.
            if b.k.rem_euclid(3) == 0 && b.width > 70.0 && b.hash(5) < 0.5 {
                pine(
                    f,
                    Vec2::new((b.outer + b.ridge) / 2.0, b.y),
                    7.0 + 4.0 * b.hash(3),
                );
            }
        }
        Biome::Forest => {
            // Une forêt serrée, de sapins et de feuillus, jusqu'au bord.
            let n = ((b.width - 14.0) / 20.0).max(0.0) as i32;
            for j in 0..n {
                let depth = 8.0 + j as f32 * 20.0 + 8.0 * b.hash(j);
                let at = b.at(depth, 10.0 * b.hash(j + 30) - 5.0);
                let r = 7.0 + 4.0 * b.hash(j + 60);
                if b.hash(j + 90) < 0.6 {
                    pine(f, at, r);
                } else {
                    cone(
                        f,
                        at,
                        r * 1.1,
                        8,
                        b.hash(j),
                        LEAF * (0.9 + 0.3 * b.hash(j + 7)),
                    );
                }
            }
        }
        Biome::Village => {
            if b.k.rem_euclid(2) == 0 && b.width > 54.0 {
                let count = if b.width > 120.0 { 2 } else { 1 };
                let room = b.width - colors.edge_width - 6.0;
                for j in 0..count {
                    let depth = room * (j as f32 + 0.5) / count as f32;
                    let half = Vec2::new(10.0 + 6.0 * b.hash(j), 9.0 + 4.0 * b.hash(j + 3));
                    let half = half.min(Vec2::splat(room / count as f32 / 2.0 - 2.0));
                    let roof = ROOFS[(b.hash(j + 11) * ROOFS.len() as f32) as usize % ROOFS.len()];
                    house(f, b.at(depth, 0.0), half, roof, b.hash(j + 17) < 0.5);
                }
            } else if b.width > 40.0 && b.hash(8) < 0.4 {
                cone(f, b.at(b.width * 0.4, 0.0), 6.0, 8, 0.0, LEAF);
            }
        }
        Biome::Canyon => {
            // Le plateau, plus haut, donc plus clair, découpé en terrasse.
            let top = (b.ridge - b.outer).abs() * 0.55;
            if top > 6.0 {
                creased(
                    f,
                    [
                        b.at(0.0, 0.0),
                        b.at(top, 0.0),
                        b.at(top * (0.9 + 0.2 * b.hash(1)), SHORE_STEP),
                        b.at(0.0, SHORE_STEP),
                    ],
                    colors.land * 1.18,
                    b.k + 1,
                );
            }
            if b.width > 50.0 && b.hash(4) < 0.2 {
                pyramid(
                    f,
                    b.at(top * 0.5, 4.0),
                    5.0 + 4.0 * b.hash(2),
                    b.hash(3),
                    colors.land * 0.8,
                );
            }
        }
        Biome::Ice => {
            if b.width > 40.0 && b.hash(4) < 0.3 {
                cone(
                    f,
                    b.at(b.width * b.hash(5).max(0.3) * 0.7, 0.0),
                    6.0 + 6.0 * b.hash(6),
                    6,
                    b.hash(7),
                    SNOW,
                );
            }
        }
        Biome::Beach => {
            // Le bord de l'eau : une vague d'écume qui va et vient.
            let swash = 6.0 + 4.0 * (t * 0.04 + b.k as f32 * 0.45).sin();
            let x = b.edge + swash * b.toward;
            f.poly(
                &[
                    Vec2::new(x, b.y),
                    Vec2::new(x + 3.0 * b.toward, b.y),
                    Vec2::new(x + 3.0 * b.toward, b.y + SHORE_STEP),
                    Vec2::new(x, b.y + SHORE_STEP),
                ],
                Vec3::new(0.85, 0.93, 0.95),
            );
            if b.width > 60.0 {
                let roll = b.hash(4);
                if roll < 0.18 {
                    palm(
                        f,
                        b.at(b.width * 0.35, 0.0),
                        11.0 + 4.0 * b.hash(5),
                        b.hash(6) * TAU,
                    );
                } else if roll < 0.3 {
                    let color = PARASOLS[(b.hash(7) * 3.0) as usize % 3];
                    parasol(f, b.at(b.width * 0.7, 0.0), 8.0, color);
                }
            }
        }
        Biome::Castle => {
            // Le chemin de ronde, crénelé côté cour.
            let wall = colors.edge_width;
            for m in 0..3 {
                let dy = m as f32 * 8.0;
                let x = b.edge + wall * b.toward;
                f.poly(
                    &[
                        Vec2::new(x, b.y + dy),
                        Vec2::new(x + 4.0 * b.toward, b.y + dy),
                        Vec2::new(x + 4.0 * b.toward, b.y + dy + 4.0),
                        Vec2::new(x, b.y + dy + 4.0),
                    ],
                    STONE * 1.15,
                );
            }
            // Dans l'enceinte, des logis de pierre aux toits d'ardoise.
            if b.k.rem_euclid(4) == 2 && b.width > 80.0 {
                let room = b.width - wall - 30.0;
                let half = Vec2::new(14.0 + 6.0 * b.hash(21), 10.0 + 3.0 * b.hash(22))
                    .min(Vec2::splat(room / 2.0));
                house(
                    f,
                    b.at(room * 0.5 + 4.0, 0.0),
                    half,
                    Vec3::new(0.34, 0.36, 0.44),
                    b.hash(23) < 0.5,
                );
            }
            // Une tour ronde au toit pointu, tous les six pas.
            if b.k.rem_euclid(6) == 0 && b.width > 36.0 {
                let at = Vec2::new(b.edge - 16.0 * b.toward, b.y);
                cone(f, at, 17.0, 10, 0.0, STONE * 0.85);
                let roof = if b.k.rem_euclid(12) == 0 {
                    Vec3::new(0.3, 0.36, 0.6)
                } else {
                    Vec3::new(0.62, 0.24, 0.2)
                };
                cone(f, at, 13.0, 10, 0.3, roof);
            }
        }
    }
}

/// Une maison vue de haut : son ombre, puis un toit à deux pans, dont le
/// faîtage court en long ou en large, et une cheminée.
fn house(f: &mut Facets, c: Vec2, half: Vec2, roof: Vec3, along: bool) {
    let rect = |c: Vec2, h: Vec2| {
        [
            c + Vec2::new(-h.x, -h.y),
            c + Vec2::new(h.x, -h.y),
            c + Vec2::new(h.x, h.y),
            c + Vec2::new(-h.x, h.y),
        ]
    };
    f.poly(&rect(c + Vec2::new(2.5, -2.5), half), DARK * 1.3);
    let [a, b, d, e] = rect(c, half);
    if along {
        // Faîtage vertical : un pan à gauche, un pan à droite.
        let (top, bottom) = (Vec2::new(c.x, a.y), Vec2::new(c.x, d.y));
        f.poly(&[a, bottom, top, e].map(|p| p), roof * shade(Vec2::NEG_X));
        f.poly(&[bottom, b, d, top], roof * shade(Vec2::X));
    } else {
        let (left, right) = (Vec2::new(a.x, c.y), Vec2::new(b.x, c.y));
        f.poly(&[a, b, right, left], roof * shade(Vec2::NEG_Y));
        f.poly(&[left, right, d, e], roof * shade(Vec2::Y));
    }
    f.poly(
        &rect(c + half * Vec2::new(0.45, 0.4), Vec2::splat(2.2)),
        DARK * 2.0,
    );
}

/// Un palmier vu de haut : cinq palmes pliées autour du tronc.
fn palm(f: &mut Facets, c: Vec2, r: f32, turn: f32) {
    for k in 0..5 {
        let a = turn + k as f32 * TAU / 5.0;
        let dir = Vec2::from_angle(a);
        let tip = c + dir * r;
        let side = dir.perp() * r * 0.22;
        let mid = c + dir * r * 0.55;
        f.tri(c, mid + side, tip, PALM * shade(dir.perp()));
        f.tri(c, tip, mid - side, PALM * 0.8 * shade(-dir.perp()));
    }
}

/// Un parasol vu de haut : des quartiers de deux couleurs.
fn parasol(f: &mut Facets, c: Vec2, r: f32, color: Vec3) {
    for k in 0..8 {
        let (a0, a1) = (k as f32 * TAU / 8.0, (k + 1) as f32 * TAU / 8.0);
        let rgb = if k % 2 == 0 { color } else { Vec3::splat(0.92) };
        f.tri(
            c,
            c + Vec2::from_angle(a0) * r,
            c + Vec2::from_angle(a1) * r,
            rgb * shade(Vec2::from_angle(a0 + 0.4)),
        );
    }
}

/// Un quadrilatère plié en deux le long d'une diagonale, qui alterne d'un
/// pas à l'autre ; la moitié dans l'ombre est un peu plus sombre.
fn creased(f: &mut Facets, q: [Vec2; 4], rgb: Vec3, k: i32) {
    if k.rem_euclid(2) == 0 {
        f.tri(q[0], q[1], q[2], rgb);
        f.tri(q[0], q[2], q[3], rgb * 0.92);
    } else {
        f.tri(q[0], q[1], q[3], rgb * 0.92);
        f.tri(q[1], q[2], q[3], rgb);
    }
}

/// Un sapin vu de haut : une pyramide à quatre faces.
fn pine(f: &mut Facets, at: Vec2, r: f32) {
    pyramid(f, at, r, 0.6, PINE);
}

/// Une pyramide de papier vue de haut : un carré dont les quatre faces se
/// rejoignent au sommet, chacune éclairée selon son côté.
fn pyramid(f: &mut Facets, at: Vec2, r: f32, angle: f32, rgb: Vec3) {
    cone(f, at, r, 4, angle, rgb);
}

/// Un cône de papier à `sides` faces, vu de haut.
fn cone(f: &mut Facets, at: Vec2, r: f32, sides: usize, angle: f32, rgb: Vec3) {
    let corner = |k: usize| at + Vec2::from_angle(angle + k as f32 * TAU / sides as f32) * r;
    for k in 0..sides {
        let (a, b) = (corner(k), corner(k + 1));
        let normal = (a + b) / 2.0 - at;
        f.tri(at, a, b, rgb * shade(normal));
    }
}

/// Un membre droit, en bande de papier de largeur `width`.
fn limb(f: &mut Facets, a: Vec2, b: Vec2, width: f32, rgb: Vec3) {
    let side = (b - a).normalize_or_zero().perp() * width / 2.0;
    f.poly(&[a - side, b - side, b + side, a + side], rgb * shade(side));
}

/// Bateaux et tourelles : du papier, plus clair un instant quand on les
/// touche.
fn enemy(f: &mut Facets, e: &Enemy) {
    let hit = if e.flash > 0 { 1.6 } else { 1.0 };
    let c = e.mover.pos;
    match e.unit {
        Unit::Boat(hull) => {
            let half = hull.half_size();
            boat(f, c, direction_vec(e.mover.direction), half.y, half.x, hit);
            if hull == Hull::Barge {
                for gun in &e.guns {
                    pyramid(f, e.gun_pos(gun), 6.0, 0.4, TURRET * hit);
                }
            }
        }
        Unit::Turret => {
            // Un socle carré, puis la tourelle elle-même.
            pyramid(f, c, 13.0, TAU / 8.0, LAND * 0.8 * hit);
            pyramid(f, c, 9.0, 0.0, TURRET * hit);
        }
        Unit::Tank => {
            let aim = e.guns.first().map_or(180.0, |g| g.facing);
            tank(
                f,
                c,
                direction_vec(e.mover.direction),
                direction_vec(aim),
                hit,
            );
        }
        Unit::Helicopter => {
            // Le nez suit le canon : l'hélicoptère se tourne vers sa cible.
            let aim = e.guns.first().map_or(180.0, |g| g.facing);
            helicopter(f, c, direction_vec(aim), e.age as f32, hit);
        }
        Unit::Flyer(size) => {
            let heading = direction_vec(e.mover.direction);
            let age = e.age as f32;
            match size {
                Size::Small => crane(f, c, heading, size.radius(), age, hit),
                Size::Middle => pinwheel(f, c, size.radius(), age * 0.05, hit),
                Size::Large => star(f, c, size.radius(), age * 0.012, hit),
            }
        }
    }
}

/// Une couleur de Bevy, en composantes sRGB.
fn rgb(color: Color) -> Vec3 {
    let c = color.to_srgba();
    Vec3::new(c.red, c.green, c.blue)
}

/// L'avion de papier du joueur, vu de haut : deux ailes en flèche et, au
/// milieu, la quille repliée dessous, dont on voit les deux faces.
fn plane(f: &mut Facets, c: Vec2) {
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let nose = at(0.0, 15.0);
    for side in [1.0, -1.0] {
        f.tri(
            nose,
            at(13.0 * side, -9.0),
            at(3.0 * side, -9.0),
            PLANE * shade(Vec2::new(side, 0.4)),
        );
        // La quille : sa face regarde vers l'intérieur.
        f.tri(
            nose,
            at(3.0 * side, -9.0),
            at(0.0, -11.0),
            PLANE * 0.8 * shade(Vec2::new(-side, 0.0)),
        );
    }
}

/// Un papillon de papier vu de dessus : deux grandes ailes devant, deux
/// petites derrière, chacune pliée sur sa nervure, qui battent en se
/// rétrécissant vers le corps.
fn butterfly(f: &mut Facets, c: Vec2, scale: f32, t: f32) {
    let flap = 0.55 + 0.45 * (t * 0.3).sin().abs();
    let at = |x: f32, y: f32| c + Vec2::new(x * flap, y) * scale;
    for side in [1.0, -1.0] {
        let normal = Vec2::new(side, 0.3);
        // L'aile avant, en deux faces.
        let (root, tip, back) = (at(0.0, 6.0), at(side * 14.0, 9.0), at(side * 11.0, -1.0));
        f.tri(root, tip, at(side * 1.5, 1.0), BUTTERFLY * shade(normal));
        f.tri(
            at(side * 1.5, 1.0),
            tip,
            back,
            BUTTERFLY * 0.78 * shade(normal),
        );
        // L'aile arrière, plus petite et plus sombre.
        f.tri(
            at(side * 1.5, 0.0),
            at(side * 9.0, -3.0),
            at(side * 5.0, -10.0),
            BUTTERFLY * 0.62 * shade(-normal),
        );
    }
    // Le corps, mince, que les ailes ne rétrécissent pas.
    let body = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
    f.poly(
        &[
            body(0.0, 9.0),
            body(1.5, 2.0),
            body(0.0, -9.0),
            body(-1.5, 2.0),
        ],
        PLANE * 0.75,
    );
}

/// Une lanterne de papier ronde : des côtes verticales qui alternent clair et
/// sombre, et un chapeau sombre en haut comme en bas.
fn lantern(f: &mut Facets, c: Vec2, t: f32) {
    let (rx, ry) = (8.5, 11.0);
    let ribs = 6;
    let flicker = 1.0 + 0.06 * (t * 0.37).sin() + 0.04 * (t * 1.13).sin();
    for k in 0..ribs {
        let x0 = -1.0 + 2.0 * k as f32 / ribs as f32;
        let x1 = -1.0 + 2.0 * (k + 1) as f32 / ribs as f32;
        // Le contour d'une sphère aplatie : chaque côte s'amincit en haut
        // et en bas.
        let h = |x: f32| (1.0 - x * x).max(0.0).sqrt() * 0.85 + 0.15;
        let light = if k % 2 == 0 { 1.0 } else { 0.82 };
        let middle = 1.0 - ((x0 + x1) / 2.0).abs() * 0.35;
        f.poly(
            &[
                c + Vec2::new(x0 * rx, -h(x0) * ry),
                c + Vec2::new(x1 * rx, -h(x1) * ry),
                c + Vec2::new(x1 * rx, h(x1) * ry),
                c + Vec2::new(x0 * rx, h(x0) * ry),
            ],
            LANTERN * light * middle * flicker,
        );
    }
    for y in [1.0, -1.0] {
        f.poly(
            &[
                c + Vec2::new(-3.5, y * (ry - 1.0)),
                c + Vec2::new(3.5, y * (ry - 1.0)),
                c + Vec2::new(2.5, y * (ry + 2.0)),
                c + Vec2::new(-2.5, y * (ry + 2.0)),
            ],
            DARK,
        );
    }
}

/// Une grue de papier qui bat des ailes : le corps en losange, le cou et la
/// queue effilés, et deux ailes pliées sur leur nervure.
fn crane(f: &mut Facets, c: Vec2, forward: Vec2, r: f32, age: f32, hit: f32) {
    let right = Vec2::new(forward.y, -forward.x);
    let at = |x: f32, y: f32| c + right * x * r + forward * y * r;
    let flap = (age * 0.25).sin();
    let paper = CRANE * hit;
    for side in [1.0, -1.0] {
        let tip = at(side * (1.3 + 0.2 * flap), -0.1 + 0.35 * flap);
        let normal = right * side;
        // L'aile, en deux faces de part et d'autre de sa nervure.
        f.tri(
            at(0.0, 0.3),
            tip,
            at(0.0, 0.0),
            paper * shade(normal + forward),
        );
        f.tri(
            at(0.0, 0.0),
            tip,
            at(0.0, -0.3),
            paper * 0.85 * shade(normal - forward),
        );
        // Cou et queue, chacun en deux moitiés.
        f.tri(
            at(0.0, 0.2),
            at(side * 0.13, 0.25),
            at(0.0, 1.15),
            paper * shade(normal),
        );
        f.tri(
            at(0.0, -0.2),
            at(side * 0.13, -0.25),
            at(0.0, -1.0),
            paper * shade(normal),
        );
    }
}

/// Un moulinet de papier qui tourne : quatre pales, chacune pliée en deux.
fn pinwheel(f: &mut Facets, c: Vec2, r: f32, spin: f32, hit: f32) {
    let corner = |k: usize| c + Vec2::from_angle(spin + k as f32 * TAU / 4.0) * r;
    for k in 0..4 {
        let (a, b) = (corner(k), corner(k + 1));
        let mid = (a + b) / 2.0;
        f.tri(c, a, mid, PINWHEEL * shade(a - c) * hit);
        f.tri(c, mid, b, PINWHEEL * 0.6 * shade(b - c) * hit);
    }
}

/// Une étoile de papier à huit branches, chacune pliée sur son arête.
fn star(f: &mut Facets, c: Vec2, r: f32, spin: f32, hit: f32) {
    let step = TAU / 8.0;
    let outer = |k: f32| c + Vec2::from_angle(spin + k * step) * r;
    let inner = |k: f32| c + Vec2::from_angle(spin + (k + 0.5) * step) * r * 0.45;
    for k in 0..8 {
        let k = k as f32;
        let tip = outer(k);
        f.tri(
            c,
            inner(k - 1.0),
            tip,
            STAR * shade(inner(k - 1.0) - c) * hit,
        );
        f.tri(c, tip, inner(k), STAR * 0.75 * shade(inner(k) - c) * hit);
    }
    pyramid(f, c, r * 0.3, spin, STAR * 1.15 * hit);
}

/// Le pont du train : un tablier de papier d'une rive à l'autre, coupé en
/// travées, avec ses traverses et ses deux rails.
fn bridge(f: &mut Facets, y: f32) {
    let span = 2.0 * HALF_W / 8.0;
    for k in 0..8 {
        let x0 = -HALF_W + k as f32 * span;
        let q = [
            Vec2::new(x0, y - BRIDGE_HALF),
            Vec2::new(x0 + span, y - BRIDGE_HALF),
            Vec2::new(x0 + span, y + BRIDGE_HALF),
            Vec2::new(x0, y + BRIDGE_HALF),
        ];
        creased(f, q, LAND * 1.5, k);
    }
    let sleeper = 14.0;
    for k in 0..(2.0 * HALF_W / sleeper) as i32 {
        let x = -HALF_W + k as f32 * sleeper + 3.0;
        f.poly(
            &[
                Vec2::new(x, y - 20.0),
                Vec2::new(x + 6.0, y - 20.0),
                Vec2::new(x + 6.0, y + 20.0),
                Vec2::new(x, y + 20.0),
            ],
            LAND * 0.8,
        );
    }
    for rail in [-13.0, 13.0] {
        f.poly(
            &[
                Vec2::new(-HALF_W, y + rail - 1.5),
                Vec2::new(HALF_W, y + rail - 1.5),
                Vec2::new(HALF_W, y + rail + 1.5),
                Vec2::new(-HALF_W, y + rail + 1.5),
            ],
            Vec3::splat(0.45),
        );
    }
}

/// Le corps d'un boss, selon sa forme.
fn boss_body(f: &mut Facets, boss: &Boss, t: f32) {
    let hue = boss.plan.hue * 360.0;
    let flash = if boss.flash > 0 { 1.5 } else { 1.0 };
    let paper = rgb(Color::hsl(hue, 0.5, 0.5)) * flash;
    let accent = rgb(Color::hsl((hue + 40.0) % 360.0, 0.55, 0.5)) * flash;
    match boss.plan.form {
        Form::Saucer => saucer(f, boss, t, paper),
        Form::Ship => ship(f, boss, paper),
        Form::Train => train(f, boss, paper, accent),
        Form::Crab => crab(f, boss, t, paper),
        Form::Spider => spider(f, boss, t, paper, accent),
        Form::Dragon => dragon(f, boss, t, paper, accent),
        Form::Eagle => eagle(f, boss, t, paper, accent),
        Form::Snake => snake(f, boss, t, paper, accent),
    }
    for turret in &boss.turrets {
        let spin = t * 0.05 * turret.offset.x.signum();
        pyramid(f, turret.mover.pos, 11.0, spin, accent);
    }
}

/// Le grand navire : une coque de bateau de papier, proue vers le haut, et
/// au milieu une passerelle en pyramide.
fn ship(f: &mut Facets, boss: &Boss, paper: Vec3) {
    let h = boss.plan.half_size;
    boat(f, boss.pos, Vec2::Y, h.y, h.x, 1.0);
    // Le pont, d'une teinte à part, puis la passerelle.
    let deck = |x: f32, y: f32| boss.pos + Vec2::new(x * h.x, y * h.y);
    for side in [1.0, -1.0] {
        f.poly(
            &[
                deck(0.0, 0.8),
                deck(side * 0.6, 0.3),
                deck(side * 0.6, -0.5),
                deck(0.0, -0.8),
            ],
            paper * 0.7 * shade(Vec2::new(side, 0.0)),
        );
    }
    pyramid(f, boss.pos, h.x * 0.35, TAU / 8.0, paper * 1.2);
}

/// Le train : des wagons au toit plié en long, la locomotive en dernier
/// (à gauche), et les épaves des wagons vaincus.
fn train(f: &mut Facets, boss: &Boss, paper: Vec3, accent: Vec3) {
    let h = boss.plan.half_size;
    let cars = boss.cars();
    let last = cars.len() - 1;
    for (k, &(c, state)) in cars.iter().enumerate() {
        let color = match state {
            Car::Wrecked => Vec3::splat(0.18),
            Car::Active => paper,
            Car::Waiting => paper * 0.75,
        };
        // L'attelage vers la voiture suivante, à gauche.
        if k < last {
            let gap = c - Vec2::new(h.x + 7.0, 0.0);
            f.poly(
                &[
                    gap + Vec2::new(-8.0, -3.0),
                    gap + Vec2::new(8.0, -3.0),
                    gap + Vec2::new(8.0, 3.0),
                    gap + Vec2::new(-8.0, 3.0),
                ],
                Vec3::splat(0.3),
            );
        }
        let at = |x: f32, y: f32| c + Vec2::new(x * h.x, y * h.y);
        if state == Car::Wrecked {
            // Un wagon froissé : des facettes cassées, sans toit.
            for i in 0..4 {
                let x = -1.0 + i as f32 * 0.5;
                let dent = if i % 2 == 0 { 0.6 } else { 1.0 };
                f.poly(
                    &[
                        at(x, -dent),
                        at(x + 0.5, -1.0),
                        at(x + 0.5, dent),
                        at(x, 1.0),
                    ],
                    color * (0.8 + 0.2 * dent),
                );
            }
            continue;
        }
        if k == last {
            // La locomotive : une chaudière pliée en long, une cabine et une
            // cheminée.
            for side in [1.0, -1.0] {
                f.poly(
                    &[
                        at(-0.2, 0.0),
                        at(1.0, 0.0),
                        at(0.95, side * 0.7),
                        at(-0.2, side * 0.7),
                    ],
                    color * shade(Vec2::new(0.0, side)),
                );
            }
            pyramid(f, at(-0.6, 0.0), h.y * 1.1, TAU / 8.0, color * 0.9);
            pyramid(f, at(0.7, 0.0), h.y * 0.35, 0.0, Vec3::splat(0.25));
        } else {
            // Le toit d'un wagon, plié le long du train.
            for side in [1.0, -1.0] {
                f.poly(
                    &[at(-1.0, 0.0), at(1.0, 0.0), at(1.0, side), at(-1.0, side)],
                    color * shade(Vec2::new(0.0, side)),
                );
            }
        }
        // Les tourelles des voitures qui attendent leur tour, éteintes.
        if state == Car::Waiting {
            for &o in &boss.plan.turrets {
                for o in [o, Vec2::new(-o.x, o.y)] {
                    pyramid(f, c + o, 8.0, 0.0, accent * 0.5);
                }
            }
        }
    }
}

/// La soucoupe : une rosace de papier plié en ellipse, qui tourne.
fn saucer(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3) {
    let folds = if boss.plan.big { 24 } else { 16 };
    rosace(f, boss.pos, boss.plan.half_size, folds, t * 0.003, paper);
}

/// Une rosace de papier plié en ellipse, dont l'arête intérieure zigzague.
fn rosace(f: &mut Facets, c: Vec2, h: Vec2, folds: usize, turn: f32, paper: Vec3) {
    let step = TAU / folds as f32;
    let on_rim = |a: f32, k: f32| c + Vec2::new(a.cos() * h.x, a.sin() * h.y) * k;
    for i in 0..folds {
        let a = turn + i as f32 * step;
        let (rim0, rim1) = (on_rim(a, 1.0), on_rim(a + step, 1.0));
        let (in0, in1) = (on_rim(a + step / 2.0, 0.6), on_rim(a + step * 1.5, 0.6));
        let dim = if i % 2 == 0 { 1.0 } else { 0.82 };
        f.tri(rim0, rim1, in0, paper * dim * shade(rim0 - c));
        f.tri(in0, rim1, in1, paper * 0.75 * shade(rim1 - c));
        f.tri(c, in0, in1, paper * 1.2 * dim * shade(in0 - c));
    }
}

/// Un bateau de papier vu de haut : une coque en losange allongé, et au
/// milieu le pli de la voile, deux faces de part et d'autre de l'arête.
fn boat(f: &mut Facets, c: Vec2, forward: Vec2, length: f32, width: f32, hit: f32) {
    let right = Vec2::new(forward.y, -forward.x);
    let at = |x: f32, y: f32| c + right * x * width + forward * y * length;
    let (bow, stern) = (at(0.0, 1.0), at(0.0, -1.0));
    for side in [1.0, -1.0] {
        let normal = right * side;
        // Le flanc de la coque.
        f.poly(
            &[bow, at(side, 0.35), at(side, -0.35), stern],
            BOAT * 0.8 * shade(normal) * hit,
        );
        // La voile, pliée en arête le long du bateau.
        f.tri(
            at(0.0, 0.6),
            at(side * 0.45, 0.0),
            at(0.0, -0.6),
            BOAT * shade(normal + forward * 0.2) * hit,
        );
    }
}

/// Un hélicoptère vu de haut, nez vers `nose` : un fuselage plié, une
/// verrière, une poutre de queue, et les pales du rotor qui tournent.
fn helicopter(f: &mut Facets, c: Vec2, nose: Vec2, age: f32, hit: f32) {
    let right = Vec2::new(nose.y, -nose.x);
    let at = |x: f32, y: f32| c + right * x + nose * y;
    let body = HELI * hit;
    // Son ombre au sol, décalée : elle le détache du décor et montre qu'il
    // vole.
    let shadow = |x: f32, y: f32| at(x, y) + Vec2::new(6.0, -7.0);
    f.poly(
        &[
            shadow(0.0, 11.0),
            shadow(5.5, 3.0),
            shadow(4.5, -5.0),
            shadow(0.0, -8.0),
            shadow(-4.5, -5.0),
            shadow(-5.5, 3.0),
        ],
        DARK * 0.7,
    );
    f.poly(
        &[
            shadow(-1.3, -6.0),
            shadow(1.3, -6.0),
            shadow(0.8, -22.0),
            shadow(-0.8, -22.0),
        ],
        DARK * 0.7,
    );
    // La poutre et le petit rotor de queue, sous le fuselage.
    f.poly(
        &[
            at(-1.3, -6.0),
            at(1.3, -6.0),
            at(0.8, -22.0),
            at(-0.8, -22.0),
        ],
        body * 0.8,
    );
    f.poly(
        &[
            at(-5.0, -20.0),
            at(5.0, -20.0),
            at(5.0, -22.0),
            at(-5.0, -22.0),
        ],
        DARK,
    );
    for side in [1.0, -1.0] {
        f.poly(
            &[
                at(0.0, 11.0),
                at(side * 5.5, 3.0),
                at(side * 4.5, -5.0),
                at(0.0, -8.0),
            ],
            body * shade(right * side),
        );
    }
    f.tri(
        at(0.0, 11.0),
        at(3.0, 5.0),
        at(-3.0, 5.0),
        Vec3::new(0.55, 0.75, 0.85) * hit,
    );
    // Le rotor : deux pales croisées qui tournent vite.
    let turn = age * 0.7;
    for b in 0..2 {
        let dir = Vec2::from_angle(turn + b as f32 * TAU / 4.0);
        limb(f, c - dir * 19.0, c + dir * 19.0, 2.4, DARK * 1.4);
    }
    pyramid(f, c, 2.5, turn, DARK * 2.0);
}

/// Un tank vu de haut : deux chenilles, une caisse pliée en long, et la
/// tourelle tournée vers le joueur (le canon est un trait des gizmos).
fn tank(f: &mut Facets, c: Vec2, forward: Vec2, aim: Vec2, hit: f32) {
    let right = Vec2::new(forward.y, -forward.x);
    let at = |x: f32, y: f32| c + right * x + forward * y;
    let body = TANK * hit;
    for side in [1.0, -1.0] {
        f.poly(
            &[
                at(side * 7.0, 12.0),
                at(side * 10.5, 12.0),
                at(side * 10.5, -12.0),
                at(side * 7.0, -12.0),
            ],
            DARK,
        );
        f.poly(
            &[
                at(0.0, 10.0),
                at(side * 7.5, 8.0),
                at(side * 7.5, -11.0),
                at(0.0, -11.0),
            ],
            body * shade(right * side),
        );
    }
    cone(f, c, 6.5, 6, aim.to_angle(), body * 1.15);
}

/// Le crabe géant : une carapace en rosace, quatre pattes de chaque côté
/// qui trottinent, et deux grosses pinces qui s'ouvrent et se ferment au
/// bout de leurs bras. Les pinces portent la première paire de tourelles.
fn crab(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3) {
    let (c, h) = (boss.pos, boss.plan.half_size);
    let leg = paper * 0.7;
    for side in [1.0, -1.0] {
        for i in 0..4 {
            let step = (t * 0.25 + i as f32 * 1.7 + side).sin();
            let base = c + Vec2::new(side * h.x * 0.8, h.y * (0.35 - 0.3 * i as f32));
            let knee = base + Vec2::new(side * h.x * 0.45, 8.0 + i as f32 * 5.0 + step * 6.0);
            let foot = knee + Vec2::new(side * h.x * 0.25, -16.0 - step * 4.0);
            limb(f, base, knee, 7.0, leg);
            limb(f, knee, foot, 5.0, leg * 0.9);
        }
        // Le bras, puis la pince au bout.
        let claw = c + boss.plan.turrets[0] * Vec2::new(side, 1.0);
        let shoulder = c + Vec2::new(side * h.x * 0.55, -h.y * 0.6);
        let elbow = c + Vec2::new(side * h.x * 1.1, -h.y * 0.55);
        limb(f, shoulder, elbow, 10.0, leg);
        limb(f, elbow, claw, 9.0, leg);
        let open = 0.35 + 0.3 * (t * 0.08 + side).sin();
        let ahead = Vec2::new(side * 0.25, -1.0).normalize();
        let size = h.x * 0.45;
        for jaw in [1.0, -1.0] {
            let dir = Vec2::from_angle(ahead.to_angle() + jaw * side * open);
            let tip = claw + dir * size;
            let back = dir.perp() * size * 0.28 * jaw * side;
            f.tri(
                claw + back,
                tip,
                claw - back * 0.3,
                paper * shade(back) * 1.1,
            );
        }
        cone(f, claw, size * 0.45, 6, 0.0, paper * 0.95);
        // Les yeux, au bout de leurs pédoncules.
        let eye = c + Vec2::new(side * h.x * 0.22, -h.y * 1.05);
        limb(
            f,
            c + Vec2::new(side * h.x * 0.15, -h.y * 0.7),
            eye,
            3.0,
            leg,
        );
        cone(f, eye, 4.0, 6, 0.0, DARK);
    }
    rosace(f, c, h, 14, 0.0, paper);
}

/// L'araignée géante : un gros abdomen marqué d'un sablier, une tête plus
/// petite à l'avant, et huit longues pattes articulées qui avancent
/// chacune à son tour.
fn spider(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3, accent: Vec3) {
    let (c, h) = (boss.pos, boss.plan.half_size);
    let head = c + Vec2::new(0.0, -h.y * 0.6);
    let leg = paper * 0.45;
    for side in [1.0, -1.0] {
        for i in 0..4 {
            let phase = t * 0.12 + i as f32 * TAU / 4.0 + if side > 0.0 { TAU / 2.0 } else { 0.0 };
            let base = head + Vec2::new(side * h.x * 0.4, h.y * (0.3 - 0.18 * i as f32));
            // Les pattes s'ouvrent en éventail, de l'avant vers l'arrière.
            let fan = (-55.0 + i as f32 * 38.0_f32).to_radians();
            let out = Vec2::from_angle(fan) * Vec2::new(side, -1.0);
            let reach = h.x * 2.1;
            let foot = base + out * reach + Vec2::new(0.0, phase.sin() * 8.0);
            let knee =
                base + out * reach * 0.5 + Vec2::new(side * h.x * 0.45, phase.cos().max(0.0) * 6.0);
            limb(f, base, knee, 6.0, leg);
            limb(f, knee, foot, 4.0, leg * 0.85);
        }
    }
    let belly = Vec2::new(h.x, h.y * 0.8);
    let abdomen = c + Vec2::new(0.0, h.y * 0.35);
    rosace(f, abdomen, belly, 12, 0.0, paper * 0.7);
    // Le sablier sur le dos.
    let mark = accent * 1.2;
    f.tri(
        abdomen + Vec2::new(-belly.x * 0.25, belly.y * 0.45),
        abdomen + Vec2::new(belly.x * 0.25, belly.y * 0.45),
        abdomen,
        mark,
    );
    f.tri(
        abdomen + Vec2::new(-belly.x * 0.25, -belly.y * 0.45),
        abdomen,
        abdomen + Vec2::new(belly.x * 0.25, -belly.y * 0.45),
        mark * 0.85,
    );
    rosace(
        f,
        head,
        Vec2::new(h.x * 0.55, h.y * 0.42),
        8,
        0.0,
        paper * 0.55,
    );
    // Les crochets.
    for side in [1.0, -1.0] {
        let root = head + Vec2::new(side * h.x * 0.18, -h.y * 0.35);
        limb(
            f,
            root,
            root + Vec2::new(-side * 5.0, -14.0),
            4.0,
            DARK * 1.5,
        );
    }
}

/// Le dragon : un long corps d'écailles qui suit le chemin de sa tête, deux
/// grandes ailes qui battent, et la tête cornue à l'avant.
fn dragon(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3, accent: Vec3) {
    let (c, h) = (boss.pos, boss.plan.half_size);
    // Le corps : chaque anneau reprend l'abscisse qu'avait la tête un peu
    // plus tôt, et s'empile derrière elle.
    const RINGS: usize = 14;
    for i in (1..=RINGS).rev() {
        let x = boss.trail.get(i * 6).map_or(c.x, |p| p.x);
        let at = Vec2::new(x, c.y + i as f32 * 12.0);
        let r = h.x * 0.42 * (1.0 - 0.65 * i as f32 / RINGS as f32);
        let ahead = boss.trail.get(i * 6 - 6).map_or(c.x, |p| p.x);
        let turn = (ahead - x).atan2(12.0);
        pyramid(
            f,
            at,
            r,
            TAU / 8.0 + turn,
            paper * (0.85 + 0.1 * (i % 2) as f32),
        );
        f.tri(
            at + Vec2::new(-r * 0.25, 0.0),
            at + Vec2::new(r * 0.25, 0.0),
            at + Vec2::new(0.0, r * 0.9),
            accent,
        );
    }
    // Les ailes : une membrane pliée, tendue entre l'épaule et la pointe.
    let flap = 0.5 + 0.5 * (t * 0.09).sin();
    let span = h.x * (1.5 + 0.9 * flap);
    for side in [1.0, -1.0] {
        let shoulder = c + Vec2::new(side * h.x * 0.3, h.y * 0.2);
        let tip = c + Vec2::new(side * span, -h.y * (0.25 + 0.4 * flap));
        let mid = c + Vec2::new(side * span * 0.75, h.y * 0.6);
        let root = c + Vec2::new(side * span * 0.35, h.y * 0.8);
        f.tri(
            shoulder,
            tip,
            mid,
            paper * 1.1 * shade(Vec2::new(side, 0.4)),
        );
        f.tri(
            shoulder,
            mid,
            root,
            paper * 0.8 * shade(Vec2::new(side, -0.4)),
        );
        limb(f, shoulder, tip, 3.5, accent * 0.7);
    }
    // Le cou et la tête, pointée vers le bas, avec deux cornes.
    cone(f, c, h.x * 0.45, 6, 0.0, paper);
    let at = |x: f32, y: f32| c + Vec2::new(x * h.x, y * h.y);
    for side in [1.0, -1.0] {
        f.poly(
            &[
                at(0.0, -1.3),
                at(side * 0.32, -0.75),
                at(side * 0.25, -0.35),
                at(0.0, -0.4),
            ],
            paper * 1.05 * shade(Vec2::new(side, 0.0)),
        );
        f.tri(
            at(side * 0.2, -0.45),
            at(side * 0.5, -0.1),
            at(side * 0.1, -0.5),
            DARK * 2.5,
        );
    }
}

/// L'aigle : deux grandes ailes aux rémiges étagées, qui battent lentement,
/// une queue en éventail, et la tête blanche au bec crochu.
fn eagle(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3, accent: Vec3) {
    let (c, h) = (boss.pos, boss.plan.half_size);
    let at = |x: f32, y: f32| c + Vec2::new(x * h.x, y * h.y);
    // La queue, en éventail derrière le corps.
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.22;
        let dir = Vec2::new(a.sin(), a.cos());
        let root = at(0.0, 0.45);
        let tip = root + dir * h.y * 0.95;
        let side = dir.perp() * h.x * 0.13;
        f.tri(
            root,
            tip + side,
            tip - side,
            paper * (0.85 + 0.08 * (k % 2) as f32),
        );
    }
    // Les ailes : un bord d'attaque de l'épaule à la pointe, et derrière
    // lui des rémiges, plus longues vers la pointe.
    let flap = 0.5 + 0.5 * (t * 0.05).sin();
    let span = h.x * (2.1 + 0.3 * flap);
    const FEATHERS: usize = 7;
    for side in [1.0, -1.0] {
        let shoulder = at(side * 0.35, -0.15);
        let tip = c + Vec2::new(side * span, -h.y * (0.05 + 0.35 * flap));
        f.tri(
            shoulder,
            tip,
            at(side * 0.35, 0.45),
            paper * 1.05 * shade(Vec2::new(side, -0.3)),
        );
        for k in 0..FEATHERS {
            let a = shoulder.lerp(tip, k as f32 / FEATHERS as f32);
            let b = shoulder.lerp(tip, (k + 1) as f32 / FEATHERS as f32);
            let length = h.y * (0.55 + 0.5 * k as f32 / FEATHERS as f32);
            let back = Vec2::new(side * h.x * 0.08, length);
            let tone = if k % 2 == 0 { 0.9 } else { 0.78 };
            f.tri(a, b, b + back, paper * tone);
        }
        limb(f, shoulder, tip, 3.0, accent * 0.7);
    }
    // Le corps, puis la tête blanche et le bec.
    rosace(
        f,
        at(0.0, 0.1),
        Vec2::new(h.x * 0.38, h.y * 0.6),
        8,
        0.0,
        paper * 0.8,
    );
    cone(f, at(0.0, -0.6), h.x * 0.28, 7, 0.0, Vec3::splat(0.95));
    f.tri(at(-0.12, -0.75), at(0.12, -0.75), at(0.0, -0.98), BEAK);
}

/// Le serpent : un corps d'anneaux qui suit le chemin de la tête, de plus
/// en plus fin vers la queue, et la tête dressée, capuchon ouvert, la
/// langue qui fourche. Il tremble avant de foncer.
fn snake(f: &mut Facets, boss: &Boss, t: f32, paper: Vec3, accent: Vec3) {
    let h = boss.plan.half_size;
    let c = boss.pos + boss.coil_shake();
    const RINGS: usize = 18;
    let body = boss.body(RINGS, h.x * 0.55);
    for (i, &at) in body.iter().enumerate().rev() {
        let k = i as f32 / RINGS as f32;
        let r = h.x * 0.5 * (1.0 - 0.7 * k);
        let ahead = if i == 0 { boss.pos } else { body[i - 1] };
        let turn = (ahead - at).to_angle();
        pyramid(
            f,
            at,
            r,
            turn + TAU / 8.0,
            paper * (0.8 + 0.12 * (i % 2) as f32),
        );
        // Le losange du dos.
        let along = Vec2::from_angle(turn) * r * 0.6;
        let across = along.perp() * 0.45;
        f.poly(
            &[at + along, at + across, at - along, at - across],
            accent * 0.9,
        );
    }
    // Le capuchon, marqué de deux ocelles.
    rosace(f, c, Vec2::new(h.x, h.y * 0.7), 10, 0.0, paper * 0.75);
    for side in [1.0, -1.0] {
        let spot = c + Vec2::new(side * h.x * 0.45, h.y * 0.05);
        cone(f, spot, h.x * 0.16, 6, 0.0, accent * 1.2);
        cone(f, spot, h.x * 0.07, 6, 0.0, DARK);
    }
    // La tête, en avant du capuchon.
    let at = |x: f32, y: f32| c + Vec2::new(x * h.x, y * h.y);
    for side in [1.0, -1.0] {
        f.poly(
            &[
                at(0.0, -1.0),
                at(side * 0.38, -0.75),
                at(side * 0.34, -0.35),
                at(0.0, -0.3),
            ],
            paper * 1.05 * shade(Vec2::new(side, 0.0)),
        );
    }
    // La langue fourchue, qui sort et rentre.
    let out = 0.5 + 0.5 * (t * 0.15).sin();
    if out > 0.3 {
        let root = at(0.0, -1.0);
        let fork = root + Vec2::new(0.0, -h.y * 0.35 * out);
        limb(f, root, fork, 2.0, TONGUE);
        for side in [1.0, -1.0] {
            limb(f, fork, fork + Vec2::new(side * 4.0, -5.0), 1.5, TONGUE);
        }
    }
}
