//! Cached, nonblocking gameplay audio. Asset credits are in `assets/audio/README.md`.

use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;

use super::tunes;
use rodio::source::Amplify;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

const SAMPLE_RATE: NonZeroU32 = NonZeroU32::new(tunes::SAMPLE_RATE).unwrap();
// Verified from shipped Jstris replayer.js (RainforestSFXset) and game.js (loadSounds):
// comboTones = { duration: 1000 ms, spacing: 500 ms, cnt: 15 }, startTime = i * 1500 ms.
const COMBO_STEPS: usize = 15;
const COMBO_SLICE_DURATION_MS: usize = 1000;
const COMBO_SLICE_STRIDE_MS: usize = 1500;
const LOCK: &[u8] = include_bytes!("../../assets/audio/lock.mp3");
const TOP_OUT: &[u8] = include_bytes!("../../assets/audio/topout.mp3");
const COMBO_TONES: &[u8] = include_bytes!("../../assets/audio/comboTones.mp3");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    Start,
    Move,
    Rotate,
    Hold,
    HardDrop,
    Lock,
    Clear(u8),
    Combo(u32),
    PerfectClear,
    GameOver,
    /// A practice drill was missed.
    Miss,
}

/// Retains the output device and predecoded samples for the game's lifetime.
///
/// Construct this before entering the terminal's alternate screen. Missing or
/// failed audio output is silent; callers can show `available()` in settings.
pub struct Audio {
    output: Option<MixerDeviceSink>,
    stream_failed: Arc<AtomicBool>,
    sounds: SoundBank,
    music: Option<Music>,
    game_music: Option<Music>,
    scene: MusicScene,
    tunes: Tunes,
}

/// Which music should be heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MusicScene {
    Menu,
    /// A game in progress. `tension` (0 to 1) speeds the music up as the stack
    /// climbs or garbage waits.
    Game {
        tension: f32,
    },
    Silent,
}

/// A built-in tune, filled in once by the background thread that composes it.
type Tune = Arc<OnceLock<SamplesBuffer>>;

/// Tracks kept in the queue, so one ending never has to wait for the next.
const QUEUED_AHEAD: usize = 2;

/// The built-in music. Composing takes 10 to 25 ms per tune, too long for the
/// thread that reads the keys, so it happens once on a thread of its own.
struct Tunes {
    menu: Tune,
    battle: Tune,
}

impl Tunes {
    fn compose_in_background() -> Self {
        let tunes = Self {
            menu: Tune::default(),
            battle: Tune::default(),
        };
        let (menu, battle) = (Arc::clone(&tunes.menu), Arc::clone(&tunes.battle));
        std::thread::spawn(move || {
            let _ = menu.set(tune_buffer(tunes::menu_loop()));
            let _ = battle.set(tune_buffer(tunes::battle_loop()));
        });
        tunes
    }
}

fn tune_buffer(samples: Vec<f32>) -> SamplesBuffer {
    SamplesBuffer::new(std::num::NonZeroU16::MIN, SAMPLE_RATE, samples)
}

/// One music track: the player's own files when there are any, else a built-in loop.
struct Music {
    player: Player,
    /// Where a fresh player connects on restart; `None` in tests.
    mixer: Option<Mixer>,
    files: Vec<PathBuf>,
    next_file: usize,
    volume: u8,
    builtin: Tune,
    speed_step: u32,
}

impl Audio {
    pub fn new() -> Self {
        let sounds = SoundBank::new();
        let stream_failed = Arc::new(AtomicBool::new(false));
        let failed = Arc::clone(&stream_failed);
        // open_default_sink() installs stderr logging. Use the builder instead
        // so device errors and shutdown cannot corrupt the terminal display.
        let output = DeviceSinkBuilder::from_default_device()
            .ok()
            .and_then(|builder| {
                builder
                    .with_error_callback(move |_| failed.store(true, Ordering::Relaxed))
                    .open_sink_or_fallback()
                    .ok()
            })
            .map(|mut output| {
                output.log_on_drop(false);
                output
            });
        Self {
            output,
            stream_failed,
            sounds,
            music: None,
            game_music: None,
            scene: MusicScene::Silent,
            tunes: Tunes::compose_in_background(),
        }
    }

    /// Keeps the right music playing. Call it every frame: it is cheap when
    /// nothing changes, and it queues the next track when one ends.
    pub fn music(&mut self, scene: MusicScene, menu_volume: u8, game_volume: u8) {
        if !self.available() {
            return;
        }
        let Some(output) = &self.output else {
            return;
        };
        let menu = self.music.get_or_insert_with(|| {
            Music::new(
                Some(output.mixer().clone()),
                music_files(),
                Arc::clone(&self.tunes.menu),
            )
        });
        menu.update(scene == MusicScene::Menu, menu_volume);
        let game = self.game_music.get_or_insert_with(|| {
            Music::new(
                Some(output.mixer().clone()),
                game_music_files(),
                Arc::clone(&self.tunes.battle),
            )
        });
        let in_game = matches!(scene, MusicScene::Game { .. });
        // Every game starts the music from the top, at its normal speed.
        if in_game && !matches!(self.scene, MusicScene::Game { .. }) {
            game.restart();
        }
        if let MusicScene::Game { tension } = scene {
            game.set_tension(tension);
        }
        game.update(in_game, game_volume);
        self.scene = scene;
    }

    pub fn available(&self) -> bool {
        self.output.is_some() && !self.stream_failed.load(Ordering::Relaxed)
    }

    /// Mix a successful gameplay event immediately, without decoding or file I/O.
    ///
    /// Volume is a percentage: zero mutes; values above 100 clamp to 100.
    /// Clear(0) and Combo(0) are silent. Rotation/start preferences and failed
    /// action filtering belong to the runtime, not this adapter.
    pub fn play(&self, cue: SoundCue, volume: u8) {
        if !self.available() {
            return;
        }
        if let (Some(output), Some(source)) = (&self.output, self.sounds.source(cue, volume)) {
            output.mixer().add(source);
        }
    }
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Music {
    fn new(mixer: Option<Mixer>, files: Vec<PathBuf>, builtin: Tune) -> Self {
        let player = Self::fresh_player(mixer.as_ref());
        Self {
            player,
            mixer,
            files,
            next_file: 0,
            volume: u8::MAX,
            builtin,
            speed_step: 0,
        }
    }

    fn fresh_player(mixer: Option<&Mixer>) -> Player {
        let player = mixer.map_or_else(|| Player::new().0, Player::connect_new);
        player.pause();
        player
    }

    /// Back to the top of the music. Not `Player::clear`: that waits for the
    /// audio thread, which freezes the game. A new player is instant, and
    /// dropping the old one stops it without waiting.
    fn restart(&mut self) {
        self.player = Self::fresh_player(self.mixer.as_ref());
        self.speed_step = 0;
        self.volume = u8::MAX;
    }

    /// Up to 10% faster under pressure, in steps of 2% so it does not wobble.
    fn set_tension(&mut self, tension: f32) {
        let step = (tension.clamp(0.0, 1.0) * 5.0).round() as u32;
        if step != self.speed_step {
            self.speed_step = step;
            self.player.set_speed(1.0 + 0.02 * step as f32);
        }
    }

    fn update(&mut self, playing: bool, volume: u8) {
        if !playing || volume == 0 {
            if !self.player.is_paused() {
                self.player.pause();
            }
            return;
        }
        if self.volume != volume {
            self.volume = volume;
            // Music sits under the sound effects.
            self.player
                .set_volume(f32::from(volume.min(100)) / 100.0 * 0.6);
        }
        // Two tracks queued at all times: the next one starts with no gap, and
        // nothing is decoded or copied at the moment a track ends.
        while self.player.len() < QUEUED_AHEAD && self.queue_next() {}
        if self.player.is_paused() {
            self.player.play();
        }
    }

    /// Queues one more track. False when there is nothing to queue yet (the
    /// built-in tune is still being composed); the caller tries again next frame.
    fn queue_next(&mut self) -> bool {
        // The player's files in name order, one after another, then around again.
        for _ in 0..self.files.len() {
            let path = &self.files[self.next_file % self.files.len()];
            self.next_file += 1;
            if let Some(decoder) = File::open(path)
                .ok()
                .and_then(|file| Decoder::try_from(BufReader::new(file)).ok())
            {
                self.player.append(decoder);
                return true;
            }
        }
        // A clone shares the samples: nothing is composed or copied here.
        let Some(tune) = self.builtin.get() else {
            return false;
        };
        self.player.append(tune.clone());
        true
    }
}

/// Where the player can put their own menu music:
/// `~/.config/tetris-io/music` (`%APPDATA%\tetris-io\music` on Windows).
pub fn music_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("tetris-io").join("music"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|base| base.join("tetris-io").join("music"))
    }
}

fn music_files() -> Vec<PathBuf> {
    music_dir().map_or_else(Vec::new, |dir| music_files_in(&dir))
}

/// In-game music lives in the `game` folder inside the music folder.
fn game_music_files() -> Vec<PathBuf> {
    music_dir().map_or_else(Vec::new, |dir| music_files_in(&dir.join("game")))
}

fn music_files_in(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    matches!(ext.to_ascii_lowercase().as_str(), "mp3" | "ogg" | "wav")
                })
        })
        .collect();
    files.sort();
    files
}

struct SoundBank {
    start: SamplesBuffer,
    move_piece: SamplesBuffer,
    rotate: SamplesBuffer,
    hold: SamplesBuffer,
    hard_drop: SamplesBuffer,
    lock: SamplesBuffer,
    clears: [SamplesBuffer; 4],
    combos: [SamplesBuffer; COMBO_STEPS],
    perfect_clear: SamplesBuffer,
    miss: SamplesBuffer,
    game_over: SamplesBuffer,
}

impl SoundBank {
    fn new() -> Self {
        let lock = decode(LOCK, 0.36).unwrap_or_else(|| chime(&[110.0], 0.08, 0.24));
        let combos = decode_sprite(
            COMBO_TONES,
            COMBO_STEPS,
            COMBO_SLICE_STRIDE_MS,
            COMBO_SLICE_DURATION_MS,
            0.38,
        )
        .unwrap_or_else(|| {
            std::array::from_fn(|index| {
                let frequency = 392.0 * 2.0_f32.powf(index as f32 / 12.0);
                chime(&[frequency, frequency * 1.5], 0.075, 0.25)
            })
        });
        Self {
            start: chime(&[523.25, 659.25, 783.99], 0.075, 0.25),
            move_piece: chime(&[300.0], 0.018, 0.08),
            rotate: chime(&[680.0], 0.035, 0.11),
            hold: chime(&[523.25, 783.99], 0.035, 0.16),
            // Jstris RainforestSFXset leaves harddrop null, which loadSounds aliases to lock.mp3.
            hard_drop: lock.clone(),
            lock,
            clears: std::array::from_fn(|index| combos[index.min(COMBO_STEPS - 1)].clone()),
            combos,
            perfect_clear: chime(&[523.25, 659.25, 783.99, 1046.5], 0.08, 0.34),
            miss: chime(&[392.0, 311.13], 0.09, 0.22),
            game_over: decode(TOP_OUT, 0.45)
                .unwrap_or_else(|| chime(&[392.0, 293.66, 196.0], 0.12, 0.30)),
        }
    }

    fn source(&self, cue: SoundCue, volume: u8) -> Option<Amplify<SamplesBuffer>> {
        if volume == 0 {
            return None;
        }
        let sound = match cue {
            SoundCue::Start => &self.start,
            SoundCue::Move => &self.move_piece,
            SoundCue::Rotate => &self.rotate,
            SoundCue::Hold => &self.hold,
            SoundCue::HardDrop => &self.hard_drop,
            SoundCue::Lock => &self.lock,
            SoundCue::Clear(0) | SoundCue::Combo(0) => return None,
            SoundCue::Clear(lines) => &self.clears[usize::from(lines.min(4) - 1)],
            SoundCue::Combo(combo) => {
                &self.combos[(combo - 1).min(COMBO_STEPS as u32 - 1) as usize]
            }
            SoundCue::PerfectClear => &self.perfect_clear,
            SoundCue::GameOver => &self.game_over,
            SoundCue::Miss => &self.miss,
        };
        // SamplesBuffer clones share their immutable PCM allocation.
        Some(sound.clone().amplify(f32::from(volume.min(100)) / 100.0))
    }
}

fn decode(bytes: &'static [u8], peak: f32) -> Option<SamplesBuffer> {
    let decoder = Decoder::try_from(Cursor::new(bytes)).ok()?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let mut samples: Vec<f32> = decoder.collect();
    if samples.is_empty() || samples.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let maximum = samples
        .iter()
        .fold(0.0_f32, |max, sample| max.max(sample.abs()));
    if maximum == 0.0 {
        return None;
    }
    // Preserve the downloaded files verbatim; scale only the cached playback
    // samples, leaving headroom when a lock, clear and combo overlap.
    let gain = peak / maximum;
    for sample in &mut samples {
        *sample *= gain;
    }
    Some(SamplesBuffer::new(channels, sample_rate, samples))
}

fn decode_sprite<const N: usize>(
    bytes: &'static [u8],
    count: usize,
    stride_ms: usize,
    duration_ms: usize,
    peak: f32,
) -> Option<[SamplesBuffer; N]> {
    if count != N {
        return None;
    }
    let decoder = Decoder::try_from(Cursor::new(bytes)).ok()?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let mut all: Vec<f32> = decoder.collect();
    if all.is_empty() || all.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let maximum = all
        .iter()
        .fold(0.0_f32, |max, sample| max.max(sample.abs()));
    if maximum == 0.0 {
        return None;
    }
    let gain = peak / maximum;
    for sample in &mut all {
        *sample *= gain;
    }

    let ch = usize::from(channels.get());
    let sr = sample_rate.get() as usize;
    let mut slices: Vec<SamplesBuffer> = Vec::with_capacity(N);
    for idx in 0..N {
        let start_frame = idx * stride_ms * sr / 1000;
        let len_frames = duration_ms * sr / 1000;
        let start = (start_frame * ch).min(all.len());
        let end = ((start_frame + len_frames) * ch).min(all.len());
        if end <= start {
            return None;
        }
        let mut slice = all[start..end].to_vec();
        // Smooth 3ms fade-out at slice end to avoid clicks at sprite boundaries.
        let fade_frames = (sr * 3 / 1000).min(slice.len() / ch);
        let total_frames = slice.len() / ch;
        for f in 0..fade_frames {
            let factor = (fade_frames - f) as f32 / fade_frames as f32;
            let frame_idx = total_frames - fade_frames + f;
            for c in 0..ch {
                slice[frame_idx * ch + c] *= factor;
            }
        }
        slices.push(SamplesBuffer::new(channels, sample_rate, slice));
    }
    slices.try_into().ok()
}

/// Original short, decaying arpeggios, not transcriptions of Jstris assets.
fn chime(notes: &[f32], note_seconds: f32, peak: f32) -> SamplesBuffer {
    let note_samples = (SAMPLE_RATE.get() as f32 * note_seconds) as usize;
    let mut samples = Vec::with_capacity(note_samples * notes.len());
    for frequency in notes {
        for frame in 0..note_samples {
            let time = frame as f32 / SAMPLE_RATE.get() as f32;
            let progress = frame as f32 / note_samples as f32;
            let attack = (time / 0.002).min(1.0);
            let release =
                ((note_samples - 1 - frame) as f32 / (SAMPLE_RATE.get() as f32 * 0.008)).min(1.0);
            let phase = TAU * frequency * time;
            let wave = (phase.sin() + 0.25 * (phase * 2.0).sin()) / 1.25;
            samples.push(wave * peak * attack * release * (-5.0 * progress).exp());
        }
    }
    SamplesBuffer::new(std::num::NonZeroU16::MIN, SAMPLE_RATE, samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A built-in tune that is already composed.
    fn short_tune() -> Tune {
        let tune = Tune::default();
        let _ = tune.set(tune_buffer(vec![0.0; 64]));
        tune
    }

    #[test]
    fn music_waits_quietly_while_the_tune_is_still_being_composed() {
        let pending = Tune::default();
        let mut music = Music::new(None, Vec::new(), Arc::clone(&pending));
        music.update(true, 40);
        assert!(
            music.player.empty(),
            "nothing to queue yet, and no waiting for it"
        );
        let _ = pending.set(tune_buffer(vec![0.0; 64]));
        music.update(true, 40);
        assert_eq!(
            music.player.len(),
            QUEUED_AHEAD,
            "queued ahead once it is ready"
        );
    }

    #[test]
    fn music_plays_on_menus_pauses_for_games_and_follows_the_volume() {
        let mut music = Music::new(None, Vec::new(), short_tune());
        assert!(
            music.player.is_paused() && music.player.empty(),
            "silent until asked"
        );
        music.update(true, 40);
        assert!(
            !music.player.is_paused() && !music.player.empty(),
            "menu: the loop plays"
        );
        assert!((music.player.volume() - 0.24).abs() < 1e-6);
        music.update(false, 40);
        assert!(music.player.is_paused(), "game: paused");
        music.update(true, 40);
        assert!(!music.player.is_paused(), "back on the menu: resumes");
        music.update(true, 0);
        assert!(music.player.is_paused(), "volume 0: off");
        music.update(true, 100);
        assert!((music.player.volume() - 0.6).abs() < 1e-6);
    }

    #[test]
    fn unreadable_music_files_fall_back_to_the_built_in_loop() {
        let broken =
            std::env::temp_dir().join(format!("tetris-io-broken-{}.mp3", std::process::id()));
        std::fs::write(&broken, b"not audio").unwrap();
        let mut music = Music::new(None, vec![broken.clone()], short_tune());
        music.update(true, 40);
        std::fs::remove_file(&broken).unwrap();
        assert_eq!(
            music.player.len(),
            QUEUED_AHEAD,
            "the built-in tune was queued instead"
        );
    }

    #[test]
    fn tension_speeds_the_music_up_and_a_restart_resets_it() {
        let mut music = Music::new(None, Vec::new(), short_tune());
        music.update(true, 40);
        music.set_tension(0.0);
        assert!((music.player.speed() - 1.0).abs() < 1e-6);
        music.set_tension(1.0);
        assert!(
            (music.player.speed() - 1.10).abs() < 1e-6,
            "{}",
            music.player.speed()
        );
        music.set_tension(0.5);
        assert!(
            (music.player.speed() - 1.06).abs() < 1e-6,
            "{}",
            music.player.speed()
        );
        music.restart();
        assert!((music.player.speed() - 1.0).abs() < 1e-6 && music.player.empty());
        music.update(true, 40);
        assert!(
            !music.player.empty() && !music.player.is_paused(),
            "plays again after restart"
        );
    }

    #[test]
    fn the_music_folder_takes_mp3_ogg_and_wav_in_name_order() {
        let dir = std::env::temp_dir().join(format!("tetris-io-music-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["b.ogg", "a.MP3", "c.wav", "notes.txt", "cover.jpg"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let names: Vec<String> = music_files_in(&dir)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["a.MP3", "b.ogg", "c.wav"]);
    }

    fn cues() -> Vec<SoundCue> {
        let mut cues = vec![
            SoundCue::Start,
            SoundCue::Move,
            SoundCue::Rotate,
            SoundCue::Hold,
            SoundCue::HardDrop,
            SoundCue::Lock,
            SoundCue::PerfectClear,
            SoundCue::GameOver,
            SoundCue::Miss,
        ];
        cues.extend((1..=4).map(SoundCue::Clear));
        cues.extend((1..=COMBO_STEPS as u32).map(SoundCue::Combo));
        cues
    }

    #[test]
    fn bundled_rainforest_assets_decode_as_stereo_mp3() {
        for (bytes, minimum, maximum) in [
            (LOCK, Duration::from_millis(600), Duration::from_millis(800)),
            (TOP_OUT, Duration::from_secs(1), Duration::from_millis(1200)),
            (
                COMBO_TONES,
                Duration::from_secs(21),
                Duration::from_millis(22_500),
            ),
        ] {
            let sound = decode(bytes, 0.45).expect("bundled asset decodes");
            assert_eq!(sound.channels().get(), 2);
            assert_eq!(sound.sample_rate(), SAMPLE_RATE);
            assert!((minimum..=maximum).contains(&sound.total_duration().unwrap()));
            assert!(sound.len() > 1000);
        }
    }

    #[test]
    fn rainforest_combo_sprite_slices_all_fifteen_tones() {
        let slices = decode_sprite::<COMBO_STEPS>(
            COMBO_TONES,
            COMBO_STEPS,
            COMBO_SLICE_STRIDE_MS,
            COMBO_SLICE_DURATION_MS,
            0.38,
        )
        .expect("combo sprite slices cleanly");
        for (i, slice) in slices.iter().enumerate() {
            let dur = slice.total_duration().unwrap();
            assert!(
                (Duration::from_millis(850)..=Duration::from_millis(1005)).contains(&dur),
                "combo tone {i} duration {dur:?}"
            );
            let samples: Vec<f32> = slice.clone().collect();
            assert!(
                samples.iter().any(|s| s.abs() > 0.01),
                "combo tone {i} must be audible"
            );
        }
    }

    #[test]
    fn every_cue_is_audible_finite_normalized_and_short() {
        let sounds = SoundBank::new();
        for cue in cues() {
            let source = sounds.source(cue, 100).unwrap();
            let duration = source.total_duration().unwrap();
            assert!(
                (Duration::from_millis(10)..=Duration::from_secs(2)).contains(&duration),
                "{cue:?}: {duration:?}"
            );
            let samples: Vec<f32> = source.collect();
            assert!(!samples.is_empty(), "{cue:?}");
            assert!(
                samples
                    .iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 0.46),
                "{cue:?}"
            );
            assert!(samples.iter().any(|sample| sample.abs() > 0.01), "{cue:?}");
        }
    }

    #[test]
    fn zero_volume_and_empty_clear_or_combo_are_silent() {
        let sounds = SoundBank::new();
        for cue in cues() {
            assert!(sounds.source(cue, 0).is_none(), "{cue:?}");
        }
        assert!(sounds.source(SoundCue::Clear(0), 60).is_none());
        assert!(sounds.source(SoundCue::Combo(0), 60).is_none());
    }

    #[test]
    fn volume_is_linear_and_clamped_to_a_percentage() {
        let sounds = SoundBank::new();
        let samples = |volume| {
            sounds
                .source(SoundCue::Lock, volume)
                .unwrap()
                .collect::<Vec<_>>()
        };
        let full = samples(100);
        assert_eq!(samples(u8::MAX), full);
        for (quiet, full) in samples(60).into_iter().zip(full) {
            assert!((quiet - full * 0.6).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn out_of_range_counts_use_last_cached_sound() {
        let sounds = SoundBank::new();
        for (maximum, overflow) in [
            (SoundCue::Clear(4), SoundCue::Clear(u8::MAX)),
            (
                SoundCue::Combo(COMBO_STEPS as u32),
                SoundCue::Combo(u32::MAX),
            ),
        ] {
            assert_eq!(
                sounds.source(maximum, 60).unwrap().collect::<Vec<_>>(),
                sounds.source(overflow, 60).unwrap().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn disabled_or_failed_output_does_not_panic() {
        let audio = Audio {
            output: None,
            stream_failed: Arc::new(AtomicBool::new(false)),
            sounds: SoundBank::new(),
            music: None,
            game_music: None,
            scene: MusicScene::Silent,
            tunes: Tunes {
                menu: Tune::default(),
                battle: Tune::default(),
            },
        };
        assert!(!audio.available());
        for cue in cues() {
            audio.play(cue, 60);
            audio.play(cue, 0);
        }
        audio.stream_failed.store(true, Ordering::Relaxed);
        assert!(!audio.available());
        audio.play(SoundCue::GameOver, u8::MAX);
    }

    #[test]
    fn invalid_audio_falls_back_without_panicking() {
        assert!(decode(b"not audio", 0.4).is_none());
        assert!(decode(b"", 0.4).is_none());
    }

    #[test]
    fn synthesized_notes_start_and_end_without_a_step() {
        let sounds = SoundBank::new();
        for cue in [
            SoundCue::Start,
            SoundCue::Move,
            SoundCue::Rotate,
            SoundCue::Hold,
            SoundCue::PerfectClear,
            SoundCue::Miss,
        ] {
            let samples: Vec<_> = sounds.source(cue, 100).unwrap().collect();
            assert_eq!(samples.first(), Some(&0.0));
            assert_eq!(samples.last(), Some(&0.0));
        }
    }
}
