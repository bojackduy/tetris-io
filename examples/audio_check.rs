//! Brief, quiet output-device smoke check. No terminal UI or persistent state.
//! Add `music` to also hear six seconds of the menu music and of the game
//! music, calm and then under full pressure:
//! `cargo run --release --example audio_check -- music`

use std::thread;
use std::time::{Duration, Instant};

use rodio::DeviceTrait;
use rodio::cpal::traits::HostTrait;
use tetris_io::adapters::audio::{Audio, MusicScene, SoundCue};

fn main() {
    let mut audio = Audio::new();
    if !audio.available() {
        println!("Audio unavailable; gameplay will remain silent.");
        return;
    }
    let device_name = rodio::cpal::default_host()
        .default_output_device()
        .and_then(|device| device.description().ok())
        .map(|description| description.name().to_owned())
        .unwrap_or_else(|| "unnamed default device".to_owned());
    println!("Audio available: {device_name}. Playing three short cues at 30%.");
    for (cue, wait_ms) in [
        (SoundCue::Start, 320),
        (SoundCue::Lock, 720),
        (SoundCue::Combo(3), 240),
    ] {
        audio.play(cue, 30);
        thread::sleep(Duration::from_millis(wait_ms));
    }
    if std::env::args().any(|arg| arg == "music") {
        for (label, scene) in [
            ("menu music", MusicScene::Menu),
            ("game music, calm", MusicScene::Game { tension: 0.0 }),
            (
                "game music, full pressure (15% faster)",
                MusicScene::Game { tension: 1.0 },
            ),
        ] {
            println!("{label} ...");
            let until = Instant::now() + Duration::from_secs(6);
            while Instant::now() < until {
                // Called every frame, as the game does.
                audio.music(scene, 40, 40);
                thread::sleep(Duration::from_millis(16));
            }
        }
        audio.music(MusicScene::Silent, 40, 40);
    }
    println!(
        "Audio check finished. Output stream healthy: {}.",
        audio.available()
    );
}
