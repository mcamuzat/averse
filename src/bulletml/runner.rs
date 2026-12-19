//! Exécution d'un [`Program`] BulletML, image par image (60 par seconde).
//!
//! Un [`Runner`] pilote un [`Mover`] : un tireur ou un projectile. Il en
//! change la vitesse et la direction, et émet des [`Shot`] qui peuvent porter
//! leur propre runner. Les unités sont celles de BulletML : degrés (0 vers le
//! haut, sens horaire) et unités de vitesse par image ; la mise à l'échelle en
//! pixels revient au jeu.

use std::sync::Arc;

use glam::Vec2;

use super::expr::{Env, Expr};
use super::parse::{
    DirKind, DirSpec, Program, Ref, Shape, SpeedKind, SpeedSpec, Step, Tint, TintSpec,
};

/// Garde-fou contre une boucle sans `<wait>` qui bloquerait l'image.
const MAX_STEPS_PER_FRAME: usize = 10_000;

/// L'état physique piloté par un runner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    pub pos: Vec2,
    /// Degrés, 0 vers le haut, sens horaire.
    pub direction: f32,
    pub speed: f32,
    /// Vitesse additionnelle de `<accel>`, en repère écran (y vers le haut).
    pub accel: Vec2,
    pub vanished: bool,
}

impl Mover {
    pub fn new(pos: Vec2, direction: f32, speed: f32) -> Self {
        Self {
            pos,
            direction,
            speed,
            accel: Vec2::ZERO,
            vanished: false,
        }
    }

    /// Vitesse résultante, en unités par image.
    pub fn velocity(&self) -> Vec2 {
        direction_vec(self.direction) * self.speed + self.accel
    }
}

/// Vecteur unitaire d'une direction BulletML (0 = haut, sens horaire).
pub fn direction_vec(degrees: f32) -> Vec2 {
    let r = degrees.to_radians();
    Vec2::new(r.sin(), r.cos())
}

/// Direction BulletML qui va de `from` vers `to`.
pub fn aim_angle(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    d.x.atan2(d.y).to_degrees()
}

fn wrap180(a: f32) -> f32 {
    let a = (a + 180.0).rem_euclid(360.0) - 180.0;
    if a == -180.0 { 180.0 } else { a }
}

/// Le contexte d'une image : la cible visée, la difficulté, l'aléa.
pub struct Ctx<'a> {
    pub target: Vec2,
    /// Difficulté, dans [0, 1].
    pub rank: f32,
    pub rand: &'a mut dyn FnMut() -> f32,
}

/// Un projectile émis pendant l'image.
#[derive(Debug, Clone)]
pub struct Shot {
    pub mover: Mover,
    /// Présent si le projectile a ses propres actions.
    pub runner: Option<Runner>,
    pub shape: Shape,
    /// La couleur choisie par le motif, s'il en choisit une.
    pub tint: Option<Tint>,
    /// Décalage de la teinte du tireur, de 0 à 1 : chaque tourelle d'un
    /// boss a sa nuance.
    pub hue_shift: f32,
}

#[derive(Debug, Clone)]
struct Frame {
    action: usize,
    pc: usize,
    params: Arc<[f32]>,
    loops_left: u32,
}

/// Une suite d'actions ; un runner en exécute plusieurs en parallèle.
#[derive(Debug, Clone)]
struct Thread {
    frames: Vec<Frame>,
    wait: u32,
}

/// Variation progressive : `per_frame` ajouté pendant `frames` images.
#[derive(Debug, Clone, Copy)]
struct Change<T> {
    per_frame: T,
    frames: u32,
}

#[derive(Debug, Clone)]
pub struct Runner {
    program: Arc<Program>,
    threads: Vec<Thread>,
    speed_change: Option<Change<f32>>,
    direction_change: Option<Change<f32>>,
    accel_change: Option<Change<Vec2>>,
    last_fire: Option<(f32, f32)>,
    /// Tourelle miroir : directions et accélération horizontale inversées.
    mirror: bool,
    /// Orientation, en degrés dans le sens horaire : les directions
    /// absolues et les accélérations tournent d'autant. Un motif écrit
    /// pour entrer par le haut entre ainsi par un côté ou par le bas.
    turn: f32,
}

impl Runner {
    /// Exécute les actions `top` d'un programme.
    pub fn new(program: Arc<Program>, mirror: bool) -> Self {
        Self::turned(program, mirror, 0.0)
    }

    /// Un runner orienté : « vers le bas » devient la direction
    /// `180 + turn`. Le miroir s'applique avant la rotation.
    pub fn turned(program: Arc<Program>, mirror: bool, turn: f32) -> Self {
        let threads = program
            .tops
            .iter()
            .map(|&action| Thread {
                frames: vec![Frame {
                    action,
                    pc: 0,
                    params: Arc::from([]),
                    loops_left: 0,
                }],
                wait: 0,
            })
            .collect();
        Self::with_threads(program, threads, mirror, turn)
    }

    fn with_threads(program: Arc<Program>, threads: Vec<Thread>, mirror: bool, turn: f32) -> Self {
        Self {
            program,
            threads,
            speed_change: None,
            direction_change: None,
            accel_change: None,
            last_fire: None,
            mirror,
            turn,
        }
    }

    /// Plus rien à exécuter ni à faire varier.
    pub fn is_finished(&self) -> bool {
        self.threads.is_empty()
            && self.speed_change.is_none()
            && self.direction_change.is_none()
            && self.accel_change.is_none()
    }

    fn signed(&self, v: f32) -> f32 {
        if self.mirror { -v } else { v }
    }

    /// Avance d'une image. Le déplacement lui-même revient à l'appelant
    /// (`mover.velocity()`), qui choisit l'échelle.
    pub fn step(&mut self, mover: &mut Mover, ctx: &mut Ctx<'_>, out: &mut Vec<Shot>) {
        self.apply_changes(mover);
        let mut threads = std::mem::take(&mut self.threads);
        for thread in &mut threads {
            self.run_thread(thread, mover, ctx, out);
            if mover.vanished {
                break;
            }
        }
        threads.retain(|t| !t.frames.is_empty());
        self.threads = threads;
    }

    fn apply_changes(&mut self, mover: &mut Mover) {
        if let Some(c) = &mut self.speed_change {
            mover.speed += c.per_frame;
            c.frames -= 1;
            if c.frames == 0 {
                self.speed_change = None;
            }
        }
        if let Some(c) = &mut self.direction_change {
            mover.direction += c.per_frame;
            c.frames -= 1;
            if c.frames == 0 {
                self.direction_change = None;
            }
        }
        if let Some(c) = &mut self.accel_change {
            mover.accel += c.per_frame;
            c.frames -= 1;
            if c.frames == 0 {
                self.accel_change = None;
            }
        }
    }

    fn run_thread(
        &mut self,
        thread: &mut Thread,
        mover: &mut Mover,
        ctx: &mut Ctx<'_>,
        out: &mut Vec<Shot>,
    ) {
        if thread.wait > 0 {
            thread.wait -= 1;
            return;
        }
        let program = Arc::clone(&self.program);
        for _ in 0..MAX_STEPS_PER_FRAME {
            let Some(frame) = thread.frames.last_mut() else {
                return;
            };
            let steps = &program.actions[frame.action].steps;
            if frame.pc >= steps.len() {
                if frame.loops_left > 0 {
                    frame.loops_left -= 1;
                    frame.pc = 0;
                } else {
                    thread.frames.pop();
                }
                continue;
            }
            let step = &steps[frame.pc];
            frame.pc += 1;
            let params = Arc::clone(&frame.params);
            let mut env = Env {
                params: &params,
                rank: ctx.rank,
                rand: &mut *ctx.rand,
            };
            match step {
                Step::Repeat { times, action } => {
                    let n = times.eval(&mut env).floor();
                    if n >= 1.0 {
                        let params = resolve(action, &params, &mut env);
                        thread.frames.push(Frame {
                            action: action.id,
                            pc: 0,
                            params,
                            loops_left: n as u32 - 1,
                        });
                    }
                }
                Step::Action(action) => {
                    let params = resolve(action, &params, &mut env);
                    thread.frames.push(Frame {
                        action: action.id,
                        pc: 0,
                        params,
                        loops_left: 0,
                    });
                }
                Step::Fire(fire) => self.fire(fire, &params, mover, ctx, out),
                Step::ChangeSpeed { speed, term } => {
                    let frames = frames_of(term, &mut env);
                    let v = speed.value.eval(&mut env);
                    let per_frame = match speed.kind {
                        SpeedKind::Absolute => (v - mover.speed) / frames as f32,
                        SpeedKind::Relative => v / frames as f32,
                        SpeedKind::Sequence => v,
                    };
                    self.speed_change = Some(Change { per_frame, frames });
                }
                Step::ChangeDirection { direction, term } => {
                    let frames = frames_of(term, &mut env);
                    let v = direction.value.eval(&mut env);
                    let per_frame = match direction.kind {
                        DirKind::Sequence => self.signed(v),
                        kind => {
                            let target = self.resolve_direction(kind, v, mover, ctx.target);
                            wrap180(target - mover.direction) / frames as f32
                        }
                    };
                    self.direction_change = Some(Change { per_frame, frames });
                }
                Step::Accel {
                    horizontal,
                    vertical,
                    term,
                } => {
                    let frames = frames_of(term, &mut env);
                    // BulletML compte la verticale vers le bas de l'écran.
                    let h = horizontal
                        .as_ref()
                        .map(|s| (s.kind, self.signed(s.value.eval(&mut env))));
                    let v = vertical.as_ref().map(|s| (s.kind, -s.value.eval(&mut env)));
                    let axis = |spec: Option<(SpeedKind, f32)>, current: f32| match spec {
                        None => 0.0,
                        Some((SpeedKind::Absolute, v)) => (v - current) / frames as f32,
                        Some((SpeedKind::Relative, v)) => v / frames as f32,
                        Some((SpeedKind::Sequence, v)) => v,
                    };
                    let per_frame = Vec2::new(axis(h, mover.accel.x), axis(v, mover.accel.y));
                    // Tournée dans le sens horaire, comme les directions.
                    let per_frame = Vec2::from_angle(-self.turn.to_radians()).rotate(per_frame);
                    self.accel_change = Some(Change { per_frame, frames });
                }
                Step::Wait(e) => {
                    let n = e.eval(&mut env).max(0.0) as u32;
                    if n > 0 {
                        thread.wait = n - 1;
                        return;
                    }
                }
                Step::Vanish => {
                    mover.vanished = true;
                    thread.frames.clear();
                    return;
                }
            }
        }
    }

    fn resolve_direction(&self, kind: DirKind, v: f32, mover: &Mover, target: Vec2) -> f32 {
        match kind {
            DirKind::Aim => aim_angle(mover.pos, target) + v,
            DirKind::Absolute => self.turn + self.signed(v),
            DirKind::Relative => mover.direction + self.signed(v),
            DirKind::Sequence => {
                let previous = self
                    .last_fire
                    .map_or_else(|| aim_angle(mover.pos, target), |(d, _)| d);
                previous + self.signed(v)
            }
        }
    }

    fn fire(
        &mut self,
        fire: &Ref,
        params: &Arc<[f32]>,
        mover: &Mover,
        ctx: &mut Ctx<'_>,
        out: &mut Vec<Shot>,
    ) {
        let program = Arc::clone(&self.program);
        let mut env = Env {
            params,
            rank: ctx.rank,
            rand: &mut *ctx.rand,
        };
        let fire_params = resolve(fire, params, &mut env);
        let def = &program.fires[fire.id];
        let mut env = Env {
            params: &fire_params,
            rank: ctx.rank,
            rand: &mut *ctx.rand,
        };
        let bullet_params = resolve(&def.bullet, &fire_params, &mut env);
        let bullet = &program.bullets[def.bullet.id];

        // La direction et la vitesse du <fire> priment sur celles du <bullet>,
        // chacune évaluée dans son propre jeu de paramètres.
        let direction = match (&def.direction, &bullet.direction) {
            (Some(d), _) => self.eval_direction(d, &fire_params, mover, ctx),
            (None, Some(d)) => self.eval_direction(d, &bullet_params, mover, ctx),
            (None, None) => aim_angle(mover.pos, ctx.target),
        };
        let speed = match (&def.speed, &bullet.speed) {
            (Some(s), _) => self.eval_speed(s, &fire_params, mover, ctx),
            (None, Some(s)) => self.eval_speed(s, &bullet_params, mover, ctx),
            (None, None) => 1.0,
        };
        self.last_fire = Some((direction, speed));

        let runner = (!bullet.actions.is_empty()).then(|| {
            let threads = bullet
                .actions
                .iter()
                .map(|action| {
                    let mut env = Env {
                        params: &bullet_params,
                        rank: ctx.rank,
                        rand: &mut *ctx.rand,
                    };
                    let params = resolve(action, &bullet_params, &mut env);
                    Thread {
                        frames: vec![Frame {
                            action: action.id,
                            pc: 0,
                            params,
                            loops_left: 0,
                        }],
                        wait: 0,
                    }
                })
                .collect();
            Runner::with_threads(Arc::clone(&program), threads, self.mirror, self.turn)
        });
        out.push(Shot {
            mover: Mover::new(mover.pos, direction, speed),
            runner,
            shape: bullet.shape,
            tint: bullet.tint.map(|spec| match spec {
                TintSpec::Fixed(tint) => tint,
                TintSpec::Random => {
                    let k = ((ctx.rand)() * Tint::VIVID.len() as f32) as usize;
                    Tint::VIVID[k.min(Tint::VIVID.len() - 1)]
                }
            }),
            hue_shift: 0.0,
        });
    }

    fn eval_direction(
        &self,
        spec: &DirSpec,
        params: &[f32],
        mover: &Mover,
        ctx: &mut Ctx<'_>,
    ) -> f32 {
        let mut env = Env {
            params,
            rank: ctx.rank,
            rand: &mut *ctx.rand,
        };
        let v = spec.value.eval(&mut env);
        self.resolve_direction(spec.kind, v, mover, ctx.target)
    }

    fn eval_speed(
        &self,
        spec: &SpeedSpec,
        params: &[f32],
        mover: &Mover,
        ctx: &mut Ctx<'_>,
    ) -> f32 {
        let mut env = Env {
            params,
            rank: ctx.rank,
            rand: &mut *ctx.rand,
        };
        let v = spec.value.eval(&mut env);
        match spec.kind {
            SpeedKind::Absolute => v,
            SpeedKind::Relative => mover.speed + v,
            SpeedKind::Sequence => self.last_fire.map_or(1.0, |(_, s)| s) + v,
        }
    }
}

/// Paramètres d'un renvoi : ceux du contexte pour une définition en ligne,
/// sinon les `<param>` évalués dans le contexte.
fn resolve(r: &Ref, current: &Arc<[f32]>, env: &mut Env<'_>) -> Arc<[f32]> {
    match &r.params {
        None => Arc::clone(current),
        Some(exprs) => exprs.iter().map(|e| e.eval(env)).collect(),
    }
}

/// Une durée en images, au moins 1.
fn frames_of(term: &Expr, env: &mut Env<'_>) -> u32 {
    (term.eval(env).max(1.0)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(body: &str) -> Arc<Program> {
        Arc::new(Program::parse(&format!("<bulletml>{body}</bulletml>")).unwrap())
    }

    /// Fait tourner un tireur immobile `frames` images, vise (0, -100).
    fn run(p: &Arc<Program>, frames: usize, mirror: bool) -> (Mover, Vec<Shot>) {
        let mut runner = Runner::new(Arc::clone(p), mirror);
        let mut mover = Mover::new(Vec2::ZERO, 180.0, 0.0);
        let mut out = Vec::new();
        let mut rand = || 0.25;
        for _ in 0..frames {
            let mut ctx = Ctx {
                target: Vec2::new(0.0, -100.0),
                rank: 0.5,
                rand: &mut rand,
            };
            runner.step(&mut mover, &mut ctx, &mut out);
        }
        (mover, out)
    }

    #[test]
    fn angles_follow_the_bulletml_convention() {
        assert!(direction_vec(0.0).abs_diff_eq(Vec2::Y, 1e-6));
        assert!(direction_vec(90.0).abs_diff_eq(Vec2::X, 1e-6));
        assert!(direction_vec(180.0).abs_diff_eq(Vec2::NEG_Y, 1e-6));
        assert!((aim_angle(Vec2::ZERO, Vec2::new(-5.0, 0.0)) - -90.0).abs() < 1e-4);
    }

    #[test]
    fn repeat_and_wait_pace_the_shots() {
        let p = program(
            "<action label='top'><repeat><times>4</times><action>
               <fire><bullet/></fire><wait>10</wait>
             </action></repeat></action>",
        );
        assert_eq!(run(&p, 1, false).1.len(), 1);
        assert_eq!(run(&p, 10, false).1.len(), 1);
        assert_eq!(run(&p, 11, false).1.len(), 2);
        assert_eq!(run(&p, 100, false).1.len(), 4);
    }

    #[test]
    fn default_fire_aims_at_the_target_at_speed_one() {
        let p = program("<action label='top'><fire><bullet/></fire></action>");
        let shot = &run(&p, 1, false).1[0];
        assert!((shot.mover.direction - 180.0).abs() < 1e-4);
        assert_eq!(shot.mover.speed, 1.0);
    }

    #[test]
    fn sequence_directions_build_a_fan() {
        let p = program(
            "<action label='top'>
               <fire><direction type='absolute'>90</direction><bullet/></fire>
               <repeat><times>3</times><action>
                 <fire><direction type='sequence'>10</direction><bullet/></fire>
               </action></repeat>
             </action>",
        );
        let dirs: Vec<f32> = run(&p, 1, false)
            .1
            .iter()
            .map(|s| s.mover.direction)
            .collect();
        assert_eq!(dirs, vec![90.0, 100.0, 110.0, 120.0]);
    }

    #[test]
    fn a_turned_runner_rotates_absolute_directions_only() {
        let p = Arc::new(
            Program::parse(
                r#"<bulletml><action label="top">
                    <fire><direction type="absolute">180</direction><bullet/></fire>
                    <fire><direction type="aim">0</direction><bullet/></fire>
                </action></bulletml>"#,
            )
            .unwrap(),
        );
        let mut runner = Runner::turned(Arc::clone(&p), false, -90.0);
        let mut mover = Mover::new(Vec2::ZERO, 180.0, 0.0);
        let mut out = Vec::new();
        let mut rand = || 0.5;
        let mut ctx = Ctx {
            target: Vec2::new(0.0, -100.0),
            rank: 0.5,
            rand: &mut rand,
        };
        runner.step(&mut mover, &mut ctx, &mut out);
        // « Vers le bas », tourné d'un quart de tour : vers la droite.
        assert!((out[0].mover.direction - 90.0).abs() < 1e-3);
        // La visée ne tourne pas.
        assert!((out[1].mover.direction.rem_euclid(360.0) - 180.0).abs() < 1e-3);
        // En miroir, le même motif part vers la gauche.
        let mut runner = Runner::turned(p, true, 90.0);
        out.clear();
        runner.step(&mut mover, &mut ctx, &mut out);
        assert!((out[0].mover.direction.rem_euclid(360.0) - 270.0).abs() < 1e-3);
    }

    #[test]
    fn mirroring_flips_absolute_and_sequence_but_not_aim() {
        let p = program(
            "<action label='top'>
               <fire><direction type='absolute'>90</direction><bullet/></fire>
               <fire><direction type='sequence'>10</direction><bullet/></fire>
               <fire><direction type='aim'>0</direction><bullet/></fire>
             </action>",
        );
        let dirs: Vec<f32> = run(&p, 1, true)
            .1
            .iter()
            .map(|s| s.mover.direction)
            .collect();
        assert_eq!(dirs[0], -90.0);
        assert_eq!(dirs[1], -100.0);
        assert!((dirs[2] - 180.0).abs() < 1e-4);
    }

    #[test]
    fn params_flow_through_refs_and_rank_scales() {
        let p = program(
            "<action label='top'><actionRef label='shoot'><param>2+$rank*2</param></actionRef></action>
             <action label='shoot'><fire><bulletRef label='b'><param>$1*2</param></bulletRef></fire></action>
             <bullet label='b'><speed>$1</speed></bullet>",
        );
        // rank 0,5 : $1 = 3 dans « shoot », puis 6 dans la balle.
        assert_eq!(run(&p, 1, false).1[0].mover.speed, 6.0);
    }

    #[test]
    fn change_speed_and_direction_spread_over_their_term() {
        let p = program(
            "<action label='top'>
               <changeSpeed><speed>4</speed><term>4</term></changeSpeed>
               <changeDirection><direction type='absolute'>90</direction><term>9</term></changeDirection>
               <wait>100</wait>
             </action>",
        );
        let (m, _) = run(&p, 3, false);
        assert!((m.speed - 2.0).abs() < 1e-4, "à mi-parcours : {}", m.speed);
        let (m, _) = run(&p, 20, false);
        assert!((m.speed - 4.0).abs() < 1e-4);
        // De 180° à 90° par le plus court chemin.
        assert!(
            (m.direction - 90.0).abs() < 1e-3,
            "direction finale : {}",
            m.direction
        );
    }

    #[test]
    fn bullets_run_their_own_actions_and_can_vanish() {
        let p = program(
            "<action label='top'><fire><bulletRef label='b'/></fire></action>
             <bullet label='b'><action><wait>3</wait><vanish/></action></bullet>",
        );
        let shots = run(&p, 1, false).1;
        let mut runner = shots[0].runner.clone().expect("la balle a des actions");
        let mut mover = shots[0].mover;
        let mut rand = || 0.0;
        let mut out = Vec::new();
        for frame in 0..5 {
            let mut ctx = Ctx {
                target: Vec2::ZERO,
                rank: 0.0,
                rand: &mut rand,
            };
            runner.step(&mut mover, &mut ctx, &mut out);
            assert_eq!(mover.vanished, frame >= 3, "image {frame}");
        }
    }

    #[test]
    fn accel_is_in_screen_space() {
        let p = program(
            "<action label='top'><accel><horizontal>2</horizontal><vertical>1</vertical><term>1</term></accel><wait>5</wait></action>",
        );
        let (m, _) = run(&p, 2, false);
        assert!(
            m.accel.abs_diff_eq(Vec2::new(2.0, -1.0), 1e-5),
            "{:?}",
            m.accel
        );
        let (m, _) = run(&p, 2, true);
        assert!(m.accel.abs_diff_eq(Vec2::new(-2.0, -1.0), 1e-5));
    }

    #[test]
    fn a_loop_without_wait_cannot_hang() {
        let p = program(
            "<action label='top'><repeat><times>999999</times><action><fire><bullet/></fire></action></repeat></action>",
        );
        let shots = run(&p, 1, false).1;
        assert!(shots.len() <= MAX_STEPS_PER_FRAME);
    }
}
