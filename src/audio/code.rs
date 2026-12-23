//! Les ordres au synthé réduits à des nombres : la version web les fait
//! passer du jeu au fil audio du navigateur, qui ne partage pas sa mémoire.

use crate::sim::Sound;
use crate::sim::enemy::Size;

use super::music::Cue;

/// Tous les sons, dans l'ordre de leur code.
const SOUNDS: [Sound; 22] = [
    Sound::Shot,
    Sound::EnemyHit,
    Sound::BossHit,
    Sound::Explosion(Size::Small),
    Sound::Explosion(Size::Middle),
    Sound::Explosion(Size::Large),
    Sound::Graze,
    Sound::Lock,
    Sound::Laser,
    Sound::Bomb,
    Sound::PlayerDown,
    Sound::Warning,
    Sound::PhaseOver,
    Sound::BossDown { big: false },
    Sound::BossDown { big: true },
    Sound::StageClear,
    Sound::SpellCard,
    Sound::SpellCaptured,
    Sound::ExtraLife,
    Sound::Dilation,
    Sound::Ray,
    Sound::Reflect,
];

/// Le code d'un son : sa place dans `SOUNDS`. Un `match` exhaustif plutôt
/// qu'une recherche : un son oublié ne compile pas, au lieu de planter la
/// version web en pleine partie.
pub fn sound_code(sound: Sound) -> u32 {
    match sound {
        Sound::Shot => 0,
        Sound::EnemyHit => 1,
        Sound::BossHit => 2,
        Sound::Explosion(Size::Small) => 3,
        Sound::Explosion(Size::Middle) => 4,
        Sound::Explosion(Size::Large) => 5,
        Sound::Graze => 6,
        Sound::Lock => 7,
        Sound::Laser => 8,
        Sound::Bomb => 9,
        Sound::PlayerDown => 10,
        Sound::Warning => 11,
        Sound::PhaseOver => 12,
        Sound::BossDown { big: false } => 13,
        Sound::BossDown { big: true } => 14,
        Sound::StageClear => 15,
        Sound::SpellCard => 16,
        Sound::SpellCaptured => 17,
        Sound::ExtraLife => 18,
        Sound::Dilation => 19,
        Sound::Ray => 20,
        Sound::Reflect => 21,
    }
}

pub fn sound_from_code(code: u32) -> Option<Sound> {
    SOUNDS.get(code as usize).copied()
}

/// Un morceau en quatre nombres : sorte, graine (deux moitiés de 32 bits,
/// qu'un nombre JavaScript porte sans perte), et boss géant ou non.
pub fn cue_code(cue: Cue) -> [u32; 4] {
    let split = |seed: u64| (seed as u32, (seed >> 32) as u32);
    match cue {
        Cue::Silence => [0, 0, 0, 0],
        Cue::Title => [1, 0, 0, 0],
        Cue::Stage(seed) => {
            let (lo, hi) = split(seed);
            [2, lo, hi, 0]
        }
        Cue::Boss { seed, big } => {
            let (lo, hi) = split(seed);
            [3, lo, hi, u32::from(big)]
        }
        Cue::Over => [4, 0, 0, 0],
    }
}

pub fn cue_from_code([kind, lo, hi, big]: [u32; 4]) -> Option<Cue> {
    let seed = u64::from(lo) | (u64::from(hi) << 32);
    Some(match kind {
        0 => Cue::Silence,
        1 => Cue::Title,
        2 => Cue::Stage(seed),
        3 => Cue::Boss {
            seed,
            big: big != 0,
        },
        4 => Cue::Over,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_round_trip() {
        for (i, &sound) in SOUNDS.iter().enumerate() {
            assert_eq!(sound_code(sound), i as u32);
            assert_eq!(sound_from_code(i as u32), Some(sound));
        }
        assert_eq!(sound_from_code(SOUNDS.len() as u32), None);
        // Oubliés un temps, ils plantaient la version web.
        for sound in [Sound::Dilation, Sound::Ray, Sound::Reflect] {
            assert_eq!(sound_from_code(sound_code(sound)), Some(sound));
        }
    }

    #[test]
    fn cues_round_trip() {
        let seed = 0xdead_beef_0123_4567;
        for cue in [
            Cue::Silence,
            Cue::Title,
            Cue::Stage(seed),
            Cue::Boss { seed, big: true },
            Cue::Boss { seed, big: false },
            Cue::Over,
        ] {
            assert_eq!(cue_from_code(cue_code(cue)), Some(cue));
        }
        assert_eq!(cue_from_code([9, 0, 0, 0]), None);
    }
}
