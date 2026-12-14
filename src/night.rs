//! La nuit des cartes de nuit : un voile noir percé d'un cercle autour de
//! l'avion, posé par-dessus tout ce que dessine la caméra du jeu, y compris
//! les projectiles et leur halo.
//!
//! Le voile a sa propre caméra, rendue après celle du jeu et limitée à
//! l'aire de jeu (`fit_screen` lui donne sa place) ; les textes viennent
//! encore après, sur une troisième caméra, pour rester lisibles.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::sprite_render::AlphaMode2d;

use averse::sim::{NIGHT_EDGE, NIGHT_SIGHT};

/// Le calque du voile, que seule sa caméra voit.
const LAYER: usize = 1;
/// Assez loin pour couvrir l'aire de jeu depuis n'importe quel coin.
const FAR: f32 = 2_000.0;
const SEGMENTS: usize = 64;

#[derive(Component)]
pub struct NightCamera;

#[derive(Component)]
pub struct Veil;

#[derive(Resource)]
pub struct VeilMaterial(Handle<ColorMaterial>);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn((
        Camera2d,
        NightCamera,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: crate::overlay_output(),
            ..default()
        },
        RenderLayers::layer(LAYER),
    ));
    let material = materials.add(ColorMaterial {
        color: Color::srgba(1.0, 1.0, 1.0, 0.0),
        alpha_mode: AlphaMode2d::Blend,
        ..default()
    });
    commands.spawn((
        Veil,
        Mesh2d(meshes.add(veil_mesh())),
        MeshMaterial2d(material.clone()),
        RenderLayers::layer(LAYER),
        NoFrustumCulling,
        Visibility::Hidden,
        Transform::default(),
    ));
    commands.insert_resource(VeilMaterial(material));
}

/// Trois cercles autour de l'avion : clair au centre, un dégradé jusqu'au
/// noir, puis du noir jusqu'au loin.
fn veil_mesh() -> Mesh {
    let rings = [(NIGHT_SIGHT, 0.0), (NIGHT_EDGE, 1.0), (FAR, 1.0)];
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for pair in rings.windows(2) {
        let [(r0, a0), (r1, a1)] = [pair[0], pair[1]];
        for k in 0..SEGMENTS {
            let angle = |k: usize| k as f32 / SEGMENTS as f32 * TAU;
            let (u, v) = (Vec2::from_angle(angle(k)), Vec2::from_angle(angle(k + 1)));
            for (p, a) in [
                (u * r0, a0),
                (u * r1, a1),
                (v * r1, a1),
                (u * r0, a0),
                (v * r1, a1),
                (v * r0, a0),
            ] {
                positions.push([p.x, p.y, 0.0]);
                colors.push([0.0, 0.0, 0.0, a]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Le voile suit l'avion et prend l'obscurité de la simulation.
pub fn update(
    sim: Res<crate::Sim>,
    veil_material: Res<VeilMaterial>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut veil: Single<(&mut Transform, &mut Visibility), With<Veil>>,
) {
    let game = &sim.0;
    let night = if game.mode == averse::sim::Mode::Title {
        0.0
    } else {
        game.night
    };
    let (transform, visibility) = &mut *veil;
    visibility.set_if_neq(if night > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if night <= 0.0 {
        return;
    }
    let at = game.player.pos;
    transform.translation = at.extend(0.0);
    // Le maillage est taillé pour `NIGHT_SIGHT` : on l'agrandit à la
    // portée de la lumière (la lanterne voit plus loin qu'une carte de nuit).
    transform.scale = Vec3::splat(game.sight / NIGHT_SIGHT);
    // Noir complet pendant une carte de nuit : même les projectiles les plus
    // brillants disparaissent hors du cercle. La nuit de la lanterne laisse
    // les deviner.
    let alpha = night;
    if let Some(mut material) = materials.get_mut(&veil_material.0)
        && material.color.alpha() != alpha
    {
        material.color = Color::srgba(1.0, 1.0, 1.0, alpha);
    }
}
