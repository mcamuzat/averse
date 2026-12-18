//! Lecture d'un document BulletML (XML) en un [`Program`] typé.
//!
//! Les éléments étiquetés (`<action label=…>`, `<bullet label=…>`,
//! `<fire label=…>`) sont d'abord recensés pour que les références
//! (`actionRef`, `bulletRef`, `fireRef`) puissent pointer vers l'avant.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use super::expr::Expr;

/// Comment interpréter une direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirKind {
    /// Relative à la direction qui vise le joueur (par défaut).
    Aim,
    /// En degrés, 0 vers le haut de l'écran, sens horaire.
    Absolute,
    /// Relative à la direction du tireur.
    Relative,
    /// Relative au tir précédent ; pour `changeDirection`, variation par image.
    Sequence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedKind {
    Absolute,
    Relative,
    Sequence,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirSpec {
    pub kind: DirKind,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeedSpec {
    pub kind: SpeedKind,
    pub value: Expr,
}

/// Renvoi vers une définition. `params: None` désigne une définition en
/// ligne, qui hérite des paramètres de son contexte.
#[derive(Debug, Clone, PartialEq)]
pub struct Ref {
    pub id: usize,
    pub params: Option<Vec<Expr>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Repeat {
        times: Expr,
        action: Ref,
    },
    Fire(Ref),
    ChangeSpeed {
        speed: SpeedSpec,
        term: Expr,
    },
    ChangeDirection {
        direction: DirSpec,
        term: Expr,
    },
    Accel {
        horizontal: Option<SpeedSpec>,
        vertical: Option<SpeedSpec>,
        term: Expr,
    },
    Wait(Expr),
    Vanish,
    Action(Ref),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Action {
    pub steps: Vec<Step>,
}

/// L'allure d'un projectile. C'est une extension d'Averse : l'attribut
/// `shape` d'un `<bullet>`, que les autres interpréteurs ignorent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Shape {
    /// La boule ordinaire.
    #[default]
    Orb,
    /// Une grosse boule.
    Big,
    /// Un grain de riz, allongé dans le sens de sa course.
    Rice,
    /// Une flèche, pointue dans le sens de sa course.
    Arrow,
    /// Une grosse bulle, lente.
    Bubble,
    /// Un plomb : un tout petit grain, pour les nuées serrées.
    Pellet,
    /// Une étoile à cinq branches, qui tourne sur elle-même.
    Star,
    /// Un kunai : une longue lame effilée dans le sens de sa course.
    Kunai,
    /// Un rayon de fusil (mode sniper) : une cible se dessine là où il
    /// vise, puis le coup part, presque instantané, dans sa direction. Sa
    /// vitesse BulletML est ignorée.
    Ray,
    /// Un rayon : il ne bouge pas, il s'annonce d'un trait fin puis
    /// s'allume sur toute sa longueur, dans sa direction (qui peut tourner).
    Laser,
}

impl Shape {
    fn parse(name: &str) -> Result<Shape, String> {
        Ok(match name {
            "orb" => Shape::Orb,
            "big" => Shape::Big,
            "rice" => Shape::Rice,
            "arrow" => Shape::Arrow,
            "bubble" => Shape::Bubble,
            "pellet" => Shape::Pellet,
            "star" => Shape::Star,
            "kunai" => Shape::Kunai,
            "ray" => Shape::Ray,
            "laser" => Shape::Laser,
            other => return Err(format!("forme de projectile inconnue : « {other} »")),
        })
    }
}

/// La couleur d'un projectile, autre extension d'Averse : l'attribut
/// `color` d'un `<bullet>`. Sans elle, le projectile prend la teinte du
/// boss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tint {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
    Pink,
    White,
}

impl Tint {
    /// Les couleurs qu'un tirage au hasard peut donner : toutes sauf le
    /// blanc.
    pub const VIVID: [Tint; 8] = [
        Tint::Red,
        Tint::Orange,
        Tint::Yellow,
        Tint::Green,
        Tint::Cyan,
        Tint::Blue,
        Tint::Purple,
        Tint::Pink,
    ];
}

/// L'attribut `color` : une couleur, ou `random` pour en tirer une à
/// chaque tir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TintSpec {
    Fixed(Tint),
    Random,
}

impl TintSpec {
    fn parse(name: &str) -> Result<TintSpec, String> {
        Ok(TintSpec::Fixed(match name {
            "random" => return Ok(TintSpec::Random),
            "red" => Tint::Red,
            "orange" => Tint::Orange,
            "yellow" => Tint::Yellow,
            "green" => Tint::Green,
            "cyan" => Tint::Cyan,
            "blue" => Tint::Blue,
            "purple" => Tint::Purple,
            "pink" => Tint::Pink,
            "white" => Tint::White,
            other => return Err(format!("couleur de projectile inconnue : « {other} »")),
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BulletDef {
    pub direction: Option<DirSpec>,
    pub speed: Option<SpeedSpec>,
    pub actions: Vec<Ref>,
    pub shape: Shape,
    pub tint: Option<TintSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FireDef {
    pub direction: Option<DirSpec>,
    pub speed: Option<SpeedSpec>,
    pub bullet: Ref,
}

/// Un document BulletML prêt à exécuter.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub actions: Vec<Action>,
    pub bullets: Vec<BulletDef>,
    pub fires: Vec<FireDef>,
    /// Les actions d'entrée (`top`, `top1`, `top2`…), exécutées en parallèle.
    pub tops: Vec<usize>,
}

impl Program {
    pub fn parse(xml: &str) -> Result<Program, String> {
        let doc = Document::parse(xml).map_err(|e| format!("XML invalide : {e}"))?;
        let root = doc.root_element();
        if root.tag_name().name() != "bulletml" {
            return Err("l'élément racine doit être <bulletml>".into());
        }
        let mut b = Builder::default();
        // Premier passage : réserver un identifiant à chaque élément étiqueté.
        for node in elements(root) {
            let Some(label) = node.attribute("label") else {
                continue;
            };
            let label = label.to_string();
            match node.tag_name().name() {
                "action" => {
                    let id = b.reserve_action();
                    b.action_labels.insert(label, id);
                }
                "bullet" => {
                    let id = b.reserve_bullet();
                    b.bullet_labels.insert(label, id);
                }
                "fire" => {
                    let id = b.fires.len();
                    b.fires.push(None);
                    b.fire_labels.insert(label, id);
                }
                other => return Err(format!("<{other}> ne peut pas porter d'étiquette")),
            }
        }
        // Second passage : remplir les définitions.
        let mut tops = Vec::new();
        for node in elements(root) {
            let Some(label) = node.attribute("label") else {
                continue;
            };
            match node.tag_name().name() {
                "action" => {
                    let id = b.action_labels[label];
                    let action = b.action_body(node)?;
                    b.actions[id] = Some(action);
                    if label.starts_with("top") {
                        tops.push(id);
                    }
                }
                "bullet" => {
                    let id = b.bullet_labels[label];
                    let bullet = b.bullet_body(node)?;
                    b.bullets[id] = Some(bullet);
                }
                _ => {
                    let id = b.fire_labels[label];
                    let fire = b.fire_body(node)?;
                    b.fires[id] = Some(fire);
                }
            }
        }
        if tops.is_empty() {
            return Err("aucune action « top »".into());
        }
        let unwrap = |what: &str| format!("{what} déclaré mais jamais défini");
        Ok(Program {
            actions: b
                .actions
                .into_iter()
                .map(|a| a.ok_or_else(|| unwrap("action")))
                .collect::<Result<_, _>>()?,
            bullets: b
                .bullets
                .into_iter()
                .map(|a| a.ok_or_else(|| unwrap("bullet")))
                .collect::<Result<_, _>>()?,
            fires: b
                .fires
                .into_iter()
                .map(|a| a.ok_or_else(|| unwrap("fire")))
                .collect::<Result<_, _>>()?,
            tops,
        })
    }
}

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(|n| n.is_element())
}

fn text_expr(node: Node<'_, '_>) -> Result<Expr, String> {
    let text: String = node.children().filter_map(|c| c.text()).collect();
    Expr::parse(text.trim()).map_err(|e| format!("<{}> : {e}", node.tag_name().name()))
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    elements(node).find(|n| n.tag_name().name() == name)
}

fn dir_spec(node: Node<'_, '_>) -> Result<DirSpec, String> {
    let kind = match node.attribute("type").unwrap_or("aim") {
        "aim" => DirKind::Aim,
        "absolute" => DirKind::Absolute,
        "relative" => DirKind::Relative,
        "sequence" => DirKind::Sequence,
        other => return Err(format!("type de direction inconnu : {other}")),
    };
    Ok(DirSpec {
        kind,
        value: text_expr(node)?,
    })
}

fn speed_spec(node: Node<'_, '_>) -> Result<SpeedSpec, String> {
    let kind = match node.attribute("type").unwrap_or("absolute") {
        "absolute" => SpeedKind::Absolute,
        "relative" => SpeedKind::Relative,
        "sequence" => SpeedKind::Sequence,
        other => return Err(format!("type de vitesse inconnu : {other}")),
    };
    Ok(SpeedSpec {
        kind,
        value: text_expr(node)?,
    })
}

fn term(node: Node<'_, '_>) -> Result<Expr, String> {
    child(node, "term").map_or(Ok(Expr::Num(1.0)), text_expr)
}

#[derive(Default)]
struct Builder {
    actions: Vec<Option<Action>>,
    bullets: Vec<Option<BulletDef>>,
    fires: Vec<Option<FireDef>>,
    action_labels: HashMap<String, usize>,
    bullet_labels: HashMap<String, usize>,
    fire_labels: HashMap<String, usize>,
}

impl Builder {
    fn reserve_action(&mut self) -> usize {
        self.actions.push(None);
        self.actions.len() - 1
    }

    fn reserve_bullet(&mut self) -> usize {
        self.bullets.push(None);
        self.bullets.len() - 1
    }

    fn params(&self, node: Node<'_, '_>) -> Result<Vec<Expr>, String> {
        elements(node)
            .filter(|n| n.tag_name().name() == "param")
            .map(text_expr)
            .collect()
    }

    fn lookup(labels: &HashMap<String, usize>, node: Node<'_, '_>) -> Result<usize, String> {
        let label = node
            .attribute("label")
            .ok_or_else(|| format!("<{}> sans étiquette", node.tag_name().name()))?;
        labels
            .get(label)
            .copied()
            .ok_or_else(|| format!("étiquette inconnue : « {label} »"))
    }

    /// `<action>` en ligne ou `<actionRef>`.
    fn action_ref(&mut self, node: Node<'_, '_>) -> Result<Ref, String> {
        match node.tag_name().name() {
            "actionRef" => Ok(Ref {
                id: Self::lookup(&self.action_labels, node)?,
                params: Some(self.params(node)?),
            }),
            _ => {
                let action = self.action_body(node)?;
                let id = self.reserve_action();
                self.actions[id] = Some(action);
                Ok(Ref { id, params: None })
            }
        }
    }

    fn bullet_ref(&mut self, node: Node<'_, '_>) -> Result<Ref, String> {
        match node.tag_name().name() {
            "bulletRef" => Ok(Ref {
                id: Self::lookup(&self.bullet_labels, node)?,
                params: Some(self.params(node)?),
            }),
            _ => {
                let bullet = self.bullet_body(node)?;
                let id = self.reserve_bullet();
                self.bullets[id] = Some(bullet);
                Ok(Ref { id, params: None })
            }
        }
    }

    fn fire_ref(&mut self, node: Node<'_, '_>) -> Result<Ref, String> {
        match node.tag_name().name() {
            "fireRef" => Ok(Ref {
                id: Self::lookup(&self.fire_labels, node)?,
                params: Some(self.params(node)?),
            }),
            _ => {
                let fire = self.fire_body(node)?;
                self.fires.push(Some(fire));
                Ok(Ref {
                    id: self.fires.len() - 1,
                    params: None,
                })
            }
        }
    }

    fn action_body(&mut self, node: Node<'_, '_>) -> Result<Action, String> {
        let mut steps = Vec::new();
        for n in elements(node) {
            let step = match n.tag_name().name() {
                "repeat" => {
                    let times = child(n, "times").ok_or("<repeat> sans <times>")?;
                    let body = elements(n)
                        .find(|c| matches!(c.tag_name().name(), "action" | "actionRef"))
                        .ok_or("<repeat> sans action")?;
                    Step::Repeat {
                        times: text_expr(times)?,
                        action: self.action_ref(body)?,
                    }
                }
                "fire" | "fireRef" => Step::Fire(self.fire_ref(n)?),
                "changeSpeed" => Step::ChangeSpeed {
                    speed: speed_spec(child(n, "speed").ok_or("<changeSpeed> sans <speed>")?)?,
                    term: term(n)?,
                },
                "changeDirection" => Step::ChangeDirection {
                    direction: dir_spec(
                        child(n, "direction").ok_or("<changeDirection> sans <direction>")?,
                    )?,
                    term: term(n)?,
                },
                "accel" => Step::Accel {
                    horizontal: child(n, "horizontal").map(speed_spec).transpose()?,
                    vertical: child(n, "vertical").map(speed_spec).transpose()?,
                    term: term(n)?,
                },
                "wait" => Step::Wait(text_expr(n)?),
                "vanish" => Step::Vanish,
                "action" | "actionRef" => Step::Action(self.action_ref(n)?),
                other => return Err(format!("<{other}> inattendu dans une action")),
            };
            steps.push(step);
        }
        Ok(Action { steps })
    }

    fn bullet_body(&mut self, node: Node<'_, '_>) -> Result<BulletDef, String> {
        let mut bullet = BulletDef {
            shape: node
                .attribute("shape")
                .map_or(Ok(Shape::Orb), Shape::parse)?,
            tint: node.attribute("color").map(TintSpec::parse).transpose()?,
            ..BulletDef::default()
        };
        for n in elements(node) {
            match n.tag_name().name() {
                "direction" => bullet.direction = Some(dir_spec(n)?),
                "speed" => bullet.speed = Some(speed_spec(n)?),
                "action" | "actionRef" => bullet.actions.push(self.action_ref(n)?),
                other => return Err(format!("<{other}> inattendu dans un <bullet>")),
            }
        }
        Ok(bullet)
    }

    fn fire_body(&mut self, node: Node<'_, '_>) -> Result<FireDef, String> {
        let mut direction = None;
        let mut speed = None;
        let mut bullet = None;
        for n in elements(node) {
            match n.tag_name().name() {
                "direction" => direction = Some(dir_spec(n)?),
                "speed" => speed = Some(speed_spec(n)?),
                "bullet" | "bulletRef" => bullet = Some(self.bullet_ref(n)?),
                other => return Err(format!("<{other}> inattendu dans un <fire>")),
            }
        }
        Ok(FireDef {
            direction,
            speed,
            bullet: bullet.ok_or("<fire> sans <bullet>")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" ?>
<bulletml type="vertical">
  <action label="top">
    <repeat><times>3+$rank*2</times>
      <action>
        <fire><direction type="absolute">180</direction><bulletRef label="slow"><param>2</param></bulletRef></fire>
        <wait>10</wait>
      </action>
    </repeat>
    <actionRef label="spin"><param>30</param></actionRef>
  </action>
  <action label="spin">
    <changeDirection><direction type="sequence">$1</direction><term>20</term></changeDirection>
  </action>
  <bullet label="slow">
    <speed>$1</speed>
    <action><wait>5</wait><vanish/></action>
  </bullet>
</bulletml>"#;

    #[test]
    fn parses_labels_refs_and_inline_definitions() {
        let p = Program::parse(SAMPLE).unwrap();
        assert_eq!(p.tops.len(), 1);
        let top = &p.actions[p.tops[0]];
        assert_eq!(top.steps.len(), 2);
        let Step::Repeat { action, .. } = &top.steps[0] else {
            panic!("repeat attendu")
        };
        assert!(
            action.params.is_none(),
            "action en ligne : hérite des paramètres"
        );
        let Step::Action(spin) = &top.steps[1] else {
            panic!("actionRef attendu")
        };
        assert_eq!(spin.params.as_ref().unwrap().len(), 1);
        assert_eq!(p.bullets.len(), 1);
        assert_eq!(p.bullets[0].actions.len(), 1);
    }

    #[test]
    fn rejects_broken_documents() {
        assert!(Program::parse("<pas_bulletml/>").is_err());
        assert!(
            Program::parse("<bulletml><action label='x'/></bulletml>").is_err(),
            "pas de top"
        );
        let unknown = "<bulletml><action label='top'><actionRef label='nope'/></action></bulletml>";
        assert!(Program::parse(unknown).is_err());
        let bad_expr = "<bulletml><action label='top'><wait>1+</wait></action></bulletml>";
        assert!(Program::parse(bad_expr).is_err());
    }
}
