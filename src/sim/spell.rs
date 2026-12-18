//! Les spell cards, à la manière de Touhou : des attaques nommées, écrites à
//! la main, qui ne changent jamais. Chacune a une idée forte et une solution
//! qu'on apprend en la rejouant.
//!
//! Le hasard ne décide que des cartes qu'un boss reçoit, parmi cette
//! bibliothèque, selon la graine du niveau : en niveaux fixes, on retrouve
//! toujours les mêmes ; en niveaux aléatoires, des cartes connues dans un
//! ordre nouveau.

use glam::Vec2;

use super::boss::Form;
use super::patterns::Pattern;
use super::rng::Rng;

/// D'où tire une carte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    /// La gueule des monstres, l'avant des autres.
    Mouth,
    /// La première paire de tourelles, en miroir : les pinces du crabe,
    /// les ailes du dragon et de l'aigle, le capuchon du serpent.
    Pair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpellCard {
    CrabTide,
    CrabClaws,
    SpiderSilk,
    SpiderLegs,
    DragonBlaze,
    DragonScales,
    EagleTalons,
    EagleGaze,
    SnakeCoils,
    SnakeFangs,
    CraneFolds,
    CraneMigration,
    FanAutumn,
    FanBlades,
    BatEcholocation,
    BatCave,
    SphinxRiddle,
    SphinxSandstorm,
    PaperCranes,
    RainStorm,
    FoldRose,
    WindVortex,
    MoonCrescents,
    MirrorKaleidoscope,
    WaterCascade,
    FireworkBloom,
    PaperBoomerangs,
    SnowFlakes,
    TimeClock,
    ShootingStars,
    // Les cartes de nuit : l'écran s'éteint, l'avion ne voit qu'autour de
    // lui.
    BlackMoonEclipse,
    NightFireflies,
    ShadowBats,
}

impl SpellCard {
    pub const ALL: [SpellCard; 33] = [
        SpellCard::CrabTide,
        SpellCard::CrabClaws,
        SpellCard::SpiderSilk,
        SpellCard::SpiderLegs,
        SpellCard::DragonBlaze,
        SpellCard::DragonScales,
        SpellCard::EagleTalons,
        SpellCard::EagleGaze,
        SpellCard::SnakeCoils,
        SpellCard::SnakeFangs,
        SpellCard::CraneFolds,
        SpellCard::CraneMigration,
        SpellCard::FanAutumn,
        SpellCard::FanBlades,
        SpellCard::BatEcholocation,
        SpellCard::BatCave,
        SpellCard::SphinxRiddle,
        SpellCard::SphinxSandstorm,
        SpellCard::PaperCranes,
        SpellCard::RainStorm,
        SpellCard::FoldRose,
        SpellCard::WindVortex,
        SpellCard::MoonCrescents,
        SpellCard::MirrorKaleidoscope,
        SpellCard::WaterCascade,
        SpellCard::FireworkBloom,
        SpellCard::PaperBoomerangs,
        SpellCard::SnowFlakes,
        SpellCard::TimeClock,
        SpellCard::ShootingStars,
        SpellCard::BlackMoonEclipse,
        SpellCard::NightFireflies,
        SpellCard::ShadowBats,
    ];

    /// Le nom affiché à la déclaration.
    pub fn name(self) -> &'static str {
        match self {
            SpellCard::CrabTide => "Signe du crabe : Marée montante",
            SpellCard::CrabClaws => "Signe du crabe : Pinces de corail",
            SpellCard::SpiderSilk => "Signe de l'araignée : Fils de soie",
            SpellCard::SpiderLegs => "Signe de l'araignée : Huit pattes",
            SpellCard::DragonBlaze => "Signe du dragon : Souffle ardent",
            SpellCard::DragonScales => "Signe du dragon : Pluie d'écailles",
            SpellCard::EagleTalons => "Signe de l'aigle : Serres",
            SpellCard::EagleGaze => "Signe de l'aigle : Regard du rapace",
            SpellCard::SnakeCoils => "Signe du serpent : Anneaux",
            SpellCard::SnakeFangs => "Signe du serpent : Crocs venimeux",
            SpellCard::CraneFolds => "Signe de la grue : Mille plis",
            SpellCard::CraneMigration => "Signe de la grue : Vol migrateur",
            SpellCard::FanAutumn => "Signe de l'éventail : Brise d'automne",
            SpellCard::FanBlades => "Signe de l'éventail : Danse des lames",
            SpellCard::BatEcholocation => "Signe de la chauve-souris : Écholocation",
            SpellCard::BatCave => "Signe de la chauve-souris : Nuit de la caverne",
            SpellCard::SphinxRiddle => "Signe du sphinx : Énigme",
            SpellCard::SphinxSandstorm => "Signe du sphinx : Tempête de sable",
            SpellCard::PaperCranes => "Signe du papier : Mille grues",
            SpellCard::RainStorm => "Signe de l'averse : Orage",
            SpellCard::FoldRose => "Signe du pliage : Rose des vents",
            SpellCard::WindVortex => "Signe du vent : Double tourbillon",
            SpellCard::MoonCrescents => "Signe de la lune : Croissants",
            SpellCard::MirrorKaleidoscope => "Signe du miroir : Kaléidoscope",
            SpellCard::WaterCascade => "Signe de l'eau : Cascade",
            SpellCard::FireworkBloom => "Signe du feu : Feu d'artifice",
            SpellCard::PaperBoomerangs => "Signe du papier : Boomerangs",
            SpellCard::SnowFlakes => "Signe de la neige : Flocons",
            SpellCard::TimeClock => "Signe du temps : Horloge",
            SpellCard::ShootingStars => "Signe des étoiles : Étoiles filantes",
            SpellCard::BlackMoonEclipse => "Signe de la lune noire : Éclipse",
            SpellCard::NightFireflies => "Signe de la nuit : Lucioles",
            SpellCard::ShadowBats => "Signe de l'ombre : Chauves-souris",
        }
    }

    /// Une carte de nuit plonge l'écran dans le noir : l'avion ne voit
    /// qu'à une certaine distance autour de lui. Ses projectiles sont lents,
    /// pour qu'on ait le temps de les voir arriver.
    pub fn dark(self) -> bool {
        matches!(
            self,
            SpellCard::BlackMoonEclipse
                | SpellCard::NightFireflies
                | SpellCard::ShadowBats
                | SpellCard::BatCave
        )
    }

    /// Le monstre à qui la carte appartient ; les autres vont à tous les
    /// boss sans attaque signature.
    pub fn owner(self) -> Option<Form> {
        match self {
            SpellCard::CrabTide | SpellCard::CrabClaws => Some(Form::Crab),
            SpellCard::SpiderSilk | SpellCard::SpiderLegs => Some(Form::Spider),
            SpellCard::DragonBlaze | SpellCard::DragonScales => Some(Form::Dragon),
            SpellCard::EagleTalons | SpellCard::EagleGaze => Some(Form::Eagle),
            SpellCard::SnakeCoils | SpellCard::SnakeFangs => Some(Form::Snake),
            SpellCard::CraneFolds | SpellCard::CraneMigration => Some(Form::Crane),
            SpellCard::FanAutumn | SpellCard::FanBlades => Some(Form::Fan),
            SpellCard::BatEcholocation | SpellCard::BatCave => Some(Form::Bat),
            SpellCard::SphinxRiddle | SpellCard::SphinxSandstorm => Some(Form::Sphinx),
            SpellCard::PaperCranes
            | SpellCard::RainStorm
            | SpellCard::FoldRose
            | SpellCard::WindVortex
            | SpellCard::MoonCrescents
            | SpellCard::MirrorKaleidoscope
            | SpellCard::WaterCascade
            | SpellCard::FireworkBloom
            | SpellCard::PaperBoomerangs
            | SpellCard::SnowFlakes
            | SpellCard::TimeClock
            | SpellCard::ShootingStars
            | SpellCard::BlackMoonEclipse
            | SpellCard::NightFireflies
            | SpellCard::ShadowBats => None,
        }
    }

    /// Le motif de la carte et d'où il part.
    pub fn gun(self) -> (Site, Pattern) {
        match self {
            SpellCard::CrabTide => (Site::Mouth, Pattern::SpellTide),
            SpellCard::CrabClaws => (Site::Pair, Pattern::SpellClaws),
            SpellCard::SpiderSilk => (Site::Mouth, Pattern::SpellSilk),
            SpellCard::SpiderLegs => (Site::Pair, Pattern::SpellLegs),
            SpellCard::DragonBlaze => (Site::Mouth, Pattern::SpellBlaze),
            SpellCard::DragonScales => (Site::Pair, Pattern::SpellScales),
            SpellCard::EagleTalons => (Site::Pair, Pattern::SpellTalons),
            SpellCard::EagleGaze => (Site::Mouth, Pattern::SpellGaze),
            SpellCard::SnakeCoils => (Site::Pair, Pattern::SpellCoils),
            SpellCard::SnakeFangs => (Site::Mouth, Pattern::SpellFangs),
            SpellCard::CraneFolds => (Site::Pair, Pattern::SpellFolds),
            SpellCard::CraneMigration => (Site::Mouth, Pattern::SpellMigration),
            SpellCard::FanAutumn => (Site::Mouth, Pattern::SpellAutumn),
            SpellCard::FanBlades => (Site::Pair, Pattern::SpellBlades),
            SpellCard::BatEcholocation => (Site::Mouth, Pattern::SpellEcholocation),
            SpellCard::BatCave => (Site::Mouth, Pattern::SpellCave),
            SpellCard::SphinxRiddle => (Site::Mouth, Pattern::SpellRiddle),
            SpellCard::SphinxSandstorm => (Site::Pair, Pattern::SpellSandstorm),
            SpellCard::PaperCranes => (Site::Mouth, Pattern::SpellCranes),
            SpellCard::RainStorm => (Site::Mouth, Pattern::SpellStorm),
            SpellCard::FoldRose => (Site::Mouth, Pattern::SpellRose),
            SpellCard::WindVortex => (Site::Pair, Pattern::SpellVortex),
            SpellCard::MoonCrescents => (Site::Mouth, Pattern::SpellCrescents),
            SpellCard::MirrorKaleidoscope => (Site::Pair, Pattern::SpellMirror),
            SpellCard::WaterCascade => (Site::Mouth, Pattern::SpellCascade),
            SpellCard::FireworkBloom => (Site::Mouth, Pattern::SpellFireworks),
            SpellCard::PaperBoomerangs => (Site::Mouth, Pattern::SpellBoomerangs),
            SpellCard::SnowFlakes => (Site::Mouth, Pattern::SpellSnowflakes),
            SpellCard::TimeClock => (Site::Mouth, Pattern::SpellClock),
            SpellCard::ShootingStars => (Site::Mouth, Pattern::SpellMeteors),
            SpellCard::BlackMoonEclipse => (Site::Mouth, Pattern::SpellEclipse),
            SpellCard::NightFireflies => (Site::Mouth, Pattern::SpellFireflies),
            SpellCard::ShadowBats => (Site::Mouth, Pattern::SpellBats),
        }
    }

    /// Les tourelles de la carte, en demi-tailles du corps, et si chacune
    /// tire en miroir : la gueule seule, ou la paire `pair` des deux côtés.
    pub fn turrets(self, form: Form, pair: Vec2) -> Vec<(Vec2, bool)> {
        match self.gun().0 {
            Site::Mouth => vec![(form.mouth(), false)],
            Site::Pair => vec![(pair, false), (Vec2::new(-pair.x, pair.y), true)],
        }
    }

    /// Distribue `count` cartes à un boss : d'abord celles de son monstre,
    /// puis des cartes communes, jamais l'une de `taken`.
    pub fn deal(rng: &mut Rng, form: Form, count: usize, taken: &[SpellCard]) -> Vec<SpellCard> {
        let mut own: Vec<SpellCard> = SpellCard::ALL
            .into_iter()
            .filter(|c| c.owner() == Some(form))
            .collect();
        let mut common: Vec<SpellCard> = SpellCard::ALL
            .into_iter()
            .filter(|c| c.owner().is_none() && !taken.contains(c))
            .collect();
        shuffle(rng, &mut own);
        shuffle(rng, &mut common);
        own.into_iter().chain(common).take(count).collect()
    }
}

fn shuffle(rng: &mut Rng, items: &mut [SpellCard]) {
    for i in (1..items.len()).rev() {
        let j = ((rng.unit() * (i + 1) as f32) as usize).min(i);
        items.swap(i, j);
    }
}

/// La prime d'une carte capturée : plus elle tombe vite, plus elle rapporte.
/// `time_left` va de 0 à 1.
pub fn bonus(stage: u32, time_left: f32) -> u64 {
    let base = 10_000.0 + 20_000.0 * time_left.clamp(0.0, 1.0);
    (base as u64 / 10 * 10) * u64::from(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monsters_get_their_own_cards_others_get_common_ones() {
        for seed in 1..200 {
            let mut rng = Rng::new(seed);
            let crab = SpellCard::deal(&mut rng, Form::Crab, 2, &[]);
            assert!(crab.iter().all(|c| c.owner() == Some(Form::Crab)));
            assert_ne!(crab[0], crab[1]);
            let saucer = SpellCard::deal(&mut rng, Form::Machine, 2, &[]);
            assert!(saucer.iter().all(|c| c.owner().is_none()));
            assert_ne!(saucer[0], saucer[1]);
        }
    }

    #[test]
    fn a_card_already_dealt_in_the_stage_is_not_dealt_again() {
        for seed in 1..200 {
            let mut rng = Rng::new(seed);
            let mid = SpellCard::deal(&mut rng, Form::Ship, 1, &[]);
            let big = SpellCard::deal(&mut rng, Form::Train, 2, &mid);
            assert!(!big.contains(&mid[0]));
        }
    }

    #[test]
    fn the_same_seed_deals_the_same_cards() {
        let deal = |seed| SpellCard::deal(&mut Rng::new(seed), Form::Machine, 2, &[]);
        assert_eq!(deal(42), deal(42));
        // Et toutes les cartes communes finissent par sortir.
        let seen: std::collections::HashSet<_> = (1..300).flat_map(deal).collect();
        assert_eq!(seen.len(), 15);
    }

    #[test]
    fn a_quick_capture_pays_more() {
        assert!(bonus(1, 1.0) > bonus(1, 0.1));
        assert_eq!(bonus(2, 0.0), 2 * bonus(1, 0.0));
    }
}
