//! Sortie audio de la version web. Le synthé tourne dans le fil audio du
//! navigateur (`web/synth.js`, qui charge `web/synth`) : ici, on ne fait
//! que lui passer les ordres, réduits à des nombres, par `averseAudio.send`
//! (défini dans `web/index.html`).

use averse::audio::code::{cue_code, sound_code};
use averse::audio::music::Cue;
use averse::sim::Sound;
use bevy::prelude::Resource;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = averseAudio, js_name = send)]
    fn send_to_page(op: u32, a: f64, b: f64, c: f64, d: f64);
}

/// Les codes d'ordre, les mêmes que dans `web/synth.js`.
const PLAY: u32 = 0;
const CUE: u32 = 1;
const VOLUME: u32 = 2;

pub enum Order {
    Play(Sound),
    Cue(Cue),
    MusicVolume(f32),
}

#[derive(Resource)]
pub struct Audio;

impl Audio {
    pub fn send(&self, order: Order) {
        match order {
            Order::Play(sound) => send_to_page(PLAY, f64::from(sound_code(sound)), 0.0, 0.0, 0.0),
            Order::Cue(cue) => {
                let [kind, lo, hi, big] = cue_code(cue).map(f64::from);
                send_to_page(CUE, kind, lo, hi, big);
            }
            Order::MusicVolume(v) => send_to_page(VOLUME, f64::from(v), 0.0, 0.0, 0.0),
        }
    }
}

/// Le son démarre de lui-même au premier geste du joueur (règle des
/// navigateurs) : jusque-là, la page garde le morceau et le volume demandés.
pub fn start() -> Option<Audio> {
    Some(Audio)
}
