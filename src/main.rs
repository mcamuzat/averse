//! Couche Bevy : fenêtre, clavier, panneau d'informations. Toute la logique
//! est dans `averse::sim`, avancée ici à pas fixe (60 Hz) ; le dessin est
//! dans `render`.

mod night;
mod paper;
mod render;
#[cfg(not(target_arch = "wasm32"))]
mod sound;
/// Le navigateur n'a ni `pw-cat` ni `aplay` : la version web est muette.
#[cfg(target_arch = "wasm32")]
#[path = "sound_web.rs"]
mod sound;

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, Viewport};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode, WindowResolution};

use averse::audio::music::Cue;
use averse::sim::stage::{SECTIONS, stage_seed};
use averse::sim::{
    Craft, Firing, Game, HALF_H, HALF_W, Input, Levels, Message, Mode, Revenge, SpellOutcome,
    TitleRow, extend_at,
};

/// Marge autour de l'aire de jeu, et largeur du panneau de droite.
const MARGIN: f32 = 20.0;
const PANEL: f32 = 260.0;
const WINDOW: Vec2 = Vec2::new(
    2.0 * HALF_W + 2.0 * MARGIN + PANEL,
    2.0 * HALF_H + 2.0 * MARGIN,
);
/// L'aire de jeu est centrée sur l'origine ; la caméra est décalée pour la
/// placer à gauche et laisser le panneau à droite.
const CAMERA_SHIFT: f32 = WINDOW.x / 2.0 - MARGIN - HALF_W;
/// Épaisseur des traits lumineux, en unités du jeu.
const LINE: f32 = 1.5;
const TEXT: Color = Color::srgb(0.85, 0.9, 1.0);

#[derive(Resource)]
struct Sim(Game);

/// Fronts montants captés à chaque image, consommés au pas fixe suivant
/// (une image peut ne contenir aucun pas fixe, ou plusieurs).
#[derive(Resource, Default)]
struct Latch {
    bomb: bool,
    start: bool,
    pause: bool,
    mute: bool,
    menu: i32,
    row: i32,
}

/// La caméra de la scène et des textes, cadrée sur l'écran de jeu.
#[derive(Component)]
struct GameCamera;

/// Le cadre des textes, à la taille de l'écran de jeu.
#[derive(Component)]
struct Screen;

/// Voile sombre sur l'aire de jeu figée, pour lire la pause ou le compte
/// à rebours.
#[derive(Component)]
struct Veil;

/// La caméra des textes, cadrée comme celle du jeu.
#[derive(Component)]
struct UiCamera;

#[derive(Component)]
struct PanelText;

#[derive(Component)]
struct CenterText;

/// Le nom de la spell card en cours, en haut de l'aire de jeu, puis son
/// résultat.
#[derive(Component)]
struct SpellText;

/// Filtre du panneau : les deux textes sont disjoints pour Bevy.
type PanelOnly = (With<PanelText>, Without<CenterText>);

/// Filtre de la caméra de la nuit, disjointe des deux autres.
type NightOnly = (
    With<night::NightCamera>,
    Without<GameCamera>,
    Without<UiCamera>,
);

fn main() {
    let seed = seed();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Averse".into(),
            resolution: WindowResolution::new(WINDOW.x as u32, WINDOW.y as u32),
            // Web : le jeu dessine dans le <canvas> de `web/index.html`
            // et en prend toute la place.
            #[cfg(target_arch = "wasm32")]
            canvas: Some("#averse".into()),
            #[cfg(target_arch = "wasm32")]
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(render::BACKGROUND))
    .insert_resource(Time::<Fixed>::from_hz(60.0))
    .insert_resource(Sim(Game::new(seed)))
    .init_resource::<MusicState>()
    .init_resource::<Latch>()
    .add_systems(Startup, (setup, paper::setup, night::setup, start_audio))
    .add_systems(
        Update,
        (
            latch_input,
            toggle_fullscreen,
            fit_screen,
            paper::paint,
            night::update,
            draw,
            update_text,
            update_spell_text,
            shake_camera,
            music,
            pace,
        ),
    )
    .add_systems(FixedUpdate, step);
    #[cfg(not(target_arch = "wasm32"))]
    snapshot::install(&mut app);
    app.run();
}

/// Outil de développement : `AVERSE_SNAPSHOT=décor[:boss]:fichier.ppm`
/// (par exemple `japon:Crane:/tmp/a.ppm`) lance une partie dans ce décor,
/// avec ce grand boss en place, attend quatre secondes, enregistre l'écran
/// en PPM et quitte. L'avion est invulnérable pendant ce temps.
#[cfg(not(target_arch = "wasm32"))]
mod snapshot {
    use bevy::prelude::*;
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

    use averse::sim::boss::Form;
    use averse::sim::terrain::Biome;

    use crate::Sim;

    #[derive(Resource)]
    struct Snapshot {
        path: String,
        frames: i32,
    }

    const FORMS: [Form; 12] = [
        Form::Machine,
        Form::Ship,
        Form::Train,
        Form::Crab,
        Form::Spider,
        Form::Dragon,
        Form::Eagle,
        Form::Snake,
        Form::Crane,
        Form::Fan,
        Form::Bat,
        Form::Sphinx,
    ];

    pub fn install(app: &mut App) {
        let Ok(spec) = std::env::var("AVERSE_SNAPSHOT") else {
            return;
        };
        let parts: Vec<&str> = spec.split(':').collect();
        let (biome, form, path) = match parts.as_slice() {
            [b, path] => (*b, None, *path),
            [b, f, path] => (*b, Some(*f), *path),
            _ => panic!("AVERSE_SNAPSHOT=décor[:boss]:fichier.ppm"),
        };
        let biome = Biome::ALL
            .into_iter()
            .find(|b| b.label().to_lowercase() == biome.to_lowercase())
            .unwrap_or_else(|| panic!("décor inconnu : {biome}"));
        let form = form.map(|f| {
            FORMS
                .into_iter()
                .find(|x| format!("{x:?}").eq_ignore_ascii_case(f))
                .unwrap_or_else(|| panic!("boss inconnu : {f}"))
        });
        let mut sim = app.world_mut().resource_mut::<Sim>();
        sim.0.staged(biome, form);
        // Même cachée, la fenêtre doit continuer à produire des images.
        app.insert_resource(bevy::winit::WinitSettings::continuous());
        let mut windows = app
            .world_mut()
            .query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.present_mode = bevy::window::PresentMode::AutoNoVsync;
        }
        app.insert_resource(Snapshot {
            path: path.to_string(),
            frames: 240,
        })
        .add_systems(Update, tick);
    }

    fn tick(
        mut commands: Commands,
        mut snap: ResMut<Snapshot>,
        mut sim: ResMut<Sim>,
        mut exit: MessageWriter<AppExit>,
    ) {
        sim.0.player.grace = 10;
        snap.frames -= 1;
        // AVERSE_SNAPSHOT_PHASE=n : le boss passe à sa phase n dès le début.
        if snap.frames == 239
            && let Some(n) = std::env::var("AVERSE_SNAPSHOT_PHASE")
                .ok()
                .and_then(|n| n.parse::<usize>().ok())
            && let Some(boss) = &mut sim.0.boss
        {
            boss.skip_to_phase(n);
        }
        // AVERSE_SNAPSHOT_MIRROR=n : l'avion miroir lance son onde `n`
        // images avant la capture.
        let mirror = std::env::var("AVERSE_SNAPSHOT_MIRROR").ok();
        if let Some(n) = mirror.and_then(|n| n.parse::<i32>().ok()) {
            let game = &mut sim.0;
            game.player.craft = averse::sim::Craft::Mirror;
            if snap.frames == n {
                game.player.charge = 1.0;
                game.bomb();
            } else if snap.frames > n {
                game.player.charge = 0.7;
            }
        }
        if snap.frames == 0 {
            let path = snap.path.clone();
            commands
                .spawn(Screenshot::primary_window())
                .observe(move |shot: On<ScreenshotCaptured>| save(&shot.image, &path));
        }
        if snap.frames < -40 {
            exit.write(AppExit::Success);
        }
    }

    /// Un PPM binaire : l'en-tête, puis les pixels en RVB.
    fn save(image: &Image, path: &str) {
        let size = image.size();
        let Some(data) = &image.data else {
            return;
        };
        let bgra = format!("{:?}", image.texture_descriptor.format).starts_with("Bgra");
        let mut out = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
        for px in data.as_chunks::<4>().0 {
            let (r, b) = if bgra { (px[2], px[0]) } else { (px[0], px[2]) };
            out.extend_from_slice(&[r, px[1], b]);
        }
        std::fs::write(path, out).expect("capture enregistrée");
    }
}

/// Graine de la partie, tirée de l'horloge.
#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

/// `SystemTime::now` n'existe pas dans le navigateur : on prend
/// `Date.now()`, en millisecondes.
#[cfg(target_arch = "wasm32")]
fn seed() -> u64 {
    js_sys::Date::now() as u64
}

/// DejaVu Sans Mono (licence Bitstream Vera, voir `assets/fonts`) : la
/// police par défaut de Bevy n'a pas les lettres accentuées.
const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

fn setup(
    mut commands: Commands,
    mut gizmo_store: ResMut<GizmoConfigStore>,
    mut fonts: ResMut<Assets<Font>>,
) {
    // Elle remplace la police par défaut, pour tous les textes.
    fonts
        .insert(&Handle::<Font>::default(), Font::from_bytes(FONT.to_vec()))
        .expect("la poignée de la police par défaut est valide");
    let (config, _) = gizmo_store.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = LINE;

    // Une caméra qui ne dessine rien : elle peint en noir les bords autour
    // de l'écran de jeu quand la fenêtre n'a pas ses proportions.
    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderLayers::none(),
    ));
    // Halo lumineux : seules les couleurs au-delà de 1 (le boss, le cœur
    // des projectiles) débordent en lumière, le décor reste net.
    // Les textes ont leur caméra, rendue en dernier : par-dessus le jeu et
    // par-dessus la nuit des cartes de nuit (`night`).
    commands.spawn((
        Camera2d,
        UiCamera,
        IsDefaultUiCamera,
        Camera {
            order: 2,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: crate::overlay_output(),
            ..default()
        },
        RenderLayers::none(),
    ));
    commands.spawn((
        Camera2d,
        GameCamera,
        Transform::from_xyz(CAMERA_SHIFT, 0.0, 0.0),
        Bloom {
            intensity: 0.35,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.4,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
    ));

    // Les textes suivent l'agrandissement de l'écran de jeu (`fit_screen`).
    let screen = commands
        .spawn((
            Screen,
            Node {
                position_type: PositionType::Absolute,
                width: px(WINDOW.x),
                height: px(WINDOW.y),
                ..default()
            },
        ))
        .id();
    commands.spawn((
        ChildOf(screen),
        Veil,
        Visibility::Hidden,
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            left: px(MARGIN),
            top: px(MARGIN),
            width: px(2.0 * HALF_W),
            height: px(2.0 * HALF_H),
            ..default()
        },
    ));
    commands.spawn((
        ChildOf(screen),
        PanelText,
        Text::new(""),
        TextFont::from_font_size(17.0),
        TextColor(TEXT),
        Node {
            position_type: PositionType::Absolute,
            top: px(MARGIN + 10.0),
            left: px(2.0 * HALF_W + 2.0 * MARGIN + 20.0),
            ..default()
        },
    ));
    commands.spawn((
        ChildOf(screen),
        SpellText,
        Text::new(""),
        TextFont::from_font_size(15.0),
        TextColor(TEXT),
        TextLayout::justify(Justify::Right),
        Node {
            position_type: PositionType::Absolute,
            top: px(MARGIN + 18.0),
            left: px(MARGIN),
            width: px(2.0 * HALF_W - 12.0),
            justify_content: JustifyContent::End,
            ..default()
        },
    ));
    commands.spawn((
        ChildOf(screen),
        CenterText,
        Text::new(""),
        TextFont::from_font_size(20.0),
        TextColor(TEXT),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            top: percent(24),
            left: px(MARGIN),
            width: px(2.0 * HALF_W),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

/// Dernière ligne de l'aide : on ne quitte pas un jeu dans le navigateur.
const QUIT: &str = if cfg!(target_arch = "wasm32") {
    ""
} else {
    "\nÉchap : quitter"
};

/// Tir : Z (QWERTY), W (AZERTY) ou Espace. Bombe : X. Lent : Maj.
const FIRE_KEYS: [KeyCode; 3] = [KeyCode::KeyZ, KeyCode::KeyW, KeyCode::Space];
const FOCUS_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];

fn latch_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut latch: ResMut<Latch>,
    mut exit: MessageWriter<AppExit>,
) {
    // Pas dans le navigateur : arrêter le jeu y laisserait une page figée.
    if cfg!(not(target_arch = "wasm32")) && keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    latch.bomb |= keys.just_pressed(KeyCode::KeyX);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    latch.start |= keys.any_just_pressed(FIRE_KEYS) || (!alt && keys.just_pressed(KeyCode::Enter));
    latch.pause |= keys.just_pressed(KeyCode::KeyP);
    // M, là où il est en QWERTY comme en AZERTY.
    latch.mute |= keys.any_just_pressed([KeyCode::KeyM, KeyCode::Semicolon]);
    latch.menu += i32::from(keys.just_pressed(KeyCode::ArrowRight))
        - i32::from(keys.just_pressed(KeyCode::ArrowLeft));
    latch.row += i32::from(keys.just_pressed(KeyCode::ArrowDown))
        - i32::from(keys.just_pressed(KeyCode::ArrowUp));
}

/// F11 ou Alt+Entrée : plein écran, ou retour en fenêtre.
fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::F11) || (alt && keys.just_pressed(KeyCode::Enter)) {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(..) => {
                WindowMode::Windowed
            }
        };
    }
}

/// Agrandit l'écran de jeu autant que la fenêtre le permet, en gardant
/// ses proportions, et le centre. La scène est dessinée à la résolution de
/// l'écran : les traits restent fins et nets à toute taille.
fn fit_screen(
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<(&mut Camera, &mut Projection), With<GameCamera>>,
    mut ui_camera: Single<&mut Camera, (With<UiCamera>, Without<GameCamera>)>,
    mut night_camera: Single<(&mut Camera, &mut Projection), NightOnly>,
    mut ui_scale: ResMut<UiScale>,
    mut gizmo_store: ResMut<GizmoConfigStore>,
) {
    let size = window.physical_size().as_vec2();
    let zoom = (size / WINDOW).min_element().max(0.1);
    let factor = window.scale_factor();
    let shown = (WINDOW * zoom).round();
    let viewport = Viewport {
        physical_position: ((size - shown) / 2.0).floor().as_uvec2(),
        physical_size: shown.as_uvec2().max(UVec2::ONE),
        ..default()
    };
    // La nuit ne couvre que l'aire de jeu, centrée sur l'origine du monde.
    let night_viewport = Viewport {
        physical_position: viewport.physical_position
            + (Vec2::splat(MARGIN) * zoom).round().as_uvec2(),
        physical_size: (Vec2::new(HALF_W, HALF_H) * 2.0 * zoom)
            .round()
            .as_uvec2()
            .max(UVec2::ONE),
        ..default()
    };
    set_viewport(&mut ui_camera, &viewport);
    set_viewport(&mut night_camera.0, &night_viewport);
    let (camera, projection) = &mut *camera;
    set_viewport(camera, &viewport);
    // Une unité du jeu couvre `zoom` pixels physiques ; la projection, les
    // textes et les traits comptent en pixels logiques.
    let logical = zoom / factor;
    for projection in [&mut **projection, &mut *night_camera.1] {
        if let Projection::Orthographic(ortho) = projection
            && ortho.scale != 1.0 / logical
        {
            ortho.scale = 1.0 / logical;
        }
    }
    if ui_scale.0 != logical {
        ui_scale.0 = logical;
    }
    let (config, _) = gizmo_store.config_mut::<DefaultGizmoConfigGroup>();
    if config.line.width != LINE * logical {
        config.line.width = LINE * logical;
    }
}

/// Une caméra posée par-dessus la scène : la caméra du jeu rend en HDR
/// (pour le halo), les autres non ; elles n'ont donc pas la même texture,
/// et leur image, transparente hors de ce qu'elles dessinent, se mélange à
/// l'écran au lieu de l'écraser.
fn overlay_output() -> CameraOutputMode {
    CameraOutputMode::Write {
        blend_state: Some(BlendState::ALPHA_BLENDING),
        clear_color: ClearColorConfig::None,
    }
}

fn set_viewport(camera: &mut Camera, viewport: &Viewport) {
    if camera
        .viewport
        .as_ref()
        .map(|v| (v.physical_position, v.physical_size))
        != Some((viewport.physical_position, viewport.physical_size))
    {
        camera.viewport = Some(viewport.clone());
    }
}

fn step(
    keys: Res<ButtonInput<KeyCode>>,
    mut latch: ResMut<Latch>,
    mut sim: ResMut<Sim>,
    audio: Option<Res<sound::Audio>>,
) {
    let axis = Vec2::new(
        f32::from(keys.pressed(KeyCode::ArrowRight)) - f32::from(keys.pressed(KeyCode::ArrowLeft)),
        f32::from(keys.pressed(KeyCode::ArrowUp)) - f32::from(keys.pressed(KeyCode::ArrowDown)),
    );
    let input = Input {
        axis,
        fire: keys.any_pressed(FIRE_KEYS),
        focus: keys.any_pressed(FOCUS_KEYS),
        bomb: std::mem::take(&mut latch.bomb),
        start: std::mem::take(&mut latch.start),
        pause: std::mem::take(&mut latch.pause),
        menu: std::mem::take(&mut latch.menu).signum(),
        row: std::mem::take(&mut latch.row).signum(),
    };
    sim.0.step(&input);
    if let Some(audio) = audio {
        for &s in &sim.0.sounds {
            audio.send(sound::Order::Play(s));
        }
    }
}

/// Le ralentissement : la simulation décide de sa vitesse, la boucle
/// espace les images en conséquence. La musique, elle, ne ralentit pas.
fn pace(sim: Res<Sim>, mut fixed: ResMut<Time<Fixed>>) {
    let hz = 60.0 * f64::from(sim.0.speed);
    if (fixed.timestep().as_secs_f64() * hz - 1.0).abs() > 1e-3 {
        fixed.set_timestep_hz(hz);
    }
}

fn start_audio(mut commands: Commands) {
    match sound::start() {
        Some(audio) => commands.insert_resource(audio),
        None => warn!("ni pw-cat ni aplay : le jeu sera muet"),
    }
}

/// Le morceau en cours, et la musique coupée ou non (touche M).
#[derive(Resource, Default)]
struct MusicState {
    cue: Option<Cue>,
    volume: Option<f32>,
    muted: bool,
}

/// Choisit le morceau d'après l'état du jeu : un par niveau, un pour son
/// boss, un pour l'écran titre et un pour la fin de partie.
fn music(
    sim: Res<Sim>,
    mut latch: ResMut<Latch>,
    mut state: ResMut<MusicState>,
    audio: Option<Res<sound::Audio>>,
) {
    let Some(audio) = audio else {
        return;
    };
    let game = &sim.0;
    if std::mem::take(&mut latch.mute) {
        state.muted = !state.muted;
    }
    let seed = stage_seed(game.plan.number, game.run_seed);
    let cue = match game.mode {
        Mode::Title => Cue::Title,
        Mode::Over => Cue::Over,
        Mode::Playing | Mode::Continue { .. } => match &game.boss {
            Some(boss) => Cue::Boss {
                seed,
                big: boss.plan.big,
            },
            None => Cue::Stage(seed),
        },
    };
    if state.cue != Some(cue) {
        state.cue = Some(cue);
        audio.send(sound::Order::Cue(cue));
    }
    let volume = if state.muted {
        0.0
    } else if game.paused || matches!(game.mode, Mode::Continue { .. }) {
        0.3
    } else {
        1.0
    };
    if state.volume != Some(volume) {
        state.volume = Some(volume);
        audio.send(sound::Order::MusicVolume(volume));
    }
}

/// Les explosions secouent l'écran : la caméra tremble autour de sa place.
fn shake_camera(
    sim: Res<Sim>,
    mut camera: Single<&mut Transform, With<GameCamera>>,
    mut night: Single<&mut Transform, (With<night::NightCamera>, Without<GameCamera>)>,
) {
    let game = &sim.0;
    let t = game.frame as f32;
    let jitter = Vec2::new((t * 1.7).sin(), (t * 2.3).cos()) * game.shake;
    camera.translation.x = CAMERA_SHIFT + jitter.x;
    camera.translation.y = jitter.y;
    // Le voile tremble avec la scène, pour rester sur l'avion.
    night.translation.x = jitter.x;
    night.translation.y = jitter.y;
}

fn draw(sim: Res<Sim>, mut gizmos: Gizmos) {
    render::draw_scene(&mut gizmos, &sim.0);
}

/// « ‹ NORMAL › », avec les flèches seulement là où l'on peut aller.
fn choice(label: &str, left: bool, right: bool) -> String {
    let left = if left { "‹" } else { " " };
    let right = if right { "›" } else { " " };
    format!("{left}  {label}  {right}")
}

/// Les réglages de l'écran titre, la ligne choisie marquée.
fn settings(game: &Game) -> String {
    let d = game.difficulty;
    TitleRow::ALL
        .iter()
        .map(|&row| {
            let (title, value) = match row {
                TitleRow::Difficulty => (
                    "Difficulté",
                    choice(d.label(), d.shifted(-1) != d, d.shifted(1) != d),
                ),
                TitleRow::Levels => ("Niveaux", levels_choice(game.levels)),
                TitleRow::Firing => ("Tirs ennemis", firing_choice(game.firing)),
                TitleRow::Revenge => ("Tirs de vengeance", revenge_choice(game.revenge)),
                TitleRow::Craft => ("Avion", craft_choice(game.craft)),
            };
            let mark = if row == game.title_row { "▸ " } else { "  " };
            format!("{mark}{title}\n{value}")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn craft_choice(craft: Craft) -> String {
    let text = match craft {
        Craft::Classic => "CLASSIQUE : 3 bombes qui effacent tout",
        Craft::Mirror => "MIROIR : frôler charge une onde\n  qui renvoie les tirs",
    };
    choice(text, craft.shifted(-1) != craft, craft.shifted(1) != craft)
}

fn revenge_choice(revenge: Revenge) -> String {
    let text = match revenge {
        Revenge::Off => "NON",
        Revenge::Sometimes => "PARFOIS : les marqués ripostent",
        Revenge::Always => "TOUJOURS : chacun riposte",
    };
    choice(
        text,
        revenge.shifted(-1) != revenge,
        revenge.shifted(1) != revenge,
    )
}

fn firing_choice(firing: Firing) -> String {
    let text = match firing {
        Firing::Normal => "NORMAUX : couronnes et spirales",
        Firing::Mixed => "MÉLANGÉS : des snipers parmi eux",
        Firing::Sniper => "SNIPER : une cible, puis le rayon",
    };
    choice(
        text,
        firing.shifted(-1) != firing,
        firing.shifted(1) != firing,
    )
}

fn levels_choice(levels: Levels) -> String {
    match levels {
        Levels::Random => "ALÉATOIRES : chaque partie est neuve".into(),
        Levels::Fixed => "FIXES : toujours les mêmes".into(),
    }
}

/// La réserve de bombes : un nombre, ou la charge du miroir.
fn bomb_line(p: &averse::sim::player::Player) -> String {
    match p.craft {
        Craft::Classic => format!("BOMBES   {}", p.bombs),
        Craft::Mirror if p.charge >= 1.0 => "MIROIR   PRÊT !".into(),
        Craft::Mirror => format!("MIROIR   {:.0} %", (p.charge * 100.0).floor()),
    }
}

fn message_text(message: Message) -> String {
    match message {
        // Les nouveaux venus cherchent des bonus : étoiles, glaçons…
        Message::Stage(1) => "NIVEAU 1\n\nRien à ramasser :\névite les tirs et les ennemis".into(),
        Message::Stage(n) => format!("NIVEAU {n}"),
        Message::Warning => "ATTENTION\nUN BOSS APPROCHE".into(),
        Message::PhaseBonus(bonus) => format!("PHASE VAINCUE\n+{bonus}"),
        Message::PhaseFailed => "PHASE MANQUÉE".into(),
        Message::StageClear(n) => format!("NIVEAU {n} TERMINÉ"),
        Message::ExtraLife => "VIE SUPPLÉMENTAIRE !".into(),
    }
}

fn update_spell_text(sim: Res<Sim>, mut text: Single<&mut Text, With<SpellText>>) {
    let game = &sim.0;
    let shown = match (game.spell, game.spell_outcome) {
        _ if game.mode == Mode::Title || game.mode == Mode::Over => String::new(),
        (Some(spell), _) => {
            let left = game
                .boss
                .as_ref()
                .map_or(0.0, |b| b.phase_frames as f32 / 60.0);
            let mark = if spell.clean { "" } else { "  (prime perdue)" };
            format!("{}\n{left:.0} s{mark}", spell.card.name())
        }
        (None, Some((SpellOutcome::Captured { card, bonus }, _))) => {
            format!("{}\nCARTE CAPTURÉE !  +{bonus}", card.name())
        }
        (None, Some((SpellOutcome::Failed { card }, _))) => {
            format!("{}\ncarte manquée", card.name())
        }
        (None, None) => String::new(),
    };
    if text.0 != shown {
        text.0 = shown;
    }
}

fn update_text(
    sim: Res<Sim>,
    mut panel: Query<&mut Text, PanelOnly>,
    mut center: Query<&mut Text, (With<CenterText>, Without<PanelText>)>,
    mut veil: Single<&mut Visibility, With<Veil>>,
) {
    let game = &sim.0;
    let veiled = match game.mode {
        Mode::Continue { .. } => true,
        Mode::Playing => game.paused,
        Mode::Title | Mode::Over => false,
    };
    veil.set_if_neq(if veiled {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Ok(mut text) = panel.single_mut() {
        let p = &game.player;
        let mut s = format!(
            "AVERSE · {}\nniveaux {}\n\nDÉCOR : {}\n\nRECORD\n{}\nSCORE\n{}\nVIE EN PLUS À\n{}\n\nVIES     {}\n{}\nFRÔLÉS   {}\nCONTINUES {}\n\nNIVEAU {}\nSECTION {}/{}",
            game.difficulty.label(),
            game.levels.label().to_lowercase(),
            game.plan.terrain.biome.label(),
            game.hi_score.max(game.score),
            game.score,
            extend_at(game.extends()),
            p.lives,
            bomb_line(p),
            game.graze,
            game.continues,
            game.plan.number,
            game.section + 1,
            SECTIONS,
        );
        if let Some(boss) = game.boss.as_ref().filter(|b| !b.entering) {
            s.push_str(&format!(
                "\n\nBOSS\nphase {}/{}\n{:.0} s",
                boss.phase + 1,
                boss.plan.phases.len(),
                boss.phase_frames as f32 / 60.0
            ));
        }
        s.push_str(&format!("\n\n\nFlèches : bouger\nZ / W / Espace : tirer\nMaj : lent, montre le\n  point touchable et\n  verrouille les cibles\nX : bombe\nP : pause   M : musique\nF11 : plein écran{QUIT}"));
        text.0 = s;
    }
    if let Ok(mut text) = center.single_mut() {
        text.0 = match game.mode {
            Mode::Title => format!(
                "AVERSE\n\nDes vagues, des boss,\net des projectiles par centaines.\n\nSeul le point blanc de l'avion\nest touchable.\nRien à ramasser :\névite les tirs et les ennemis.\n\n{}\n\n↑ ↓ choisir, ← → changer\nZ, W ou Espace pour commencer",
                settings(game)
            ),
            Mode::Over => format!(
                "PARTIE TERMINÉE\n\nNiveau {}\nScore {}\nRecord {}\n\n{}\n\nZ, W ou Espace pour rejouer",
                game.plan.number,
                game.score,
                game.hi_score,
                settings(game)
            ),
            Mode::Continue { .. } => format!(
                "CONTINUER ?\n\n{}\n\nZ, W ou Espace : continuer\nX : plus vite\n\nLe score repart de zéro,\nle record est gardé.",
                game.countdown().unwrap_or(0)
            ),
            Mode::Playing if game.paused => "PAUSE".into(),
            Mode::Playing => game
                .message
                .map(|(m, _)| message_text(m))
                .unwrap_or_default(),
        };
    }
}
