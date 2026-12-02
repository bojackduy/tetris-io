use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::ops::{Deref, DerefMut};
use std::time::{Duration, Instant};

use crate::adapters::audio::{Audio, MusicScene, SoundCue};
use crate::adapters::fx::{DISSOLVE_SECS, FxLevel, GameFx, dissolve, draw_ready_go};
use crate::adapters::input::{InputConfig, InputState, keycode_label};
use crate::adapters::menu::{MenuAnim, flash_slab, render_menu};
use crate::adapters::net::parse_endpoint;
use crate::adapters::net::wire::{NAME_MAX_CHARS, clean_name};
use crate::adapters::render::{
    ChatRow, OpponentSlot, PracticeView, RenderContext, ResultsView, VersusView, render_chat_row,
    render_game, render_game_over, render_pause, render_practice, render_results_overlay,
    render_versus, render_watch,
};
use crate::adapters::screens::{
    LobbyPlayer, LobbyView, PracticeMenuView, PracticeRow, SaveView, ScoreRow, ScreenAnim,
    SettingRow, render_high_scores, render_join, render_lobby, render_name_popup,
    render_practice_menu, render_save_score, render_settings, render_version_gap,
};
use crate::adapters::terminal_watch;
use crate::domain::command::Command;
use crate::domain::events::Event as GameEvent;
use crate::domain::rng::random_seed;
use crate::domain::rules::RulesConfig;
use crossterm::ExecutableCommand;
use crossterm::event::{
    self, DisableFocusChange, EnableFocusChange, Event as CrosstermEvent, KeyCode, KeyEvent,
    KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
    disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement,
};
use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::config::AppConfig;
use crate::app::storage::{HighScore, Storage};
use crate::app::versus::{NetGame, NetRoom, RoomEvent};
use crate::application::flow::{
    GAME_OVER_ITEMS, GameMode, MENU_HOST, MENU_JOIN, MENU_PRACTICE, NET_OVER_ITEMS, PAUSE_ITEMS,
    SETTINGS_ITEMS, Screen, SettingItem, clamp_u64, menu_items, menu_items_typing,
};
use crate::application::gameplay::{SinglePlayerStep, advance_single_player, frame_dt_ms};
use crate::application::model::AppState;
use crate::application::practice::{CATALOG, Goal, Hint, Phase, filter_catalog};
use crate::application::reducer::{
    GameOverIntent, JoinInputIntent, MenuIntent, NameEntryIntent, NetOverIntent, PauseIntent,
    PracticeMenuIntent, SettingsIntent, UiKey, reduce_game_over_input, reduce_join_input,
    reduce_menu_input, reduce_menu_number, reduce_name_entry_input, reduce_net_over_input,
    reduce_paused_input, reduce_practice_menu_input, reduce_settings_input,
    reduce_simple_back_input,
};
use crate::application::service::{build_pending_score, resolve_player_name};
use crate::application::session::GameSessionState;

struct GameSession {
    session: GameSessionState,
    input: InputState,
    fx: GameFx,
}

impl GameSession {
    fn new(config: &AppConfig, mode: GameMode) -> Self {
        let seed = random_seed();
        let now = Instant::now();
        let mut session = GameSessionState::new(seed, mode);
        // Practice drills come one after another: no READY / GO before each.
        if config.countdown && !matches!(mode, GameMode::Practice { .. }) {
            session.arm_countdown(now);
        }
        Self {
            session,
            fx: GameFx::new(FxLevel::from_setting(config.effects), config.shake_pct, now),
            input: InputState::new(
                InputConfig {
                    das_ms: config.das_ms,
                    arr_ms: config.arr_ms,
                    dcd_ms: config.dcd_ms,
                    frame_hz: config.ref_hz,
                },
                config.key_bindings,
            ),
        }
    }
}

impl Deref for GameSession {
    type Target = GameSessionState;

    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

impl DerefMut for GameSession {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.session
    }
}

struct App {
    storage: Storage,
    config: AppConfig,
    session: GameSession,
    /// The multiplayer room this player is in, if any.
    net: Option<NetRoom>,
    player_name: String,
    state: AppState,
    high_scores: Vec<HighScore>,
    /// A solo game has ended and its closing animation is still running.
    ending: Option<Instant>,
}

impl App {
    fn new(storage: Storage) -> io::Result<Self> {
        let config = match storage.load_config()? {
            Some(config) => config,
            None => {
                let config = AppConfig::default();
                let _ = storage.save_config(&config);
                config
            }
        };
        let session = GameSession::new(&config, GameMode::Endless);
        let player_name = storage
            .load_player_name()
            .ok()
            .flatten()
            .map(|name| clean_name(&name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Player".to_string());
        Ok(Self {
            storage,
            config,
            session,
            net: None,
            player_name,
            state: AppState::default(),
            high_scores: Vec::new(),
            ending: None,
        })
    }
}

impl Deref for App {
    type Target = AppState;

    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

struct TraceLogger {
    start: Instant,
    writer: BufWriter<File>,
}

impl TraceLogger {
    fn from_args() -> io::Result<Option<Self>> {
        let mut args = std::env::args().skip(1);
        let mut path = None;
        while let Some(arg) = args.next() {
            if arg == "--trace" {
                let next = args
                    .next()
                    .filter(|s| !s.starts_with('-'))
                    .unwrap_or_else(|| "tetris-trace.log".to_string());
                path = Some(next);
            } else if let Some(rest) = arg.strip_prefix("--trace=") {
                path = Some(rest.to_string());
            }
        }
        let Some(path) = path else {
            return Ok(None);
        };
        let file = File::create(path)?;
        Ok(Some(Self {
            start: Instant::now(),
            writer: BufWriter::new(file),
        }))
    }

    fn log(&mut self, msg: &str) {
        let ms = self.start.elapsed().as_millis();
        let _ = writeln!(self.writer, "+{ms:>7}ms {msg}");
        let _ = self.writer.flush();
    }
}

pub fn run() -> io::Result<()> {
    let mut trace = TraceLogger::from_args()?;
    let mut audio = Audio::new();
    let mut stdout = io::stdout();
    enable_raw_mode()?;
    let _cleanup = CleanupGuard;
    terminal_watch::exit_when_the_terminal_goes_away();
    stdout.execute(EnterAlternateScreen)?;
    let kitty_supported = supports_keyboard_enhancement().unwrap_or(false);
    if kitty_supported {
        stdout.execute(PushKeyboardEnhancementFlags(
            KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                // Without this, Shift+; arrives as ';' + SHIFT instead of ':'.
                | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES,
        ))?;
    }
    stdout.execute(EnableFocusChange)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    // Not `terminal.clear()`: that first asks the terminal where the cursor is and
    // gives up after two seconds, and the answer is not needed on a blank screen.
    terminal.backend_mut().clear()?;

    let storage = Storage::open_default()?;
    let mut app = App::new(storage)?;
    if let Some(logger) = trace.as_mut() {
        logger.log(&format!(
            "startup TERM={:?} TERM_PROGRAM={:?} TERM_PROGRAM_VERSION={:?} kitty_supported={} cfg(das={},arr={},hz={},dcd={},sd={},lock={},reset={})",
            std::env::var("TERM").ok(),
            std::env::var("TERM_PROGRAM").ok(),
            std::env::var("TERM_PROGRAM_VERSION").ok(),
            kitty_supported,
            app.config.das_ms,
            app.config.arr_ms,
            app.config.ref_hz,
            app.config.dcd_ms,
            app.config.soft_drop_factor,
            app.config.lock_delay_ms,
            app.config.lock_reset_limit,
        ));
    }

    // Never trust CSI ? u handshake alone: many terminals answer CSI ? u without
    // actually sending KeyEventKind::Release, which would leave held keys stuck.
    // Activate release-dependent DAS/ARR only after observing a real Release event
    // (for example, releasing Enter on the Main Menu).
    let mut observed_release = false;
    let mut last_render = Instant::now() - Duration::from_secs(1);

    // Presentation clocks: what the menu and screen changes animate from.
    let mut last_screen = app.screen;
    let mut screen_opened = Instant::now();
    let mut sel_moved = screen_opened;
    let mut sel_now = 0usize;
    let mut sel_previous = 0usize;
    let mut menu_slab = Rect::default();
    let mut last_frame: Option<Buffer> = None;
    let mut transition: Option<(Instant, Buffer)> = None;

    loop {
        // Input and simulation run independently of the terminal's rendering rate.
        let _ = event::poll(Duration::from_millis(1))?;
        let now = Instant::now();
        if observed_release {
            app.session.input.set_enhanced_input(true);
            if let Some(game) = app.net.as_mut().and_then(|room| room.game.as_mut()) {
                game.input.set_enhanced_input(true);
            }
        }

        if !matches!(app.screen, Screen::Playing) {
            app.ending = None;
        }

        let mut dirty = false;
        let mut commands = Vec::new();
        while event::poll(Duration::from_millis(0))? {
            let ev = event::read()?;
            if !matches!(
                ev,
                CrosstermEvent::Key(crossterm::event::KeyEvent {
                    kind: KeyEventKind::Release | KeyEventKind::Repeat,
                    ..
                })
            ) {
                dirty = true;
            }
            if let CrosstermEvent::Key(key) = ev
                && key.kind == KeyEventKind::Release
            {
                observed_release = true;
            }
            if let Some(logger) = trace.as_mut() {
                logger.log(&format!(
                    "ev={ev:?} observed_release={observed_release} enh={}",
                    app.session.input.enhanced_input_active()
                ));
            }
            if matches!(ev, CrosstermEvent::FocusLost) {
                app.session.input.clear_motion();
                if matches!(app.screen, Screen::Playing) {
                    app.session.pause(now);
                    app.screen = Screen::Paused { selected: 0 };
                }
                if let Some(game) = app.net.as_mut().and_then(|room| room.game.as_mut()) {
                    game.input.clear_motion();
                }
                commands.clear();
                continue;
            }
            if let CrosstermEvent::Key(key) = ev
                && key.modifiers.contains(KeyModifiers::CONTROL)
                && matches!(key.code, KeyCode::Char('c'))
            {
                app.exit = true;
                break;
            }
            // Restart: the bound key (R by default), or F4 as in Jstris. While a
            // name is typed, letters are letters, so only F4 restarts there.
            if let CrosstermEvent::Key(key) = ev
                && key.kind == KeyEventKind::Press
                && (key.code == KeyCode::F(4)
                    || (normalize_keycode(key.code)
                        == normalize_keycode(app.config.key_bindings.restart)
                        && !matches!(app.screen, Screen::NameEntry)))
                && matches!(
                    app.screen,
                    Screen::Playing
                        | Screen::Paused { .. }
                        | Screen::GameOver { .. }
                        | Screen::NameEntry
                )
            {
                if app.session.practice.is_some() {
                    // Practice keeps its session: the key retries the drill.
                    app.session.resume(now);
                    let now_ms = app.session.elapsed_ms(now);
                    let GameSessionState {
                        practice, state, ..
                    } = &mut app.session.session;
                    if let Some(run) = practice.as_mut() {
                        run.retry(state, now_ms);
                    }
                    app.screen = Screen::Playing;
                    commands.clear();
                    continue;
                }
                let mode = app.session.mode;
                app.session = GameSession::new(&app.config, mode);
                app.pending_score = None;
                app.ending = None;
                app.screen = Screen::Playing;
                audio.play(SoundCue::Start, app.config.sound_volume);
                commands.clear();
                continue;
            }
            if app.ending.is_some() {
                // The closing animation is running: Enter or Esc skips it,
                // anything else (keys still being mashed) is ignored.
                if let CrosstermEvent::Key(key) = ev
                    && key.kind == KeyEventKind::Press
                    && matches!(key.code, KeyCode::Enter | KeyCode::Esc)
                {
                    app.ending = None;
                    queue_name_entry(&mut app, now);
                }
                continue;
            }
            let App {
                storage,
                config,
                session,
                net,
                player_name,
                high_scores,
                state,
                ..
            } = &mut app;
            let AppState {
                screen,
                join_input,
                join_error,
                version_gap,
                name_input,
                pending_score,
                blitz_duration_secs,
                forty_lines_target,
                cheese_target,
                practice_search,
                practice_pack,
                menu_number,
                exit,
            } = state;
            match screen {
                Screen::Playing => {
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                        && matches!(
                            key.code,
                            KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('P')
                        )
                    {
                        session.pause(now);
                        session.input.clear_motion();
                        *screen = Screen::Paused { selected: 0 };
                        continue;
                    }
                    // Practice: Tab/Enter skips; H toggles the step-by-step outline.
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                        && !config.key_bindings.uses(key.code)
                        && session.practice.is_some()
                    {
                        if matches!(key.code, KeyCode::Tab | KeyCode::Enter) {
                            let now_ms = session.elapsed_ms(now);
                            let GameSessionState {
                                practice, state, ..
                            } = &mut session.session;
                            if let Some(run) = practice.as_mut() {
                                run.skip(state, now_ms);
                            }
                            commands.clear();
                            continue;
                        }
                        if matches!(key.code, KeyCode::Char('h' | 'H')) {
                            if let Some(run) = session.practice.as_mut() {
                                run.toggle_hint();
                            }
                            continue;
                        }
                    }
                    if observed_release {
                        session.input.set_enhanced_input(true);
                    }
                    session.input.handle_event(ev, now, &mut commands);
                }
                Screen::NetPlaying => {
                    // The open chat field takes every key; the piece keeps falling.
                    if let CrosstermEvent::Key(key) = ev
                        && net.as_mut().is_some_and(|room| chat_key(room, key))
                    {
                        continue;
                    }
                    // Enter opens the chat, and so does T unless a game key uses it.
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                        && let Some(room) = net.as_mut()
                        && (matches!(key.code, KeyCode::Enter)
                            || (matches!(key.code, KeyCode::Char('t' | 'T'))
                                && !config.key_bindings.uses(KeyCode::Char('t'))))
                    {
                        room.open_chat();
                        if let Some(game) = room.game.as_mut() {
                            // Keys held when the field opens must not stay held.
                            game.input.clear_motion();
                        }
                        continue;
                    }
                    // No pause in a live round (as in Jstris): Esc leaves the room.
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                        && matches!(key.code, KeyCode::Esc)
                    {
                        *net = None;
                        *screen = Screen::Menu { selected: 0 };
                        continue;
                    }
                    if let Some(game) = net.as_mut().and_then(|room| room.game.as_mut())
                        && !game.finished()
                    {
                        if observed_release {
                            game.input.set_enhanced_input(true);
                        }
                        game.input.handle_event(ev, now, &mut commands);
                    }
                }
                Screen::Menu { selected } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        // A number typed onto Blitz, 40 Lines or Cheese Race.
                        if reduce_menu_number(
                            *selected,
                            to_ui_key(key.code),
                            menu_number,
                            blitz_duration_secs,
                            forty_lines_target,
                            cheese_target,
                        ) {
                            continue;
                        }
                        let intent = reduce_menu_input(
                            selected,
                            to_ui_key(key.code).vim_nav(),
                            blitz_duration_secs,
                            forty_lines_target,
                            cheese_target,
                        );
                        match intent {
                            MenuIntent::None => {}
                            MenuIntent::StartMode(mode) => {
                                *net = None;
                                *session = GameSession::new(config, mode);
                                *screen = Screen::Playing;
                                audio.play(SoundCue::Start, config.sound_volume);
                            }
                            MenuIntent::Practice => {
                                let at = filter_catalog(practice_search)
                                    .iter()
                                    .position(|info| info.pack == *practice_pack)
                                    .unwrap_or(0);
                                *screen = Screen::PracticeMenu { selected: at };
                            }
                            MenuIntent::Host | MenuIntent::Join => {
                                // A room needs a name the player chose: the one saved
                                // last time, or one typed now.
                                *net = None;
                                name_input.clear();
                                if let Ok(Some(saved)) = storage.load_player_name() {
                                    name_input.push_str(&clean_name(&saved));
                                }
                                *screen = Screen::NetName {
                                    host: matches!(intent, MenuIntent::Host),
                                    refused: false,
                                };
                            }
                            MenuIntent::Scores => {
                                *high_scores = storage.fetch_high_scores(10).unwrap_or_default();
                                *screen = Screen::HighScores;
                            }
                            MenuIntent::Settings => {
                                *screen = Screen::Settings {
                                    selected: 0,
                                    capture: None,
                                };
                            }
                            MenuIntent::Quit => *exit = true,
                        }
                    }
                }
                Screen::PracticeMenu { selected } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        match reduce_practice_menu_input(
                            selected,
                            practice_search,
                            to_ui_key(key.code),
                        ) {
                            PracticeMenuIntent::None => {}
                            PracticeMenuIntent::Start(pack) => {
                                *net = None;
                                *practice_pack = pack;
                                *session = GameSession::new(config, GameMode::Practice { pack });
                                *screen = Screen::Playing;
                                audio.play(SoundCue::Start, config.sound_volume);
                            }
                            PracticeMenuIntent::BackToMenu => {
                                *screen = Screen::Menu {
                                    selected: MENU_PRACTICE,
                                };
                            }
                        }
                    }
                }
                Screen::Settings { selected, capture } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if capture.is_some() && !matches!(key.kind, KeyEventKind::Press) {
                            continue;
                        }
                        if capture.is_none() && !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        let ui_key = if capture.is_some() {
                            to_ui_key(key.code)
                        } else {
                            to_ui_key(key.code).vim_nav()
                        };
                        match reduce_settings_input(selected, capture, ui_key) {
                            SettingsIntent::None => {}
                            SettingsIntent::AdjustTiming { item, direction } => {
                                adjust_setting(config, item, direction);
                                let _ = storage.save_config(config);
                            }
                            SettingsIntent::ApplyBinding { item } => {
                                apply_binding(config, item, normalize_keycode(key.code));
                                let _ = storage.save_config(config);
                            }
                            SettingsIntent::BackToMenu => {
                                *screen = Screen::Menu { selected: 0 };
                            }
                        }
                    }
                }
                Screen::GameOver { selected } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        match reduce_game_over_input(
                            selected,
                            to_ui_key(key.code).vim_nav(),
                            GAME_OVER_ITEMS.len(),
                        ) {
                            GameOverIntent::None => {}
                            GameOverIntent::Retry => {
                                let mode = session.mode;
                                *session = GameSession::new(config, mode);
                                *screen = Screen::Playing;
                                audio.play(SoundCue::Start, config.sound_volume);
                            }
                            GameOverIntent::Menu => {
                                *screen = Screen::Menu { selected: 0 };
                            }
                            GameOverIntent::Quit => *exit = true,
                        }
                    }
                }
                Screen::NameEntry => {
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                    {
                        match reduce_name_entry_input(name_input, to_ui_key(key.code), 12) {
                            NameEntryIntent::None => {}
                            NameEntryIntent::SaveDefault => {
                                if let Some(score) = pending_score.take() {
                                    let entry = HighScore {
                                        name: "Player".to_string(),
                                        score: score.score,
                                        lines: score.lines,
                                        time_secs: score.time_secs,
                                        mode: score.mode,
                                    };
                                    let _ = storage.insert_high_score(&entry);
                                    *high_scores =
                                        storage.fetch_high_scores(10).unwrap_or_default();
                                }
                                name_input.clear();
                                *screen = Screen::GameOver { selected: 0 };
                            }
                            NameEntryIntent::Save => {
                                if let Some(score) = pending_score.take() {
                                    let entry = HighScore {
                                        name: resolve_player_name(name_input),
                                        score: score.score,
                                        lines: score.lines,
                                        time_secs: score.time_secs,
                                        mode: score.mode,
                                    };
                                    let _ = storage.insert_high_score(&entry);
                                    *high_scores =
                                        storage.fetch_high_scores(10).unwrap_or_default();
                                }
                                name_input.clear();
                                *screen = Screen::GameOver { selected: 0 };
                            }
                        }
                    }
                }
                Screen::HighScores => {
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                        && reduce_simple_back_input(to_ui_key(key.code))
                    {
                        *screen = Screen::Menu { selected: 0 };
                    }
                }
                Screen::NetName { host, refused } => {
                    let CrosstermEvent::Key(key) = ev else {
                        continue;
                    };
                    if !matches!(key.kind, KeyEventKind::Press) {
                        continue;
                    }
                    match key.code {
                        KeyCode::Enter => {
                            let name = clean_name(name_input);
                            if name.is_empty() {
                                *refused = true;
                                continue;
                            }
                            let _ = storage.save_player_name(&name);
                            *player_name = name;
                            *join_error = None;
                            if *host {
                                match NetRoom::host(player_name) {
                                    Ok(room) => {
                                        *net = Some(room);
                                        *screen = Screen::NetLobby { renaming: false };
                                    }
                                    Err(err) => {
                                        *net = None;
                                        *join_error = Some(format!("Host error: {err}"));
                                        *screen = Screen::NetJoinInput;
                                    }
                                }
                            } else {
                                join_input.clear();
                                *screen = Screen::NetJoinInput;
                            }
                        }
                        KeyCode::Esc => {
                            let selected = if *host { MENU_HOST } else { MENU_JOIN };
                            *screen = Screen::Menu { selected };
                        }
                        KeyCode::Backspace => {
                            name_input.pop();
                        }
                        KeyCode::Char(c)
                            if !c.is_control() && name_input.chars().count() < NAME_MAX_CHARS =>
                        {
                            name_input.push(c);
                            *refused = false;
                        }
                        _ => {}
                    }
                }
                Screen::NetJoinInput => {
                    if let CrosstermEvent::Key(key) = ev
                        && matches!(key.kind, KeyEventKind::Press)
                    {
                        // The update popup takes the first key, so nothing is typed by mistake.
                        if version_gap.take().is_some() {
                            continue;
                        }
                        match reduce_join_input(join_input, join_error, to_ui_key(key.code)) {
                            JoinInputIntent::None => {}
                            JoinInputIntent::BackToMenu => {
                                *screen = Screen::Menu { selected: 0 };
                            }
                            JoinInputIntent::Connect => match parse_endpoint(join_input) {
                                Ok(endpoint) => {
                                    let address = join_input.trim().to_string();
                                    *net = Some(NetRoom::join(endpoint, address, player_name));
                                    *screen = Screen::NetLobby { renaming: false };
                                }
                                Err(err) => *join_error = Some(err),
                            },
                        }
                    }
                }
                Screen::NetLobby { renaming } => {
                    let CrosstermEvent::Key(key) = ev else {
                        continue;
                    };
                    if net.as_mut().is_some_and(|room| chat_key(room, key)) {
                        continue;
                    }
                    if !matches!(key.kind, KeyEventKind::Press) {
                        continue;
                    }
                    if *renaming {
                        match key.code {
                            KeyCode::Enter => {
                                let name = clean_name(name_input);
                                if !name.is_empty() {
                                    let _ = storage.save_player_name(&name);
                                    if let Some(room) = net.as_mut() {
                                        room.rename(&name);
                                    }
                                    *player_name = name;
                                }
                                *renaming = false;
                            }
                            KeyCode::Esc => *renaming = false,
                            KeyCode::Backspace => {
                                name_input.pop();
                            }
                            KeyCode::Char(c)
                                if !c.is_control()
                                    && name_input.chars().count() < NAME_MAX_CHARS =>
                            {
                                name_input.push(c);
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Esc => {
                                *net = None;
                                *screen = Screen::Menu { selected: 0 };
                            }
                            KeyCode::Enter => {
                                if let Some(room) = net.as_ref()
                                    && room.is_host()
                                {
                                    room.request_start();
                                }
                            }
                            KeyCode::Char('n' | 'N') => {
                                name_input.clone_from(player_name);
                                *renaming = true;
                            }
                            KeyCode::Char('t' | 'T') => {
                                if let Some(room) = net.as_mut() {
                                    room.open_chat();
                                }
                            }
                            KeyCode::Char('s' | 'S') => {
                                if let Some(room) = net.as_ref() {
                                    room.toggle_spectating();
                                }
                            }
                            KeyCode::Char('b' | 'B') => {
                                if let Some(room) = net.as_mut() {
                                    room.add_bot(config);
                                }
                            }
                            KeyCode::Char('x' | 'X') => {
                                if let Some(room) = net.as_mut() {
                                    room.remove_bot();
                                }
                            }
                            KeyCode::Left
                            | KeyCode::Right
                            | KeyCode::Char('h' | 'H' | 'l' | 'L') => {
                                if let Some(room) = net.as_mut() {
                                    let up = matches!(
                                        key.code,
                                        KeyCode::Right | KeyCode::Char('l' | 'L')
                                    );
                                    room.bot_level = room.bot_level.stepped(up);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Screen::NetOver { selected } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if net.as_mut().is_some_and(|room| chat_key(room, key)) {
                            continue;
                        }
                        if !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        if matches!(key.code, KeyCode::Char('t' | 'T')) {
                            if let Some(room) = net.as_mut() {
                                room.open_chat();
                            }
                            continue;
                        }
                        match reduce_net_over_input(
                            selected,
                            to_ui_key(key.code).vim_nav(),
                            NET_OVER_ITEMS.len(),
                        ) {
                            NetOverIntent::None => {}
                            NetOverIntent::Lobby => {
                                *screen = Screen::NetLobby { renaming: false };
                            }
                            NetOverIntent::Leave => {
                                *net = None;
                                *screen = Screen::Menu { selected: 0 };
                            }
                        }
                    }
                }
                Screen::Paused { selected } => {
                    if let CrosstermEvent::Key(key) = ev {
                        if !is_press_or_repeat(key.kind) {
                            continue;
                        }
                        let ui_key = if matches!(key.kind, KeyEventKind::Repeat)
                            && matches!(
                                key.code,
                                KeyCode::Char('p') | KeyCode::Char('P') | KeyCode::Esc
                            ) {
                            UiKey::Other
                        } else {
                            to_ui_key(key.code).vim_nav()
                        };
                        match reduce_paused_input(selected, ui_key, PAUSE_ITEMS.len()) {
                            PauseIntent::None => {}
                            PauseIntent::Resume => {
                                session.resume(now);
                                *screen = Screen::Playing;
                            }
                            PauseIntent::Menu => {
                                if session.practice.is_some() {
                                    let at = filter_catalog(practice_search)
                                        .iter()
                                        .position(|info| info.pack == *practice_pack)
                                        .unwrap_or(0);
                                    *screen = Screen::PracticeMenu { selected: at };
                                } else {
                                    *screen = Screen::Menu { selected: 0 };
                                }
                            }
                            PauseIntent::Quit => *exit = true,
                        }
                    }
                }
            }
            if app.exit {
                break;
            }
        }

        if app.exit {
            break;
        }

        if let Some(at) = app.ending {
            commands.clear();
            if now.duration_since(at).as_secs_f64() >= app.session.fx.finish_secs() {
                app.ending = None;
                queue_name_entry(&mut app, now);
                dirty = true;
            }
        } else if matches!(app.screen, Screen::Playing) && app.session.ready_go(now).is_some() {
            // READY / GO: keys are tracked (a held direction is already charged
            // when play starts) but nothing reaches the game yet.
            app.session.input.repeat_commands(now, &mut commands);
            if commands.iter().any(|c| matches!(c, Command::Quit)) {
                app.session.input.clear_motion();
                app.screen = Screen::Menu { selected: 0 };
                continue;
            }
            commands.clear();
        } else if matches!(app.screen, Screen::Playing) {
            // Count manual finesse inputs before software ARR repeats are appended.
            let manual_finesse = count_finesse_inputs(&commands);
            if manual_finesse > 0 {
                app.session.state.add_finesse_inputs(manual_finesse);
            }
            app.session.input.repeat_commands(now, &mut commands);
            if commands.iter().any(|c| matches!(c, Command::Quit)) {
                app.session.input.clear_motion();
                if app.session.practice.is_some() {
                    let at = filter_catalog(&app.practice_search)
                        .iter()
                        .position(|info| info.pack == app.practice_pack)
                        .unwrap_or(0);
                    app.screen = Screen::PracticeMenu { selected: at };
                } else {
                    app.screen = Screen::Menu { selected: 0 };
                }
                continue;
            }

            let dt_ms = frame_dt_ms(&mut app.session.last_frame, now, 50);

            let rules_cfg = RulesConfig {
                gravity_ms: app.config.gravity_ms,
                soft_drop_factor: app.config.soft_drop_factor,
                lock_delay_ms: app.config.lock_delay_ms,
                lock_reset_limit: app.config.lock_reset_limit,
            };

            let soft_drop_active = app.session.input.soft_drop_active();
            let before_active = app.session.state.active;
            let before_hold = app.session.state.hold;
            let before_pieces = app.session.state.pieces_placed;
            let before_phase = app.session.practice.as_ref().map(|run| run.phase);
            if let Some(logger) = trace.as_mut()
                && !commands.is_empty()
            {
                logger.log(&format!(
                    "step dt={dt_ms}ms cmds={commands:?} sd={soft_drop_active} before=({:?},x={},y={},r={})",
                    app.session.state.active.kind,
                    app.session.state.active.x,
                    app.session.state.active.y,
                    app.session.state.active.rotation.0
                ));
            }
            match advance_single_player(
                &mut app.session,
                now,
                rules_cfg,
                dt_ms,
                &commands,
                soft_drop_active,
            ) {
                SinglePlayerStep::Continue { events } => {
                    if !events.is_empty()
                        || app.session.state.active != before_active
                        || app.session.state.hold != before_hold
                        || app.session.state.pieces_placed != before_pieces
                    {
                        dirty = true;
                    }
                    if let Some(logger) = trace.as_mut()
                        && (!commands.is_empty() || !events.is_empty())
                    {
                        logger.log(&format!(
                            "after active=({:?},x={},y={},r={}) events={events:?} pieces={}",
                            app.session.state.active.kind,
                            app.session.state.active.x,
                            app.session.state.active.y,
                            app.session.state.active.rotation.0,
                            app.session.state.pieces_placed
                        ));
                    }
                    play_events(&audio, &app.config, &events, &app.session.state);
                    // Practice: a drill was just solved, missed or dealt.
                    let phase = app.session.practice.as_ref().map(|run| run.phase);
                    if phase != before_phase {
                        dirty = true;
                        let volume = app.config.sound_volume;
                        match phase {
                            Some(Phase::Solved { .. }) => {
                                // A perfect clear has already rung this chime.
                                if !app.session.state.last_clear_was_pc {
                                    audio.play(SoundCue::PerfectClear, volume);
                                }
                            }
                            Some(Phase::Missed { .. }) => {
                                audio.play(SoundCue::Miss, volume);
                            }
                            _ => {}
                        }
                    }
                }
                SinglePlayerStep::Ended => {
                    dirty = true;
                    let won = app.session.time_up
                        || !app.session.state.game_over
                        || (matches!(app.session.mode, GameMode::Cheese { .. })
                            && app.session.state.garbage_remaining == 0);
                    audio.play(
                        if won {
                            SoundCue::PerfectClear
                        } else {
                            SoundCue::GameOver
                        },
                        app.config.sound_volume,
                    );
                    app.session.input.clear_motion();
                    app.session.fx.finish(won, now);
                    if app.session.fx.finish_secs() > 0.0 {
                        app.ending = Some(now);
                    } else {
                        queue_name_entry(&mut app, now);
                    }
                }
            }
            let GameSession { session, fx, .. } = &mut app.session;
            fx.observe(&session.state, now);
            if matches!(app.screen, Screen::NameEntry) {
                app.session.input.clear_motion();
            }
        }

        {
            let App {
                net, config, state, ..
            } = &mut app;
            let mut closed = None;
            if let Some(room) = net.as_mut() {
                for event in room.poll(config, now) {
                    dirty = true;
                    match event {
                        RoomEvent::RoundStarted => {
                            commands.clear();
                            state.screen = Screen::NetPlaying;
                            audio.play(SoundCue::Start, config.sound_volume);
                        }
                        RoomEvent::RoundEnded => {
                            if matches!(state.screen, Screen::NetPlaying) {
                                state.screen = Screen::NetOver { selected: 0 };
                            }
                        }
                        RoomEvent::Closed(reason) => closed = Some(reason),
                        RoomEvent::VersionMismatch(gap) => {
                            state.version_gap = Some(gap);
                            closed = Some(String::new());
                        }
                        RoomEvent::Changed => {}
                    }
                }
            }
            if let Some(reason) = closed {
                *net = None;
                state.join_error = Some(reason).filter(|reason| !reason.is_empty());
                state.screen = Screen::NetJoinInput;
            }
            // Joined while a round is running: watch it instead of a lobby that
            // only says "wait".
            if matches!(state.screen, Screen::NetLobby { renaming: false })
                && net
                    .as_ref()
                    .is_some_and(|room| room.watching() && room.chat_input.is_none())
            {
                state.screen = Screen::NetPlaying;
                dirty = true;
            }

            if matches!(state.screen, Screen::NetPlaying)
                && let Some(room) = net.as_mut()
            {
                let mut before_active = None;
                if let Some(game) = room.game.as_mut().filter(|game| !game.finished()) {
                    let manual_finesse = count_finesse_inputs(&commands);
                    if manual_finesse > 0 {
                        game.session.state.add_finesse_inputs(manual_finesse);
                    }
                    game.input.repeat_commands(now, &mut commands);
                    before_active = Some(game.session.state.active);
                }
                if commands.iter().any(|c| matches!(c, Command::Quit)) {
                    *net = None;
                    state.screen = Screen::Menu { selected: 0 };
                    continue;
                }
                if before_active.is_some() {
                    let events = room.step_game(config, &commands, now);
                    if let Some(game) = room.game.as_ref() {
                        if !events.is_empty() || Some(game.session.state.active) != before_active {
                            dirty = true;
                        }
                        play_events(&audio, config, &events, &game.session.state);
                    }
                }
            }
            if let Some(game) = net.as_mut().and_then(|room| room.game.as_mut()) {
                game.fx.observe(&game.session.state, now);
            }
        }

        // Render immediately on any input or piece movement (matches Jstris's
        // synchronous redraw on move); throttle only idle clock ticks to frame_ms.
        if !dirty && now.duration_since(last_render) < Duration::from_millis(app.config.frame_ms) {
            continue;
        }
        last_render = now;

        // Menu music on the pages, game music while playing, quiet on overlays.
        // Once per drawn frame is plenty; the loop itself turns a thousand times a second.
        let scene = match app.screen {
            Screen::Playing => MusicScene::Game {
                tension: app.session.state.pressure(),
            },
            Screen::NetPlaying => MusicScene::Game {
                tension: app
                    .net
                    .as_ref()
                    .and_then(|room| room.game.as_ref())
                    .filter(|game| !game.finished())
                    .map_or(0.0, |game| game.session.state.pressure()),
            },
            screen if screen.is_page() => MusicScene::Menu,
            _ => MusicScene::Silent,
        };
        audio.music(scene, app.config.music_volume, app.config.game_music_volume);

        let level = FxLevel::from_setting(app.config.effects);
        let secs = |since: Instant| now.duration_since(since).as_secs_f64();
        if std::mem::discriminant(&app.screen) != std::mem::discriminant(&last_screen) {
            // Opening or leaving a page chimes; starting a game has its own sound.
            if last_screen.is_page() && app.screen.is_page() {
                audio.play(SoundCue::Hold, app.config.sound_volume);
            }
            screen_opened = now;
            sel_moved = now;
            sel_now = selection_of(app.screen);
            sel_previous = sel_now;
            // Resuming must show the board at once.
            let resumed = matches!(app.screen, Screen::Playing)
                && matches!(last_screen, Screen::Paused { .. });
            transition = None;
            // The name popup sits over the menu: neither crumbles into the other.
            let popup = matches!(
                (last_screen, app.screen),
                (Screen::Menu { .. }, Screen::NetName { .. })
                    | (Screen::NetName { .. }, Screen::Menu { .. })
            );
            if popup {
                screen_opened = now - Duration::from_secs(10);
            }
            if level == FxLevel::Full
                && !resumed
                && !popup
                && let Some(mut old) = last_frame.take()
            {
                if matches!(last_screen, Screen::Menu { .. }) {
                    flash_slab(&mut old, menu_slab);
                }
                transition = Some((now, old));
            }
        }
        if selection_of(app.screen) != sel_now {
            sel_previous = sel_now;
            sel_now = selection_of(app.screen);
            sel_moved = now;
            // The highlight moved: a soft tick.
            audio.play(SoundCue::Move, app.config.sound_volume);
        }
        let anim = ScreenAnim {
            level,
            opened: secs(screen_opened),
            moved: secs(sel_moved),
        };
        last_screen = app.screen;
        terminal.backend_mut().execute(BeginSynchronizedUpdate)?;
        let completed = terminal.draw(|f| {
            match app.screen {
                Screen::Menu { selected } => {
                    let items = menu_items_typing(
                        app.blitz_duration_secs,
                        app.forty_lines_target,
                        app.cheese_target,
                        selected,
                        app.menu_number.as_deref(),
                    );
                    menu_slab = render_menu(
                        f,
                        &items,
                        selected,
                        MenuAnim {
                            level,
                            opened: anim.opened,
                            selected_for: anim.moved,
                            previous: sel_previous,
                        },
                    );
                }
                Screen::PracticeMenu { selected } => {
                    let filtered = filter_catalog(&app.practice_search);
                    let rows: Vec<PracticeRow> = filtered
                        .iter()
                        .map(|info| PracticeRow {
                            category: info.category.label(),
                            label: info.label,
                            goal_tag: info.goal_tag,
                            forms_tag: info.pack.form_summary(),
                            blurb: info.blurb,
                        })
                        .collect();
                    let view = PracticeMenuView {
                        query: &app.practice_search,
                        rows: &rows,
                        total: CATALOG.len(),
                        selected,
                    };
                    render_practice_menu(f, &view, anim);
                }
                Screen::Settings { selected, capture } => {
                    let rows = settings_rows(&app.config);
                    let status = match capture {
                        Some(item) => format!("PRESS A KEY FOR {}", item.label().to_uppercase()),
                        None if !audio.available() => "AUDIO UNAVAILABLE".to_string(),
                        None => "CHANGES SAVE AS YOU GO".to_string(),
                    };
                    render_settings(f, &rows, selected, capture.is_some(), &status, anim);
                }
                Screen::Playing => {
                    let ready = app.session.ready_go(now);
                    let mut ctx = single_render_ctx(&app, now);
                    ctx.hide_active = ready.is_some();
                    let rects = if let Some(run) = &app.session.practice {
                        // While a result is up there is no piece to show.
                        ctx.hide_active |= run.phase != Phase::Playing;
                        let hint = run.hint(&app.session.state);
                        let goal = match run.drill.goal {
                            Goal::Chain(steps)
                                if run.progress > 0 && run.progress < steps.len() =>
                            {
                                format!(
                                    "{} ({}/{})",
                                    run.drill.goal.label(),
                                    run.progress,
                                    steps.len()
                                )
                            }
                            other => other.label(),
                        };
                        let view = PracticeView {
                            goal: &goal,
                            note: run.drill.note,
                            result: match run.phase {
                                Phase::Playing => None,
                                Phase::Solved { .. } => Some(true),
                                Phase::Missed { .. } => Some(false),
                            },
                            finesse_fault: run.finesse_fault,
                            is_finesse: run.drill.goal == Goal::Finesse,
                            hold_first: hint == Some(Hint::Hold),
                            hint: match hint {
                                Some(Hint::Place(cells)) => Some(cells),
                                _ => None,
                            },
                            solved: run.solved,
                            streak: run.streak,
                            best: run.best_streak,
                            misses: run.misses,
                        };
                        render_practice(f, &app.session.state, ctx, view)
                    } else {
                        render_game(f, &app.session.state, ctx)
                    };
                    app.session
                        .fx
                        .draw(f.buffer_mut(), &rects, &app.session.state, now);
                    if let Some((phase, age)) = ready {
                        draw_ready_go(f.buffer_mut(), rects.board, phase, age.as_secs_f64(), level);
                    }
                }
                Screen::GameOver { selected } => {
                    let title = match app.session.mode {
                        GameMode::FortyLines { .. } => "40 LINES",
                        GameMode::Cheese { .. } => "CHEESE RACE",
                        _ => {
                            if app.session.time_up {
                                "TIME UP"
                            } else {
                                "GAME OVER"
                            }
                        }
                    };
                    let mut ctx = single_render_ctx(&app, now);
                    if let GameMode::Blitz { duration_secs } = app.session.mode {
                        ctx.time_ms = duration_secs.saturating_mul(1000);
                        ctx.time_label = "Time";
                    }
                    render_game_over(f, &app.session.state, ctx, selected, title);
                }
                Screen::NameEntry => {
                    let score = app.pending_score.as_ref();
                    render_save_score(
                        f,
                        &SaveView {
                            name: &app.name_input,
                            score: score.map_or(0, |s| s.score),
                            lines: score.map_or(0, |s| s.lines),
                            time_secs: score.map_or(0, |s| s.time_secs),
                            mode: score.map_or("", |s| s.mode.as_str()),
                        },
                        anim,
                    );
                }
                Screen::HighScores => {
                    let rows: Vec<ScoreRow> = app
                        .high_scores
                        .iter()
                        .map(|score| ScoreRow {
                            name: score.name.trim(),
                            score: score.score,
                            lines: score.lines,
                            time_secs: score.time_secs,
                            mode: &score.mode,
                        })
                        .collect();
                    render_high_scores(f, &rows, anim);
                }
                Screen::NetName { host, refused } => {
                    let items = menu_items(
                        app.blitz_duration_secs,
                        app.forty_lines_target,
                        app.cheese_target,
                    );
                    let selected = if host { MENU_HOST } else { MENU_JOIN };
                    render_menu(f, &items, selected, MenuAnim::still(selected));
                    render_name_popup(f, &app.name_input, host, refused, anim);
                }
                Screen::NetJoinInput => {
                    render_join(f, &app.join_input, app.join_error.as_deref(), anim);
                    if let Some(gap) = &app.version_gap {
                        render_version_gap(f, gap.host_newer, gap.host_app.as_deref());
                    }
                }
                Screen::NetLobby { renaming } => {
                    if let Some(room) = &app.net {
                        let players: Vec<LobbyPlayer> = room
                            .members
                            .iter()
                            .map(|member| LobbyPlayer {
                                name: &member.name,
                                wins: member.wins,
                                host: member.cid == room.host,
                                you: member.cid == room.my_cid,
                                spectator: member.spectator,
                            })
                            .collect();
                        let chat: Vec<(Option<&str>, &str)> = room
                            .chat
                            .iter()
                            .map(|line| (line.who.as_deref(), line.text.as_str()))
                            .collect();
                        let view = LobbyView {
                            connected: room.connected,
                            address: &room.address,
                            hosted_port: room.hosted_port(),
                            bot_level: room.bot_level.label(),
                            bots: room.bot_count(),
                            players: &players,
                            max_players: room.conf.max_players,
                            is_host: room.is_host(),
                            round_running: room.round_running,
                            last_winner: room.results.first().map(|row| row.name.as_str()),
                            notice: room.notice.as_deref(),
                            renaming: renaming.then_some(app.name_input.as_str()),
                            chat: &chat,
                            chat_input: room.chat_input.as_deref(),
                        };
                        render_lobby(f, &view, anim);
                    }
                }
                Screen::NetPlaying => {
                    if let Some(room) = &app.net {
                        let chat_at = if let Some(game) = &room.game {
                            let slots = opponent_slots(room, game, now);
                            let view = VersusView {
                                slots: &slots,
                                place: room.me().map_or(0, |me| me.place),
                            };
                            let ready = game.session.ready_go(now);
                            let mut ctx = net_render_ctx(&app.config, game, now);
                            ctx.hide_active = ready.is_some();
                            let rects = render_versus(f, &game.session.state, ctx, view);
                            game.fx
                                .draw(f.buffer_mut(), &rects, &game.session.state, now);
                            if let Some((phase, age)) = ready {
                                draw_ready_go(
                                    f.buffer_mut(),
                                    rects.board,
                                    phase,
                                    age.as_secs_f64(),
                                    level,
                                );
                            }
                            rects.status
                        } else {
                            // Watching: everyone's board, none of our own.
                            render_watch(f, &watch_slots(room, now), room.spectating())
                        };
                        if let Some(row) = chat_row(room, now) {
                            render_chat_row(f, chat_at, row);
                        }
                    }
                }
                Screen::NetOver { selected } => {
                    if let Some(room) = &app.net {
                        let chat_at = if let Some(game) = &room.game {
                            let slots = opponent_slots(room, game, now);
                            let view = VersusView {
                                slots: &slots,
                                place: 0,
                            };
                            let ctx = net_render_ctx(&app.config, game, now);
                            let rects = render_versus(f, &game.session.state, ctx, view);
                            // Confetti falls behind the results table, not through it.
                            game.fx
                                .draw(f.buffer_mut(), &rects, &game.session.state, now);
                            rects.status
                        } else {
                            render_watch(f, &watch_slots(room, now), room.spectating())
                        };
                        render_results_overlay(
                            f,
                            ResultsView {
                                results: &room.results,
                                my_cid: room.my_cid,
                                selected,
                                items: &NET_OVER_ITEMS,
                            },
                        );
                        if let Some(row) = chat_row(room, now) {
                            render_chat_row(f, chat_at, row);
                        }
                    }
                }
                Screen::Paused { selected } => {
                    render_pause(
                        f,
                        &app.session.state,
                        single_render_ctx(&app, now),
                        selected,
                    );
                }
            }
            if let Some((at, old)) = &transition {
                dissolve(f.buffer_mut(), old, secs(*at) / DISSOLVE_SECS);
            }
        })?;
        // Kept for the dissolve into the next screen. Not while a game runs:
        // nothing may be added to the path from a key to the screen.
        last_frame = (level == FxLevel::Full
            && !matches!(app.screen, Screen::Playing | Screen::NetPlaying))
        .then(|| completed.buffer.clone());
        if transition
            .as_ref()
            .is_some_and(|(at, _)| secs(*at) >= DISSOLVE_SECS)
        {
            transition = None;
        }
        terminal.backend_mut().execute(EndSynchronizedUpdate)?;
    }

    Ok(())
}

fn queue_name_entry(app: &mut App, now: Instant) {
    app.pending_score = Some(build_pending_score(&app.session, now));
    app.name_input.clear();
    app.screen = Screen::NameEntry;
}

fn single_render_ctx(app: &App, now: Instant) -> RenderContext {
    let (time_ms, time_label, mode_label, lines_target) = match app.session.mode {
        GameMode::Endless => (app.session.elapsed_ms(now), "Time", "ENDLESS", None),
        GameMode::Blitz { .. } => (
            app.session.remaining_ms(now).unwrap_or(0),
            "Left",
            "BLITZ",
            None,
        ),
        GameMode::FortyLines { target } => (
            app.session.elapsed_ms(now),
            "Time",
            "40 LINES",
            Some(target),
        ),
        GameMode::Cheese { .. } => (app.session.elapsed_ms(now), "Time", "CHEESE", None),
        // The clock is the current drill's.
        GameMode::Practice { .. } => (
            app.session
                .practice
                .as_ref()
                .map_or(0, |run| run.clock_ms(app.session.elapsed_ms(now))),
            "Time",
            "PRACTICE",
            None,
        ),
    };
    RenderContext {
        time_ms,
        time_label,
        enhanced_input: app.session.input.enhanced_input_active(),
        ghost: app.config.ghost,
        grid_style: app.config.grid_style,
        key_presses: app.session.input.key_presses(),
        lock_delay_ms: app.config.lock_delay_ms,
        mode_label,
        lines_target,
        hide_active: false,
        restart_key: app.config.key_bindings.restart,
    }
}

fn net_render_ctx(config: &AppConfig, game: &NetGame, now: Instant) -> RenderContext {
    RenderContext {
        time_ms: game.session.elapsed_ms(now),
        time_label: "Time",
        enhanced_input: game.input.enhanced_input_active(),
        ghost: config.ghost,
        grid_style: config.grid_style,
        key_presses: game.input.key_presses(),
        lock_delay_ms: config.lock_delay_ms,
        mode_label: "VERSUS",
        lines_target: None,
        hide_active: false,
        restart_key: config.key_bindings.restart,
    }
}

fn opponent_slots<'a>(room: &'a NetRoom, game: &NetGame, now: Instant) -> Vec<OpponentSlot<'a>> {
    let lively = game.fx.level() != FxLevel::Off;
    let since = |at: Instant| now.duration_since(at).as_secs_f32();
    room.opponents()
        .map(|member| OpponentSlot {
            hit: match game.last_hit {
                Some((cid, at)) if lively && cid == member.cid => (1.0 - since(at) / 0.3).max(0.0),
                _ => 0.0,
            },
            place_fresh: lively && member.out_at.is_some_and(|at| since(at) < 0.25),
            name: &member.name,
            matrix: member.matrix.as_ref(),
            red_bar: member.red_bar,
            playing: member.playing,
            place: member.place,
            targeted: !game.finished() && member.cid == game.target,
        })
        .collect()
}

/// Keys for the room's chat field. True when the key belonged to the field
/// (it is open), so nothing else may act on it.
fn chat_key(room: &mut NetRoom, key: KeyEvent) -> bool {
    if room.chat_input.is_none() {
        return false;
    }
    if is_press_or_repeat(key.kind) {
        match key.code {
            KeyCode::Enter => room.chat_send(),
            KeyCode::Esc => room.chat_input = None,
            KeyCode::Backspace => room.chat_backspace(),
            KeyCode::Char(c) => room.chat_type(c),
            _ => {}
        }
    }
    true
}

/// The boards a watcher sees: everyone in the round, nobody targeted.
fn watch_slots(room: &NetRoom, now: Instant) -> Vec<OpponentSlot<'_>> {
    room.opponents()
        .map(|member| OpponentSlot {
            hit: 0.0,
            place_fresh: member
                .out_at
                .is_some_and(|at| now.duration_since(at).as_secs_f32() < 0.25),
            name: &member.name,
            matrix: member.matrix.as_ref(),
            red_bar: member.red_bar,
            playing: member.playing,
            place: member.place,
            targeted: false,
        })
        .collect()
}

/// What the chat row of a round shows right now: the field while typing,
/// else the newest line while it is fresh.
fn chat_row(room: &NetRoom, now: Instant) -> Option<ChatRow<'_>> {
    if let Some(text) = room.chat_input.as_deref() {
        return Some(ChatRow::Typing(text));
    }
    room.fresh_chat(now).map(|line| ChatRow::Said {
        who: line.who.as_deref(),
        text: &line.text,
    })
}

/// The highlighted entry of screens that have one.
fn selection_of(screen: Screen) -> usize {
    match screen {
        Screen::Menu { selected }
        | Screen::PracticeMenu { selected }
        | Screen::Settings { selected, .. }
        | Screen::Paused { selected }
        | Screen::GameOver { selected }
        | Screen::NetOver { selected } => selected,
        _ => 0,
    }
}

fn count_finesse_inputs(commands: &[Command]) -> u32 {
    let mut total = 0u32;
    for cmd in commands {
        match cmd {
            Command::MoveLeft | Command::MoveRight | Command::RotateLeft | Command::RotateRight => {
                total = total.saturating_add(1);
            }
            // Verified in Jstris rotateCurrentBlock: 180 rotation adds +2 to finesse counter.
            Command::Rotate180 => {
                total = total.saturating_add(2);
            }
            _ => {}
        }
    }
    total
}

fn play_events(
    audio: &Audio,
    config: &AppConfig,
    events: &[GameEvent],
    state: &crate::domain::state::GameState,
) {
    for cue in event_sounds(
        events,
        state.combo,
        state.last_clear_was_pc,
        config.rotation_sound,
    ) {
        audio.play(cue, config.sound_volume);
    }
}

fn event_sounds(
    events: &[GameEvent],
    combo: u32,
    perfect_clear: bool,
    rotation_sound: bool,
) -> Vec<SoundCue> {
    let mut sounds = Vec::new();
    // Matches Jstris RainforestSFXset dispatch:
    // - rotation sound only when enabled (#SErot)
    // - harddrop aliases lock.mp3 once (do not double-trigger HardDrop + Lock)
    // - every line clear triggers the exact Rainforest comboTones.mp3 step (c0..c14)
    if events.contains(&GameEvent::Rotated) && rotation_sound {
        sounds.push(SoundCue::Rotate);
    }
    if events.contains(&GameEvent::HardDropped) {
        sounds.push(SoundCue::HardDrop);
    } else if events.contains(&GameEvent::Locked) {
        sounds.push(SoundCue::Lock);
    }
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::LinesCleared(_)))
    {
        if combo > 0 {
            sounds.push(SoundCue::Combo(combo));
        }
        if perfect_clear {
            sounds.push(SoundCue::PerfectClear);
        }
    }
    if events.contains(&GameEvent::GameOver) {
        sounds.push(SoundCue::GameOver);
    }
    sounds
}

fn settings_rows(config: &AppConfig) -> Vec<SettingRow> {
    let keys = config.key_bindings;
    let on_off = |on: bool| if on { "On" } else { "Off" }.to_string();
    SETTINGS_ITEMS
        .iter()
        .map(|item| {
            let value = match item {
                SettingItem::Das => config.das_ms.to_string(),
                SettingItem::Arr => config.arr_ms.to_string(),
                SettingItem::RefHz => match config.ref_hz {
                    0 => "Off (exact ms)".to_string(),
                    hz => format!("{hz} Hz"),
                },
                SettingItem::Dcd => config.dcd_ms.to_string(),
                SettingItem::SoftDropSpeed => config
                    .soft_drop_label()
                    .replace(" (", " ")
                    .replace(" cells/s)", "/s"),
                SettingItem::SoundVolume => config.sound_volume.to_string(),
                SettingItem::MusicVolume => config.music_volume.to_string(),
                SettingItem::GameMusicVolume => config.game_music_volume.to_string(),
                SettingItem::RotationSound => on_off(config.rotation_sound),
                SettingItem::Ghost => on_off(config.ghost),
                SettingItem::Grid => ["None", "Standard", "Partial", "Vertical", "Full"]
                    [usize::from(config.grid_style.min(4))]
                .to_string(),
                SettingItem::Effects => {
                    ["Off", "Calm", "Full"][usize::from(config.effects.min(2))].to_string()
                }
                SettingItem::Shake => config.shake_pct.to_string(),
                SettingItem::Countdown => on_off(config.countdown),
                SettingItem::JstrisProfile => "⏎ reset".to_string(),
                SettingItem::MoveLeft => keycode_label(keys.move_left),
                SettingItem::MoveRight => keycode_label(keys.move_right),
                SettingItem::SoftDrop => keycode_label(keys.soft_drop),
                SettingItem::RotateLeft => keycode_label(keys.rotate_left),
                SettingItem::RotateRight => keycode_label(keys.rotate_right),
                SettingItem::Rotate180 => keycode_label(keys.rotate_180),
                SettingItem::Hold => keycode_label(keys.hold),
                SettingItem::HardDrop => keycode_label(keys.hard_drop),
                SettingItem::Restart => keycode_label(keys.restart),
                SettingItem::Back => String::new(),
            };
            SettingRow {
                group: item.group(),
                label: item.label(),
                value,
                gauge: match item {
                    SettingItem::SoundVolume => Some(f32::from(config.sound_volume) / 100.0),
                    SettingItem::MusicVolume => Some(f32::from(config.music_volume) / 100.0),
                    SettingItem::GameMusicVolume => {
                        Some(f32::from(config.game_music_volume) / 100.0)
                    }
                    SettingItem::Shake => Some(f32::from(config.shake_pct) / 200.0),
                    _ => None,
                },
                adjustable: !item.is_binding()
                    && !matches!(item, SettingItem::Back | SettingItem::JstrisProfile),
            }
        })
        .collect()
}

fn adjust_setting(config: &mut AppConfig, item: SettingItem, direction: i32) {
    let delta = direction as i64;
    match item {
        SettingItem::Das => config.das_ms = clamp_u64(config.das_ms, delta * 5, 0, 1000),
        SettingItem::Arr => config.arr_ms = clamp_u64(config.arr_ms, delta, 0, 200),
        SettingItem::RefHz => {
            let rates = [0, 60, 75, 120, 144, 165, 240];
            let current = rates
                .iter()
                .position(|rate| *rate == config.ref_hz)
                .unwrap_or(1);
            config.ref_hz =
                rates[(current as i32 + direction).rem_euclid(rates.len() as i32) as usize];
        }
        SettingItem::Dcd => config.dcd_ms = clamp_u64(config.dcd_ms, delta * 5, 0, 500),
        SettingItem::SoftDropSpeed => {
            let rates = [20, 60, 120, 180, 0];
            let current = rates
                .iter()
                .position(|rate| *rate == config.soft_drop_factor)
                .unwrap_or(2);
            config.soft_drop_factor =
                rates[(current as i32 + direction).rem_euclid(rates.len() as i32) as usize];
        }
        SettingItem::SoundVolume => {
            config.sound_volume = clamp_u64(u64::from(config.sound_volume), delta * 5, 0, 100) as u8
        }
        SettingItem::MusicVolume => {
            config.music_volume = clamp_u64(u64::from(config.music_volume), delta * 5, 0, 100) as u8
        }
        SettingItem::GameMusicVolume => {
            config.game_music_volume =
                clamp_u64(u64::from(config.game_music_volume), delta * 5, 0, 100) as u8
        }
        SettingItem::RotationSound => config.rotation_sound = !config.rotation_sound,
        SettingItem::Ghost => config.ghost = !config.ghost,
        SettingItem::Grid => {
            config.grid_style = (i32::from(config.grid_style) + direction).rem_euclid(5) as u8
        }
        SettingItem::Effects => {
            config.effects = (i32::from(config.effects) + direction).rem_euclid(3) as u8
        }
        SettingItem::Shake => {
            config.shake_pct = clamp_u64(u64::from(config.shake_pct), delta * 25, 0, 200) as u8
        }
        SettingItem::Countdown => config.countdown = !config.countdown,
        SettingItem::JstrisProfile => config.apply_jstris_profile(),
        _ => {}
    }
}

fn apply_binding(config: &mut AppConfig, item: SettingItem, code: KeyCode) {
    match item {
        SettingItem::MoveLeft => config.key_bindings.move_left = code,
        SettingItem::MoveRight => config.key_bindings.move_right = code,
        SettingItem::SoftDrop => config.key_bindings.soft_drop = code,
        SettingItem::RotateLeft => config.key_bindings.rotate_left = code,
        SettingItem::RotateRight => config.key_bindings.rotate_right = code,
        SettingItem::Rotate180 => config.key_bindings.rotate_180 = code,
        SettingItem::Hold => config.key_bindings.hold = code,
        SettingItem::HardDrop => config.key_bindings.hard_drop = code,
        SettingItem::Restart => config.key_bindings.restart = code,
        _ => {}
    }
}

fn is_press_or_repeat(kind: KeyEventKind) -> bool {
    matches!(kind, KeyEventKind::Press | KeyEventKind::Repeat)
}

fn to_ui_key(code: KeyCode) -> UiKey {
    match code {
        KeyCode::Up => UiKey::Up,
        KeyCode::Down => UiKey::Down,
        KeyCode::Left => UiKey::Left,
        KeyCode::Right => UiKey::Right,
        KeyCode::Enter => UiKey::Enter,
        KeyCode::Esc => UiKey::Esc,
        KeyCode::Backspace => UiKey::Backspace,
        KeyCode::Char(c) => UiKey::Char(c),
        _ => UiKey::Other,
    }
}

fn normalize_keycode(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
        other => other,
    }
}

struct CleanupGuard;

impl Drop for CleanupGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        let _ = stdout.execute(EndSynchronizedUpdate);
        let _ = stdout.execute(DisableFocusChange);
        let _ = stdout.execute(PopKeyboardEnhancementFlags);
        let _ = disable_raw_mode();
        let _ = stdout.execute(LeaveAlternateScreen);
    }
}
