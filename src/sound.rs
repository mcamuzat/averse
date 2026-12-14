//! Sortie audio : le synthétiseur tourne dans son propre fil et écrit des
//! échantillons bruts dans l'entrée de `pw-cat` (PipeWire), ou d'`aplay`
//! (ALSA) à défaut. Aucune bibliothèque audio n'est liée au jeu, donc aucun
//! paquet de développement système n'est nécessaire. Sans lecteur, le jeu
//! reste muet.

use std::io::Write;
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use averse::audio::Synth;
use averse::audio::music::Cue;
use averse::sim::Sound;
use bevy::prelude::Resource;

const SAMPLE_RATE: u32 = 48_000;
/// Échantillons stéréo calculés à la fois : environ 5 ms.
const CHUNK: usize = 256;
/// Tampon du tube vers le lecteur : 8 Kio, soit environ 40 ms de son.
const PIPE_BYTES: i32 = 8 * 1024;

pub enum Order {
    Play(Sound),
    Cue(Cue),
    MusicVolume(f32),
}

#[derive(Resource)]
pub struct Audio(Sender<Order>);

impl Audio {
    pub fn send(&self, order: Order) {
        // Si le fil audio s'est arrêté, le jeu continue en silence.
        let _ = self.0.send(order);
    }
}

/// Lance le lecteur et le fil de synthèse ; `None` si aucun lecteur n'est
/// disponible.
pub fn start() -> Option<Audio> {
    let rate = SAMPLE_RATE.to_string();
    let pw_cat = Command::new("pw-cat")
        .args(["--playback", "--raw", "--format", "s16", "--channels", "2"])
        .args(["--rate", &rate, "--latency", "20ms", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let child = pw_cat
        .or_else(|_| {
            Command::new("aplay")
                .args(["-q", "-t", "raw", "-f", "S16_LE", "-c", "2"])
                .args(["-r", &rate, "--buffer-time=40000", "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        })
        .ok()?;
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || run(child, rx))
        .ok()?;
    Some(Audio(tx))
}

fn run(mut child: Child, orders: Receiver<Order>) {
    let Some(mut pipe) = child.stdin.take() else {
        return;
    };
    // Un petit tube : les sons partent sans retard perceptible.
    // SAFETY : `fcntl` sur un descripteur valide que nous possédons.
    unsafe {
        libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, PIPE_BYTES);
    }
    let mut synth = Synth::new(SAMPLE_RATE as f32);
    let mut samples = vec![0.0f32; CHUNK * 2];
    let mut bytes = Vec::with_capacity(CHUNK * 4);
    loop {
        loop {
            match orders.try_recv() {
                Ok(Order::Play(sound)) => synth.play(sound),
                Ok(Order::Cue(cue)) => synth.cue(cue),
                Ok(Order::MusicVolume(v)) => synth.set_music_volume(v),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = child.kill();
                    return;
                }
            }
        }
        synth.render(&mut samples);
        bytes.clear();
        for s in &samples {
            bytes.extend_from_slice(&((s * 32_000.0) as i16).to_le_bytes());
        }
        // L'écriture bloque quand le tube est plein : c'est l'horloge.
        if pipe.write_all(&bytes).is_err() {
            let _ = child.kill();
            return;
        }
    }
}
