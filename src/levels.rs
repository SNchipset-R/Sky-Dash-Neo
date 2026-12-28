use crate::particles::Rng;

pub const WORLD_HEIGHT: f32 = 1220.0;
pub const WALL_SPR_W: f32 = 300.0;
pub const WALL_SPR_H: f32 = 900.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    Extreme,
    Endless,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "EASY",
            Self::Normal => "NORMAL",
            Self::Hard => "HARD",
            Self::Extreme => "EXTREME",
            Self::Endless => "ENDLESS",
        }
    }

    pub fn color(self) -> [f32; 4] {
        match self {
            Self::Easy => [0.30, 0.95, 0.62, 1.0],
            Self::Normal => [0.36, 0.86, 1.0, 1.0],
            Self::Hard => [1.0, 0.74, 0.24, 1.0],
            Self::Extreme => [1.0, 0.30, 0.42, 1.0],
            Self::Endless => [0.80, 0.48, 1.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SkyTheme {
    pub sky_top: [f32; 4],
    pub sky_bot: [f32; 4],
    pub city_tint: [f32; 4],
    pub cloud_tint: [f32; 4],
    pub wall_tint: [f32; 4],
    pub sun_color: [f32; 4],
    pub _accent: [f32; 4],
    pub has_stars: bool,
    pub has_rain: bool,
    pub has_lightning: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Tower {
    pub x: f32,
    pub base_y: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub inverted: bool,
    pub move_amp: f32,
    pub move_speed: f32,
    pub move_phase: f32,
    pub near_missed: bool,
    pub impact_flash: f32,
}

impl Tower {
    pub fn static_tower(x: f32, y: f32, sx: f32, sy: f32, inverted: bool) -> Self {
        Self {
            x,
            base_y: y,
            y,
            sx,
            sy,
            inverted,
            move_amp: 0.0,
            move_speed: 0.0,
            move_phase: 0.0,
            near_missed: false,
            impact_flash: 0.0,
        }
    }

    pub fn moving(mut self, amp: f32, speed: f32, phase: f32) -> Self {
        self.move_amp = amp;
        self.move_speed = speed;
        self.move_phase = phase;
        self
    }

    /// Forgiving arcade tower hitbox slightly tucked inside the skyscraper silhouette.
    pub fn hitbox(&self) -> (f32, f32, f32, f32) {
        let w = WALL_SPR_W * self.sx;
        let h = WALL_SPR_H * self.sy;
        let pad_x = 58.0 * self.sx;
        let pad_top = 122.0 * self.sy;
        if !self.inverted {
            (self.x + pad_x, self.y + pad_top, self.x + w - pad_x, self.y + h)
        } else {
            (self.x - w + pad_x, self.y - h, self.x - pad_x, self.y - pad_top)
        }
    }

    pub fn visual_rect(&self) -> (f32, f32, f32, f32) {
        let w = WALL_SPR_W * self.sx;
        let h = WALL_SPR_H * self.sy;
        if !self.inverted {
            (self.x + w * 0.5, self.y + h * 0.5, w, h)
        } else {
            (self.x - w * 0.5, self.y - h * 0.5, w, h)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StarItem {
    pub x: f32,
    pub y: f32,
    pub collected: bool,
    pub phase: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BoostRing {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub triggered: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct WindZone {
    pub x: f32,
    pub w: f32,
    pub force_y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CloudProp {
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct LevelMeta {
    pub _index: usize,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub difficulty: Difficulty,
    pub scroll_speed: f32,
    pub theme: SkyTheme,
    pub endless: bool,
}

#[derive(Clone, Debug)]
pub struct LevelInstance {
    pub meta: LevelMeta,
    pub towers: Vec<Tower>,
    pub stars: Vec<StarItem>,
    pub boost_rings: Vec<BoostRing>,
    pub wind_zones: Vec<WindZone>,
    pub clouds: Vec<CloudProp>,
    pub goal_x: f32,
    pub endless_cursor_x: f32,
    pub endless_rng: Rng,
}

pub fn all_level_metas() -> [LevelMeta; 8] {
    [
        LevelMeta {
            _index: 0,
            name: "SKYLINE RUN",
            subtitle: "CITY SKYWAY",
            difficulty: Difficulty::Easy,
            scroll_speed: 470.0,
            theme: theme_day(),
            endless: false,
        },
        LevelMeta {
            _index: 1,
            name: "CLOUD CANYON",
            subtitle: "RING SLALOM",
            difficulty: Difficulty::Easy,
            scroll_speed: 505.0,
            theme: theme_azure(),
            endless: false,
        },
        LevelMeta {
            _index: 2,
            name: "SUNSET METRO",
            subtitle: "MOVING TOWERS",
            difficulty: Difficulty::Normal,
            scroll_speed: 540.0,
            theme: theme_sunset(),
            endless: false,
        },
        LevelMeta {
            _index: 3,
            name: "TURBULENCE",
            subtitle: "WIND CURRENTS",
            difficulty: Difficulty::Normal,
            scroll_speed: 575.0,
            theme: theme_storm_teal(),
            endless: false,
        },
        LevelMeta {
            _index: 4,
            name: "NEON NIGHT",
            subtitle: "MIDNIGHT GATES",
            difficulty: Difficulty::Hard,
            scroll_speed: 615.0,
            theme: theme_neon_night(),
            endless: false,
        },
        LevelMeta {
            _index: 5,
            name: "STRATOSPHERE",
            subtitle: "TWIN ELEVATORS",
            difficulty: Difficulty::Hard,
            scroll_speed: 655.0,
            theme: theme_stratosphere(),
            endless: false,
        },
        LevelMeta {
            _index: 6,
            name: "HYPER NEO",
            subtitle: "CYBER STORM",
            difficulty: Difficulty::Extreme,
            scroll_speed: 705.0,
            theme: theme_hyper_storm(),
            endless: false,
        },
        LevelMeta {
            _index: 7,
            name: "ENDLESS",
            subtitle: "INFINITE FLIGHT",
            difficulty: Difficulty::Endless,
            scroll_speed: 485.0,
            theme: theme_neon_night(),
            endless: true,
        },
    ]
}

pub fn build_level(index: usize) -> LevelInstance {
    let metas = all_level_metas();
    let meta = metas[index.min(7)].clone();
    match index {
        0 => build_level_1_skyline(meta),
        1 => build_level_2_cloud_canyon(meta),
        2 => build_level_3_sunset_metro(meta),
        3 => build_level_4_turbulence(meta),
        4 => build_level_5_neon_nightfall(meta),
        5 => build_level_6_stratosphere(meta),
        6 => build_level_7_hyper_neo(meta),
        _ => build_level_8_endless(meta),
    }
}

/// Level 1: Punchy, exciting skyline course — challenging but fair!
fn build_level_1_skyline(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();

    // 24 lively gates with crisp climbs/dives + moving towers in the final stretch!
    let pattern: &[(f32, f32, u8, f32)] = &[
        // (gap_y, gap_h, mode: 0=bot, 1=top, 2=paired, move_amp)
        (480.0, 455.0, 0, 0.0),
        (740.0, 450.0, 1, 0.0),
        (430.0, 445.0, 2, 0.0),
        (760.0, 445.0, 2, 0.0),
        (540.0, 440.0, 2, 0.0),
        (380.0, 435.0, 2, 0.0),
        (710.0, 435.0, 2, 0.0),
        (820.0, 440.0, 1, 0.0),
        (460.0, 430.0, 2, 0.0),
        (750.0, 430.0, 2, 0.0),
        (390.0, 425.0, 2, 0.0),
        (650.0, 425.0, 2, 65.0),
        (450.0, 425.0, 2, 0.0),
        (790.0, 425.0, 2, 0.0),
        (520.0, 420.0, 2, 75.0),
        (370.0, 420.0, 2, 0.0),
        (720.0, 420.0, 2, 0.0),
        (560.0, 415.0, 2, 85.0),
        (410.0, 415.0, 2, 0.0),
        (760.0, 415.0, 2, 0.0),
        (580.0, 415.0, 2, 90.0),
        (440.0, 415.0, 2, 0.0),
        (700.0, 420.0, 2, 80.0),
        (590.0, 430.0, 2, 0.0),
    ];

    for (i, &(gap_y, gap_h, mode, amp)) in pattern.iter().enumerate() {
        let x = 2400.0 + i as f32 * 900.0;
        let phase = i as f32 * 0.8;
        if mode == 0 || mode == 2 {
            let mut t = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.32, false);
            if amp > 0.1 { t = t.moving(amp, 1.35, phase); }
            towers.push(t);
        }
        if mode == 1 || mode == 2 {
            let mut t = Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.32, true);
            if amp > 0.1 { t = t.moving(amp, 1.35, phase); }
            towers.push(t);
        }
        if i % 2 == 0 || i >= 18 {
            stars.push(StarItem {
                x: x + 150.0,
                y: gap_y,
                collected: false,
                phase: i as f32 * 0.5,
            });
        }
        if i == 5 || i == 11 || i == 17 {
            boost_rings.push(BoostRing {
                x: x + 470.0,
                y: 590.0,
                radius: 128.0,
                triggered: false,
            });
        }
    }

    let goal_x = 24_600.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones: Vec::new(),
        clouds: build_clouds(goal_x + 2500.0, 14, 101),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(101),
    }
}

fn build_level_2_cloud_canyon(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();

    for i in 0..22 {
        let x = 2500.0 + i as f32 * 1080.0;
        let wave = (i as f32 * 0.50).sin();
        let gap_y = 610.0 + wave * 220.0;
        let gap_h = 520.0;
        if i % 2 == 0 {
            towers.push(Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.25, false));
        } else {
            towers.push(Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.25, true));
        }
        if i % 3 == 0 {
            towers.push(Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 0.95, 1.15, true));
        }
        stars.push(StarItem { x: x + 150.0, y: gap_y, collected: false, phase: i as f32 * 0.5 });
        if i % 5 == 2 {
            boost_rings.push(BoostRing { x: x + 540.0, y: gap_y, radius: 135.0, triggered: false });
        }
    }

    let goal_x = 26_600.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones: Vec::new(),
        clouds: build_clouds(goal_x + 2000.0, 30, 202),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(202),
    }
}

fn build_level_3_sunset_metro(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();

    for i in 0..24 {
        let x = 2500.0 + i as f32 * 1040.0;
        let gap_y = 610.0 + (i as f32 * 0.72).sin() * 225.0;
        let gap_h = 485.0;
        let mut bot = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.30, false);
        let mut top = Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.30, true);
        if i % 3 == 1 {
            bot = bot.moving(95.0, 1.15, i as f32);
            top = top.moving(95.0, 1.15, i as f32);
        }
        towers.push(bot);
        if i % 2 == 0 || i % 3 == 1 {
            towers.push(top);
        }
        stars.push(StarItem { x: x + 150.0, y: gap_y, collected: false, phase: i as f32 * 0.6 });
        if i % 6 == 3 {
            boost_rings.push(BoostRing { x: x + 520.0, y: 610.0, radius: 130.0, triggered: false });
        }
    }

    let goal_x = 27_900.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones: Vec::new(),
        clouds: build_clouds(goal_x + 2000.0, 28, 303),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(303),
    }
}

fn build_level_4_turbulence(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();
    let mut wind_zones = Vec::new();

    for i in 0..24 {
        let x = 2500.0 + i as f32 * 1020.0;
        let stair = ((i % 6) as f32 - 2.5) * 80.0;
        let gap_y = (610.0 + stair).clamp(350.0, 870.0);
        let gap_h = 470.0;
        towers.push(Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.35, false));
        towers.push(Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.35, true));
        stars.push(StarItem { x: x + 150.0, y: gap_y, collected: false, phase: i as f32 * 0.7 });
        if i % 4 == 1 {
            wind_zones.push(WindZone {
                x: x + 340.0,
                w: 520.0,
                force_y: if i % 8 == 1 { -140.0 } else { 140.0 },
            });
        }
        if i % 6 == 3 {
            boost_rings.push(BoostRing { x: x + 520.0, y: gap_y, radius: 130.0, triggered: false });
        }
    }

    let goal_x = 27_400.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones,
        clouds: build_clouds(goal_x + 2000.0, 30, 404),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(404),
    }
}

fn build_level_5_neon_nightfall(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();

    for i in 0..28 {
        let x = 2500.0 + i as f32 * 980.0;
        let gap_y = 610.0 + (i as f32 * 0.95).sin() * 240.0;
        let gap_h = 435.0;
        let mut bot = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.40, false);
        let mut top = Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.40, true);
        if i % 2 == 1 {
            bot = bot.moving(110.0, 1.45, i as f32 * 0.85);
            top = top.moving(110.0, 1.45, i as f32 * 0.85);
        }
        towers.push(bot);
        towers.push(top);
        if i % 2 == 0 {
            stars.push(StarItem { x: x + 150.0, y: gap_y, collected: false, phase: i as f32 });
        }
        if i % 5 == 2 {
            boost_rings.push(BoostRing { x: x + 490.0, y: gap_y, radius: 125.0, triggered: false });
        }
    }

    let goal_x = 30_400.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones: Vec::new(),
        clouds: build_clouds(goal_x + 2000.0, 24, 505),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(505),
    }
}

fn build_level_6_stratosphere(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();
    let mut wind_zones = Vec::new();

    for i in 0..30 {
        let x = 2500.0 + i as f32 * 940.0;
        let gap_y = 610.0 + (i as f32 * 1.10).cos() * 250.0;
        let gap_h = 415.0;
        let bot = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.02, 1.45, false)
            .moving(115.0, 1.65, i as f32 * 0.95);
        let top = Tower::static_tower(x + 306.0, gap_y - gap_h * 0.5 + 122.0, 1.02, 1.45, true)
            .moving(115.0, 1.65, i as f32 * 0.95);
        towers.push(bot);
        towers.push(top);
        if i % 2 == 0 {
            stars.push(StarItem { x: x + 150.0, y: gap_y, collected: false, phase: i as f32 });
        }
        if i % 5 == 0 {
            boost_rings.push(BoostRing { x: x + 470.0, y: gap_y, radius: 125.0, triggered: false });
        }
        if i % 6 == 3 {
            wind_zones.push(WindZone { x: x + 320.0, w: 480.0, force_y: -165.0 });
        }
    }

    let goal_x = 31_200.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones,
        clouds: build_clouds(goal_x + 2000.0, 26, 606),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(606),
    }
}

fn build_level_7_hyper_neo(meta: LevelMeta) -> LevelInstance {
    let mut towers = Vec::new();
    let mut stars = Vec::new();
    let mut boost_rings = Vec::new();
    let mut wind_zones = Vec::new();

    for i in 0..32 {
        let x = 2500.0 + i as f32 * 900.0;
        let gap_y = 610.0 + (i as f32 * 1.25).sin() * 265.0;
        let gap_h = 390.0;
        let bot = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.05, 1.50, false)
            .moving(125.0, 1.95, i as f32 * 0.85);
        let top = Tower::static_tower(x + 315.0, gap_y - gap_h * 0.5 + 122.0, 1.05, 1.50, true)
            .moving(125.0, 1.95, i as f32 * 0.85);
        towers.push(bot);
        towers.push(top);
        if i % 2 == 0 {
            stars.push(StarItem { x: x + 158.0, y: gap_y, collected: false, phase: i as f32 });
        }
        if i % 4 == 2 {
            boost_rings.push(BoostRing { x: x + 460.0, y: gap_y, radius: 120.0, triggered: false });
        }
        if i % 5 == 1 {
            wind_zones.push(WindZone {
                x: x + 320.0,
                w: 460.0,
                force_y: if i % 10 == 1 { -185.0 } else { 185.0 },
            });
        }
    }

    let goal_x = 31_800.0;
    LevelInstance {
        meta,
        towers,
        stars,
        boost_rings,
        wind_zones,
        clouds: build_clouds(goal_x + 2000.0, 26, 707),
        goal_x,
        endless_cursor_x: 0.0,
        endless_rng: Rng::new(707),
    }
}

fn build_level_8_endless(meta: LevelMeta) -> LevelInstance {
    let mut lvl = LevelInstance {
        meta,
        towers: Vec::with_capacity(64),
        stars: Vec::with_capacity(64),
        boost_rings: Vec::with_capacity(16),
        wind_zones: Vec::with_capacity(16),
        clouds: build_clouds(14_000.0, 24, 808),
        goal_x: f32::MAX,
        endless_cursor_x: 2500.0,
        endless_rng: Rng::new(0xE4D1_E550),
    };
    lvl.extend_endless(10_000.0);
    lvl
}

impl LevelInstance {
    pub fn extend_endless(&mut self, target_x: f32) {
        if !self.meta.endless {
            return;
        }
        while self.endless_cursor_x < target_x {
            let x = self.endless_cursor_x;
            let progress = (x / 35_000.0).clamp(0.0, 1.0);
            let spacing = 1080.0 - progress * 180.0;
            let gap_h = 520.0 - progress * 115.0;
            let gap_y = self.endless_rng.range(330.0, 890.0);

            let moving = self.endless_rng.f32() < (0.15 + progress * 0.45);
            let amp = if moving { self.endless_rng.range(70.0, 125.0) } else { 0.0 };
            let spd = if moving { self.endless_rng.range(1.1, 1.8) } else { 0.0 };
            let phase = self.endless_rng.range(0.0, 6.28);

            let bot = Tower::static_tower(x, gap_y + gap_h * 0.5 - 122.0, 1.0, 1.45, false).moving(amp, spd, phase);
            let top = Tower::static_tower(x + 300.0, gap_y - gap_h * 0.5 + 122.0, 1.0, 1.45, true).moving(amp, spd, phase);
            self.towers.push(bot);
            self.towers.push(top);

            if self.endless_rng.f32() < 0.72 {
                self.stars.push(StarItem {
                    x: x + 150.0,
                    y: gap_y,
                    collected: false,
                    phase,
                });
            }
            if self.endless_rng.f32() < 0.25 {
                self.boost_rings.push(BoostRing {
                    x: x + spacing * 0.52,
                    y: self.endless_rng.range(380.0, 840.0),
                    radius: 130.0,
                    triggered: false,
                });
            }
            self.endless_cursor_x += spacing;
        }
    }

    pub fn prune_behind(&mut self, min_x: f32) {
        if !self.meta.endless {
            return;
        }
        self.towers.retain(|t| t.x > min_x);
        self.stars.retain(|s| s.x > min_x);
        self.boost_rings.retain(|r| r.x > min_x);
    }
}

fn build_clouds(max_x: f32, count: usize, seed: u64) -> Vec<CloudProp> {
    let mut rng = Rng::new(seed);
    let n = count.min(14);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(CloudProp {
            x: (i as f32 / n as f32) * max_x + rng.range(-240.0, 240.0),
            y: rng.range(-180.0, 380.0),
            sx: rng.range(0.85, 1.35),
            sy: rng.range(0.80, 1.25),
            speed: rng.range(60.0, 150.0),
        });
    }
    out
}

fn theme_day() -> SkyTheme {
    SkyTheme {
        sky_top: [0.06, 0.52, 0.96, 1.0],
        sky_bot: [0.56, 0.88, 1.0, 1.0],
        city_tint: [1.0, 1.0, 1.0, 1.0],
        cloud_tint: [1.0, 1.0, 1.0, 0.92],
        wall_tint: [1.0, 1.0, 1.0, 1.0],
        sun_color: [1.0, 0.94, 0.65, 1.0],
        _accent: [0.27, 0.76, 0.91, 1.0],
        has_stars: false,
        has_rain: false,
        has_lightning: false,
    }
}

fn theme_azure() -> SkyTheme {
    SkyTheme {
        sky_top: [0.04, 0.44, 0.88, 1.0],
        sky_bot: [0.48, 0.92, 0.98, 1.0],
        city_tint: [0.92, 0.98, 1.0, 1.0],
        cloud_tint: [0.98, 1.0, 1.0, 0.94],
        wall_tint: [0.94, 0.98, 1.0, 1.0],
        sun_color: [1.0, 0.96, 0.78, 1.0],
        _accent: [0.24, 0.95, 0.86, 1.0],
        has_stars: false,
        has_rain: false,
        has_lightning: false,
    }
}

fn theme_sunset() -> SkyTheme {
    SkyTheme {
        sky_top: [0.18, 0.12, 0.38, 1.0],
        sky_bot: [1.0, 0.48, 0.24, 1.0],
        city_tint: [1.0, 0.72, 0.58, 1.0],
        cloud_tint: [1.0, 0.78, 0.62, 0.88],
        wall_tint: [1.0, 0.82, 0.70, 1.0],
        sun_color: [1.0, 0.56, 0.20, 1.0],
        _accent: [1.0, 0.76, 0.28, 1.0],
        has_stars: true,
        has_rain: false,
        has_lightning: false,
    }
}

fn theme_storm_teal() -> SkyTheme {
    SkyTheme {
        sky_top: [0.05, 0.16, 0.24, 1.0],
        sky_bot: [0.18, 0.42, 0.48, 1.0],
        city_tint: [0.64, 0.82, 0.86, 1.0],
        cloud_tint: [0.58, 0.72, 0.78, 0.82],
        wall_tint: [0.76, 0.88, 0.94, 1.0],
        sun_color: [0.55, 0.95, 1.0, 0.7],
        _accent: [0.35, 0.98, 0.92, 1.0],
        has_stars: false,
        has_rain: true,
        has_lightning: false,
    }
}

fn theme_neon_night() -> SkyTheme {
    SkyTheme {
        sky_top: [0.02, 0.04, 0.14, 1.0],
        sky_bot: [0.14, 0.09, 0.34, 1.0],
        city_tint: [0.46, 0.56, 0.88, 1.0],
        cloud_tint: [0.35, 0.42, 0.72, 0.68],
        wall_tint: [0.72, 0.84, 1.0, 1.0],
        sun_color: [0.45, 0.92, 1.0, 0.9],
        _accent: [0.40, 1.0, 1.0, 1.0],
        has_stars: true,
        has_rain: false,
        has_lightning: false,
    }
}

fn theme_stratosphere() -> SkyTheme {
    SkyTheme {
        sky_top: [0.02, 0.02, 0.10, 1.0],
        sky_bot: [0.08, 0.28, 0.56, 1.0],
        city_tint: [0.58, 0.76, 0.98, 1.0],
        cloud_tint: [0.55, 0.78, 1.0, 0.75],
        wall_tint: [0.80, 0.92, 1.0, 1.0],
        sun_color: [0.70, 0.92, 1.0, 1.0],
        _accent: [0.42, 0.86, 1.0, 1.0],
        has_stars: true,
        has_rain: false,
        has_lightning: false,
    }
}

fn theme_hyper_storm() -> SkyTheme {
    SkyTheme {
        sky_top: [0.12, 0.02, 0.10, 1.0],
        sky_bot: [0.46, 0.09, 0.22, 1.0],
        city_tint: [0.88, 0.42, 0.54, 1.0],
        cloud_tint: [0.68, 0.32, 0.45, 0.75],
        wall_tint: [1.0, 0.70, 0.76, 1.0],
        sun_color: [1.0, 0.35, 0.48, 0.95],
        _accent: [1.0, 0.32, 0.46, 1.0],
        has_stars: true,
        has_rain: true,
        has_lightning: true,
    }
}
