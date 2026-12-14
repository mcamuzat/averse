//! Le synthé d'Averse dans le fil audio du navigateur. `web/synth.js`
//! instancie ce module et appelle ces fonctions : des nombres en entrée, un
//! pointeur vers les échantillons en sortie, rien d'autre.

use std::cell::RefCell;

use averse::audio::Synth;
use averse::audio::code::{cue_from_code, sound_from_code};

struct State {
    synth: Synth,
    /// Échantillons stéréo entrelacés du dernier bloc rendu.
    out: Vec<f32>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut State)) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            f(state);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_new(sample_rate: f32) {
    STATE.set(Some(State {
        synth: Synth::new(sample_rate),
        out: Vec::new(),
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_play(code: u32) {
    if let Some(sound) = sound_from_code(code) {
        with(|s| s.synth.play(sound));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_cue(kind: u32, seed_lo: u32, seed_hi: u32, big: u32) {
    if let Some(cue) = cue_from_code([kind, seed_lo, seed_hi, big]) {
        with(|s| s.synth.cue(cue));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_music_volume(volume: f32) {
    with(|s| s.synth.set_music_volume(volume));
}

/// Rend `frames` échantillons stéréo et rend l'adresse du premier, dans la
/// mémoire du module. L'adresse vaut jusqu'à l'appel suivant.
#[unsafe(no_mangle)]
pub extern "C" fn synth_render(frames: u32) -> *const f32 {
    let mut ptr = std::ptr::null();
    with(|s| {
        s.out.resize(frames as usize * 2, 0.0);
        s.synth.render(&mut s.out);
        ptr = s.out.as_ptr();
    });
    ptr
}
