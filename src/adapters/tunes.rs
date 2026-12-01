//! The built-in music, composed here as plain samples (mono, [`SAMPLE_RATE`]).
//!
//! Pure functions: no audio device and no playback library, so they can be
//! tested and timed anywhere. They take 10 to 25 ms each, which is why the
//! audio adapter runs them once, on a background thread.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;

/// The built-in menu music: an original 8-bar loop, about 17 seconds, made
/// here from sine tones (A minor: Am F C G | Am F Dm E at 112 bpm).
pub fn menu_loop() -> Vec<f32> {
    const BPM: f32 = 112.0;
    let rate = SAMPLE_RATE as f32;
    let beat = 60.0 / BPM;
    let bars = 8;
    let total = (rate * beat * 4.0 * bars as f32) as usize;
    let mut mix = vec![0.0_f32; total];
    let midi = |note: i32| 440.0 * 2.0_f32.powf((note - 69) as f32 / 12.0);
    let mut note = |start_beats: f32, beats: f32, pitch: i32, level: f32, decay: f32| {
        let start = (start_beats * beat * rate) as usize;
        let length = (beats * beat * rate) as usize;
        let frequency = midi(pitch);
        for frame in 0..length {
            let at = start + frame;
            if at >= total {
                break;
            }
            let time = frame as f32 / rate;
            let attack = (time / 0.01).min(1.0);
            let release = ((length - frame) as f32 / (rate * 0.03)).min(1.0);
            let phase = TAU * frequency * time;
            let wave = phase.sin() + 0.3 * (2.0 * phase).sin() + 0.1 * (3.0 * phase).sin();
            mix[at] += wave * level * attack * release * (-decay * time).exp();
        }
    };
    // Chords as MIDI notes: root (bass octave), then the triad for the arpeggio.
    let chords: [(i32, [i32; 3]); 8] = [
        (45, [57, 60, 64]), // Am
        (41, [53, 57, 60]), // F
        (48, [55, 60, 64]), // C
        (43, [55, 59, 62]), // G
        (45, [57, 60, 64]), // Am
        (41, [53, 57, 60]), // F
        (50, [57, 62, 65]), // Dm
        (40, [56, 59, 64]), // E
    ];
    for (bar, (bass, triad)) in chords.iter().enumerate() {
        let at = bar as f32 * 4.0;
        note(at, 2.0, *bass, 0.22, 1.2);
        note(at + 2.0, 2.0, *bass, 0.18, 1.2);
        // Eighth-note arpeggio: up and back down the triad, an octave reach in the middle.
        let pattern = [
            triad[0],
            triad[1],
            triad[2],
            triad[0] + 12,
            triad[2],
            triad[1],
            triad[2],
            triad[1],
        ];
        for (step, pitch) in pattern.iter().enumerate() {
            note(at + step as f32 * 0.5, 0.5, *pitch, 0.07, 6.0);
        }
    }
    // The tune: (beat, length in beats, MIDI note).
    let tune: [(f32, f32, i32); 22] = [
        (0.0, 1.5, 76),
        (1.5, 0.5, 74),
        (2.0, 2.0, 72),
        (4.0, 1.0, 72),
        (5.0, 1.0, 74),
        (6.0, 2.0, 76),
        (8.0, 1.5, 79),
        (9.5, 0.5, 76),
        (10.0, 2.0, 72),
        (12.0, 1.0, 74),
        (13.0, 1.0, 71),
        (14.0, 2.0, 67),
        (16.0, 1.5, 76),
        (17.5, 0.5, 77),
        (18.0, 2.0, 76),
        (20.0, 1.0, 72),
        (21.0, 1.0, 69),
        (22.0, 2.0, 72),
        (24.0, 2.0, 74),
        (26.0, 2.0, 77),
        (28.0, 2.0, 76),
        (30.0, 2.0, 71),
    ];
    for (at, beats, pitch) in tune {
        note(at, beats, pitch, 0.11, 1.6);
    }
    let peak = mix
        .iter()
        .fold(0.0_f32, |max, s| max.max(s.abs()))
        .max(f32::EPSILON);
    for sample in &mut mix {
        *sample *= 0.32 / peak;
    }
    mix
}

/// Tempo of the in-game music. 152 was tried first and felt too rushed.
pub const BATTLE_BPM: f32 = 126.0;

/// The built-in in-game music: an original 8-bar loop at [`BATTLE_BPM`] in E minor
/// (Em C D B | Em C Am B), about 15 seconds. Four-on-the-floor kick, snare
/// on 2 and 4, eighth-note hats, a pumping bass and a staccato lead: made to
/// feel hurried.
pub fn battle_loop() -> Vec<f32> {
    const BPM: f32 = BATTLE_BPM;
    let rate = SAMPLE_RATE as f32;
    let beat = 60.0 / BPM;
    let bars = 8;
    let total = (rate * beat * 4.0 * bars as f32) as usize;
    let mut mix = vec![0.0_f32; total];
    let midi = |note: i32| 440.0 * 2.0_f32.powf((note - 69) as f32 / 12.0);
    let mut seed = 0x2545_F491_u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mut add = |start_beats: f32, seconds: f32, voice: &mut dyn FnMut(f32) -> f32| {
        let start = (start_beats * beat * rate) as usize;
        let length = (seconds * rate) as usize;
        for frame in 0..length {
            let at = start + frame;
            if at >= total {
                break;
            }
            let fade = ((length - frame) as f32 / (rate * 0.004)).min(1.0);
            mix[at] += voice(frame as f32 / rate) * fade;
        }
    };
    // Square-ish tone: odd harmonics.
    let square = |phase: f32| phase.sin() + (3.0 * phase).sin() / 3.0 + (5.0 * phase).sin() / 5.0;
    for step in 0..bars * 4 {
        let at = step as f32;
        // Kick: a falling sine thump.
        add(at, 0.16, &mut |t| {
            let pitch = 50.0 + 90.0 * (-t * 35.0).exp();
            (TAU * pitch * t).sin() * 0.55 * (-t * 18.0).exp()
        });
        // Snare on 2 and 4: noise with a short tone body.
        if step % 2 == 1 {
            add(at, 0.14, &mut |t| {
                (noise() * 0.30 + (TAU * 190.0 * t).sin() * 0.12) * (-t * 22.0).exp()
            });
        }
        // Hats on every eighth, the off-beat one a little louder and longer.
        add(at, 0.03, &mut |t| noise() * 0.07 * (-t * 120.0).exp());
        add(at + 0.5, 0.06, &mut |t| noise() * 0.10 * (-t * 60.0).exp());
    }
    // Bass: pumping eighth notes, root and octave.
    let roots = [40, 36, 38, 35, 40, 36, 33, 35]; // E C D B E C A B
    for (bar, root) in roots.iter().enumerate() {
        for eighth in 0..8 {
            let pitch = if eighth % 4 == 3 { root + 12 } else { *root };
            let frequency = midi(pitch);
            add(
                bar as f32 * 4.0 + eighth as f32 * 0.5,
                beat * 0.42,
                &mut |t| square(TAU * frequency * t) * 0.16 * (-t * 7.0).exp(),
            );
        }
    }
    // Lead: staccato sixteenths on a two-bar riff, answered in the second half.
    let riff: [i32; 16] = [64, 0, 67, 64, 71, 0, 69, 67, 64, 0, 67, 69, 71, 72, 71, 67];
    let answer: [i32; 16] = [64, 0, 67, 64, 72, 0, 71, 69, 67, 0, 64, 67, 71, 0, 66, 63];
    for bar in 0..bars {
        let line = if bar >= 4 { &answer } else { &riff };
        for (n, pitch) in line.iter().enumerate() {
            // Every other bar thins out to the on-beat sixteenths.
            if *pitch == 0 || n % 2 == 1 && bar % 2 == 1 {
                continue;
            }
            let frequency = midi(pitch + 12);
            add(bar as f32 * 4.0 + n as f32 * 0.25, beat * 0.2, &mut |t| {
                square(TAU * frequency * t) * 0.055 * (-t * 14.0).exp()
            });
        }
    }
    let peak = mix
        .iter()
        .fold(0.0_f32, |max, s| max.max(s.abs()))
        .max(f32::EPSILON);
    for sample in &mut mix {
        *sample *= 0.34 / peak;
    }
    mix
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(samples: &[f32]) -> f32 {
        samples.len() as f32 / SAMPLE_RATE as f32
    }

    #[test]
    fn the_menu_loop_is_eight_bars_and_loops_without_a_click() {
        let samples = menu_loop();
        assert!((seconds(&samples) - 8.0 * 4.0 * 60.0 / 112.0).abs() < 0.01);
        let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak <= 0.3201 && peak > 0.2, "{peak}");
        // The seam: last and first samples are both near silence.
        assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.01);
    }

    #[test]
    fn the_battle_loop_is_eight_fast_bars() {
        let samples = battle_loop();
        assert!((seconds(&samples) - 8.0 * 4.0 * 60.0 / BATTLE_BPM).abs() < 0.01);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 0.3401));
    }

    /// `TUNE_DIR=some/folder cargo test --lib export_tunes -- --ignored`
    #[test]
    #[ignore = "writes files"]
    fn export_tunes() {
        let dir = std::path::PathBuf::from(std::env::var("TUNE_DIR").expect("TUNE_DIR"));
        for (name, samples) in [("menu", menu_loop()), ("game", battle_loop())] {
            let data = (samples.len() * 2) as u32;
            let mut wav = Vec::new();
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16u32.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
            wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
            wav.extend_from_slice(&2u16.to_le_bytes());
            wav.extend_from_slice(&16u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&data.to_le_bytes());
            for s in samples {
                wav.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
            std::fs::write(dir.join(format!("tetris-io-{name}-loop.wav")), wav).unwrap();
        }
    }
}
