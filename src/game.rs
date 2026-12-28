use crate::audio::{AudioEngine, Sfx};
use crate::draw::{DrawList, Layer, TextAlign, TEX_CITY, TEX_CLOUD, TEX_LOGO, TEX_PLANE, TEX_SN_LOGO, TEX_WALL};
use crate::levels::{all_level_metas, build_level, LevelInstance, WORLD_HEIGHT};
use crate::mobile::{
    draw_mobile_controls, evaluate_mobile_controls, ui_scale, MobileLayoutEditor, PointerPoint,
    TouchControlsState,
};
use crate::particles::FxSystem;
use crate::settings::{GameSettings, SaveData, ScreenScaleMode};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

const PLANE_W: f32 = 218.0;
const PLANE_H: f32 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    IntroSplash,
    MainMenu,
    LevelSelect,
    Playing,
    Paused,
    Settings { from_pause: bool },
    MobileEditor { from_pause: bool },
    Controls { from_pause: bool },
    LevelComplete,
}

#[derive(Default)]
pub struct Input {
    pub held: HashSet<KeyCode>,
    pub pressed: HashSet<KeyCode>,
    pub mouse_pos: (f32, f32),
    pub mouse_down: bool,
    pub real_mouse_down: bool,
    pub mouse_clicked: bool,
    pub pointers: Vec<PointerPoint>,
    pub any_touch_seen: bool,
}

impl Input {
    pub fn begin_frame(&mut self) {
        self.pressed.clear();
        self.mouse_clicked = false;
    }

    pub fn is_down(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }

    pub fn just_pressed(&self, k: KeyCode) -> bool {
        self.pressed.contains(&k)
    }

    pub fn any_key_pressed(&self) -> bool {
        !self.pressed.is_empty()
    }
}

pub struct SkyDashGame {
    pub save: SaveData,
    pub screen: Screen,
    pub audio: AudioEngine,
    pub fx: FxSystem,
    pub level: LevelInstance,
    pub current_level_idx: usize,
    pub mobile_editor: MobileLayoutEditor,
    pub touch_state: TouchControlsState,
    pub prev_touch_dash: bool,

    // Timers & Animations
    pub time: f32,
    pub splash_age: f32,
    pub menu_choice: usize,
    pub pause_choice: usize,
    pub settings_choice: usize,
    pub level_sel_choice: usize,
    pub menu_scroll_x: f32,
    pub menu_plane_x: f32,

    // Plane Gameplay State (Delta-time normalized for 60..240+ FPS!)
    pub cam_x: f32,
    pub plane_x: f32,
    pub plane_y: f32,
    pub hsp: f32,
    pub vsp: f32,
    pub pitch_deg: f32,
    pub dash_time_left: f32,
    pub dash_cd_left: f32,
    pub is_dashing: bool,
    pub is_dead: bool,
    pub death_timer: f32,
    pub spawn_shield: f32,
    pub fx_emit_accum: f32,
    pub afterimage_accum: f32,
    pub screen_shake: f32,
    pub hit_stop: f32,
    pub lightning_flash: f32,
    pub lightning_timer: f32,
    pub speed_boost_timer: f32,

    // Scoring & Progression
    pub score: u32,
    pub score_accum: f32,
    pub stars_collected: u32,
    pub stars_total: u32,
    pub combo: u32,
    pub combo_timer: f32,
    pub near_misses: u32,
    pub deaths_this_run: u32,
    pub victory_stars: u8,
    pub victory_firework_timer: f32,

    // Runtime flags
    pub fps_smooth: f32,
    pub frame_ms: f32,
    pub request_quit: bool,
    pub vsync_changed: Option<bool>,
}

impl SkyDashGame {
    pub fn new(
        headless: bool,
        start_screen: Option<Screen>,
        start_level: usize,
        save_dir: Option<std::path::PathBuf>,
    ) -> Self {
        let save = SaveData::load_from(save_dir);
        let mut audio = AudioEngine::new(headless);
        audio.update_volumes(
            save.settings.master_volume,
            save.settings.sfx_volume,
            save.settings.music_volume,
        );
        let level = build_level(start_level);
        let stars_total = level.stars.len() as u32;
        let mut g = Self {
            save,
            screen: start_screen.unwrap_or(Screen::IntroSplash),
            audio,
            fx: FxSystem::new(),
            level,
            current_level_idx: start_level,
            mobile_editor: MobileLayoutEditor::default(),
            touch_state: TouchControlsState::default(),
            prev_touch_dash: false,
            time: 0.0,
            splash_age: 0.0,
            menu_choice: 0,
            pause_choice: 0,
            settings_choice: 0,
            level_sel_choice: start_level,
            menu_scroll_x: 0.0,
            menu_plane_x: -180.0,
            cam_x: 0.0,
            plane_x: 780.0,
            plane_y: 590.0,
            hsp: 0.0,
            vsp: 0.0,
            pitch_deg: 0.0,
            dash_time_left: 0.0,
            dash_cd_left: 0.0,
            is_dashing: false,
            is_dead: false,
            death_timer: 0.0,
            spawn_shield: 1.5,
            fx_emit_accum: 0.0,
            afterimage_accum: 0.0,
            screen_shake: 0.0,
            hit_stop: 0.0,
            lightning_flash: 0.0,
            lightning_timer: 4.0,
            speed_boost_timer: 0.0,
            score: 0,
            score_accum: 0.0,
            stars_collected: 0,
            stars_total,
            combo: 0,
            combo_timer: 0.0,
            near_misses: 0,
            deaths_this_run: 0,
            victory_stars: 0,
            victory_firework_timer: 0.0,
            fps_smooth: 240.0,
            frame_ms: 4.16,
            request_quit: false,
            vsync_changed: None,
        };
        if matches!(g.screen, Screen::Playing) {
            g.start_level(start_level, true);
        }
        g
    }

    pub fn settings(&self) -> &GameSettings {
        &self.save.settings
    }

    pub fn start_level(&mut self, idx: usize, reset_deaths: bool) {
        self.current_level_idx = idx.min(7);
        self.level = build_level(self.current_level_idx);
        self.stars_total = self.level.stars.len() as u32;
        self.fx.clear();
        self.cam_x = 0.0;
        self.plane_x = 760.0;
        self.plane_y = 590.0;
        self.hsp = self.level.meta.scroll_speed;
        self.vsp = 0.0;
        self.pitch_deg = 0.0;
        self.dash_time_left = 0.0;
        self.dash_cd_left = 0.0;
        self.is_dashing = false;
        self.is_dead = false;
        self.death_timer = 0.0;
        self.spawn_shield = 1.5;
        self.screen_shake = 0.0;
        self.hit_stop = 0.0;
        self.speed_boost_timer = 0.0;
        self.score = 0;
        self.score_accum = 0.0;
        self.stars_collected = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.near_misses = 0;
        if reset_deaths {
            self.deaths_this_run = 0;
        }
        self.screen = Screen::Playing;
    }

    /// Compute responsive screen transform `(vp_x, vp_y, vp_w, vp_h, world_scale, world_view_w)`
    /// so Sky Dash Neo fits ANY screen resolution & aspect ratio cleanly!
    pub fn viewport(&self, sw: f32, sh: f32) -> (f32, f32, f32, f32, f32, f32) {
        match self.save.settings.scale_mode {
            ScreenScaleMode::AutoFit => {
                let scale = sh / WORLD_HEIGHT;
                (0.0, 0.0, sw, sh, scale, sw / scale)
            }
            ScreenScaleMode::FillWide => {
                let scale = (sh / WORLD_HEIGHT) * 1.12;
                (0.0, 0.0, sw, sh, scale, sw / scale)
            }
            ScreenScaleMode::Classic16x9 => {
                let target_aspect = 16.0 / 9.0;
                let cur_aspect = sw / sh.max(1.0);
                let (vw, vh) = if cur_aspect > target_aspect {
                    (sh * target_aspect, sh)
                } else {
                    (sw, sw / target_aspect)
                };
                let vx = (sw - vw) * 0.5;
                let vy = (sh - vh) * 0.5;
                let scale = vh / WORLD_HEIGHT;
                (vx, vy, vw, vh, scale, vw / scale)
            }
        }
    }

    pub fn update_and_render(&mut self, dt: f32, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        self.time += dt;
        dl.clear();

        // Lush menu music plays ONLY outside gameplay — cleanly muted while flying!
        self.audio.set_music_active(!matches!(self.screen, Screen::Playing | Screen::Paused));

        self.screen_shake = (self.screen_shake - dt * 2.8).max(0.0);
        self.lightning_flash = (self.lightning_flash - dt * 3.2).max(0.0);

        // True multi-touch pointer list: NEVER inject touch-synthesized mouse_down as a ghost finger!
        let mut active_pts = input.pointers.clone();
        if input.real_mouse_down {
            active_pts.push(PointerPoint {
                id: u64::MAX,
                x: input.mouse_pos.0,
                y: input.mouse_pos.1,
            });
        }

        match self.screen {
            Screen::IntroSplash => self.step_intro(dt, input, sw, sh, dl),
            Screen::MainMenu => self.step_main_menu(dt, input, sw, sh, dl),
            Screen::LevelSelect => self.step_level_select(dt, input, sw, sh, dl),
            Screen::Playing => self.step_playing(dt, input, &active_pts, sw, sh, dl),
            Screen::Paused => {
                self.render_world(sw, sh, dl);
                self.step_pause_menu(input, sw, sh, dl);
            }
            Screen::Settings { from_pause } => {
                if from_pause {
                    self.render_world(sw, sh, dl);
                } else {
                    self.render_live_menu_sky(dt, sw, sh, dl, false);
                }
                self.step_settings_menu(input, from_pause, sw, sh, dl);
            }
            Screen::MobileEditor { from_pause } => {
                if from_pause {
                    self.render_world(sw, sh, dl);
                } else {
                    self.render_live_menu_sky(dt, sw, sh, dl, false);
                }
                let (done, sfx) = self.mobile_editor.update_and_draw(
                    dl,
                    &mut self.save.settings,
                    input.mouse_pos,
                    input.mouse_down,
                    input.mouse_clicked,
                    sw,
                    sh,
                );
                if sfx {
                    self.audio.play(Sfx::UiClick);
                }
                if done || input.just_pressed(KeyCode::Escape) {
                    self.audio.play(Sfx::UiBack);
                    self.save.save();
                    self.screen = Screen::Settings { from_pause };
                }
            }
            Screen::Controls { from_pause } => {
                if from_pause {
                    self.render_world(sw, sh, dl);
                } else {
                    self.render_live_menu_sky(dt, sw, sh, dl, false);
                }
                self.step_controls_screen(input, from_pause, sw, sh, dl);
            }
            Screen::LevelComplete => {
                self.step_level_complete(dt, input, sw, sh, dl);
            }
        }

        // Optional FPS Pill (OFF by default on first launch — toggle in Settings!)
        if self.save.settings.show_fps && !matches!(self.screen, Screen::IntroSplash) {
            dl.set_layer(Layer::Ui);
            let s = ui_scale(sh);
            let txt = format!("{:3.0} FPS", self.fps_smooth);
            let pw = 104.0 * s;
            let ph = 26.0 * s;
            dl.rrect(14.0 * s, sh - ph - 14.0 * s, pw, ph, ph * 0.5, [0.03, 0.07, 0.14, 0.74]);
            dl.rrect_border(14.0 * s, sh - ph - 14.0 * s, pw, ph, ph * 0.5, false, [0.45, 0.90, 1.0, 0.38]);
            dl.text(14.0 * s + pw * 0.5, sh - ph - 14.0 * s + (ph - 9.0 * s) * 0.5, 1.3 * s, [0.55, 0.96, 1.0, 0.95], TextAlign::Center, &txt);
        }
    }

    // ==================== 1. SLEEK STUDIO INTRO SPLASH (USER'S DESIGNED SN LOGO -> SKY DASH NEO) ====================
    fn step_intro(&mut self, dt: f32, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        self.splash_age += dt;
        let dur = 2.4f32;
        if input.any_key_pressed() || input.mouse_clicked {
            self.splash_age = self.splash_age.max(dur - 0.18);
        }
        if self.splash_age >= dur {
            self.screen = Screen::MainMenu;
            return;
        }

        // Deep cinematic black-to-midnight backdrop
        dl.rect_vgrad(0.0, 0.0, sw, sh, [0.01, 0.02, 0.05, 1.0], [0.02, 0.04, 0.09, 1.0]);

        // Phase 1 (0.0s .. 1.25s): User's crisp white "SN" studio logo
        if self.splash_age < 1.28 {
            let fi = (self.splash_age / 0.28).clamp(0.0, 1.0);
            let fo = ((1.28 - self.splash_age) / 0.28).clamp(0.0, 1.0);
            let a = fi.min(fo);
            let sn_w = (sw * 0.20).clamp(150.0, 260.0) * (0.96 + 0.04 * fi);
            let sn_h = sn_w * (189.0 / 426.0);
            dl.glow(sw * 0.5, sh * 0.48, sn_w * 0.65, [0.35, 0.80, 1.0, 0.16 * a]);
            dl.quad_uv(
                (sw - sn_w) * 0.5,
                sh * 0.48 - sn_h * 0.5,
                sn_w,
                sn_h,
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, a],
                TEX_SN_LOGO,
                false,
            );
        } else {
            // Phase 2 (1.28s .. 2.40s): Iconic golden SKY DASH NEO logo
            let lt = self.splash_age - 1.28;
            let fi = (lt / 0.26).clamp(0.0, 1.0);
            let fo = ((dur - self.splash_age) / 0.28).clamp(0.0, 1.0);
            let a = fi.min(fo);
            let logo_w = (sw * 0.42).clamp(280.0, 500.0) * (0.96 + 0.04 * fi);
            let logo_h = logo_w * (234.0 / 577.0);
            dl.glow(sw * 0.5, sh * 0.48, logo_w * 0.45, [1.0, 0.78, 0.26, 0.22 * a]);
            dl.quad_uv(
                (sw - logo_w) * 0.5,
                sh * 0.48 - logo_h * 0.5,
                logo_w,
                logo_h,
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, a],
                TEX_LOGO,
                false,
            );
        }
    }

    // ==================== 2. LIVE ANIMATED SKY BACKDROP + BRAND-NEW MAIN MENU ====================
    fn render_live_menu_sky(&mut self, dt: f32, sw: f32, sh: f32, dl: &mut DrawList, show_fx_glow: bool) {
        self.menu_scroll_x += dt * 95.0;

        // Sky, distant parallax city backdrop, & Sun drawn on Layer::Sky (strictly BEHIND clouds & skyscrapers!)
        dl.set_layer(Layer::Sky);
        dl.rect_vgrad(0.0, 0.0, sw, sh, [0.06, 0.52, 0.96, 1.0], [0.56, 0.88, 1.0, 1.0]);
        let city_h = sh * 1.88;
        let city_w = city_h * (2720.0 / 1220.0);
        let px = -(self.menu_scroll_x * 0.85).rem_euclid(city_w);
        let mut cx = px - city_w;
        while cx < sw + city_w {
            dl.quad_uv(cx, 0.0, city_w, city_h, [0.0, 0.0, 1.0, 1.0], [0.96, 0.98, 1.0, 1.0], TEX_CITY, false);
            cx += city_w;
        }
        if show_fx_glow {
            let sun_x = sw * 0.84;
            let sun_y = sh * 0.18;
            dl.glow(sun_x, sun_y, sh * 0.22, [1.0, 0.94, 0.66, 0.42]);
            dl.glow(sun_x, sun_y, sh * 0.085, [1.0, 0.99, 0.90, 0.85]);
        }

        // Foreground clouds & cruising jet on Layer::World
        dl.set_layer(Layer::World);

        // Lighter cloud layer (4 crisp drifting clouds -> fast on mobile GPU!)
        let cloud_specs = [
            (0.10, 0.22, 0.36, 0.42),
            (0.46, 0.16, 0.30, 0.32),
            (0.76, 0.28, 0.38, 0.50),
            (0.28, 0.44, 0.40, 0.60),
        ];
        for (i, &(bx, by, sc, spd)) in cloud_specs.iter().enumerate() {
            let cw = sh * sc * 0.88;
            let ch = cw;
            let span = sw + cw * 1.4;
            let cx = (bx * sw - self.menu_scroll_x * spd).rem_euclid(span) - cw * 0.4;
            let cy = by * sh + (self.time * 0.6 + i as f32).sin() * 6.0;
            dl.quad_uv(cx, cy - ch * 0.35, cw, ch, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.88], TEX_CLOUD, false);
        }

        // Subtle atmospheric bottom vignette so menu buttons pop crisply over the city skyline
        dl.rect_vgrad(0.0, sh * 0.52, sw, sh * 0.48, [0.02, 0.06, 0.14, 0.0], [0.02, 0.06, 0.14, 0.64]);

        // Live cruising pixel airliner sweeping gracefully across the upper sky!
        self.menu_plane_x += dt * 195.0;
        if self.menu_plane_x > sw + 240.0 {
            self.menu_plane_x = -240.0;
        }
        let plane_y = sh * 0.13 + (self.time * 1.7).sin() * 12.0;
        let plane_ang = (self.time * 1.7).cos() * 0.07;
        if show_fx_glow {
            for k in 1..=6 {
                let kf = k as f32;
                let tx = self.menu_plane_x - 68.0 - kf * 22.0;
                let ty = plane_y + 4.0 + (self.time * 1.7 - kf * 0.14).sin() * 3.0;
                let a = (1.0 - kf / 7.0) * 0.32;
                dl.glow(tx, ty, 12.0 + kf * 2.5, [0.75, 0.96, 1.0, a]);
            }
        }
        let pw = (sh * 0.23).clamp(135.0, 320.0);
        let ph = pw * (PLANE_H / PLANE_W);
        dl.sprite_rot(TEX_PLANE, self.menu_plane_x, plane_y, pw, ph, plane_ang, [1.0, 1.0, 1.0, 1.0], false);
    }

    fn step_main_menu(&mut self, dt: f32, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        self.render_live_menu_sky(dt, sw, sh, dl, true);
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);

        let nav_count = 5usize;
        if input.just_pressed(KeyCode::ArrowDown) || input.just_pressed(KeyCode::KeyS) {
            self.menu_choice = if self.menu_choice == 0 { 1 } else { 0 };
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowUp) || input.just_pressed(KeyCode::KeyW) {
            self.menu_choice = 0;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowRight) || input.just_pressed(KeyCode::KeyD) {
            self.menu_choice = (self.menu_choice + 1) % nav_count;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowLeft) || input.just_pressed(KeyCode::KeyA) {
            self.menu_choice = (self.menu_choice + nav_count - 1) % nav_count;
            self.audio.play(Sfx::UiMove);
        }

        // Large, bold iconic golden SKY DASH NEO logo dominating the upper sky!
        let logo_w = (sw * 0.56).min(sh * 0.98).clamp(360.0, 1180.0);
        let logo_h = logo_w * (234.0 / 577.0);
        let bob = (self.time * 2.1).sin() * (6.0 * s);
        let lx = (sw - logo_w) * 0.5;
        let ly = (sh * 0.085).max(18.0 * s) + bob;

        dl.glow(sw * 0.5, ly + logo_h * 0.5, logo_w * 0.42, [1.0, 0.80, 0.28, 0.20]);
        dl.quad_uv(lx, ly, logo_w, logo_h, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0], TEX_LOGO, false);

        // High-DPI frosted-glass Stars pill top-right
        let total_stars: u32 = self.save.level_stars.iter().map(|&st| st as u32).sum();
        let pill_w = 150.0 * s;
        let pill_h = 42.0 * s;
        let pill_x = sw - pill_w - 20.0 * s;
        let pill_y = 18.0 * s;
        dl.glass_card(
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            pill_h * 0.5,
            [0.08, 0.16, 0.30, 0.78],
            [0.04, 0.09, 0.18, 0.86],
            [0.75, 0.90, 1.0, 0.30],
        );
        dl.text_shadow(
            pill_x + pill_w * 0.5,
            pill_y + (pill_h - 12.0 * s) * 0.5,
            1.75 * s,
            [1.0, 0.86, 0.32, 1.0],
            TextAlign::Center,
            &format!("* {}/21", total_stars),
        );

        let (mx, my) = input.mouse_pos;
        let mut confirm = input.just_pressed(KeyCode::Enter) || input.just_pressed(KeyCode::Space);

        // 1. Big High-DPI Hero Capsule Pill: CAMPAIGN
        let hero_w = (330.0 * s).min(sw * 0.46);
        let hero_h = (66.0 * s).min(sh * 0.115);
        let hero_x = (sw - hero_w) * 0.5;
        let btn_h = (52.0 * s).min(sh * 0.090);
        let row_gap = 22.0 * s;
        let hero_y = (ly + logo_h + 26.0 * s).min(sh - hero_h - btn_h - row_gap - 30.0 * s);
        let hero_hov = mx >= hero_x && mx <= hero_x + hero_w && my >= hero_y && my <= hero_y + hero_h;
        if hero_hov {
            if self.menu_choice != 0 {
                self.menu_choice = 0;
                self.audio.play(Sfx::UiMove);
            }
            if input.mouse_clicked {
                confirm = true;
            }
        }
        let hero_pulse = if self.menu_choice == 0 { 1.0 + (self.time * 3.5).sin() * 0.015 } else { 1.0 };
        let hw = hero_w * hero_pulse;
        let hh = hero_h * hero_pulse;
        dl.glass_button(
            hero_x - (hw - hero_w) * 0.5,
            hero_y - (hh - hero_h) * 0.5,
            hw,
            hh,
            "CAMPAIGN",
            self.menu_choice == 0,
            true,
            2.5 * s,
        );

        // 2. Clean High-DPI Horizontal Row of 4 One-Word Frosted-Glass Pill Buttons
        let row_labels = ["ENDLESS", "SETTINGS", "LAYOUT", "EXIT"];
        let gap = 16.0 * s;
        let row_total_w = (720.0 * s).min(sw - 36.0 * s);
        let btn_w = (row_total_w - gap * 3.0) / 4.0;
        let row_x = (sw - row_total_w) * 0.5;
        let row_y = hero_y + hero_h + row_gap;

        for (i, lbl) in row_labels.iter().enumerate() {
            let idx = i + 1;
            let bx = row_x + i as f32 * (btn_w + gap);
            let hov = mx >= bx && mx <= bx + btn_w && my >= row_y && my <= row_y + btn_h;
            if hov {
                if self.menu_choice != idx {
                    self.menu_choice = idx;
                    self.audio.play(Sfx::UiMove);
                }
                if input.mouse_clicked {
                    confirm = true;
                }
            }
            dl.glass_button(
                bx,
                row_y,
                btn_w,
                btn_h,
                lbl,
                self.menu_choice == idx,
                false,
                1.80 * s,
            );
        }

        if confirm {
            self.audio.play(Sfx::UiClick);
            match self.menu_choice {
                0 => self.screen = Screen::LevelSelect,
                1 => self.start_level(7, true),
                2 => {
                    self.settings_choice = 0;
                    self.screen = Screen::Settings { from_pause: false };
                }
                3 => self.screen = Screen::MobileEditor { from_pause: false },
                4 => self.request_quit = true,
                _ => {}
            }
        }
    }

    // ==================== 3. MODERN GLASS LEVEL SELECT ====================
    fn step_level_select(&mut self, dt: f32, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        self.render_live_menu_sky(dt, sw, sh, dl, false);
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);
        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.05, 0.12, 0.72]);

        if input.just_pressed(KeyCode::Escape) {
            self.audio.play(Sfx::UiBack);
            self.screen = Screen::MainMenu;
            return;
        }
        if input.just_pressed(KeyCode::ArrowRight) || input.just_pressed(KeyCode::KeyD) {
            self.level_sel_choice = (self.level_sel_choice + 1) % 8;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowLeft) || input.just_pressed(KeyCode::KeyA) {
            self.level_sel_choice = (self.level_sel_choice + 7) % 8;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowDown) || input.just_pressed(KeyCode::KeyS) {
            self.level_sel_choice = (self.level_sel_choice + 4) % 8;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowUp) || input.just_pressed(KeyCode::KeyW) {
            self.level_sel_choice = (self.level_sel_choice + 4) % 8;
            self.audio.play(Sfx::UiMove);
        }

        let gold = [1.0, 0.85, 0.34, 1.0];
        dl.text_shadow(sw * 0.5, 24.0 * s, 3.2 * s, [1.0, 1.0, 1.0, 1.0], TextAlign::Center, "CAMPAIGN");

        let metas = all_level_metas();
        let cols = if sw < 760.0 { 2 } else { 4 };
        let rows = (8 + cols - 1) / cols;
        let margin_x = (sw * 0.045).clamp(18.0, 96.0);
        let gap = 16.0 * s;
        let card_w = (sw - margin_x * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let start_y = 78.0 * s;
        let bottom_pad = 92.0 * s;
        let card_h = ((sh - start_y - bottom_pad - gap * (rows as f32 - 1.0)) / rows as f32).clamp(120.0 * s, 260.0 * s);
        let (mx, my) = input.mouse_pos;
        let mut launch = input.just_pressed(KeyCode::Enter) || input.just_pressed(KeyCode::Space);

        for (i, m) in metas.iter().enumerate() {
            let c = i % cols;
            let r = i / cols;
            let x = margin_x + c as f32 * (card_w + gap);
            let y = start_y + r as f32 * (card_h + gap);
            let hov = mx >= x && mx <= x + card_w && my >= y && my <= y + card_h;
            if hov {
                if self.level_sel_choice != i {
                    self.level_sel_choice = i;
                    self.audio.play(Sfx::UiMove);
                }
                if input.mouse_clicked {
                    launch = true;
                }
            }
            let sel = i == self.level_sel_choice;
            let dcol = m.difficulty.color();

            dl.glass_card(
                x,
                y,
                card_w,
                card_h,
                18.0 * s,
                if sel { [0.14, 0.26, 0.44, 0.94] } else { [0.07, 0.13, 0.24, 0.86] },
                if sel { [0.08, 0.16, 0.30, 0.96] } else { [0.04, 0.08, 0.16, 0.92] },
                if sel { gold } else { [0.70, 0.86, 1.0, 0.24] },
            );
            if sel {
                dl.rrect_border(x, y, card_w, card_h, 18.0 * s, true, gold);
            }

            let hdr_h = 38.0 * s;
            dl.rrect_vgrad(x + 8.0 * s, y + 8.0 * s, card_w - 16.0 * s, hdr_h, 12.0 * s, m.theme.sky_top, m.theme.sky_bot);
            dl.text_shadow(x + 18.0 * s, y + 8.0 * s + (hdr_h - 11.0 * s) * 0.5, 1.55 * s, [1.0, 1.0, 1.0, 1.0], TextAlign::Left, &format!("0{}", i + 1));

            let badge_h = 24.0 * s;
            let badge_w = m.difficulty.label().len() as f32 * 8.6 * s + 20.0 * s;
            dl.rrect(x + card_w - badge_w - 14.0 * s, y + 8.0 * s + (hdr_h - badge_h) * 0.5, badge_w, badge_h, badge_h * 0.5, [0.04, 0.08, 0.16, 0.74]);
            dl.text(x + card_w - badge_w * 0.5 - 14.0 * s, y + 8.0 * s + (hdr_h - 9.0 * s) * 0.5, 1.3 * s, dcol, TextAlign::Center, m.difficulty.label());

            dl.text_shadow(
                x + card_w * 0.5,
                y + hdr_h + 24.0 * s,
                1.95 * s,
                if sel { gold } else { [1.0, 1.0, 1.0, 1.0] },
                TextAlign::Center,
                m.name,
            );
            dl.text(x + card_w * 0.5, y + hdr_h + 50.0 * s, 1.25 * s, [0.72, 0.84, 0.95, 0.88], TextAlign::Center, m.subtitle);

            if m.endless {
                dl.text_shadow(
                    x + card_w * 0.5,
                    y + card_h - 42.0 * s,
                    1.65 * s,
                    dcol,
                    TextAlign::Center,
                    &format!("BEST {}", self.save.endless_best),
                );
            } else {
                let st = self.save.level_stars[i];
                let star_str = match st {
                    3 => "* * *",
                    2 => "* * -",
                    1 => "* - -",
                    _ => "- - -",
                };
                dl.text_shadow(
                    x + card_w * 0.5,
                    y + card_h - 52.0 * s,
                    2.25 * s,
                    if st > 0 { gold } else { [0.42, 0.52, 0.64, 0.70] },
                    TextAlign::Center,
                    star_str,
                );
                if self.save.level_best_scores[i] > 0 {
                    dl.text(
                        x + card_w * 0.5,
                        y + card_h - 24.0 * s,
                        1.25 * s,
                        [0.72, 0.84, 0.94, 0.84],
                        TextAlign::Center,
                        &format!("BEST {}", self.save.level_best_scores[i]),
                    );
                }
            }
        }

        let bw = 210.0 * s;
        let bh = 48.0 * s;
        let bx = sw * 0.5 - bw * 0.5;
        let by = sh - bh - 20.0 * s;
        let bhov = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
        dl.glass_button(bx, by, bw, bh, "BACK", bhov, false, 1.8 * s);
        if bhov && input.mouse_clicked {
            self.audio.play(Sfx::UiBack);
            self.screen = Screen::MainMenu;
            return;
        }

        if launch {
            self.audio.play(Sfx::UiClick);
            self.start_level(self.level_sel_choice, true);
        }
    }

    // ==================== 4. SMOOTH, FAIR GAMEPLAY LOOP ====================
    fn step_playing(
        &mut self,
        dt: f32,
        input: &Input,
        active_pts: &[PointerPoint],
        sw: f32,
        sh: f32,
        dl: &mut DrawList,
    ) {
        let just_tap = if input.mouse_clicked { Some(input.mouse_pos) } else { None };
        let touch = evaluate_mobile_controls(
            &self.save.settings,
            active_pts,
            just_tap,
            self.prev_touch_dash,
            sw,
            sh,
            input.any_touch_seen,
        );
        self.prev_touch_dash = touch.dash_held;
        self.touch_state = touch;

        if input.just_pressed(KeyCode::Escape) || input.just_pressed(KeyCode::KeyP) || touch.pause_tapped {
            self.audio.play(Sfx::Pause);
            self.pause_choice = 0;
            self.screen = Screen::Paused;
            self.render_world(sw, sh, dl);
            return;
        }

        if self.hit_stop > 0.0 {
            self.hit_stop -= dt;
            self.render_world(sw, sh, dl);
            self.render_hud(sw, sh, dl);
            return;
        }

        let assist = self.save.settings.difficulty_assist;
        let p_mult = self.save.settings.particle_quality.multiplier();

        if self.spawn_shield > 0.0 {
            self.spawn_shield = (self.spawn_shield - dt).max(0.0);
        }
        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.combo = 0;
            }
        }
        if self.speed_boost_timer > 0.0 {
            self.speed_boost_timer -= dt;
        }

        if self.level.meta.theme.has_lightning {
            self.lightning_timer -= dt;
            if self.lightning_timer <= 0.0 {
                self.lightning_timer = self.fx.rng.range(3.5, 7.5);
                self.lightning_flash = 0.82;
                self.audio.play(Sfx::Thunder);
            }
        }

        // Gentle ramp for Endless mode
        let endless_ramp = if self.level.meta.endless {
            1.0 + (self.cam_x / 55_000.0).min(0.45)
        } else {
            1.0
        };
        let scroll_speed = self.level.meta.scroll_speed * assist.speed_mult() * endless_ramp;
        let (_, _, _, _, _, view_w) = self.viewport(sw, sh);

        if !self.is_dead {
            self.cam_x += scroll_speed * dt;
            // Fractional accumulator -> accurate scoring at 60 FPS, 240 FPS, AND 3000+ FPS!
            self.score_accum += (scroll_speed * dt * 0.14) * assist.score_mult();
            let add_pts = self.score_accum.floor() as u32;
            if add_pts > 0 {
                self.score += add_pts;
                self.score_accum -= add_pts as f32;
            }
        }
        for c in &mut self.level.clouds {
            c.x -= c.speed * dt;
            if c.x < self.cam_x - 1600.0 {
                c.x = self.cam_x + view_w + 1400.0;
            }
        }

        for t in &mut self.level.towers {
            if t.move_amp > 0.1 {
                t.y = t.base_y + (self.time * t.move_speed + t.move_phase).sin() * t.move_amp;
            }
            if t.impact_flash > 0.0 {
                t.impact_flash = (t.impact_flash - dt * 2.4).max(0.0);
            }
        }

        if self.level.meta.endless {
            self.level.extend_endless(self.cam_x + view_w + 5500.0);
            self.level.prune_behind(self.cam_x - 1200.0);
        }

        // Inputs (Keyboard + Modern Circular Touch Controls)
        let climb = input.is_down(KeyCode::ArrowUp) || input.is_down(KeyCode::KeyW) || touch.climb;
        let dive = input.is_down(KeyCode::ArrowDown) || input.is_down(KeyCode::KeyS) || touch.dive;
        let thrust = input.is_down(KeyCode::ShiftLeft)
            || input.is_down(KeyCode::ShiftRight)
            || input.is_down(KeyCode::KeyD)
            || input.is_down(KeyCode::ArrowRight)
            || touch.thrust;
        let reverse = input.is_down(KeyCode::KeyA) || input.is_down(KeyCode::ArrowLeft);
        let dash_pressed = input.just_pressed(KeyCode::Space) || touch.dash_pressed;

        if !self.is_dead {
            // Exact rotated tail nozzle anchor so Dash burst & engine contrails follow pitch up/down!
            let (cur_sin, cur_cos) = self.pitch_deg.to_radians().sin_cos();
            let tail_lx = -PLANE_W * 0.44;
            let tail_ly = PLANE_H * 0.08;
            let tail_wx_cur = self.plane_x + tail_lx * cur_cos - tail_ly * cur_sin;
            let tail_wy_cur = self.plane_y + tail_lx * cur_sin + tail_ly * cur_cos;

            self.dash_cd_left = (self.dash_cd_left - dt).max(0.0);
            if dash_pressed && self.dash_cd_left <= 0.0 && !self.is_dashing {
                self.is_dashing = true;
                self.dash_time_left = 0.24;
                self.dash_cd_left = 0.85;
                self.audio.play(Sfx::Dash);
                self.fx.emit_dash_burst(tail_wx_cur, tail_wy_cur, p_mult);
                if self.save.settings.screen_shake {
                    self.screen_shake = self.screen_shake.max(0.24);
                }
            }
            if self.is_dashing {
                self.dash_time_left -= dt;
                if self.dash_time_left <= 0.0 {
                    self.is_dashing = false;
                }
            }

            // Smooth, fair flight physics — ZERO punishing backward drift!
            let boost_bonus = if self.speed_boost_timer > 0.0 { 220.0 } else { 0.0 };
            let fwd_spd = (scroll_speed * 1.38) + boost_bonus;
            let dash_spd = (scroll_speed * 2.25) + boost_bonus;
            let vert_spd = 540.0;

            let ideal_x = self.cam_x + view_w * 0.28;
            let center_pull = ((ideal_x - self.plane_x) * 1.15).clamp(-140.0, 180.0);

            let target_hsp = if self.is_dashing {
                dash_spd
            } else if reverse {
                scroll_speed * 0.45
            } else if thrust {
                fwd_spd
            } else {
                // Cruises effortlessly at camera speed & gently centers so you focus on dodging!
                scroll_speed + center_pull + boost_bonus * 0.65
            };
            let h_alpha = 1.0 - (1.0f32 - if self.is_dashing { 0.60 } else { 0.22 }).powf(dt * 60.0);
            self.hsp += (target_hsp - self.hsp) * h_alpha;

            let mut wind_vy = 0.0f32;
            for wz in &self.level.wind_zones {
                if self.plane_x >= wz.x && self.plane_x <= wz.x + wz.w {
                    wind_vy += wz.force_y;
                }
            }

            let target_vsp = (if climb { -vert_spd } else if dive { vert_spd } else { 0.0 }) + wind_vy;
            let v_alpha = 1.0 - (1.0f32 - 0.36).powf(dt * 60.0);
            self.vsp += (target_vsp - self.vsp) * v_alpha;

            let target_pitch = (self.vsp / vert_spd).clamp(-1.0, 1.0) * 18.0;
            let p_alpha = 1.0 - (1.0f32 - 0.18).powf(dt * 60.0);
            self.pitch_deg += (target_pitch - self.pitch_deg) * p_alpha;

            self.plane_x += self.hsp * dt;
            self.plane_y = (self.plane_y + self.vsp * dt).clamp(58.0, WORLD_HEIGHT - 58.0);
            // Keep plane comfortably inside screen bounds
            let min_x = self.cam_x + 120.0;
            let max_x = self.cam_x + view_w - 220.0;
            self.plane_x = self.plane_x.clamp(min_x, max_x.max(min_x + 100.0));

            // Vapor trails & dash afterimages locked accurately to the rotated plane tail!
            let (new_sin, new_cos) = self.pitch_deg.to_radians().sin_cos();
            let tail_wx = self.plane_x + tail_lx * new_cos - tail_ly * new_sin;
            let tail_wy = self.plane_y + tail_lx * new_sin + tail_ly * new_cos;

            let emit_rate = if self.is_dashing { 56.0 } else if thrust { 38.0 } else { 20.0 };
            self.fx_emit_accum += dt * emit_rate;
            while self.fx_emit_accum >= 1.0 {
                self.fx_emit_accum -= 1.0;
                self.fx.emit_flight_trail(
                    tail_wx,
                    tail_wy,
                    self.hsp,
                    self.vsp,
                    thrust || self.speed_boost_timer > 0.0,
                    self.is_dashing,
                    p_mult,
                );
            }
            if self.is_dashing || self.speed_boost_timer > 0.0 {
                self.afterimage_accum += dt;
                if self.afterimage_accum >= 0.028 {
                    self.afterimage_accum = 0.0;
                    let col = if self.is_dashing {
                        [1.0, 0.86, 0.34, 1.0]
                    } else {
                        [0.35, 0.94, 1.0, 1.0]
                    };
                    self.fx.add_afterimage(self.plane_x, self.plane_y, self.pitch_deg.to_radians(), col);
                }
            }

            // Forgiving inner-fuselage hurtbox + spawn shield & brief dash invulnerability!
            let hb_s = assist.hitbox_scale();
            let phw = PLANE_W * 0.30 * hb_s;
            let phh = PLANE_H * 0.28 * hb_s;
            let pl = self.plane_x - phw;
            let pr = self.plane_x + phw;
            let pt = self.plane_y - phh;
            let pb = self.plane_y + phh;

            let vulnerable = self.spawn_shield <= 0.0 && !self.is_dashing;
            let mut crashed: Option<(f32, f32)> = None;
            let mut near_hit_pts: Vec<(f32, f32)> = Vec::new();
            for t in &mut self.level.towers {
                let (tl, tt, tr, tb) = t.hitbox();
                if vulnerable && pr > tl && pl < tr && pb > tt && pt < tb {
                    let ix = self.plane_x.clamp(tl, tr);
                    let iy = self.plane_y.clamp(tt, tb);
                    t.impact_flash = 1.0;
                    crashed = Some((ix, iy));
                    break;
                }
                if !t.near_missed && self.plane_x > tr && self.plane_x < tr + 140.0 {
                    let dy_top = (self.plane_y - tt).abs();
                    let dy_bot = (self.plane_y - tb).abs();
                    if dy_top < 95.0 || dy_bot < 95.0 {
                        t.near_missed = true;
                        near_hit_pts.push((self.plane_x, self.plane_y - 52.0));
                    }
                }
            }

            if let Some((ix, iy)) = crashed {
                self.trigger_death(ix, iy, true);
            } else {
                for (nx, ny) in near_hit_pts {
                    self.near_misses += 1;
                    self.combo = (self.combo + 1).min(10);
                    self.combo_timer = 3.8;
                    let pts = (250 * self.combo.max(1)) as u32;
                    self.score += pts;
                    self.audio.play(Sfx::NearMiss);
                    self.fx.add_popup(nx, ny, format!("CLOSE +{}", pts), [0.40, 1.0, 1.0, 1.0], 1.15);
                }

                // Generous Star pickup radius
                for s in &mut self.level.stars {
                    if !s.collected {
                        let dx = self.plane_x - s.x;
                        let dy = self.plane_y - s.y;
                        if dx * dx + dy * dy < 115.0 * 115.0 {
                            s.collected = true;
                            self.stars_collected += 1;
                            self.combo = (self.combo + 1).min(10);
                            self.combo_timer = 3.8;
                            let pts = 150 * self.combo.max(1);
                            self.score += pts;
                            self.audio.play(Sfx::Star(self.combo));
                            self.fx.emit_collect_burst(s.x, s.y, [1.0, 0.88, 0.30, 1.0], p_mult);
                            self.fx.add_popup(s.x, s.y - 38.0, format!("+{}", pts), [1.0, 0.90, 0.35, 1.0], 1.1);
                        }
                    }
                }

                // Boost Rings
                for r in &mut self.level.boost_rings {
                    if !r.triggered {
                        let dx = self.plane_x - r.x;
                        let dy = self.plane_y - r.y;
                        if dx * dx + dy * dy < (r.radius + 55.0).powi(2) {
                            r.triggered = true;
                            self.dash_cd_left = 0.0;
                            self.speed_boost_timer = 1.4;
                            self.score += 350;
                            self.audio.play(Sfx::BoostRing);
                            self.fx.emit_collect_burst(r.x, r.y, [0.35, 0.96, 1.0, 1.0], p_mult * 1.2);
                            self.fx.add_popup(r.x, r.y - 50.0, "BOOST +350".into(), [0.35, 0.98, 1.0, 1.0], 1.2);
                        }
                    }
                }

                if !self.level.meta.endless && self.plane_x >= self.level.goal_x {
                    self.complete_level();
                }
            }
        } else {
            self.death_timer -= dt;
            if self.death_timer <= 0.0 {
                if self.level.meta.endless && self.score > self.save.endless_best {
                    self.save.endless_best = self.score;
                    self.save.save();
                }
                self.start_level(self.current_level_idx, false);
            }
        }

        self.fx.update(dt, WORLD_HEIGHT);
        self.render_world(sw, sh, dl);
        self.render_hud(sw, sh, dl);
    }

    fn trigger_death(&mut self, ix: f32, iy: f32, hit_building: bool) {
        if self.is_dead {
            return;
        }
        self.is_dead = true;
        self.deaths_this_run += 1;
        self.is_dashing = false;
        self.hsp = 0.0;
        self.vsp = 0.0;
        self.death_timer = 0.78;
        self.hit_stop = 0.04;
        if self.save.settings.screen_shake {
            self.screen_shake = 0.78;
        }
        self.audio.play(Sfx::Crash);
        let mult = self.save.settings.particle_quality.multiplier();
        self.fx.emit_crash_explosion(self.plane_x, self.plane_y, ix, iy, hit_building, mult);
    }

    fn complete_level(&mut self) {
        self.audio.play(Sfx::Victory);
        let star_ratio = if self.stars_total > 0 {
            self.stars_collected as f32 / self.stars_total as f32
        } else {
            1.0
        };
        let bonus = if self.deaths_this_run == 0 { 1500 } else { 0 };
        self.score += bonus;
        let earned = if star_ratio >= 0.70 && self.deaths_this_run == 0 {
            3
        } else if star_ratio >= 0.35 || self.deaths_this_run == 0 {
            2
        } else {
            1
        };
        self.victory_stars = earned;
        let idx = self.current_level_idx;
        if earned > self.save.level_stars[idx] {
            self.save.level_stars[idx] = earned;
        }
        if self.score > self.save.level_best_scores[idx] {
            self.save.level_best_scores[idx] = self.score;
        }
        self.save.save();
        self.victory_firework_timer = 0.0;
        self.screen = Screen::LevelComplete;
    }

    // ==================== 5. WORLD RENDERING ====================
    fn render_world(&self, sw: f32, sh: f32, dl: &mut DrawList) {
        let (vp_x, vp_y, vp_w, vp_h, scale, view_w) = self.viewport(sw, sh);
        let theme = self.level.meta.theme;

        let (sh_x, sh_y) = if self.screen_shake > 0.01 && self.save.settings.screen_shake {
            let amp = self.screen_shake * self.screen_shake * 24.0;
            ((self.time * 62.0).sin() * amp, (self.time * 79.0).cos() * amp)
        } else {
            (0.0, 0.0)
        };
        let world_to_scr = |wx: f32, wy: f32| -> (f32, f32) {
            (
                vp_x + (wx - self.cam_x) * scale + sh_x,
                vp_y + wy * scale + sh_y,
            )
        };

        // Layer::Sky -> Sky gradient, distant city backdrop, twinkling stars, & Sun (strictly BEHIND clouds & skyscrapers!)
        dl.set_layer(Layer::Sky);
        dl.rect_vgrad(0.0, 0.0, sw, sh, theme.sky_top, theme.sky_bot);

        let city_tile_h = vp_h * 1.88;
        let city_tile_w = city_tile_h * (2720.0 / 1220.0);
        let parallax_x = -(self.cam_x * 0.28 * scale).rem_euclid(city_tile_w);
        let city_y = vp_y;
        let city_alpha = if theme.has_stars { 0.68 } else { 0.94 };
        let city_col = [theme.city_tint[0], theme.city_tint[1], theme.city_tint[2], city_alpha];
        let mut cx = parallax_x - city_tile_w;
        while cx < sw + city_tile_w {
            dl.quad_uv(cx, city_y, city_tile_w, city_tile_h, [0.0, 0.0, 1.0, 1.0], city_col, TEX_CITY, false);
            cx += city_tile_w;
        }

        if theme.has_stars {
            for i in 0..48u32 {
                let h1 = ((i.wrapping_mul(747796405) ^ 0xA5A5) % 10_000) as f32 / 10_000.0;
                let h2 = ((i.wrapping_mul(289133645) ^ 0x5A5A) % 10_000) as f32 / 10_000.0;
                let sx = (h1 * sw - self.cam_x * 0.015).rem_euclid(sw);
                let sy = h2 * sh * 0.62;
                let tw = 0.45 + 0.55 * (self.time * (2.0 + h1 * 3.0) + i as f32).sin().abs();
                let sz = 1.5 + h2 * 2.5;
                dl.rect_add(sx, sy, sz, sz, [0.85, 0.94, 1.0, tw * 0.85]);
            }
        }

        if self.save.settings.glow_and_speedlines {
            let sun_x = vp_x + vp_w * 0.78;
            let sun_y = vp_y + vp_h * 0.22;
            dl.glow(sun_x, sun_y, vp_h * 0.22, [theme.sun_color[0], theme.sun_color[1], theme.sun_color[2], 0.44]);
            dl.glow(sun_x, sun_y, vp_h * 0.08, [1.0, 0.98, 0.90, 0.82]);
        }

        // Layer::World -> Clouds, wind, skyscrapers (occlude the Sun!), collectibles, portal, particles, plane!
        dl.set_layer(Layer::World);

        for c in &self.level.clouds {
            let (sx, sy) = world_to_scr(c.x, c.y);
            let cw = 1022.0 * c.sx * 0.55 * scale;
            let ch = 1024.0 * c.sy * 0.55 * scale;
            if sx + cw > -100.0 && sx - cw < sw + 100.0 {
                dl.quad_uv(sx - cw * 0.5, sy, cw, ch, [0.0, 0.0, 1.0, 1.0], theme.cloud_tint, TEX_CLOUD, false);
            }
        }

        for wz in &self.level.wind_zones {
            let (sx, _) = world_to_scr(wz.x, 0.0);
            let ww = wz.w * scale;
            if sx + ww < 0.0 || sx > sw {
                continue;
            }
            let up = wz.force_y < 0.0;
            let col = if up { [0.25, 0.96, 0.88, 0.13] } else { [1.0, 0.45, 0.25, 0.13] };
            dl.rect(sx, vp_y, ww, vp_h, col);
            for k in 0..8 {
                let lx = sx + (k as f32 + 0.5) * (ww / 8.0);
                let dir = if up { -1.0 } else { 1.0 };
                let off = (self.time * 400.0 * dir + k as f32 * 130.0).rem_euclid(vp_h);
                dl.rect_add(lx - 2.0, vp_y + off, 4.0, 56.0, [col[0], col[1], col[2], 0.48]);
            }
        }

        for t in &self.level.towers {
            let (cx, cy, w, h) = t.visual_rect();
            let (sx, sy) = world_to_scr(cx, cy);
            let sw_px = w * scale;
            let sh_px = h * scale;
            if sx + sw_px < -80.0 || sx - sw_px > sw + 80.0 {
                continue;
            }
            let mut tint = theme.wall_tint;
            if t.impact_flash > 0.01 {
                tint = [1.0, 0.78 + 0.22 * t.impact_flash, 0.45, 1.0];
            }
            let angle = if t.inverted { std::f32::consts::PI } else { 0.0 };
            dl.sprite_rot(TEX_WALL, sx, sy, sw_px, sh_px, angle, tint, false);

            if t.move_amp > 0.1 {
                let pulse = 0.5 + 0.5 * (self.time * 5.0 + t.move_phase).sin();
                let tip_y = if t.inverted { sy + sh_px * 0.38 } else { sy - sh_px * 0.38 };
                dl.glow(sx, tip_y, 34.0 * scale, [1.0, 0.32, 0.42, 0.50 * pulse]);
            }
        }

        for s in &self.level.stars {
            if s.collected {
                continue;
            }
            let bob = (self.time * 3.6 + s.phase).sin() * 14.0;
            let (sx, sy) = world_to_scr(s.x, s.y + bob);
            if sx < -60.0 || sx > sw + 60.0 {
                continue;
            }
            let r = 28.0 * scale;
            let rot = self.time * 2.2 + s.phase;
            if self.save.settings.glow_and_speedlines {
                dl.glow(sx, sy, r * 2.1, [1.0, 0.86, 0.28, 0.52]);
            }
            dl.sprite_rot(0, sx, sy, r * 1.4, r * 1.4, rot, [1.0, 0.90, 0.30, 1.0], false);
            dl.sprite_rot(0, sx, sy, r * 1.4, r * 1.4, rot + std::f32::consts::FRAC_PI_4, [1.0, 0.98, 0.72, 1.0], false);
        }

        for r in &self.level.boost_rings {
            let (sx, sy) = world_to_scr(r.x, r.y);
            if sx < -200.0 || sx > sw + 200.0 {
                continue;
            }
            let pulse = 1.0 + 0.07 * (self.time * 4.5).sin();
            let rx = r.radius * 0.42 * scale * pulse;
            let ry = r.radius * scale * pulse;
            let col = if r.triggered {
                [0.40, 1.0, 0.72, 0.45]
            } else {
                [0.32, 0.96, 1.0, 0.95]
            };
            if self.save.settings.glow_and_speedlines {
                dl.glow(sx, sy, ry * 1.15, [col[0], col[1], col[2], 0.32]);
            }
            dl.ring(sx, sy, rx, ry, (10.0 * scale).max(3.0), 28, col, true);
            dl.ring(sx, sy, rx * 0.72, ry * 0.72, (4.0 * scale).max(2.0), 24, [1.0, 0.92, 0.45, 0.85], true);
        }

        if !self.level.meta.endless {
            let (gx, gy) = world_to_scr(self.level.goal_x, WORLD_HEIGHT * 0.5);
            if gx > -300.0 && gx < sw + 300.0 {
                let p = 0.75 + 0.25 * (self.time * 5.0).sin();
                dl.rect_add(gx - 22.0 * scale, vp_y, 44.0 * scale, vp_h, [0.32, 0.96, 1.0, 0.35 * p]);
                dl.rect_add(gx - 6.0 * scale, vp_y, 12.0 * scale, vp_h, [1.0, 0.92, 0.42, 0.85 * p]);
                dl.ring(gx, gy, 110.0 * scale, 380.0 * scale, 16.0 * scale, 32, [1.0, 0.86, 0.35, 0.95], true);
                dl.text_shadow(gx, vp_y + 42.0, 2.2, [1.0, 0.92, 0.42, 1.0], TextAlign::Center, "FINISH");
            }
        }

        self.fx.render(dl, world_to_scr, scale, PLANE_W, PLANE_H, self.save.settings.glow_and_speedlines);

        if !self.is_dead {
            let (px, py) = world_to_scr(self.plane_x, self.plane_y);
            let pw = PLANE_W * scale * if self.is_dashing { 1.14 } else { 1.0 };
            let ph = PLANE_H * scale * if self.is_dashing { 0.88 } else { 1.0 };
            let ang = self.pitch_deg.to_radians();

            if self.save.settings.glow_and_speedlines {
                let (sin_a, cos_a) = ang.sin_cos();
                let noz_lx = -pw * 0.45;
                let noz_ly = ph * 0.08;
                let noz_x = px + noz_lx * cos_a - noz_ly * sin_a;
                let noz_y = py + noz_lx * sin_a + noz_ly * cos_a;
                let glow_col = if self.is_dashing {
                    [1.0, 0.88, 0.35, 0.85]
                } else {
                    [0.32, 0.88, 1.0, 0.42]
                };
                let plume_r = if self.is_dashing { 66.0 } else { 30.0 } * scale;
                dl.glow(noz_x, noz_y, plume_r, glow_col);
            }
            dl.sprite_rot(TEX_PLANE, px, py, pw, ph, ang, [1.0, 1.0, 1.0, 1.0], false);

            // Subtle protective shimmer ring during spawn shield
            if self.spawn_shield > 0.0 {
                let sa = (self.spawn_shield / 1.5).clamp(0.0, 1.0) * (0.55 + 0.35 * (self.time * 14.0).sin());
                dl.circle_arc(px, py, pw * 0.58, 1.0, [0.42, 0.94, 1.0, sa]);
            }
        }

        if theme.has_rain {
            for i in 0..48u32 {
                let rx = ((i as f32 * 137.0 - self.time * 900.0).rem_euclid(sw + 100.0)) - 50.0;
                let ry = ((i as f32 * 89.0 + self.time * 1050.0).rem_euclid(sh + 100.0)) - 50.0;
                dl.line_quad(rx, ry, rx - 18.0, ry + 34.0, 2.0, [0.72, 0.88, 1.0, 0.36], true);
            }
        }
        if self.save.settings.glow_and_speedlines && (self.is_dashing || self.speed_boost_timer > 0.0) {
            for i in 0..14u32 {
                let sy = (i as f32 * 73.0 + 30.0) % sh;
                let sx = sw - ((self.time * 2400.0 + i as f32 * 240.0) % (sw + 320.0));
                dl.rect_add(sx, sy, 190.0, 2.5, [0.45, 0.96, 1.0, 0.48]);
            }
        }
        if self.lightning_flash > 0.01 {
            dl.rect_add(0.0, 0.0, sw, sh, [0.85, 0.94, 1.0, self.lightning_flash * 0.40]);
        }

        if vp_x > 1.0 {
            dl.rect(0.0, 0.0, vp_x, sh, [0.02, 0.04, 0.10, 1.0]);
            dl.rect(vp_x + vp_w, 0.0, sw - (vp_x + vp_w), sh, [0.02, 0.04, 0.10, 1.0]);
        }
        if vp_y > 1.0 {
            dl.rect(0.0, 0.0, sw, vp_y, [0.02, 0.04, 0.10, 1.0]);
            dl.rect(0.0, vp_y + vp_h, sw, sh - (vp_y + vp_h), [0.02, 0.04, 0.10, 1.0]);
        }
        let _ = view_w;
    }

    // ==================== 6. SINGLE SLIM HIGH-DPI TOP-CENTER BAR HUD ====================
    fn render_hud(&self, sw: f32, sh: f32, dl: &mut DrawList) {
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);
        let gold = [1.0, 0.86, 0.34, 1.0];
        let cyan = [0.36, 0.88, 1.0, 1.0];

        // Single sleek high-DPI floating pill bar centered at the top
        let bar_w = (410.0 * s).min(sw * 0.58);
        let bar_h = 44.0 * s;
        let bar_x = (sw - bar_w) * 0.5;
        let bar_y = 16.0 * s;
        let dash_ready = self.dash_cd_left <= 0.01;
        let dash_frac = 1.0 - (self.dash_cd_left / 0.85).clamp(0.0, 1.0);

        dl.glass_card(
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            bar_h * 0.5,
            [0.06, 0.12, 0.22, 0.76],
            [0.03, 0.07, 0.14, 0.86],
            if dash_ready { [1.0, 0.86, 0.34, 0.52] } else { [0.75, 0.90, 1.0, 0.26] },
        );

        let combo_txt = if self.combo > 1 { format!(" X{}", self.combo) } else { String::new() };
        dl.text_shadow(
            bar_x + 22.0 * s,
            bar_y + (bar_h - 11.0 * s) * 0.5,
            1.6 * s,
            [1.0, 1.0, 1.0, 0.98],
            TextAlign::Left,
            &format!("{}{}", self.score, combo_txt),
        );

        let mid_w = (bar_w * 0.36).clamp(110.0 * s, 190.0 * s);
        let mid_x = sw * 0.5 - mid_w * 0.5;
        if !self.level.meta.endless {
            let prog = ((self.plane_x - 760.0) / (self.level.goal_x - 760.0).max(1.0)).clamp(0.0, 1.0);
            dl.rbar(mid_x, bar_y + 13.0 * s, mid_w, 8.0 * s, prog, cyan, [0.05, 0.10, 0.20, 0.85]);
        } else {
            dl.text(
                sw * 0.5,
                bar_y + 10.0 * s,
                1.35 * s,
                cyan,
                TextAlign::Center,
                &format!("{:.0}M", (self.cam_x / 10.0).max(0.0)),
            );
        }
        dl.rbar(
            mid_x + 14.0 * s,
            bar_y + 27.0 * s,
            mid_w - 28.0 * s,
            5.5 * s,
            dash_frac,
            if dash_ready { gold } else { [0.42, 0.88, 1.0, 0.85] },
            [0.05, 0.10, 0.20, 0.85],
        );

        if !self.level.meta.endless {
            dl.text_shadow(
                bar_x + bar_w - 22.0 * s,
                bar_y + (bar_h - 11.0 * s) * 0.5,
                1.55 * s,
                gold,
                TextAlign::Right,
                &format!("* {}/{}", self.stars_collected, self.stars_total),
            );
        } else {
            dl.text_shadow(
                bar_x + bar_w - 22.0 * s,
                bar_y + (bar_h - 10.0 * s) * 0.5,
                1.45 * s,
                gold,
                TextAlign::Right,
                &format!("BEST {}", self.save.endless_best),
            );
        }

        draw_mobile_controls(
            dl,
            &self.save.settings,
            &self.touch_state,
            (self.dash_cd_left / 0.85).clamp(0.0, 1.0),
            sw,
            sh,
            true,
        );
    }

    // ==================== 7. SLEEK HIGH-DPI PAUSE MENU ====================
    fn step_pause_menu(&mut self, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);
        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.05, 0.12, 0.65]);

        let items = ["RESUME", "RESTART", "SETTINGS", "LAYOUT", "STAGES", "MENU"];
        if input.just_pressed(KeyCode::Escape) {
            self.audio.play(Sfx::UiBack);
            self.screen = Screen::Playing;
            return;
        }
        if input.just_pressed(KeyCode::ArrowDown) || input.just_pressed(KeyCode::KeyS) {
            self.pause_choice = (self.pause_choice + 1) % items.len();
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowUp) || input.just_pressed(KeyCode::KeyW) {
            self.pause_choice = (self.pause_choice + items.len() - 1) % items.len();
            self.audio.play(Sfx::UiMove);
        }

        let pw = (390.0 * s).min(sw - 36.0 * s);
        let ph = (446.0 * s).min(sh - 32.0 * s);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;

        dl.glass_card(
            px,
            py,
            pw,
            ph,
            24.0 * s,
            [0.08, 0.15, 0.28, 0.92],
            [0.04, 0.08, 0.16, 0.95],
            [0.72, 0.88, 1.0, 0.30],
        );
        dl.text_shadow(sw * 0.5, py + 24.0 * s, 2.7 * s, [1.0, 1.0, 1.0, 1.0], TextAlign::Center, "PAUSED");

        let (mx, my) = input.mouse_pos;
        let mut trigger = input.just_pressed(KeyCode::Enter) || input.just_pressed(KeyCode::Space);
        let step_y = (ph - 96.0 * s) / items.len() as f32;
        let bh = (step_y - 10.0 * s).clamp(36.0, 68.0 * s);
        for (i, lbl) in items.iter().enumerate() {
            let bx = px + 28.0 * s;
            let by = py + 78.0 * s + i as f32 * step_y;
            let bw = pw - 56.0 * s;
            let hov = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
            if hov {
                if self.pause_choice != i {
                    self.pause_choice = i;
                    self.audio.play(Sfx::UiMove);
                }
                if input.mouse_clicked {
                    trigger = true;
                }
            }
            let sel = i == self.pause_choice;
            dl.glass_button(bx, by, bw, bh, lbl, sel, i == 0, 1.75 * s);
        }

        if trigger {
            self.audio.play(Sfx::UiClick);
            match self.pause_choice {
                0 => self.screen = Screen::Playing,
                1 => self.start_level(self.current_level_idx, true),
                2 => {
                    self.settings_choice = 0;
                    self.screen = Screen::Settings { from_pause: true };
                }
                3 => self.screen = Screen::MobileEditor { from_pause: true },
                4 => self.screen = Screen::LevelSelect,
                5 => self.screen = Screen::MainMenu,
                _ => {}
            }
        }
    }

    // ==================== 8. MODERN HIGH-DPI GLASS SETTINGS MENU ====================
    fn step_settings_menu(&mut self, input: &Input, from_pause: bool, sw: f32, sh: f32, dl: &mut DrawList) {
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);
        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.05, 0.12, 0.72]);

        const COUNT: usize = 15;
        if input.just_pressed(KeyCode::Escape) {
            self.audio.play(Sfx::UiBack);
            self.save.save();
            self.screen = if from_pause { Screen::Paused } else { Screen::MainMenu };
            return;
        }
        if input.just_pressed(KeyCode::ArrowDown) || input.just_pressed(KeyCode::KeyS) {
            self.settings_choice = (self.settings_choice + 1) % COUNT;
            self.audio.play(Sfx::UiMove);
        }
        if input.just_pressed(KeyCode::ArrowUp) || input.just_pressed(KeyCode::KeyW) {
            self.settings_choice = (self.settings_choice + COUNT - 1) % COUNT;
            self.audio.play(Sfx::UiMove);
        }

        let inc = input.just_pressed(KeyCode::ArrowRight) || input.just_pressed(KeyCode::KeyD) || input.just_pressed(KeyCode::Enter);
        let dec = input.just_pressed(KeyCode::ArrowLeft) || input.just_pressed(KeyCode::KeyA);

        let pw = (680.0 * s).min(sw - 36.0 * s);
        let ph = (650.0 * s).min(sh - 28.0 * s);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let gold = [1.0, 0.86, 0.34, 1.0];
        let cyan = [0.42, 0.90, 1.0, 1.0];

        dl.glass_card(
            px,
            py,
            pw,
            ph,
            24.0 * s,
            [0.08, 0.14, 0.26, 0.92],
            [0.04, 0.08, 0.16, 0.96],
            [0.72, 0.88, 1.0, 0.28],
        );
        dl.text_shadow(sw * 0.5, py + 18.0 * s, 2.5 * s, [1.0, 1.0, 1.0, 1.0], TextAlign::Center, "SETTINGS");

        let cfg = &self.save.settings;
        let rows: [(&str, String); COUNT] = [
            ("FPS CAP", cfg.fps_cap.label().to_string()),
            ("VSYNC", on_off(cfg.vsync)),
            ("SCALING", cfg.scale_mode.label().to_string()),
            ("MASTER AUDIO", format!("{:.0}%", cfg.master_volume * 100.0)),
            ("SFX AUDIO", format!("{:.0}%", cfg.sfx_volume * 100.0)),
            ("MUSIC AUDIO", format!("{:.0}%", cfg.music_volume * 100.0)),
            ("TOUCH PAD", cfg.mobile_controls.label().to_string()),
            ("TOUCH FADE", format!("{:.0}%", cfg.mobile_opacity * 100.0)),
            ("TOUCH SIZE", format!("{:.0}%", cfg.mobile_scale * 100.0)),
            ("TOUCH LAYOUT", "EDIT".to_string()),
            ("PARTICLES", cfg.particle_quality.label().to_string()),
            ("SHAKE", on_off(cfg.screen_shake)),
            ("GLOW FX", on_off(cfg.glow_and_speedlines)),
            ("FPS COUNTER", on_off(cfg.show_fps)),
            ("ASSIST", cfg.difficulty_assist.label().to_string()),
        ];

        let list_y = py + 56.0 * s;
        let footer_h = 68.0 * s;
        let row_h = ((ph - 56.0 * s - footer_h) / COUNT as f32).clamp(24.0 * s, 38.0 * s);
        let (mx, my) = input.mouse_pos;
        let mut clicked_row = None;

        for (i, (label, val)) in rows.iter().enumerate() {
            let ry = list_y + i as f32 * row_h;
            let hov = mx >= px + 20.0 * s && mx <= px + pw - 20.0 * s && my >= ry && my < ry + row_h;
            if hov {
                if self.settings_choice != i {
                    self.settings_choice = i;
                    self.audio.play(Sfx::UiMove);
                }
                if input.mouse_clicked {
                    clicked_row = Some(i);
                }
            }
            let sel = i == self.settings_choice;
            if sel {
                dl.rrect(px + 20.0 * s, ry + 1.0, pw - 40.0 * s, row_h - 2.0, (row_h - 2.0) * 0.45, [0.18, 0.34, 0.56, 0.65]);
            }
            let is_editor = i == 9;
            dl.text(
                px + 34.0 * s,
                ry + (row_h - 10.5 * s) * 0.5,
                1.5 * s,
                if is_editor { gold } else { [0.90, 0.95, 1.0, 0.96] },
                TextAlign::Left,
                label,
            );
            let val_w = (val.len() as f32 * 9.2 * s + 28.0 * s).max(82.0 * s);
            let vx = px + pw - 28.0 * s - val_w;
            let vh = (row_h - 6.0 * s).max(18.0 * s);
            let vy = ry + (row_h - vh) * 0.5;
            dl.rrect(
                vx,
                vy,
                val_w,
                vh,
                vh * 0.5,
                if is_editor {
                    [0.95, 0.66, 0.14, 0.92]
                } else if sel {
                    [0.18, 0.46, 0.72, 0.92]
                } else {
                    [0.06, 0.12, 0.22, 0.84]
                },
            );
            dl.text(
                vx + val_w * 0.5,
                vy + (vh - 9.8 * s) * 0.5,
                1.4 * s,
                if is_editor { [0.08, 0.05, 0.01, 1.0] } else if sel { [1.0, 1.0, 1.0, 1.0] } else { cyan },
                TextAlign::Center,
                val,
            );
        }

        let bw = 210.0 * s;
        let bh = 44.0 * s;
        let by = py + ph - bh - 14.0 * s;
        let bx = sw * 0.5 - bw * 0.5;
        let bhov = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
        dl.glass_button(bx, by, bw, bh, "DONE", bhov, true, 1.75 * s);
        if bhov && input.mouse_clicked {
            self.audio.play(Sfx::UiBack);
            self.save.save();
            self.screen = if from_pause { Screen::Paused } else { Screen::MainMenu };
            return;
        }

        let trigger = clicked_row.or(if inc || dec { Some(self.settings_choice) } else { None });
        if let Some(idx) = trigger {
            let dir = if dec { -1.0 } else { 1.0 };
            self.audio.play(Sfx::UiClick);
            let cfg = &mut self.save.settings;
            match idx {
                0 => cfg.fps_cap = if dec { cfg.fps_cap.prev() } else { cfg.fps_cap.next() },
                1 => {
                    cfg.vsync = !cfg.vsync;
                    self.vsync_changed = Some(cfg.vsync);
                }
                2 => cfg.scale_mode = cfg.scale_mode.next(),
                3 => cfg.master_volume = (cfg.master_volume + dir * 0.1).clamp(0.0, 1.0),
                4 => cfg.sfx_volume = (cfg.sfx_volume + dir * 0.1).clamp(0.0, 1.0),
                5 => cfg.music_volume = (cfg.music_volume + dir * 0.1).clamp(0.0, 1.0),
                6 => cfg.mobile_controls = cfg.mobile_controls.next(),
                7 => cfg.mobile_opacity = (cfg.mobile_opacity + dir * 0.1).clamp(0.2, 1.0),
                8 => cfg.mobile_scale = (cfg.mobile_scale + dir * 0.1).clamp(0.65, 1.45),
                9 => {
                    self.screen = Screen::MobileEditor { from_pause };
                    return;
                }
                10 => cfg.particle_quality = cfg.particle_quality.next(),
                11 => cfg.screen_shake = !cfg.screen_shake,
                12 => cfg.glow_and_speedlines = !cfg.glow_and_speedlines,
                13 => cfg.show_fps = !cfg.show_fps,
                14 => cfg.difficulty_assist = cfg.difficulty_assist.next(),
                _ => {}
            }
            self.audio.update_volumes(cfg.master_volume, cfg.sfx_volume, cfg.music_volume);
            self.save.save();
        }
    }

    // ==================== 9. CONTROLS SCREEN ====================
    fn step_controls_screen(&mut self, input: &Input, from_pause: bool, sw: f32, sh: f32, dl: &mut DrawList) {
        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.05, 0.12, 0.72]);
        let pw = (sw - 32.0).min(500.0);
        let ph = 360.0;
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;

        dl.glass_card(
            px,
            py,
            pw,
            ph,
            24.0,
            [0.08, 0.14, 0.26, 0.92],
            [0.04, 0.08, 0.16, 0.96],
            [0.72, 0.88, 1.0, 0.28],
        );
        dl.text_shadow(sw * 0.5, py + 22.0, 2.4, [1.0, 1.0, 1.0, 1.0], TextAlign::Center, "CONTROLS");

        let lines = [
            ("CLIMB", "W / UP / TOUCH"),
            ("DIVE", "S / DOWN / TOUCH"),
            ("THRUST", "SHIFT / D / TOUCH"),
            ("DASH", "SPACE / TOUCH"),
            ("PAUSE", "ESC / P"),
        ];
        for (i, (k, v)) in lines.iter().enumerate() {
            let y = py + 76.0 + i as f32 * 40.0;
            dl.text(px + 32.0, y, 1.5, [1.0, 0.86, 0.34, 1.0], TextAlign::Left, k);
            dl.text(px + pw - 32.0, y, 1.4, [0.86, 0.94, 1.0, 0.95], TextAlign::Right, v);
        }

        let bx = sw * 0.5 - 95.0;
        let by = py + ph - 58.0;
        let (mx, my) = input.mouse_pos;
        let hov = mx >= bx && mx <= bx + 190.0 && my >= by && my <= by + 40.0;
        dl.glass_button(bx, by, 190.0, 40.0, "BACK", hov, false, 1.65);

        if (hov && input.mouse_clicked) || input.just_pressed(KeyCode::Escape) || input.just_pressed(KeyCode::Enter) {
            self.audio.play(Sfx::UiBack);
            self.screen = if from_pause { Screen::Paused } else { Screen::MainMenu };
        }
    }

    // ==================== 10. HIGH-DPI VICTORY SCREEN ====================
    fn step_level_complete(&mut self, dt: f32, input: &Input, sw: f32, sh: f32, dl: &mut DrawList) {
        self.victory_firework_timer -= dt;
        if self.victory_firework_timer <= 0.0 {
            self.victory_firework_timer = 0.38;
            let fx = self.cam_x + self.fx.rng.range(400.0, 2200.0);
            let fy = self.fx.rng.range(180.0, 720.0);
            self.fx.emit_firework(fx, fy, self.save.settings.particle_quality.multiplier());
        }
        self.fx.update(dt, WORLD_HEIGHT);
        self.render_world(sw, sh, dl);
        dl.set_layer(Layer::Ui);
        let s = ui_scale(sh);
        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.06, 0.14, 0.65]);

        let pw = (480.0 * s).min(sw - 36.0 * s);
        let ph = (400.0 * s).min(sh - 36.0 * s);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let gold = [1.0, 0.86, 0.34, 1.0];
        let cyan = [0.42, 0.90, 1.0, 1.0];

        dl.glass_card(
            px,
            py,
            pw,
            ph,
            24.0 * s,
            [0.08, 0.15, 0.28, 0.94],
            [0.04, 0.08, 0.16, 0.96],
            [1.0, 0.86, 0.34, 0.65],
        );
        dl.text_shadow(sw * 0.5, py + 24.0 * s, 2.9 * s, gold, TextAlign::Center, "STAGE CLEAR");
        dl.text(sw * 0.5, py + 60.0 * s, 1.7 * s, cyan, TextAlign::Center, self.level.meta.name);

        let star_str = match self.victory_stars {
            3 => "*  *  *",
            2 => "*  *  -",
            _ => "*  -  -",
        };
        dl.text_shadow(sw * 0.5, py + 96.0 * s, 4.3 * s, gold, TextAlign::Center, star_str);
        dl.text_shadow(sw * 0.5, py + 154.0 * s, 2.0 * s, [1.0, 1.0, 1.0, 1.0], TextAlign::Center, &format!("SCORE {}", self.score));
        dl.text(
            sw * 0.5,
            py + 186.0 * s,
            1.4 * s,
            [0.80, 0.90, 1.0, 0.88],
            TextAlign::Center,
            &format!("STARS {}/{}   CRASHES {}", self.stars_collected, self.stars_total, self.deaths_this_run),
        );

        let btns = [
            if self.current_level_idx + 1 < 8 { "NEXT" } else { "ENDLESS" },
            "REPLAY",
            "STAGES",
        ];
        let (mx, my) = input.mouse_pos;
        for (i, lbl) in btns.iter().enumerate() {
            let bx = px + 44.0 * s;
            let by = py + 224.0 * s + i as f32 * 52.0 * s;
            let bw = pw - 88.0 * s;
            let bh = 42.0 * s;
            let hov = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
            dl.glass_button(bx, by, bw, bh, lbl, hov || i == 0, i == 0, 1.75 * s);
            if hov && input.mouse_clicked {
                self.audio.play(Sfx::UiClick);
                match i {
                    0 => self.start_level((self.current_level_idx + 1).min(7), true),
                    1 => self.start_level(self.current_level_idx, true),
                    _ => self.screen = Screen::LevelSelect,
                }
                return;
            }
        }
        if input.just_pressed(KeyCode::Enter) || input.just_pressed(KeyCode::Space) {
            self.audio.play(Sfx::UiClick);
            self.start_level((self.current_level_idx + 1).min(7), true);
        } else if input.just_pressed(KeyCode::Escape) {
            self.screen = Screen::LevelSelect;
        }
    }
}

fn on_off(b: bool) -> String {
    if b { "ON".to_string() } else { "OFF".to_string() }
}
