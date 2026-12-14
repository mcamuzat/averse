//! Sortie audio de la version web : aucune pour l'instant. `start` rend
//! `None`, et le jeu tourne muet comme sur une machine sans lecteur.

use averse::audio::music::Cue;
use averse::sim::Sound;
use bevy::prelude::Resource;

#[allow(dead_code)]
pub enum Order {
    Play(Sound),
    Cue(Cue),
    MusicVolume(f32),
}

#[derive(Resource)]
pub struct Audio;

impl Audio {
    pub fn send(&self, _order: Order) {}
}

pub fn start() -> Option<Audio> {
    None
}
