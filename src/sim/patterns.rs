//! La bibliothèque de motifs BulletML du jeu, intégrée au binaire.

use std::sync::{Arc, LazyLock};

use crate::bulletml::Program;

/// Un motif de la bibliothèque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pattern {
    MoveDive,
    MoveSwoop,
    MoveHover,
    MoveZigzag,
    MoveLoop,
    MoveStrafe,
    MoveWeave,
    MoveOrbit,
    SmallAimed,
    SmallTrio,
    SmallHeavy,
    SmallTwin,
    MiddleRing,
    MiddleStream,
    LargeSpiral,
    BossFan,
    BossRose,
    BossRain,
    BossBurst,
    BossWhip,
    BossCross,
    BossCurtain,
    BossVortex,
    BossFold,
    BossSplit,
    BossNeedle,
    BossSnake,
    BossWings,
    BossLattice,
    BossLaserFan,
    BossLaserSweep,
    BossHelix,
    BossShotgun,
    BossPinwheel,
    BossRings,
    BossBubbles,
    BossWeb,
    BossFlame,
    BossFeathers,
    BossVenom,
    TurretBurst,
    TurretSpread,
    BoatBroadside,
    SpellTide,
    SpellClaws,
    SpellSilk,
    SpellLegs,
    SpellBlaze,
    SpellScales,
    SpellCranes,
    SpellStorm,
    SpellRose,
    SpellVortex,
    SpellCrescents,
    SpellMirror,
    SpellEclipse,
    SpellFireflies,
    SpellBats,
    SpellCascade,
    SpellFireworks,
    SpellBoomerangs,
    SpellTalons,
    SpellGaze,
    SpellCoils,
    SpellFangs,
    SpellSnowflakes,
    SpellClock,
    SpellMeteors,
    SniperSingle,
    SniperDouble,
    SniperFan,
    SniperBoss,
    BossCraneWings,
    BossFanGust,
    BossEcho,
    BossSphinxGaze,
    SpellFolds,
    SpellMigration,
    SpellAutumn,
    SpellBlades,
    SpellEcholocation,
    SpellCave,
    SpellRiddle,
    SpellSandstorm,
    BossStopgo,
    BossSpiralSplit,
    BossSquall,
    BossCounterRings,
    BossSalvo,
    BossTide,
    BossStarLines,
    BossHook,
    BossSine,
    BossFlower,
}

impl Pattern {
    pub const ALL: [Pattern; 94] = [
        Pattern::MoveDive,
        Pattern::MoveSwoop,
        Pattern::MoveHover,
        Pattern::MoveZigzag,
        Pattern::MoveLoop,
        Pattern::MoveStrafe,
        Pattern::MoveWeave,
        Pattern::MoveOrbit,
        Pattern::SmallAimed,
        Pattern::SmallTrio,
        Pattern::SmallHeavy,
        Pattern::SmallTwin,
        Pattern::MiddleRing,
        Pattern::MiddleStream,
        Pattern::LargeSpiral,
        Pattern::BossFan,
        Pattern::BossRose,
        Pattern::BossRain,
        Pattern::BossBurst,
        Pattern::BossWhip,
        Pattern::BossCross,
        Pattern::BossCurtain,
        Pattern::BossVortex,
        Pattern::BossFold,
        Pattern::BossSplit,
        Pattern::BossNeedle,
        Pattern::BossSnake,
        Pattern::BossWings,
        Pattern::BossLattice,
        Pattern::BossLaserFan,
        Pattern::BossLaserSweep,
        Pattern::BossHelix,
        Pattern::BossShotgun,
        Pattern::BossPinwheel,
        Pattern::BossRings,
        Pattern::BossBubbles,
        Pattern::BossWeb,
        Pattern::BossFlame,
        Pattern::BossFeathers,
        Pattern::BossVenom,
        Pattern::TurretBurst,
        Pattern::TurretSpread,
        Pattern::BoatBroadside,
        Pattern::SpellTide,
        Pattern::SpellClaws,
        Pattern::SpellSilk,
        Pattern::SpellLegs,
        Pattern::SpellBlaze,
        Pattern::SpellScales,
        Pattern::SpellCranes,
        Pattern::SpellStorm,
        Pattern::SpellRose,
        Pattern::SpellVortex,
        Pattern::SpellCrescents,
        Pattern::SpellMirror,
        Pattern::SpellEclipse,
        Pattern::SpellFireflies,
        Pattern::SpellBats,
        Pattern::SpellCascade,
        Pattern::SpellFireworks,
        Pattern::SpellBoomerangs,
        Pattern::SpellTalons,
        Pattern::SpellGaze,
        Pattern::SpellCoils,
        Pattern::SpellFangs,
        Pattern::SpellSnowflakes,
        Pattern::SpellClock,
        Pattern::SpellMeteors,
        Pattern::SniperSingle,
        Pattern::SniperDouble,
        Pattern::SniperFan,
        Pattern::SniperBoss,
        Pattern::BossCraneWings,
        Pattern::BossFanGust,
        Pattern::BossEcho,
        Pattern::BossSphinxGaze,
        Pattern::SpellFolds,
        Pattern::SpellMigration,
        Pattern::SpellAutumn,
        Pattern::SpellBlades,
        Pattern::SpellEcholocation,
        Pattern::SpellCave,
        Pattern::SpellRiddle,
        Pattern::SpellSandstorm,
        Pattern::BossStopgo,
        Pattern::BossSpiralSplit,
        Pattern::BossSquall,
        Pattern::BossCounterRings,
        Pattern::BossSalvo,
        Pattern::BossTide,
        Pattern::BossStarLines,
        Pattern::BossHook,
        Pattern::BossSine,
        Pattern::BossFlower,
    ];

    /// Les attaques que peut recevoir une tourelle de boss. Les attaques
    /// signatures des monstres (bulles, toile, souffle, plumes, venin) n'en
    /// font pas partie : elles leur sont réservées.
    pub const BOSS: [Pattern; 30] = [
        Pattern::BossFan,
        Pattern::BossRose,
        Pattern::BossRain,
        Pattern::BossBurst,
        Pattern::BossWhip,
        Pattern::BossCross,
        Pattern::BossCurtain,
        Pattern::BossVortex,
        Pattern::BossFold,
        Pattern::BossSplit,
        Pattern::BossNeedle,
        Pattern::BossSnake,
        Pattern::BossWings,
        Pattern::BossLattice,
        Pattern::BossLaserFan,
        Pattern::BossLaserSweep,
        Pattern::BossHelix,
        Pattern::BossShotgun,
        Pattern::BossPinwheel,
        Pattern::BossRings,
        Pattern::BossStopgo,
        Pattern::BossSpiralSplit,
        Pattern::BossSquall,
        Pattern::BossCounterRings,
        Pattern::BossSalvo,
        Pattern::BossTide,
        Pattern::BossStarLines,
        Pattern::BossHook,
        Pattern::BossSine,
        Pattern::BossFlower,
    ];

    /// Les attaques à lasers : une seule par phase de boss, sans quoi les
    /// rayons ne laissent plus aucun passage.
    pub fn fires_lasers(self) -> bool {
        matches!(
            self,
            Pattern::BossLaserFan
                | Pattern::BossLaserSweep
                | Pattern::BossWeb
                | Pattern::SpellStorm
                | Pattern::BossSphinxGaze
        )
    }

    /// Les trajectoires : elles déplacent sans tirer.
    pub fn is_movement(self) -> bool {
        matches!(
            self,
            Pattern::MoveDive
                | Pattern::MoveSwoop
                | Pattern::MoveHover
                | Pattern::MoveZigzag
                | Pattern::MoveLoop
                | Pattern::MoveStrafe
                | Pattern::MoveWeave
                | Pattern::MoveOrbit
        )
    }

    fn index(self) -> usize {
        Pattern::ALL
            .iter()
            .position(|&p| p == self)
            .expect("motif recensé")
    }

    fn source(self) -> &'static str {
        match self {
            Pattern::MoveDive => include_str!("../../patterns/move_dive.xml"),
            Pattern::MoveSwoop => include_str!("../../patterns/move_swoop.xml"),
            Pattern::MoveHover => include_str!("../../patterns/move_hover.xml"),
            Pattern::MoveZigzag => include_str!("../../patterns/move_zigzag.xml"),
            Pattern::MoveLoop => include_str!("../../patterns/move_loop.xml"),
            Pattern::MoveStrafe => include_str!("../../patterns/move_strafe.xml"),
            Pattern::MoveWeave => include_str!("../../patterns/move_weave.xml"),
            Pattern::MoveOrbit => include_str!("../../patterns/move_orbit.xml"),
            Pattern::SmallAimed => include_str!("../../patterns/small_aimed.xml"),
            Pattern::SmallTrio => include_str!("../../patterns/small_trio.xml"),
            Pattern::MiddleRing => include_str!("../../patterns/middle_ring.xml"),
            Pattern::MiddleStream => include_str!("../../patterns/middle_stream.xml"),
            Pattern::LargeSpiral => include_str!("../../patterns/large_spiral.xml"),
            Pattern::BossFan => include_str!("../../patterns/boss_fan.xml"),
            Pattern::BossRose => include_str!("../../patterns/boss_rose.xml"),
            Pattern::BossRain => include_str!("../../patterns/boss_rain.xml"),
            Pattern::BossBurst => include_str!("../../patterns/boss_burst.xml"),
            Pattern::BossWhip => include_str!("../../patterns/boss_whip.xml"),
            Pattern::BossCross => include_str!("../../patterns/boss_cross.xml"),
            Pattern::BossCurtain => include_str!("../../patterns/boss_curtain.xml"),
            Pattern::BossVortex => include_str!("../../patterns/boss_vortex.xml"),
            Pattern::BossFold => include_str!("../../patterns/boss_fold.xml"),
            Pattern::BossSplit => include_str!("../../patterns/boss_split.xml"),
            Pattern::BossNeedle => include_str!("../../patterns/boss_needle.xml"),
            Pattern::BossSnake => include_str!("../../patterns/boss_snake.xml"),
            Pattern::BossWings => include_str!("../../patterns/boss_wings.xml"),
            Pattern::BossLattice => include_str!("../../patterns/boss_lattice.xml"),
            Pattern::BossLaserFan => include_str!("../../patterns/boss_laser_fan.xml"),
            Pattern::BossLaserSweep => include_str!("../../patterns/boss_laser_sweep.xml"),
            Pattern::BossBubbles => include_str!("../../patterns/boss_bubbles.xml"),
            Pattern::BossWeb => include_str!("../../patterns/boss_web.xml"),
            Pattern::BossFlame => include_str!("../../patterns/boss_flame.xml"),
            Pattern::TurretBurst => include_str!("../../patterns/turret_burst.xml"),
            Pattern::TurretSpread => include_str!("../../patterns/turret_spread.xml"),
            Pattern::BoatBroadside => include_str!("../../patterns/boat_broadside.xml"),
            Pattern::SpellTide => include_str!("../../patterns/spell_tide.xml"),
            Pattern::SpellClaws => include_str!("../../patterns/spell_claws.xml"),
            Pattern::SpellSilk => include_str!("../../patterns/spell_silk.xml"),
            Pattern::SpellLegs => include_str!("../../patterns/spell_legs.xml"),
            Pattern::SpellBlaze => include_str!("../../patterns/spell_blaze.xml"),
            Pattern::SpellScales => include_str!("../../patterns/spell_scales.xml"),
            Pattern::SpellCranes => include_str!("../../patterns/spell_cranes.xml"),
            Pattern::SpellStorm => include_str!("../../patterns/spell_storm.xml"),
            Pattern::SpellRose => include_str!("../../patterns/spell_rose.xml"),
            Pattern::SpellVortex => include_str!("../../patterns/spell_vortex.xml"),
            Pattern::SpellCrescents => include_str!("../../patterns/spell_crescents.xml"),
            Pattern::SpellMirror => include_str!("../../patterns/spell_mirror.xml"),
            Pattern::SpellEclipse => include_str!("../../patterns/spell_eclipse.xml"),
            Pattern::SpellFireflies => include_str!("../../patterns/spell_fireflies.xml"),
            Pattern::SpellBats => include_str!("../../patterns/spell_bats.xml"),
            Pattern::SpellCascade => include_str!("../../patterns/spell_cascade.xml"),
            Pattern::SpellFireworks => include_str!("../../patterns/spell_fireworks.xml"),
            Pattern::SpellBoomerangs => include_str!("../../patterns/spell_boomerangs.xml"),
            Pattern::SmallHeavy => include_str!("../../patterns/small_heavy.xml"),
            Pattern::SmallTwin => include_str!("../../patterns/small_twin.xml"),
            Pattern::BossHelix => include_str!("../../patterns/boss_helix.xml"),
            Pattern::BossShotgun => include_str!("../../patterns/boss_shotgun.xml"),
            Pattern::BossPinwheel => include_str!("../../patterns/boss_pinwheel.xml"),
            Pattern::BossRings => include_str!("../../patterns/boss_rings.xml"),
            Pattern::BossFeathers => include_str!("../../patterns/boss_feathers.xml"),
            Pattern::BossVenom => include_str!("../../patterns/boss_venom.xml"),
            Pattern::SpellTalons => include_str!("../../patterns/spell_talons.xml"),
            Pattern::SpellGaze => include_str!("../../patterns/spell_gaze.xml"),
            Pattern::SpellCoils => include_str!("../../patterns/spell_coils.xml"),
            Pattern::SpellFangs => include_str!("../../patterns/spell_fangs.xml"),
            Pattern::SpellSnowflakes => include_str!("../../patterns/spell_snowflakes.xml"),
            Pattern::SpellClock => include_str!("../../patterns/spell_clock.xml"),
            Pattern::SpellMeteors => include_str!("../../patterns/spell_meteors.xml"),
            Pattern::SniperSingle => include_str!("../../patterns/sniper_single.xml"),
            Pattern::SniperDouble => include_str!("../../patterns/sniper_double.xml"),
            Pattern::SniperFan => include_str!("../../patterns/sniper_fan.xml"),
            Pattern::BossStopgo => include_str!("../../patterns/boss_stopgo.xml"),
            Pattern::BossSpiralSplit => include_str!("../../patterns/boss_spiral_split.xml"),
            Pattern::BossSquall => include_str!("../../patterns/boss_squall.xml"),
            Pattern::BossCounterRings => include_str!("../../patterns/boss_counter_rings.xml"),
            Pattern::BossSalvo => include_str!("../../patterns/boss_salvo.xml"),
            Pattern::BossTide => include_str!("../../patterns/boss_tide.xml"),
            Pattern::BossStarLines => include_str!("../../patterns/boss_star_lines.xml"),
            Pattern::BossHook => include_str!("../../patterns/boss_hook.xml"),
            Pattern::BossSine => include_str!("../../patterns/boss_sine.xml"),
            Pattern::BossFlower => include_str!("../../patterns/boss_flower.xml"),
            Pattern::SniperBoss => include_str!("../../patterns/sniper_boss.xml"),
            Pattern::BossCraneWings => include_str!("../../patterns/boss_crane_wings.xml"),
            Pattern::BossFanGust => include_str!("../../patterns/boss_fan_gust.xml"),
            Pattern::BossEcho => include_str!("../../patterns/boss_echo.xml"),
            Pattern::BossSphinxGaze => include_str!("../../patterns/boss_sphinx_gaze.xml"),
            Pattern::SpellFolds => include_str!("../../patterns/spell_folds.xml"),
            Pattern::SpellMigration => include_str!("../../patterns/spell_migration.xml"),
            Pattern::SpellAutumn => include_str!("../../patterns/spell_autumn.xml"),
            Pattern::SpellBlades => include_str!("../../patterns/spell_blades.xml"),
            Pattern::SpellEcholocation => include_str!("../../patterns/spell_echolocation.xml"),
            Pattern::SpellCave => include_str!("../../patterns/spell_cave.xml"),
            Pattern::SpellRiddle => include_str!("../../patterns/spell_riddle.xml"),
            Pattern::SpellSandstorm => include_str!("../../patterns/spell_sandstorm.xml"),
        }
    }

    /// Le programme compilé ; les motifs sont lus une seule fois.
    pub fn program(self) -> Arc<Program> {
        static LIBRARY: LazyLock<Vec<Arc<Program>>> = LazyLock::new(|| {
            Pattern::ALL
                .iter()
                .map(|p| {
                    let program = Program::parse(p.source())
                        .unwrap_or_else(|e| panic!("motif {p:?} invalide : {e}"));
                    Arc::new(program)
                })
                .collect()
        });
        Arc::clone(&LIBRARY[self.index()])
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::bulletml::{Ctx, Mover, Runner};

    fn simulate(p: Pattern, frames: usize) -> (Mover, usize) {
        let mut runner = Runner::new(p.program(), false);
        let mut mover = Mover::new(Vec2::new(0.0, 200.0), 180.0, 0.0);
        let mut out = Vec::new();
        let mut rand = || 0.5;
        for _ in 0..frames {
            let mut ctx = Ctx {
                target: Vec2::new(0.0, -200.0),
                rank: 0.5,
                rand: &mut rand,
            };
            runner.step(&mut mover, &mut ctx, &mut out);
            mover.pos += mover.velocity();
        }
        (mover, out.len())
    }

    #[test]
    fn spell_cards_choose_their_colors_and_children_inherit_them() {
        let mut runner = Runner::new(Pattern::SpellFireworks.program(), false);
        let mut mover = Mover::new(Vec2::ZERO, 180.0, 0.0);
        let mut out = Vec::new();
        let mut rand = || 0.3;
        let mut ctx = Ctx {
            target: Vec2::new(0.0, -200.0),
            rank: 0.5,
            rand: &mut rand,
        };
        runner.step(&mut mover, &mut ctx, &mut out);
        let rocket = out.first().expect("une fusée");
        assert!(rocket.tint.is_some(), "la fusée tire sa couleur au hasard");
        // Chaque carte colore ses projectiles.
        for p in Pattern::ALL
            .iter()
            .filter(|p| format!("{p:?}").starts_with("Spell"))
        {
            let (_, shots) = simulate_shots(*p, 200);
            assert!(shots.iter().all(|s| s.tint.is_some()), "{p:?}");
        }
    }

    fn simulate_shots(p: Pattern, frames: usize) -> (Mover, Vec<crate::bulletml::Shot>) {
        let mut runner = Runner::new(p.program(), false);
        let mut mover = Mover::new(Vec2::new(0.0, 200.0), 180.0, 0.0);
        let mut out = Vec::new();
        let mut rand = || 0.5;
        for _ in 0..frames {
            let mut ctx = Ctx {
                target: Vec2::new(0.0, -200.0),
                rank: 0.5,
                rand: &mut rand,
            };
            runner.step(&mut mover, &mut ctx, &mut out);
        }
        (mover, out)
    }

    #[test]
    fn every_pattern_parses() {
        for p in Pattern::ALL {
            let _ = p.program();
        }
    }

    #[test]
    fn fire_patterns_fire_and_move_patterns_move() {
        for p in Pattern::ALL {
            let (mover, shots) = simulate(p, 300);
            if p.is_movement() {
                assert_eq!(shots, 0, "{p:?} ne doit pas tirer");
                assert!(
                    mover.pos.distance(Vec2::new(0.0, 200.0)) > 50.0,
                    "{p:?} doit déplacer"
                );
            } else {
                assert!(shots > 0, "{p:?} doit tirer en 5 s");
                assert!(shots < 3000, "{p:?} tire beaucoup trop : {shots}");
            }
        }
    }
}
