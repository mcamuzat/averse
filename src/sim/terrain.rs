//! Le décor : un chenal qui défile entre deux rives, tiré de la graine du
//! niveau. Selon le décor, le chenal est de l'eau (rivière, banquise, mer
//! d'une plage) où passent les bateaux, ou une route (forêt, village, fond
//! de canyon, cour de château) où roulent les tanks. Les tourelles sont
//! plantées sur les rives ; le dessin, lui, plie le tout en papier.
//!
//! Les coordonnées « monde » montent avec le défilement : un point fixe du
//! décor à l'ordonnée monde `y` est à l'écran en `y - scroll`.

use super::HALF_W;

/// Défilement du décor, en pixels par image.
pub const SCROLL: f32 = 0.8;
/// Écart entre deux nœuds du bruit qui dessine les rives.
const KNOT: f32 = 230.0;
/// Largeur de terre minimale pour y planter une tourelle.
pub const MIN_LAND: f32 = 34.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Le décor d'un niveau.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Biome {
    River,
    Forest,
    Village,
    Canyon,
    Ice,
    Beach,
    Castle,
    /// Un jardin japonais : une allée de gravier ratissé entre les mousses,
    /// des toriis, des cerisiers, des lanternes et un mont enneigé.
    Japan,
    /// La jungle mexicaine : une rivière verte, une forêt serrée et des
    /// pyramides à degrés.
    Jungle,
    /// L'Égypte : le Nil entre deux bandes vertes, le sable, les pyramides
    /// et les obélisques.
    Egypt,
}

/// Ce qui coule au milieu : de l'eau pour les bateaux, ou une route pour
/// les tanks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Water,
    Road,
}

impl Biome {
    pub const ALL: [Biome; 10] = [
        Biome::River,
        Biome::Forest,
        Biome::Village,
        Biome::Canyon,
        Biome::Ice,
        Biome::Beach,
        Biome::Castle,
        Biome::Japan,
        Biome::Jungle,
        Biome::Egypt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Biome::River => "RIVIÈRE",
            Biome::Forest => "FORÊT",
            Biome::Village => "VILLAGE",
            Biome::Canyon => "CANYON",
            Biome::Ice => "BANQUISE",
            Biome::Beach => "PLAGE",
            Biome::Castle => "CHÂTEAU",
            Biome::Japan => "JAPON",
            Biome::Jungle => "JUNGLE",
            Biome::Egypt => "ÉGYPTE",
        }
    }

    pub fn channel(self) -> Channel {
        match self {
            Biome::River | Biome::Ice | Biome::Beach | Biome::Jungle | Biome::Egypt => {
                Channel::Water
            }
            Biome::Forest | Biome::Village | Biome::Canyon | Biome::Castle | Biome::Japan => {
                Channel::Road
            }
        }
    }

    /// Largeur minimale du chenal.
    pub fn min_channel(self) -> f32 {
        match self {
            Biome::River => 190.0,
            Biome::Ice => 170.0,
            Biome::Beach => 200.0,
            Biome::Forest => 60.0,
            Biome::Village => 70.0,
            Biome::Canyon => 110.0,
            Biome::Castle => 120.0,
            Biome::Japan => 90.0,
            Biome::Jungle => 150.0,
            Biome::Egypt => 130.0,
        }
    }
}

/// Une route : son axe ondule de `sway` autour du centre, sa largeur va de
/// `width` à `width + spread`.
struct Road {
    sway: f32,
    width: f32,
    spread: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terrain {
    seed: u64,
    pub biome: Biome,
}

/// Mélangeur splitmix64 : un nombre pseudo-aléatoire par clé.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Terrain {
    pub fn new(seed: u64, biome: Biome) -> Self {
        Self { seed, biome }
    }

    /// Valeur dans [0, 1) attachée au nœud `k` de la courbe `salt`.
    fn knot(&self, salt: u64, k: i64) -> f32 {
        let h = mix(self.seed ^ mix(salt) ^ (k as u64).wrapping_mul(0xa24b_aed4_963e_e407));
        (h >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Bruit lisse dans [0, 1) : interpolation douce entre les nœuds.
    fn noise(&self, salt: u64, y: f32, period: f32) -> f32 {
        let t = y / period;
        let k = t.floor();
        let f = t - k;
        let s = f * f * (3.0 - 2.0 * f);
        let k = k as i64;
        self.knot(salt, k) * (1.0 - s) + self.knot(salt, k + 1) * s
    }

    /// Largeur de terre d'un côté, à l'ordonnée monde `y`. `bias` règle la
    /// présence de la rive : par endroits elle s'efface et l'eau s'ouvre.
    fn land(&self, salt: u64, y: f32, bias: f32) -> f32 {
        let presence = (self.noise(salt + 10, y, KNOT * 2.7) * 2.0 + bias).clamp(0.0, 1.0);
        let body = self.noise(salt, y, KNOT);
        let detail = self.noise(salt + 20, y, KNOT * 0.31);
        presence * (20.0 + 120.0 * body + 22.0 * detail)
    }

    /// Les deux rives d'une étendue d'eau, rognées pour laisser au moins la
    /// largeur minimale du chenal.
    fn banks(&self, mut left: f32, mut right: f32) -> (f32, f32) {
        let room = 2.0 * HALF_W - self.biome.min_channel();
        if left + right > room {
            let k = room / (left + right);
            left *= k;
            right *= k;
        }
        (-HALF_W + left, HALF_W - right)
    }

    /// Une route qui serpente entre deux larges rives.
    fn road(&self, y: f32, road: Road) -> (f32, f32) {
        let center = (self.noise(5, y, KNOT * 1.6) * 2.0 - 1.0) * road.sway;
        let width = road.width + road.spread * self.noise(6, y, KNOT * 1.1);
        let half = width / 2.0;
        let center = center.clamp(-HALF_W + half, HALF_W - half);
        (center - half, center + half)
    }

    /// Abscisses des deux berges (gauche, droite) à l'ordonnée monde `y`.
    pub fn shores(&self, y: f32) -> (f32, f32) {
        match self.biome {
            Biome::River => self.banks(self.land(1, y, -0.4), self.land(2, y, -0.4)),
            // La banquise est partout : ses bords ne s'effacent presque jamais.
            Biome::Ice => self.banks(self.land(1, y, 0.3) + 20.0, self.land(2, y, 0.3) + 20.0),
            // La plage n'a qu'une rive, à gauche ; la mer s'étend à droite.
            Biome::Beach => self.banks(self.land(1, y, 1.0) + 40.0, 0.0),
            Biome::Forest => self.road(
                y,
                Road {
                    sway: 80.0,
                    width: 60.0,
                    spread: 40.0,
                },
            ),
            Biome::Village => self.road(
                y,
                Road {
                    sway: 50.0,
                    width: 70.0,
                    spread: 20.0,
                },
            ),
            Biome::Canyon => self.road(
                y,
                Road {
                    sway: 90.0,
                    width: 110.0,
                    spread: 90.0,
                },
            ),
            Biome::Castle => self.road(
                y,
                Road {
                    sway: 25.0,
                    width: 120.0,
                    spread: 30.0,
                },
            ),
            // L'allée du jardin serpente doucement.
            Biome::Japan => self.road(
                y,
                Road {
                    sway: 70.0,
                    width: 90.0,
                    spread: 50.0,
                },
            ),
            // La jungle mange les rives : la rivière reste étroite.
            Biome::Jungle => self.banks(self.land(1, y, 0.4) + 30.0, self.land(2, y, 0.4) + 30.0),
            // Le Nil, entre deux larges bandes de terre et de sable.
            Biome::Egypt => self.banks(self.land(1, y, 0.8) + 45.0, self.land(2, y, 0.8) + 45.0),
        }
    }

    /// Largeur de terre du côté donné.
    pub fn land_width(&self, side: Side, y: f32) -> f32 {
        let (left, right) = self.shores(y);
        match side {
            Side::Left => left + HALF_W,
            Side::Right => HALF_W - right,
        }
    }

    /// Point du chenal : `lane` va de −1 (berge gauche) à 1 (berge droite).
    pub fn river_x(&self, lane: f32, y: f32) -> f32 {
        let (left, right) = self.shores(y);
        let center = (left + right) / 2.0;
        center + lane * (right - left) / 2.0
    }

    /// Point de terre à `inset` pixels à l'intérieur de la rive, s'il y a
    /// assez de terre à cet endroit.
    pub fn shore_x(&self, side: Side, inset: f32, y: f32) -> Option<f32> {
        let width = self.land_width(side, y);
        if width < MIN_LAND {
            return None;
        }
        let inset = inset.min(width - 14.0);
        let (left, right) = self.shores(y);
        Some(match side {
            Side::Left => left - inset,
            Side::Right => right + inset,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_keeps_its_width_inside_the_field() {
        for biome in Biome::ALL {
            let t = Terrain::new(42, biome);
            for i in 0..4000 {
                let y = i as f32 * 7.0;
                let (left, right) = t.shores(y);
                assert!(
                    right - left >= biome.min_channel() - 0.01,
                    "{biome:?} à y = {y}"
                );
                assert!(left >= -HALF_W && right <= HALF_W, "{biome:?} à y = {y}");
            }
        }
    }

    #[test]
    fn shores_are_smooth_and_seeded() {
        for biome in Biome::ALL {
            let t = Terrain::new(3, biome);
            for i in 0..2000 {
                let y = i as f32 * 5.0;
                let (a, c) = t.shores(y);
                let (b, d) = t.shores(y + 1.0);
                assert!((a - b).abs() < 3.0, "{biome:?} : berge brisée à y = {y}");
                assert!((c - d).abs() < 3.0, "{biome:?} : berge brisée à y = {y}");
            }
        }
        let shore = |seed| Terrain::new(seed, Biome::River).shores(500.0);
        assert_ne!(shore(3), shore(4));
        assert_eq!(shore(3), shore(3));
    }

    #[test]
    fn roads_leave_wide_banks_for_tanks_and_turrets() {
        for biome in Biome::ALL
            .into_iter()
            .filter(|b| b.channel() == Channel::Road)
        {
            let t = Terrain::new(11, biome);
            let wide = (0..500)
                .filter(|i| {
                    let y = *i as f32 * 13.0;
                    t.land_width(Side::Left, y) > MIN_LAND
                        && t.land_width(Side::Right, y) > MIN_LAND
                })
                .count();
            assert!(wide > 400, "{biome:?} : {wide}");
        }
    }

    #[test]
    fn the_beach_has_one_shore_and_the_open_sea() {
        let t = Terrain::new(5, Biome::Beach);
        for i in 0..500 {
            let y = i as f32 * 13.0;
            assert_eq!(t.land_width(Side::Right, y), 0.0);
            assert!(t.land_width(Side::Left, y) > MIN_LAND);
        }
    }

    #[test]
    fn lanes_stay_in_the_water() {
        let t = Terrain::new(9, Biome::River);
        for i in 0..1000 {
            let y = i as f32 * 11.0;
            let (left, right) = t.shores(y);
            for lane in [-0.6, 0.0, 0.6] {
                let x = t.river_x(lane, y);
                assert!(x > left && x < right);
            }
            if let Some(x) = t.shore_x(Side::Left, 30.0, y) {
                assert!(x < left && x > -HALF_W);
            }
        }
    }
}
