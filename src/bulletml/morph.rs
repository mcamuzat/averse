//! Greffe de motifs : un nouveau programme naît d'un motif « receveur » dont
//! un renvoi (vers une action, un projectile ou un tir) est remplacé par un
//! sous-arbre pris dans un motif « donneur ».
//!
//! C'est l'idée de Bulletsmorph, de Kenta Cho : croiser des motifs BulletML
//! en échangeant des sous-arbres, comme en programmation génétique. Ce
//! module ne fait que l'opération ; juger si l'hybride est jouable revient à
//! l'appelant, qui le fait tourner.

use super::parse::{Action, Program, Ref, Step};

/// Ce vers quoi pointe un renvoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Action,
    Bullet,
    Fire,
}

/// Un emplacement de renvoi dans un programme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// Le pas `step` de l'action `action` (`repeat`, `action` ou `fire`).
    Step { action: usize, step: usize },
    /// La `i`-ième action d'un projectile.
    BulletAction { bullet: usize, i: usize },
    /// Le projectile d'un tir.
    FireBullet { fire: usize },
}

impl Slot {
    fn get(self, p: &Program) -> (Kind, &Ref) {
        match self {
            Slot::Step { action, step } => match &p.actions[action].steps[step] {
                Step::Repeat { action, .. } | Step::Action(action) => (Kind::Action, action),
                Step::Fire(fire) => (Kind::Fire, fire),
                _ => unreachable!("seuls les pas qui renvoient sont des emplacements"),
            },
            Slot::BulletAction { bullet, i } => (Kind::Action, &p.bullets[bullet].actions[i]),
            Slot::FireBullet { fire } => (Kind::Bullet, &p.fires[fire].bullet),
        }
    }

    fn get_mut(self, p: &mut Program) -> &mut Ref {
        match self {
            Slot::Step { action, step } => match &mut p.actions[action].steps[step] {
                Step::Repeat { action, .. } | Step::Action(action) => action,
                Step::Fire(fire) => fire,
                _ => unreachable!("seuls les pas qui renvoient sont des emplacements"),
            },
            Slot::BulletAction { bullet, i } => &mut p.bullets[bullet].actions[i],
            Slot::FireBullet { fire } => &mut p.fires[fire].bullet,
        }
    }
}

/// Tous les emplacements de renvoi d'un programme.
fn slots(p: &Program) -> Vec<Slot> {
    let mut out = Vec::new();
    for (action, a) in p.actions.iter().enumerate() {
        for (step, s) in a.steps.iter().enumerate() {
            if matches!(s, Step::Repeat { .. } | Step::Action(_) | Step::Fire(_)) {
                out.push(Slot::Step { action, step });
            }
        }
    }
    for (bullet, b) in p.bullets.iter().enumerate() {
        out.extend((0..b.actions.len()).map(|i| Slot::BulletAction { bullet, i }));
    }
    out.extend((0..p.fires.len()).map(|fire| Slot::FireBullet { fire }));
    out
}

/// Décale les identifiants d'un renvoi venu du donneur.
fn shift(r: &mut Ref, kind: Kind, base: [usize; 3]) {
    r.id += match kind {
        Kind::Action => base[0],
        Kind::Bullet => base[1],
        Kind::Fire => base[2],
    };
}

/// Greffe sur `recipient` un sous-arbre de `donor`, de la sorte `kind` :
/// un emplacement du receveur et un renvoi du donneur sont tirés au hasard,
/// et le premier pointe désormais vers la copie du second, avec ses
/// paramètres. Rien si l'un des deux n'a aucun renvoi de cette sorte.
///
/// Les paramètres (`$1`…) d'un sous-arbre greffé prennent les valeurs du
/// contexte du receveur : c'est ce qui rend l'hybride surprenant, et
/// parfois injouable.
pub fn graft(
    recipient: &Program,
    donor: &Program,
    kind: Kind,
    rand: &mut dyn FnMut() -> f32,
) -> Option<Program> {
    let mut pick = |n: usize| ((rand() * n as f32) as usize).min(n.saturating_sub(1));
    let targets: Vec<Slot> = slots(recipient)
        .into_iter()
        .filter(|s| s.get(recipient).0 == kind)
        .collect();
    let sources: Vec<Ref> = slots(donor)
        .into_iter()
        .filter_map(|s| {
            let (k, r) = s.get(donor);
            (k == kind).then(|| r.clone())
        })
        .collect();
    if targets.is_empty() || sources.is_empty() {
        return None;
    }
    let target = targets[pick(targets.len())];
    let mut source = sources[pick(sources.len())].clone();

    let mut child = recipient.clone();
    let base = append(&mut child, donor);
    shift(&mut source, kind, base);
    *target.get_mut(&mut child) = source;
    Some(child)
}

/// Recopie le donneur entier à la suite du programme, ses identifiants
/// décalés ; ce que l'hybride n'utilise pas ne sert simplement jamais.
/// Renvoie le décalage des actions, des projectiles et des tirs.
fn append(child: &mut Program, donor: &Program) -> [usize; 3] {
    let base = [child.actions.len(), child.bullets.len(), child.fires.len()];
    let mut copy = donor.clone();
    for slot in slots(donor) {
        let (k, _) = slot.get(donor);
        shift(slot.get_mut(&mut copy), k, base);
    }
    child.actions.extend(copy.actions);
    child.bullets.extend(copy.bullets);
    child.fires.extend(copy.fires);
    base
}

/// Croisement en un point, pour les programmes linéaires comme les
/// trajectoires : l'action d'entrée de l'enfant est le début de celle de
/// `head`, coupée au hasard, suivie de la fin de celle de `tail`, prise à
/// partir d'un pas tiré au hasard. Rien si l'une des deux est vide.
pub fn splice(head: &Program, tail: &Program, rand: &mut dyn FnMut() -> f32) -> Option<Program> {
    let mut pick = |n: usize| ((rand() * n as f32) as usize).min(n.saturating_sub(1));
    let (&a, &b) = (head.tops.first()?, tail.tops.first()?);
    let (sa, sb) = (&head.actions[a].steps, &tail.actions[b].steps);
    if sa.is_empty() || sb.is_empty() {
        return None;
    }
    // Au moins un pas de chacun.
    let cut_a = 1 + pick(sa.len());
    let cut_b = pick(sb.len());
    let mut child = head.clone();
    let base = append(&mut child, tail);
    let mut steps: Vec<Step> = sa[..cut_a.min(sa.len())].to_vec();
    steps.extend(sb[cut_b..].iter().cloned().map(|mut step| {
        match &mut step {
            Step::Repeat { action, .. } | Step::Action(action) => {
                shift(action, Kind::Action, base);
            }
            Step::Fire(fire) => shift(fire, Kind::Fire, base),
            _ => {}
        }
        step
    }));
    child.actions.push(Action { steps });
    child.tops = vec![child.actions.len() - 1];
    Some(child)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECIPIENT: &str = r#"<bulletml>
        <action label="top">
          <repeat><times>99</times><action>
            <fire><direction type="absolute">180</direction><bullet/></fire>
            <wait>10</wait>
          </action></repeat>
        </action>
    </bulletml>"#;

    const DONOR: &str = r#"<bulletml>
        <action label="top">
          <fire><bulletRef label="split"><param>3</param></bulletRef></fire>
        </action>
        <bullet label="split" shape="star">
          <action><wait>20</wait>
            <repeat><times>$1</times><action><fire><bullet shape="pellet"/></fire></action></repeat>
            <vanish/>
          </action>
        </bullet>
    </bulletml>"#;

    fn programs() -> (Program, Program) {
        (
            Program::parse(RECIPIENT).unwrap(),
            Program::parse(DONOR).unwrap(),
        )
    }

    #[test]
    fn a_bullet_graft_gives_the_recipients_volleys_the_donors_bullets() {
        let (a, b) = programs();
        let mut rand = || 0.0;
        let child = graft(&a, &b, Kind::Bullet, &mut rand).expect("une greffe");
        // Le tir du receveur lance désormais l'étoile du donneur, avec son
        // paramètre.
        let fire = &child.fires[0];
        let bullet = &child.bullets[fire.bullet.id];
        assert_eq!(bullet.shape, crate::bulletml::Shape::Star);
        assert!(fire.bullet.params.is_some());
        // Tous les renvois pointent dans le programme.
        for slot in slots(&child) {
            let (kind, r) = slot.get(&child);
            let len = match kind {
                Kind::Action => child.actions.len(),
                Kind::Bullet => child.bullets.len(),
                Kind::Fire => child.fires.len(),
            };
            assert!(r.id < len);
        }
    }

    #[test]
    fn a_splice_runs_the_head_then_the_tail() {
        let a = Program::parse(
            r#"<bulletml><action label="top">
                <changeSpeed><speed>2</speed><term>1</term></changeSpeed>
                <wait>30</wait>
            </action></bulletml>"#,
        )
        .unwrap();
        let (_, b) = programs();
        // Tout le début de a, puis b depuis son premier pas.
        let mut draws = [0.99, 0.0].into_iter();
        let mut rand = || draws.next().unwrap_or(0.0);
        let child = splice(&a, &b, &mut rand).expect("un enfant");
        let top = &child.actions[child.tops[0]].steps;
        assert_eq!(top.len(), 3);
        let Step::Fire(fire) = &top[2] else {
            panic!("le tir du donneur en dernier : {top:?}");
        };
        // Le tir greffé pointe dans le programme, vers l'étoile du donneur.
        let bullet = &child.fires[fire.id].bullet;
        assert_eq!(child.bullets[bullet.id].shape, crate::bulletml::Shape::Star);
    }

    #[test]
    fn nothing_to_graft_without_a_slot_of_that_kind() {
        let (a, b) = programs();
        let mut rand = || 0.5;
        // Le receveur n'a aucun projectile qui agit : pas d'action de
        // projectile à remplacer, mais des pas d'action, si.
        assert!(graft(&a, &b, Kind::Action, &mut rand).is_some());
        let empty =
            Program::parse(r#"<bulletml><action label="top"><wait>1</wait></action></bulletml>"#)
                .unwrap();
        assert!(graft(&empty, &b, Kind::Fire, &mut rand).is_none());
    }
}
