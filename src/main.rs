mod achievements;
mod audio;
mod campaign;
mod font;
mod game;
mod pad;
mod particles;
mod render;
mod save;

use audio::{AudioEngine, Sfx};
use campaign::{Mission, Objective, MISSIONS};
use game::{Axis, Fx, Game, WELL_D, WELL_H, WELL_W};
use particles::Particles;
use render::{CameraState, HudOverlay, Palette, Renderer};
use save::{Career, ScoreEntry, Settings};
use std::path::PathBuf;

const DAS: f64 = 0.16;
const ARR: f64 = 0.035;
const SHAKE_DUR: f64 = 0.35;

#[derive(Clone, Copy, PartialEq)]
enum HeldKey {
    Left,
    Right,
    Fwd,
    Back,
}

impl HeldKey {
    /// Input-space vector (screen right, screen up) for this key.
    fn base(self) -> (f32, f32) {
        match self {
            HeldKey::Left => (-1.0, 0.0),
            HeldKey::Right => (1.0, 0.0),
            HeldKey::Fwd => (0.0, 1.0),
            HeldKey::Back => (0.0, -1.0),
        }
    }
}

/// Map a screen-space direction (right, up) to grid steps, relative to the
/// camera's yaw so controls always match the viewport. Diagonal inputs step
/// both axes; sub-threshold components do nothing.
fn camera_delta(yaw: f32, sx: f32, sy_up: f32) -> (i32, i32) {
    let fx = -yaw.sin();
    let fz = -yaw.cos();
    let rx = -fz;
    let rz = fx;
    let dx = rx * sx + fx * sy_up;
    let dz = rz * sx + fz * sy_up;
    let step = |v: f32| -> i32 {
        if v > 0.5 {
            1
        } else if v < -0.5 {
            -1
        } else {
            0
        }
    };
    (step(dx), step(dz))
}

struct Held {
    key: HeldKey,
    timer: f64,
    das: bool,
    arr: f64,
}

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    Title,
    Missions,
    Intro,
    Play,
    Done,
    Failed,
    Ending,
    Settings,
}

const MENU_ITEMS: [&str; 6] = ["CAMPAIGN", "MISSIONS", "DAILY", "ENDLESS", "OPTIONS", "QUIT"];
const PAUSE_ITEMS: [&str; 4] = ["RESUME", "RESTART MISSION", "OPTIONS", "QUIT TO TITLE"];
const GHOST_LABELS: [&str; 4] = ["OFF", "20%", "35%", "50%"];
const GHOST_ALPHAS: [f32; 4] = [0.0, 0.2, 0.35, 0.5];

struct GameState {
    screen: Screen,
    game: Game,
    demo: Game,
    demo_accum: f64,
    run_start: f64,
    settings: Settings,
    settings_sel: usize,
    menu_sel: usize,
    mission: Option<usize>,
    mission_time: f64,
    mission_b2b: u64,
    pause_sel: usize,
    settings_return: bool,
    daily: bool,
    daily_day: u64,
    surge_warned: bool,
    missions_sel: usize,
    cam_dist_target: f32,
    last_update_screen: Screen,
    pad_repeat: f64,
    ach: u32,
    last_drawn_screen: Screen,
    screen_t0: f64,
    campaign: save::CampaignProgress,
    pad_prev: u16,
    stick_accum: f64,
    career: Career,
    top5: Vec<ScoreEntry>,
    renderer: Renderer,
    camera: CameraState,
    particles: Particles,
    audio: AudioEngine,
    shake_amp: f32,
    shake_time: f64,
    shake: [f32; 2],
    dragging: bool,
    last_mouse: (f32, f32),
    last_time: f64,
    shift_held: bool,
    held: Vec<Held>,
    high_score: u64,
    fxview: render::FxView,
    muted: bool,
}

/// Per-level atmosphere presets.
fn palette_for_idx(i: usize) -> Palette {
    const PAL: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([0.075, 0.045, 0.130], [0.010, 0.016, 0.045], [0.030, 0.038, 0.068]),
        ([0.030, 0.100, 0.120], [0.005, 0.030, 0.050], [0.020, 0.060, 0.070]),
        ([0.140, 0.050, 0.030], [0.040, 0.010, 0.010], [0.070, 0.030, 0.020]),
        ([0.040, 0.120, 0.050], [0.010, 0.040, 0.020], [0.020, 0.060, 0.030]),
        ([0.130, 0.100, 0.020], [0.040, 0.030, 0.010], [0.060, 0.050, 0.020]),
        ([0.100, 0.030, 0.140], [0.030, 0.010, 0.050], [0.050, 0.020, 0.070]),
    ];
    let (sky_a, sky_b, fogc) = PAL[i % PAL.len()];
    Palette {
        sky_a,
        sky_b,
        fogc,
    }
}

fn palette_for(level: u32) -> Palette {
    palette_for_idx((level.saturating_sub(1)) as usize)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn high_score_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| {
        PathBuf::from(d.as_os_str()).join("tetris3d").join("highscore.txt")
    })
}

fn load_high_score() -> u64 {
    high_score_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn save_high_score(v: u64) {
    if let Some(p) = high_score_path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, v.to_string());
    }
}

impl GameState {
    fn new() -> Self {
        let ctx = miniquad::window::new_rendering_backend();
        let settings = save::load_settings();
        let audio = AudioEngine::new();
        audio.set_sfx_volume(settings.sfx_vol);
        audio.set_music(settings.music);
        Self {
            screen: Screen::Title,
            game: Game::new(),
            demo: Game::new(),
            demo_accum: 0.0,
            run_start: miniquad::date::now(),
            settings,
            settings_sel: 0,
            menu_sel: 0,
            mission: None,
            mission_time: 0.0,
            mission_b2b: 0,
            pause_sel: 0,
            settings_return: false,
            daily: false,
            daily_day: 0,
            surge_warned: false,
            missions_sel: 0,
            cam_dist_target: 30.0,
            last_update_screen: Screen::Title,
            pad_repeat: 0.0,
            ach: achievements::load(),
            last_drawn_screen: Screen::Title,
            screen_t0: miniquad::date::now(),
            campaign: save::load_campaign(),
            pad_prev: 0,
            stick_accum: 0.0,
            career: save::load_career(),
            top5: save::load_top5(),
            renderer: Renderer::new(ctx),
            camera: CameraState {
                yaw: std::f32::consts::FRAC_PI_4,
                pitch: 0.42,
                dist: 30.0,
            },
            particles: Particles::new(),
            audio,
            shake_amp: 0.0,
            shake_time: 0.0,
            shake: [0.0, 0.0],
            dragging: false,
            last_mouse: (0.0, 0.0),
            last_time: miniquad::date::now(),
            shift_held: false,
            held: Vec::new(),
            high_score: load_high_score(),
            fxview: render::FxView::default(),
            muted: false,
        }
    }

    fn mission(&self) -> Option<&'static Mission> {
        self.mission.map(|i| &MISSIONS[i])
    }

    fn rules(&self) -> campaign::Rules {
        let mut r = match self.mission() {
            Some(m) => m.rules,
            None if self.daily => campaign::daily_config(self.daily_day).1,
            None => campaign::Rules::default(),
        };
        if self.mission().is_some() && self.campaign.loops > 0 {
            r.gravity += 0.25 * self.campaign.loops as f64;
        }
        r
    }

    fn active_objective(&self) -> Option<Objective> {
        if let Some(m) = self.mission() {
            return Some(m.objective);
        }
        if self.daily {
            return Some(campaign::daily_config(self.daily_day).0);
        }
        None
    }

    fn active_obstacles(&self) -> &'static [[i32; 3]] {
        if let Some(m) = self.mission() {
            return m.obstacles;
        }
        if self.daily {
            return campaign::daily_config(self.daily_day).3;
        }
        &[]
    }

    fn active_palette(&self) -> usize {
        if let Some(m) = self.mission() {
            return m.palette;
        }
        if self.daily {
            return campaign::daily_config(self.daily_day).2;
        }
        0
    }

    fn active_title(&self) -> String {
        if let Some(m) = self.mission() {
            if self.campaign.loops > 0 {
                return format!("{} NG+", m.title);
            }
            return m.title.to_string();
        }
        if self.daily {
            return format!("DAILY {}", self.daily_day);
        }
        String::new()
    }

    fn start_daily(&mut self) {
        self.daily = true;
        self.mission = None;
        self.daily_day = unix_now() / 86400;
        self.mission_time = 0.0;
        self.mission_b2b = 0;
        self.screen = Screen::Intro;
        self.audio.play(Sfx::Ui);
    }

    fn start_mission(&mut self, idx: usize) {
        self.mission = Some(idx);
        self.daily = false;
        self.mission_time = 0.0;
        self.mission_b2b = 0;
        self.camera.dist = 34.0;
        self.screen = Screen::Intro;
        self.audio.play(Sfx::Ui);
    }

    fn begin_play(&mut self) {
        self.game = Game::new();
        self.game.apply_obstacles(self.active_obstacles());
        if self.rules().big {
            self.game.set_big_pieces(true);
        }
        self.mission_time = 0.0;
        self.mission_b2b = 0;
        self.pause_sel = 0;
        self.camera.dist = 30.0;
        self.run_start = miniquad::date::now();
        self.particles.list.clear();
        self.fxview = render::FxView::default();
        self.screen = Screen::Play;
        self.audio.play(Sfx::Ui);
    }

    fn start_endless(&mut self) {
        self.mission = None;
        self.daily = false;
        self.begin_play();
    }

    fn mission_progress(&self) -> u64 {
        match self.active_objective() {
            None => 0,
            Some(Objective::ClearLayers(_)) => self.game.lines,
            Some(Objective::Score(_)) => self.game.score,
            Some(Objective::Survive(_)) => self.mission_time as u64,
            Some(Objective::Perfect(_)) => self.game.perfects as u64,
            Some(Objective::Combo(_)) => self.game.max_combo as u64,
            Some(Objective::B2B(_)) => self.mission_b2b,
        }
    }

    fn objective_line(&self) -> String {
        match self.active_objective() {
            None => String::new(),
            Some(o) => {
                let goal = o.goal();
                let done = self.mission_progress();
                match o {
                    Objective::Survive(_) => format!(
                        "SURVIVE: {}s / {}s",
                        (goal - done.min(goal)),
                        goal
                    ),
                    _ => format!("{}: {} / {}", o.label(), done.min(goal), goal),
                }
            }
        }
    }

    fn rotate(&mut self, axis: Axis, dir: i32) {
        if self.game.rotate(axis, dir) {
            self.fxview.rot_axis = Some(axis);
            self.fxview.rot_dir = dir;
            self.fxview.rot_t0 = miniquad::date::now();
            self.audio.play(Sfx::Rotate);
        }
    }

    /// (axis, clockwise dir) for a spin about the axis normal to the current
    /// viewport: whichever world axis is closest to the camera's view line,
    /// signed so RB reads clockwise from the player's side.
    fn spin_axis(&self) -> (Axis, i32) {
        let yaw = self.camera.yaw;
        let p = self.camera.pitch;
        let ox = yaw.sin() * p.cos();
        let oy = p.sin();
        let oz = yaw.cos() * p.cos();
        let (axis, comp) = if oy.abs() >= ox.abs() && oy.abs() >= oz.abs() {
            (Axis::Y, oy)
        } else if ox.abs() >= oz.abs() {
            (Axis::X, ox)
        } else {
            (Axis::Z, oz)
        };
        // rotate(axis, +1) is CCW seen from the +axis side; comp tells which
        // side of that axis the player sits on
        let cw = if comp > 0.0 { -1 } else { 1 };
        (axis, cw)
    }

    fn try_hold(&mut self) {
        if !self.rules().hold {
            return;
        }
        if self.game.hold_swap() {
            self.audio.play(Sfx::Hold);
        }
    }

    fn confirm(&mut self) {
        match self.screen {
            Screen::Title => match self.menu_sel {
                0 => {
                    let next = self.campaign.next_mission();
                    self.start_mission(next);
                }
                1 => {
                    self.missions_sel = self.campaign.next_mission();
                    self.screen = Screen::Missions;
                    self.audio.play(Sfx::Ui);
                }
                2 => self.start_daily(),
                3 => self.start_endless(),
                4 => {
                    self.screen = Screen::Settings;
                    self.settings_sel = 0;
                    self.audio.play(Sfx::Ui);
                }
                _ => miniquad::window::order_quit(),
            },
            Screen::Missions => {
                let sel = self.missions_sel;
                if sel < self.campaign.unlocked {
                    self.start_mission(sel);
                } else {
                    self.audio.play(Sfx::Ui);
                }
            }
            Screen::Intro => self.begin_play(),
            Screen::Done => {
                if let Some(idx) = self.mission {
                    if idx + 1 >= MISSIONS.len() {
                        self.screen = Screen::Ending;
                        self.audio.play(Sfx::Perfect);
                    } else {
                        self.start_mission(idx + 1);
                    }
                }
            }
            Screen::Failed => self.begin_play(),
            Screen::Ending => {
                self.screen = Screen::Title;
                self.audio.play(Sfx::Ui);
            }
            _ => {}
        }
    }

    fn go_back(&mut self) {
        match self.screen {
            Screen::Settings => {
                save::save_settings(&self.settings);
                self.screen = if self.settings_return {
                    Screen::Play
                } else {
                    Screen::Title
                };
                self.settings_return = false;
                self.audio.play(Sfx::Ui);
            }
            Screen::Missions | Screen::Intro | Screen::Done | Screen::Failed | Screen::Ending => {
                self.screen = Screen::Title;
                self.audio.play(Sfx::Ui);
            }
            Screen::Play => {
                self.screen = Screen::Title;
                self.audio.play(Sfx::Ui);
            }
            _ => {}
        }
    }

    /// (axis, dir) for a tilt about the world axis closest to the camera's
    /// right vector, so X/Y tips read consistently relative to the viewport
    /// at any orbit angle.
    fn tilt_axis_rel(&self) -> (Axis, i32) {
        let yaw = self.camera.yaw;
        let rx = yaw.cos();
        let rz = -yaw.sin();
        let (axis, comp) = if rx.abs() >= rz.abs() {
            (Axis::X, rx)
        } else {
            (Axis::Z, rz)
        };
        let dir = if comp > 0.0 { 1 } else { -1 };
        (axis, dir)
    }

    fn win_mission(&mut self) {
        if self.daily {
            let best = save::load_daily_best(self.daily_day);
            if self.game.score > best {
                save::save_daily_best(self.daily_day, self.game.score);
                self.fxview.popups.push(render::Popup {
                    pos: [WELL_W as f32 / 2.0, WELL_H as f32 - 4.0, WELL_D as f32 / 2.0],
                    text: "NEW DAILY BEST".to_string(),
                    t0: miniquad::date::now(),
                });
            }
            self.screen = Screen::Done;
            self.audio.play(Sfx::LevelUp);
            return;
        }
        if let Some(idx) = self.mission {
            self.campaign.mark_cleared(idx);
            save::save_campaign(&self.campaign);
            match idx {
                5 => self.unlock(4),
                6 => self.unlock(7),
                11 => {
                    self.unlock(5);
                    if self.campaign.loops == 0 {
                        self.campaign.loops = 1;
                        save::save_campaign(&self.campaign);
                        self.screen = Screen::Ending;
                        self.audio.play(Sfx::Perfect);
                        return;
                    }
                }
                _ => {}
            }
        }
        self.screen = Screen::Done;
        self.audio.play(Sfx::LevelUp);
    }

    /// Poll the gamepad once per frame and translate edges into actions.
    fn poll_pad(&mut self, dt: f64) {
        let Some(gp) = pad::poll() else {
            return;
        };
        let now = gp.buttons;
        let down = pad::pressed(now, self.pad_prev);
        self.pad_prev = now;

        let rx = pad::stick_axis(gp.thumb_rx);
        let ry = pad::stick_axis(gp.thumb_ry);
        if rx != 0.0 || ry != 0.0 {
            self.camera.yaw -= rx * dt as f32 * 2.2;
            self.camera.pitch = (self.camera.pitch - ry * dt as f32 * 1.6).clamp(-1.57, 1.57);
        }
        // triggers zoom: left trigger out, right trigger in, proportional
        let lt = gp.left_trigger as f32 / 255.0;
        let rt = gp.right_trigger as f32 / 255.0;
        if lt > 0.05 || rt > 0.05 {
            self.cam_dist_target = (self.cam_dist_target
                * (1.0 + (lt - rt) * dt as f32 * 1.4))
                .clamp(10.0, 70.0);
        }

        if self.screen == Screen::Play && !self.game.game_over && !self.game.paused {
            let lx = pad::stick_axis(gp.thumb_lx);
            let lz = pad::stick_axis(gp.thumb_ly);
            let mag = lx.abs().max(lz.abs());
            self.stick_accum += dt;
            // analog repeat: deeper tilt moves faster, still camera-relative
            let interval: f64 = (0.16 - 0.12 * mag).max(0.04) as f64;
            if mag > 0.35 && self.stick_accum >= interval {
                self.stick_accum = 0.0;
                let sy = if self.settings.stick_y_invert { -lz } else { lz };
                let (mx, mz) = camera_delta(self.camera.yaw, lx, sy);
                self.game.move_by(mx, 0, mz);
            }
        }

        // held d-pad directions glide, camera-relative
        let held_dpad =
            (pad::BTN_DPAD_LEFT | pad::BTN_DPAD_RIGHT | pad::BTN_DPAD_UP | pad::BTN_DPAD_DOWN)
                & now;
        if held_dpad != 0
            && self.screen == Screen::Play
            && !self.game.game_over
            && !self.game.paused
        {
            self.pad_repeat += dt;
            if self.pad_repeat >= 0.085 {
                self.pad_repeat = 0.0;
                let (sx, sy) = if held_dpad & pad::BTN_DPAD_LEFT != 0 {
                    (-1.0, 0.0)
                } else if held_dpad & pad::BTN_DPAD_RIGHT != 0 {
                    (1.0, 0.0)
                } else if held_dpad & pad::BTN_DPAD_UP != 0 {
                    (0.0, 1.0)
                } else {
                    (0.0, -1.0)
                };
                let (mx, mz) = camera_delta(self.camera.yaw, sx, sy);
                self.game.move_by(mx, 0, mz);
            }
        } else {
            self.pad_repeat = 0.0;
        }
        if down == 0 {
            return;
        }
        if down & pad::BTN_START != 0 && self.screen == Screen::Play {
            self.game.paused = !self.game.paused;
            self.audio.play(Sfx::Ui);
        }
        match self.screen {
            Screen::Missions => {
                if down & pad::BTN_DPAD_UP != 0 {
                    self.missions_sel = (self.missions_sel + MISSIONS.len() - 1) % MISSIONS.len();
                }
                if down & pad::BTN_DPAD_DOWN != 0 {
                    self.missions_sel = (self.missions_sel + 1) % MISSIONS.len();
                }
                if down & pad::BTN_A != 0 {
                    self.confirm();
                }
                if down & (pad::BTN_B | pad::BTN_BACK) != 0 {
                    self.go_back();
                }
            }
            Screen::Title | Screen::Intro | Screen::Done | Screen::Failed | Screen::Ending => {
                if down & pad::BTN_A != 0 {
                    self.confirm();
                }
                if down & (pad::BTN_B | pad::BTN_BACK) != 0 && self.screen != Screen::Title {
                    self.go_back();
                }
                if self.screen == Screen::Title {
                    if down & (pad::BTN_DPAD_UP | pad::BTN_LTHUMB) != 0 {
                        self.menu_sel =
                            (self.menu_sel + MENU_ITEMS.len() - 1) % MENU_ITEMS.len();
                    }
                    if down & (pad::BTN_DPAD_DOWN | pad::BTN_RTHUMB) != 0 {
                        self.menu_sel = (self.menu_sel + 1) % MENU_ITEMS.len();
                    }
                }
            }
            Screen::Settings => {
                if down & pad::BTN_DPAD_UP != 0 {
                    self.settings_sel = (self.settings_sel + 7) % 8;
                }
                if down & pad::BTN_DPAD_DOWN != 0 {
                    self.settings_sel = (self.settings_sel + 1) % 8;
                }
                if down & (pad::BTN_A | pad::BTN_X | pad::BTN_Y | pad::BTN_LB | pad::BTN_RB) != 0 {
                    self.change_setting(self.settings_sel);
                }
                if down & pad::BTN_B != 0 {
                    self.go_back();
                }
            }
            Screen::Play => {
                if self.game.paused {
                    if down & pad::BTN_DPAD_UP != 0 {
                        self.pause_sel = (self.pause_sel + 3) % PAUSE_ITEMS.len();
                    }
                    if down & pad::BTN_DPAD_DOWN != 0 {
                        self.pause_sel = (self.pause_sel + 1) % PAUSE_ITEMS.len();
                    }
                    if down & pad::BTN_A != 0 {
                        self.pause_action();
                    }
                    if down & (pad::BTN_B | pad::BTN_BACK) != 0 {
                        self.game.paused = false;
                        self.audio.play(Sfx::Ui);
                    }
                } else if self.game.game_over {
                    if down & pad::BTN_A != 0 {
                        self.confirm();
                    }
                } else {
                    if down & pad::BTN_A != 0 {
                        self.game.hard_drop();
                    }
                    if down & pad::BTN_X != 0 {
                        let (ax, d) = self.tilt_axis_rel();
                        self.rotate(ax, d);
                    }
                    if down & pad::BTN_Y != 0 {
                        let (ax, d) = self.tilt_axis_rel();
                        self.rotate(ax, -d);
                    }
                    if down & pad::BTN_LB != 0 {
                        // CW about the viewport normal
                        let (ax, cw) = self.spin_axis();
                        self.rotate(ax, cw);
                    }
                    if down & pad::BTN_RB != 0 {
                        // CCW about the viewport normal
                        let (ax, cw) = self.spin_axis();
                        self.rotate(ax, -cw);
                    }
                    if down & pad::BTN_B != 0 {
                        self.try_hold();
                    }
                    if down & pad::BTN_DPAD_LEFT != 0 {
                        let (mx, mz) = camera_delta(self.camera.yaw, -1.0, 0.0);
                        self.game.move_by(mx, 0, mz);
                    }
                    if down & pad::BTN_DPAD_RIGHT != 0 {
                        let (mx, mz) = camera_delta(self.camera.yaw, 1.0, 0.0);
                        self.game.move_by(mx, 0, mz);
                    }
                    if down & pad::BTN_DPAD_UP != 0 {
                        let (mx, mz) = camera_delta(self.camera.yaw, 0.0, 1.0);
                        self.game.move_by(mx, 0, mz);
                    }
                    if down & pad::BTN_DPAD_DOWN != 0 {
                        let (mx, mz) = camera_delta(self.camera.yaw, 0.0, -1.0);
                        self.game.move_by(mx, 0, mz);
                    }
                }
            }
        }
    }

    fn unlock(&mut self, id: usize) {
        if achievements::grant(&mut self.ach, id) {
            self.fxview.popups.push(render::Popup {
                pos: [WELL_W as f32 / 2.0, WELL_H as f32 - 4.0, WELL_D as f32 / 2.0],
                text: format!("ACHIEVEMENT: {}", achievements::NAMES[id]),
                t0: miniquad::date::now(),
            });
            self.audio.play(Sfx::LevelUp);
        }
    }

    fn add_shake(&mut self, amp: f32) {
        if !self.settings.shake || self.settings.reduce_motion {
            return;
        }
        self.shake_amp = self.shake_amp.max(amp);
        self.shake_time = SHAKE_DUR;
    }

    fn pause_action(&mut self) {
        match self.pause_sel {
            0 => self.game.paused = false,
            1 => self.begin_play(),
            2 => {
                self.settings_return = true;
                self.screen = Screen::Settings;
                self.settings_sel = 0;
            }
            _ => {
                self.game.paused = false;
                self.screen = Screen::Title;
            }
        }
        self.audio.play(Sfx::Ui);
    }

    fn change_setting(&mut self, idx: usize) {
        match idx {
            0 => self.settings.shake = !self.settings.shake,
            1 => {
                self.settings.music = !self.settings.music;
                self.audio.set_music(self.settings.music);
            }
            2 => {
                self.settings.sfx_vol = match self.settings.sfx_vol {
                    0 => 25,
                    25 => 50,
                    50 => 70,
                    70 => 100,
                    _ => 0,
                };
                self.audio.set_sfx_volume(self.settings.sfx_vol);
            }
            3 => self.settings.surge = !self.settings.surge,
            4 => self.settings.contrast = !self.settings.contrast,
            5 => self.settings.reduce_motion = !self.settings.reduce_motion,
            6 => self.settings.ghost = (self.settings.ghost + 1) % 4,
            _ => self.settings.stick_y_invert = !self.settings.stick_y_invert,
        }
        self.audio.play(Sfx::Ui);
        save::save_settings(&self.settings);
    }

    fn record_run(&mut self) {
        let score = self.game.score;
        let level = self.game.level;
        if score >= 50000 {
            self.unlock(6);
        }
        if score > self.high_score {
            self.high_score = score;
            save_high_score(score);
        }
        self.career.runs += 1;
        self.career.lines += self.game.lines;
        self.career.perfects += self.game.perfects as u64;
        self.career.surges += self.game.surges as u64;
        self.career.seconds += (miniquad::date::now() - self.run_start).max(0.0) as u64;
        save::save_career(&self.career);
        save::push_top5(
            &mut self.top5,
            ScoreEntry {
                score,
                level,
                when: unix_now(),
            },
        );
        save::save_top5(&self.top5);
    }

    fn drain_fx_events(&mut self, fx: Vec<Fx>) {
        let now = miniquad::date::now();
        for e in fx {
            match e {
                Fx::Lock { cells, color } => {
                    self.audio.play(Sfx::Lock);
                    self.add_shake(0.22);
                    let colors = vec![color; cells.len()];
                    self.fxview.pops.push(render::Pop {
                        cells: cells.clone(),
                        colors,
                        t0: now,
                    });
                    for [x, y, z] in cells {
                        self.particles.burst(
                            [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5],
                            color,
                            16,
                            3.2,
                            0.30,
                        );
                    }
                }
                Fx::Clear {
                    layers,
                    colors,
                    cells,
                    points,
                    combo,
                    b2b,
                } => {
                    self.audio.play(Sfx::Clear);
                    // attract-mode bot clears do not count toward achievements
                    if self.screen != Screen::Title {
                        self.unlock(0);
                        if combo >= 5 {
                            self.unlock(2);
                        }
                        if self.game.b2b >= 3 {
                            self.unlock(3);
                        }
                    }
                    self.add_shake(0.45 + 0.25 * layers.len() as f32);
                    self.fxview.kick_t0 = now;
                    self.fxview.vapor.push(render::Pop {
                        cells: cells.clone(),
                        colors: colors.clone(),
                        t0: now,
                    });
                    let mut ci = 0usize;
                    for &[x, y, z] in &cells {
                        let col = colors.get(ci).copied().unwrap_or([1.0, 1.0, 1.0]);
                        ci += 1;
                        self.particles.burst(
                            [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5],
                            col,
                            6,
                            4.5,
                            0.30,
                        );
                    }
                    let ly = layers.iter().min().copied().unwrap_or(0);
                    self.fxview.popups.push(render::Popup {
                        pos: [WELL_W as f32 / 2.0, ly as f32 + 1.5, WELL_D as f32 / 2.0],
                        text: format!("+{points}"),
                        t0: now,
                    });
                    if combo > 1 {
                        self.fxview.popups.push(render::Popup {
                            pos: [WELL_W as f32 / 2.0, ly as f32 + 4.0, WELL_D as f32 / 2.0],
                            text: format!("COMBO x{combo}"),
                            t0: now + 0.05,
                        });
                    }
                    if b2b {
                        self.fxview.popups.push(render::Popup {
                            pos: [WELL_W as f32 / 2.0, ly as f32 + 6.5, WELL_D as f32 / 2.0],
                            text: "BACK-TO-BACK!".to_string(),
                            t0: now + 0.10,
                        });
                        self.mission_b2b += 1;
                    }
                }
                Fx::Perfect => {
                    self.audio.play(Sfx::Perfect);
                    if self.screen != Screen::Title {
                        self.unlock(1);
                    }
                    self.add_shake(0.8);
                    self.fxview.kick_t0 = now;
                    let gold = [1.00, 0.80, 0.35];
                    self.fxview.popups.push(render::Popup {
                        pos: [WELL_W as f32 / 2.0, WELL_H as f32 - 3.0, WELL_D as f32 / 2.0],
                        text: "PERFECT CLEAR!".to_string(),
                        t0: now,
                    });
                    for pos in [
                        [0.5, 0.5, 0.5],
                        [WELL_W as f32 - 0.5, 0.5, 0.5],
                        [0.5, 0.5, WELL_D as f32 - 0.5],
                        [WELL_W as f32 - 0.5, 0.5, WELL_D as f32 - 0.5],
                        [WELL_W as f32 / 2.0, WELL_H as f32 - 2.0, WELL_D as f32 / 2.0],
                    ] {
                        self.particles.burst(pos, gold, 24, 6.0, 0.34);
                    }
                }
                Fx::Surge => {
                    self.audio.play(Sfx::Surge);
                    self.add_shake(0.5);
                    self.fxview.popups.push(render::Popup {
                        pos: [WELL_W as f32 / 2.0, 2.0, WELL_D as f32 / 2.0],
                        text: "SURGE!".to_string(),
                        t0: now,
                    });
                    let mut z = 0;
                    while z < WELL_D {
                        let mut x = 0;
                        while x < WELL_W {
                            self.particles.burst(
                                [x as f32 + 0.5, 0.3, z as f32 + 0.5],
                                [0.60, 0.35, 0.35],
                                3,
                                3.0,
                                0.22,
                            );
                            x += 2;
                        }
                        z += 2;
                    }
                }
                Fx::LevelUp => {
                    self.audio.play(Sfx::LevelUp);
                    self.add_shake(0.35);
                }
                Fx::GameOver => {
                    self.audio.play(Sfx::GameOver);
                    self.add_shake(0.7);
                }
            }
        }
    }

}

impl miniquad::EventHandler for GameState {
    fn update(&mut self) {
        let now = miniquad::date::now();
        let dt = (now - self.last_time).clamp(0.0, 0.1);
        self.last_time = now;

        // screen shake decay
        if self.shake_time > 0.0 {
            self.shake_time -= dt;
            let k = (self.shake_time / SHAKE_DUR).max(0.0) as f32;
            let t = now as f32;
            self.shake = [
                (t * 97.0).sin() * self.shake_amp * k * 0.35,
                (t * 83.0).cos() * self.shake_amp * k * 0.35,
            ];
            if self.shake_time <= 0.0 {
                self.shake = [0.0, 0.0];
                self.shake_amp = 0.0;
            }
        }

        self.particles.update(dt);

        // cull finished fx view entries
        let now = miniquad::date::now();
        self.fxview
            .pops
            .retain(|p| now - p.t0 < render::POP_DUR);
        self.fxview
            .vapor
            .retain(|p| now - p.t0 < render::VAPOR_DUR);
        self.fxview
            .popups
            .retain(|p| now - p.t0 < render::POPUP_DUR);

        self.game.now = now;
        self.game.tick();
        self.demo.now = now;
        self.demo.tick();

        self.poll_pad(dt);

        if (self.screen == Screen::Title || self.screen == Screen::Intro)
            && !self.settings.reduce_motion
        {
            self.camera.yaw += dt as f32 * 0.12;
        }
        if self.screen == Screen::Title {
            self.demo_accum += dt;
            if self.demo_accum >= 0.45 {
                self.demo_accum = 0.0;
                self.demo.bot_place();
                let fx = std::mem::take(&mut self.demo.fx);
                self.drain_fx_events(fx);
            }
            return;
        }
        // cinematic zoom targets follow the screen; wheel zoom retargets freely
        if self.last_update_screen != self.screen {
            self.last_update_screen = self.screen;
            self.cam_dist_target = match self.screen {
                Screen::Intro => 24.0,
                Screen::Done | Screen::Failed | Screen::Ending => 46.0,
                Screen::Play | Screen::Title => 30.0,
                _ => self.cam_dist_target,
            };
        }
        let zoom_k = if self.settings.reduce_motion {
            1.0
        } else {
            (dt as f32 * 6.0).min(1.0)
        };
        self.camera.dist += (self.cam_dist_target - self.camera.dist) * zoom_k;
        if self.screen != Screen::Play {
            return;
        }

        // DAS / ARR for held movement keys
        for h in self.held.iter_mut() {
            h.timer += dt;
            if h.das {
                h.arr += dt;
                while h.arr >= ARR {
                    h.arr -= ARR;
                    let (bx, by) = h.key.base();
                    let (mx, mz) = camera_delta(self.camera.yaw, bx, by);
                    self.game.move_by(mx, 0, mz);
                }
            } else if h.timer >= DAS {
                h.das = true;
                h.arr = 0.0;
                let (bx, by) = h.key.base();
                let (mx, mz) = camera_delta(self.camera.yaw, bx, by);
                self.game.move_by(mx, 0, mz);
            }
        }

        if !self.game.game_over && !self.game.paused {
            self.audio.set_level(if self.daily {
                self.game.level + 4
            } else {
                self.game.level
            });
            self.mission_time += dt;
            let rules = self.rules();
            self.game.surge_on = self.settings.surge && rules.surge;
            if self.game.surge_on {
                self.game.update_surge(dt);
                let remain = self.game.surge_interval() - self.game.surge_accum;
                if remain < 2.0 {
                    if !self.surge_warned {
                        self.surge_warned = true;
                        self.fxview.popups.push(render::Popup {
                            pos: [WELL_W as f32 / 2.0, 3.0, WELL_D as f32 / 2.0],
                            text: "SURGE INCOMING".to_string(),
                            t0: miniquad::date::now(),
                        });
                        self.audio.play(Sfx::Ui);
                    }
                } else {
                    self.surge_warned = false;
                }
            }
            let mut interval = self.game.gravity_interval() / rules.gravity;
            if self.shift_held {
                interval *= 0.08;
            }
            self.game.gravity_accum += dt;
            let mut guard = 0;
            while self.game.gravity_accum >= interval && guard < 32 {
                self.game.gravity_accum -= interval;
                self.game.step_down(self.shift_held);
                guard += 1;
                if self.game.game_over {
                    break;
                }
            }
            if let Some(o) = self.active_objective() {
                if o.done(self.mission_progress()) {
                    self.win_mission();
                }
            }
        }

        let fx = std::mem::take(&mut self.game.fx);
        let had_over = fx.iter().any(|e| matches!(e, Fx::GameOver));
        if had_over && self.game.score > self.high_score {
            self.game.new_record = true;
        }
        self.drain_fx_events(fx);
        if had_over {
            self.record_run();
            if self.mission().is_some() {
                self.screen = Screen::Failed;
            }
        }
    }

    fn draw(&mut self) {
        let now = miniquad::date::now();
        if self.last_drawn_screen != self.screen {
            self.last_drawn_screen = self.screen;
            self.screen_t0 = now;
        }
        let fade = ((now - self.screen_t0) / 0.35).clamp(0.0, 1.0) as f32;
        let onoff = |b: bool| if b { "ON" } else { "OFF" }.to_string();
        let overlay = match self.screen {
            Screen::Title => {
                let mut extra = Vec::new();
                let cleared = (0..MISSIONS.len())
                    .filter(|&i| self.campaign.cleared(i))
                    .count();
                for (i, item) in MENU_ITEMS.iter().enumerate() {
                    let mark = if i == self.menu_sel { "> " } else { "  " };
                    let label = match i {
                        0 => format!("CAMPAIGN  {}/{}", cleared, MISSIONS.len()),
                        _ => item.to_string(),
                    };
                    extra.push(format!("{mark}{label}"));
                }
                extra.push(format!(
                    "CAREER: {} RUNS   {} LINES   {} PERFECTS",
                    self.career.runs, self.career.lines, self.career.perfects
                ));
                if let Some(top) = self.top5.first() {
                    extra.push(format!("BEST RUN: {} PTS  LVL {}", top.score, top.level));
                }
                extra.push(format!(
                    "ACHIEVEMENTS: {}/{}",
                    achievements::count(self.ach),
                    achievements::COUNT
                ));
                extra.push("ENTER/CLICK: SELECT   PAD: A".to_string());
                HudOverlay {
                    big: Some("3D TETRIS".to_string()),
                    small: None,
                    small2: Some(format!("HIGH SCORE: {}", self.high_score)),
                    extra,
                }
            }
            Screen::Missions => {
                let mut extra = Vec::new();
                for i in 0..MISSIONS.len() {
                    let m = &MISSIONS[i];
                    let mark = if i == self.missions_sel { "> " } else { "  " };
                    let flag = if self.campaign.cleared(i) { "*" } else { " " };
                    let obj = if i >= self.campaign.unlocked {
                        "LOCKED".to_string()
                    } else {
                        format!("{} {}", m.objective.label(), m.objective.goal())
                    };
                    extra.push(format!("{mark}{flag}{:>2} {} - {}", i + 1, m.title, obj));
                }
                extra.push("W/S: SELECT   ENTER: PLAY   ESC: BACK".to_string());
                HudOverlay {
                    big: Some("MISSIONS".to_string()),
                    small: None,
                    small2: None,
                    extra,
                }
            }
            Screen::Intro => {
                let (title, small, lines): (String, String, Vec<String>) = if self.daily {
                    (
                        format!("DAILY {}", self.daily_day),
                        "ONE WEAVE PER DAY".to_string(),
                        vec![
                            "One well. One seed. One weave.".to_string(),
                            "The lattice remembers today's attempt.".to_string(),
                        ],
                    )
                } else {
                    let m = self.mission().expect("intro without mission");
                    (
                        format!("{}{}", m.title, if self.campaign.loops > 0 { " NG+" } else { "" }),
                        format!("MISSION {}", self.mission.map(|i| i + 1).unwrap_or(0)),
                        m.intro.iter().map(|s| s.to_string()).collect(),
                    )
                };
                let mut extra = lines;
                extra.push(format!("OBJECTIVE: {}", self.objective_line()));
                extra.push("ENTER/CLICK: BEGIN".to_string());
                HudOverlay {
                    big: Some(title),
                    small: Some(small),
                    small2: None,
                    extra,
                }
            }
            Screen::Play => {
                let mut extra = Vec::new();
                if self.game.paused {
                    for (i, item) in PAUSE_ITEMS.iter().enumerate() {
                        let mark = if i == self.pause_sel { "> " } else { "  " };
                        extra.push(format!("{mark}{item}"));
                    }
                    extra.push(format!(
                        "MAX COMBO x{}   PERFECTS {}   SURGES {}",
                        self.game.max_combo, self.game.perfects, self.game.surges
                    ));
                    extra.push("W/S: SELECT   ENTER: CONFIRM   P/ESC: RESUME".to_string());
                } else if self.game.game_over && self.active_objective().is_none() {
                    for (i, e) in self.top5.iter().take(5).enumerate() {
                        extra.push(format!("{}. {:>7}  LVL {}", i + 1, e.score, e.level));
                    }
                }
                let objective = if self.active_objective().is_some() && !self.game.paused {
                    self.objective_line()
                } else {
                    String::new()
                };
                HudOverlay {
                    big: if self.game.paused {
                        Some("PAUSED".to_string())
                    } else {
                        None
                    },
                    small: None,
                    small2: if objective.is_empty() {
                        None
                    } else {
                        Some(objective)
                    },
                    extra,
                }
            }
            Screen::Done => {
                let (title, small, outro): (String, String, Vec<String>) = if self.daily {
                    (
                        "DAILY CLEAR".to_string(),
                        format!("DAILY {}", self.daily_day),
                        vec!["The day's weave is done.".to_string()],
                    )
                } else {
                    let m = self.mission().expect("done without mission");
                    (
                        "MISSION CLEAR".to_string(),
                        self.active_title(),
                        m.outro.iter().map(|s| s.to_string()).collect(),
                    )
                };
                let mut extra = outro;
                extra.push(format!("SCORE {}   LINES {}", self.game.score, self.game.lines));
                extra.push("ENTER/CLICK: CONTINUE".to_string());
                HudOverlay {
                    big: Some(title),
                    small: Some(small),
                    small2: None,
                    extra,
                }
            }
            Screen::Failed => {
                HudOverlay {
                    big: Some("SIGNAL LOST".to_string()),
                    small: Some(self.active_title()),
                    small2: Some(format!("SCORE {}   LINES {}", self.game.score, self.game.lines)),
                    extra: vec![
                        "ENTER/CLICK: RETRY".to_string(),
                        "ESC: ABANDON".to_string(),
                    ],
                }
            }
            Screen::Ending => {
                let last = MISSIONS.last().expect("missions");
                let mut extra: Vec<String> = last.outro.iter().map(|s| s.to_string()).collect();
                extra.push(format!(
                    "CAREER: {} RUNS   {} LINES   {} PERFECTS   {} SECONDS",
                    self.career.runs, self.career.lines, self.career.perfects, self.career.seconds
                ));
                extra.push("ENTER/CLICK: TITLE".to_string());
                HudOverlay {
                    big: Some("THE LATTICE WAKES".to_string()),
                    small: None,
                    small2: None,
                    extra,
                }
            }
            Screen::Settings => {
        let names = [
            "SCREEN SHAKE",
            "MUSIC",
            "SFX VOLUME",
            "SURGE ROWS",
            "HIGH CONTRAST",
            "REDUCE MOTION",
            "GHOST OPACITY",
            "STICK Y INVERT",
        ];
        let mut extra = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let val = match i {
                0 => onoff(self.settings.shake),
                1 => onoff(self.settings.music),
                2 => format!("{}%", self.settings.sfx_vol),
                3 => onoff(self.settings.surge),
                4 => onoff(self.settings.contrast),
                5 => onoff(self.settings.reduce_motion),
                6 => GHOST_LABELS[self.settings.ghost as usize].to_string(),
                _ => onoff(self.settings.stick_y_invert),
            };
                    let mark = if i == self.settings_sel { "> " } else { "  " };
                    extra.push(format!("{mark}{name}: {val}"));
                }
                extra.push("W/S: SELECT   A/D: CHANGE   ESC: BACK".to_string());
                HudOverlay {
                    big: Some("OPTIONS".to_string()),
                    small: None,
                    small2: None,
                    extra,
                }
            }
        };
        let level = if self.screen == Screen::Title {
            self.demo.level
        } else {
            self.game.level
        };
        let palette = if self.mission().is_some() || self.daily {
            palette_for_idx(self.active_palette())
        } else {
            palette_for(level)
        };
        let opts = render::RenderOpts {
            contrast: self.settings.contrast,
            ghost_alpha: GHOST_ALPHAS[self.settings.ghost as usize],
        };
        let game = if self.screen == Screen::Title {
            &self.demo
        } else {
            &self.game
        };
        self.renderer.render(
            game,
            &self.camera,
            self.last_time,
            &self.particles,
            self.shake,
            &overlay,
            &self.fxview,
            &palette,
            &opts,
            fade,
        );
    }

    fn key_down_event(&mut self, keycode: miniquad::KeyCode, _keymods: miniquad::KeyMods, repeat: bool) {
        use miniquad::KeyCode;
        if self.screen == Screen::Settings {
            match keycode {
                KeyCode::W | KeyCode::Up => self.settings_sel = (self.settings_sel + 7) % 8,
                KeyCode::S | KeyCode::Down => self.settings_sel = (self.settings_sel + 1) % 8,
                KeyCode::A
                | KeyCode::Left
                | KeyCode::D
                | KeyCode::Right
                | KeyCode::Enter
                | KeyCode::Space => {
                    if !repeat {
                        self.change_setting(self.settings_sel);
                    }
                }
                KeyCode::Escape | KeyCode::Backspace => {
                    save::save_settings(&self.settings);
                    self.screen = Screen::Title;
                }
                _ => {}
            }
            return;
        }
        if self.screen == Screen::Missions {
            match keycode {
                KeyCode::W | KeyCode::Up => {
                    self.missions_sel = (self.missions_sel + MISSIONS.len() - 1) % MISSIONS.len()
                }
                KeyCode::S | KeyCode::Down => {
                    self.missions_sel = (self.missions_sel + 1) % MISSIONS.len()
                }
                KeyCode::Enter | KeyCode::Space => self.confirm(),
                KeyCode::Escape => self.go_back(),
                _ => {}
            }
            return;
        }
        if self.screen == Screen::Title {
            match keycode {
                KeyCode::W | KeyCode::Up => {
                    self.menu_sel = (self.menu_sel + MENU_ITEMS.len() - 1) % MENU_ITEMS.len()
                }
                KeyCode::S | KeyCode::Down => self.menu_sel = (self.menu_sel + 1) % MENU_ITEMS.len(),
                KeyCode::Enter | KeyCode::Space => self.confirm(),
                KeyCode::O => {
                    self.screen = Screen::Settings;
                    self.settings_sel = 0;
                    self.audio.play(Sfx::Ui);
                }
                KeyCode::Escape => miniquad::window::order_quit(),
                _ => {}
            }
            return;
        }
        if self.screen != Screen::Play {
            match self.screen {
                Screen::Intro | Screen::Done | Screen::Failed | Screen::Ending => {
                    match keycode {
                        KeyCode::Enter | KeyCode::Space => self.confirm(),
                        KeyCode::Escape => self.go_back(),
                        _ => {}
                    }
                }
                _ => {}
            }
            return;
        }

        let active = !self.game.game_over && !self.game.paused;
        if self.game.paused {
            match keycode {
                KeyCode::W | KeyCode::Up => {
                    self.pause_sel = (self.pause_sel + 3) % PAUSE_ITEMS.len()
                }
                KeyCode::S | KeyCode::Down => {
                    self.pause_sel = (self.pause_sel + 1) % PAUSE_ITEMS.len()
                }
                KeyCode::Enter | KeyCode::Space => self.pause_action(),
                KeyCode::P | KeyCode::Escape => {
                    self.game.paused = false;
                    self.audio.play(Sfx::Ui);
                }
                _ => {}
            }
            return;
        }
        let held_key = match keycode {
            KeyCode::A | KeyCode::Left => Some(HeldKey::Left),
            KeyCode::D | KeyCode::Right => Some(HeldKey::Right),
            KeyCode::W | KeyCode::Up => Some(HeldKey::Fwd),
            KeyCode::S | KeyCode::Down => Some(HeldKey::Back),
            _ => None,
        };

        if active && !repeat {
            if let Some(hk) = held_key {
                let (bx, by) = hk.base();
                let (mx, mz) = camera_delta(self.camera.yaw, bx, by);
                self.game.move_by(mx, 0, mz);
                self.audio.play(Sfx::Move);
                self.held.push(Held {
                    key: hk,
                    timer: 0.0,
                    das: false,
                    arr: 0.0,
                });
                return;
            }
        }

        match keycode {
            KeyCode::Q if active && !repeat => {
                self.rotate(Axis::Y, 1);
            }
            KeyCode::E if active && !repeat => {
                self.rotate(Axis::Y, -1);
            }
            KeyCode::R if active && !repeat => {
                self.rotate(Axis::X, 1);
            }
            KeyCode::F if active && !repeat => {
                self.rotate(Axis::X, -1);
            }
            KeyCode::T if active && !repeat => {
                self.rotate(Axis::Z, 1);
            }
            KeyCode::G if active && !repeat => {
                self.rotate(Axis::Z, -1);
            }
            KeyCode::C if active && !repeat => {
                self.try_hold();
            }
            KeyCode::M if !repeat => {
                self.muted = !self.muted;
                self.audio.set_muted(self.muted);
                self.audio.play(Sfx::Ui);
            }
            KeyCode::Space if active => {
                self.game.hard_drop();
            }
            KeyCode::LeftShift | KeyCode::RightShift => {
                self.shift_held = true;
            }
            KeyCode::P if !self.game.game_over => {
                self.game.paused = !self.game.paused;
                self.pause_sel = 0;
                self.audio.play(Sfx::Ui);
            }
            KeyCode::Enter => {
                if self.game.game_over {
                    self.mission = None;
                    self.begin_play();
                }
            }
            KeyCode::Escape => {
                self.go_back();
            }
            _ => {}
        }
    }

    fn key_up_event(&mut self, keycode: miniquad::KeyCode, _keymods: miniquad::KeyMods) {
        use miniquad::KeyCode;
        match keycode {
            KeyCode::A | KeyCode::Left => self.held.retain(|h| h.key != HeldKey::Left),
            KeyCode::D | KeyCode::Right => self.held.retain(|h| h.key != HeldKey::Right),
            KeyCode::W | KeyCode::Up => self.held.retain(|h| h.key != HeldKey::Fwd),
            KeyCode::S | KeyCode::Down => self.held.retain(|h| h.key != HeldKey::Back),
            KeyCode::LeftShift | KeyCode::RightShift => self.shift_held = false,
            _ => {}
        }
    }

    fn mouse_button_down_event(&mut self, button: miniquad::MouseButton, x: f32, y: f32) {
        if self.screen != Screen::Play {
            if button == miniquad::MouseButton::Left {
                self.confirm();
            }
            return;
        }
        if button == miniquad::MouseButton::Left {
            self.dragging = true;
            self.last_mouse = (x, y);
        } else if button == miniquad::MouseButton::Right {
            self.try_hold();
        }
    }

    fn mouse_button_up_event(&mut self, button: miniquad::MouseButton, _x: f32, _y: f32) {
        if button == miniquad::MouseButton::Left {
            self.dragging = false;
        }
    }

    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        if self.dragging {
            let dx = x - self.last_mouse.0;
            let dy = y - self.last_mouse.1;
            self.last_mouse = (x, y);
            self.camera.yaw -= dx * 0.008;
            self.camera.pitch = (self.camera.pitch + dy * 0.008).clamp(-1.57, 1.57);
        }
    }

    fn mouse_wheel_event(&mut self, x: f32, y: f32) {
        // miniquad forwards raw wheel deltas (±120 per notch on Windows, and
        // bursty from trackpads); normalize so one notch is one fine step and
        // bursts cannot slam the clamp. Tilt wheel (x) zooms too.
        let notches = (y / 120.0).clamp(-3.0, 3.0);
        let tilt = (x / 120.0).clamp(-3.0, 3.0);
        let step = notches + tilt;
        if step != 0.0 {
            self.cam_dist_target =
                (self.cam_dist_target * (1.0 - step * 0.05)).clamp(10.0, 70.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_delta_aligns_with_yaw() {
        // yaw 0: camera looks toward -Z; screen up moves -Z
        assert_eq!(camera_delta(0.0, 0.0, 1.0), (0, -1));
        assert_eq!(camera_delta(0.0, 1.0, 0.0), (1, 0));
        // yaw 90 deg: forward rotates to -X, right rotates to -Z
        let y = std::f32::consts::FRAC_PI_2;
        assert_eq!(camera_delta(y, 0.0, 1.0), (-1, 0));
        assert_eq!(camera_delta(y, 1.0, 0.0), (0, -1));
        // diagonal input steps both axes
        assert_eq!(camera_delta(0.0, 0.7, 0.7), (1, -1));
        // sub-threshold components do not step
        assert_eq!(camera_delta(0.0, 0.2, 0.0), (0, 0));
    }

    #[test]
    fn held_key_bases_match_screen_space() {
        assert_eq!(HeldKey::Fwd.base(), (0.0, 1.0));
        assert_eq!(HeldKey::Back.base(), (0.0, -1.0));
        assert_eq!(HeldKey::Left.base(), (-1.0, 0.0));
        assert_eq!(HeldKey::Right.base(), (1.0, 0.0));
    }
}

fn main() {
    let mut conf = miniquad::conf::Conf::default();
    conf.window_title = "3D Tetris".to_string();
    conf.window_width = 1280;
    conf.window_height = 860;
    conf.high_dpi = true;
    conf.sample_count = 0;

    miniquad::start(conf, || Box::new(GameState::new()));
}