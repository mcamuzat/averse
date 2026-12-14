//! Les vaisseaux, choisis sur l'écran titre. Chacun a sa façon de tirer, et
//! change aussi les niveaux qu'il traverse : ses propres niveaux tirés de la
//! graine, et sa propre manière de les peupler.

use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Ship {
    /// L'avion de papier : tir droit, et en mode lent, des lasers chercheurs
    /// verrouillés sur les cibles devant lui.
    #[default]
    Plane,
    /// Le papillon, escorté de deux petits papillons qui tirent avec lui :
    /// écartés en mode normal, resserrés devant lui en mode lent. Ses
    /// niveaux grouillent d'ennemis plus nombreux et plus fragiles.
    Butterfly,
    /// La lanterne de papier : toute la partie se joue de nuit, dans son
    /// cercle de lumière. Elle crache une flamme courte et puissante ; en
    /// mode lent, elle s'élève et voit plus loin. Les projectiles ennemis
    /// sont plus lents, pour qu'on ait le temps de les voir sortir du noir.
    Lantern,
}

impl Ship {
    pub const ALL: [Ship; 3] = [Ship::Plane, Ship::Butterfly, Ship::Lantern];

    pub fn label(self) -> &'static str {
        match self {
            Ship::Plane => "AVION",
            Ship::Butterfly => "PAPILLON",
            Ship::Lantern => "LANTERNE",
        }
    }

    /// Une ligne pour l'écran titre.
    pub fn blurb(self) -> &'static str {
        match self {
            Ship::Plane => "lasers chercheurs en mode lent",
            Ship::Butterfly => "deux escortes, des nuées d'ennemis",
            Ship::Lantern => "flamme courte, tout se joue de nuit",
        }
    }

    /// Le vaisseau voisin dans la liste, en bouclant.
    pub fn shifted(self, step: i32) -> Self {
        let n = Self::ALL.len() as i32;
        let i = Self::ALL.iter().position(|&s| s == self).expect("recensé") as i32;
        Self::ALL[(i + step).rem_euclid(n) as usize]
    }

    /// Mêlé à la graine des niveaux : chaque vaisseau a les siens, même en
    /// mode fixe. L'avion garde ceux d'origine.
    pub fn salt(self) -> u64 {
        match self {
            Ship::Plane => 0,
            Ship::Butterfly => 0x6a09_e667_f3bc_c908,
            Ship::Lantern => 0xbb67_ae85_84ca_a73b,
        }
    }

    /// Ennemis en plus dans chaque groupe de volants.
    pub fn crowd(self) -> u32 {
        match self {
            Ship::Butterfly => 2,
            Ship::Plane | Ship::Lantern => 0,
        }
    }

    /// Facteur sur la vie des ennemis (pas des boss).
    pub fn enemy_hp(self) -> f32 {
        match self {
            Ship::Butterfly => 0.6,
            Ship::Plane | Ship::Lantern => 1.0,
        }
    }

    /// Facteur sur la vitesse des projectiles ennemis.
    pub fn bullet_speed(self) -> f32 {
        match self {
            Ship::Lantern => 0.8,
            Ship::Plane | Ship::Butterfly => 1.0,
        }
    }

    /// L'obscurité de fond de ses niveaux, hors cartes de nuit : pas tout à
    /// fait noire, les projectiles brillants se devinent au loin. Le voile se
    /// mélange en lumière linéaire : 1,5 % de lumière laissée paraît déjà
    /// autour de 12 % à l'écran.
    pub fn night(self) -> f32 {
        match self {
            Ship::Lantern => 0.985,
            Ship::Plane | Ship::Butterfly => 0.0,
        }
    }

    /// Le rayon net de sa lumière, en mode normal et en mode lent ; les
    /// cartes de nuit le ramènent à `NIGHT_SIGHT`.
    pub fn sight(self, focused: bool) -> f32 {
        match (self, focused) {
            (Ship::Lantern, false) => 80.0,
            (Ship::Lantern, true) => 110.0,
            (Ship::Plane | Ship::Butterfly, _) => super::NIGHT_SIGHT,
        }
    }

    /// Où se tiennent les escortes du papillon, par rapport à lui.
    pub fn escort_offsets(self, focused: bool) -> Option<[Vec2; 2]> {
        match self {
            Ship::Butterfly if focused => Some([Vec2::new(-11.0, 14.0), Vec2::new(11.0, 14.0)]),
            Ship::Butterfly => Some([Vec2::new(-30.0, -4.0), Vec2::new(30.0, -4.0)]),
            Ship::Plane | Ship::Lantern => None,
        }
    }

    /// Seul l'avion verrouille des cibles.
    pub fn locks_on(self) -> bool {
        self == Ship::Plane
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ship_choice_wraps_around() {
        assert_eq!(Ship::Plane.shifted(-1), Ship::Lantern);
        assert_eq!(Ship::Lantern.shifted(1), Ship::Plane);
        assert_eq!(Ship::Plane.shifted(1), Ship::Butterfly);
    }

    #[test]
    fn each_ship_has_its_own_levels() {
        let salts: std::collections::HashSet<_> = Ship::ALL.iter().map(|s| s.salt()).collect();
        assert_eq!(salts.len(), Ship::ALL.len());
        assert_eq!(Ship::Plane.salt(), 0, "l'avion garde les niveaux d'origine");
    }
}
