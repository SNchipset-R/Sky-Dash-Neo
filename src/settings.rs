use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsCap {
    Fps60,
    Fps120,
    Fps144,
    Fps165,
    Fps240,
    Unlimited,
}

impl FpsCap {
    pub fn next(self) -> Self {
        match self {
            Self::Fps60 => Self::Fps120,
            Self::Fps120 => Self::Fps144,
            Self::Fps144 => Self::Fps165,
            Self::Fps165 => Self::Fps240,
            Self::Fps240 => Self::Unlimited,
            Self::Unlimited => Self::Fps60,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Fps60 => Self::Unlimited,
            Self::Fps120 => Self::Fps60,
            Self::Fps144 => Self::Fps120,
            Self::Fps165 => Self::Fps144,
            Self::Fps240 => Self::Fps165,
            Self::Unlimited => Self::Fps240,
        }
    }

    pub fn target_hz(self) -> Option<f64> {
        match self {
            Self::Fps60 => Some(60.0),
            Self::Fps120 => Some(120.0),
            Self::Fps144 => Some(144.0),
            Self::Fps165 => Some(165.0),
            Self::Fps240 => Some(240.0),
            Self::Unlimited => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps60 => "60 FPS",
            Self::Fps120 => "120 FPS",
            Self::Fps144 => "144 FPS",
            Self::Fps165 => "165 FPS",
            Self::Fps240 => "240 FPS",
            Self::Unlimited => "UNLIMITED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenScaleMode {
    AutoFit,
    Classic16x9,
    FillWide,
}

impl ScreenScaleMode {
    pub fn next(self) -> Self {
        match self {
            Self::AutoFit => Self::FillWide,
            Self::FillWide => Self::Classic16x9,
            Self::Classic16x9 => Self::AutoFit,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoFit => "AUTO FIT",
            Self::FillWide => "FILL WIDE",
            Self::Classic16x9 => "16:9",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MobileControlMode {
    Auto,
    AlwaysOn,
    Off,
}

impl MobileControlMode {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::AlwaysOn,
            Self::AlwaysOn => Self::Off,
            Self::Off => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::AlwaysOn => "ALWAYS ON",
            Self::Off => "OFF",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl ParticleQuality {
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub fn multiplier(self) -> f32 {
        match self {
            Self::Low => 0.4,
            Self::Medium => 0.75,
            Self::High => 1.0,
            Self::Ultra => 1.4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Ultra => "ULTRA",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DifficultyAssist {
    Casual,
    Standard,
    Ace,
}

impl DifficultyAssist {
    pub fn next(self) -> Self {
        match self {
            Self::Casual => Self::Standard,
            Self::Standard => Self::Ace,
            Self::Ace => Self::Casual,
        }
    }

    pub fn speed_mult(self) -> f32 {
        match self {
            Self::Casual => 0.84,
            Self::Standard => 1.0,
            Self::Ace => 1.18,
        }
    }

    pub fn hitbox_scale(self) -> f32 {
        match self {
            Self::Casual => 0.78,
            Self::Standard => 0.90,
            Self::Ace => 1.05,
        }
    }

    pub fn score_mult(self) -> f32 {
        match self {
            Self::Casual => 0.85,
            Self::Standard => 1.0,
            Self::Ace => 1.35,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Casual => "CASUAL",
            Self::Standard => "STANDARD",
            Self::Ace => "ACE",
        }
    }
}

/// Normalized screen coordinates `[0.0..1.0]` for a customizable mobile touch button.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TouchButtonSpec {
    pub nx: f32,
    pub ny: f32,
    pub scale: f32,
}

/// Complete customizable mobile touch control layout (editable live inside Settings!).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MobileLayout {
    pub climb: TouchButtonSpec,
    pub dive: TouchButtonSpec,
    pub thrust: TouchButtonSpec,
    pub dash: TouchButtonSpec,
    pub snap_to_grid: bool,
}

impl Default for MobileLayout {
    fn default() -> Self {
        Self::preset_default()
    }
}

impl MobileLayout {
    /// Modern ergonomic thumb-arc default layout.
    pub fn preset_default() -> Self {
        Self {
            climb: TouchButtonSpec { nx: 0.085, ny: 0.65, scale: 1.0 },
            dive: TouchButtonSpec { nx: 0.085, ny: 0.84, scale: 1.0 },
            thrust: TouchButtonSpec { nx: 0.795, ny: 0.84, scale: 0.96 },
            dash: TouchButtonSpec { nx: 0.910, ny: 0.75, scale: 1.14 },
            snap_to_grid: true,
        }
    }

    pub fn preset_two_thumb() -> Self {
        Self {
            climb: TouchButtonSpec { nx: 0.10, ny: 0.64, scale: 1.06 },
            dive: TouchButtonSpec { nx: 0.10, ny: 0.84, scale: 1.06 },
            thrust: TouchButtonSpec { nx: 0.90, ny: 0.64, scale: 1.04 },
            dash: TouchButtonSpec { nx: 0.90, ny: 0.84, scale: 1.14 },
            snap_to_grid: true,
        }
    }

    pub fn preset_left_handed() -> Self {
        Self {
            climb: TouchButtonSpec { nx: 0.915, ny: 0.65, scale: 1.0 },
            dive: TouchButtonSpec { nx: 0.915, ny: 0.84, scale: 1.0 },
            thrust: TouchButtonSpec { nx: 0.205, ny: 0.84, scale: 0.96 },
            dash: TouchButtonSpec { nx: 0.090, ny: 0.75, scale: 1.14 },
            snap_to_grid: true,
        }
    }

    pub fn preset_compact() -> Self {
        Self {
            climb: TouchButtonSpec { nx: 0.075, ny: 0.72, scale: 0.82 },
            dive: TouchButtonSpec { nx: 0.075, ny: 0.89, scale: 0.82 },
            thrust: TouchButtonSpec { nx: 0.825, ny: 0.88, scale: 0.82 },
            dash: TouchButtonSpec { nx: 0.925, ny: 0.82, scale: 0.92 },
            snap_to_grid: true,
        }
    }

    pub fn get_mut(&mut self, idx: usize) -> &mut TouchButtonSpec {
        match idx {
            0 => &mut self.climb,
            1 => &mut self.dive,
            2 => &mut self.thrust,
            _ => &mut self.dash,
        }
    }

    pub fn get(&self, idx: usize) -> TouchButtonSpec {
        match idx {
            0 => self.climb,
            1 => self.dive,
            2 => self.thrust,
            _ => self.dash,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameSettings {
    pub fps_cap: FpsCap,
    pub vsync: bool,
    pub scale_mode: ScreenScaleMode,
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub mobile_controls: MobileControlMode,
    pub mobile_opacity: f32,
    pub mobile_scale: f32,
    pub mobile_layout: MobileLayout,
    pub particle_quality: ParticleQuality,
    pub screen_shake: bool,
    pub glow_and_speedlines: bool,
    pub show_fps: bool,
    pub difficulty_assist: DifficultyAssist,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            fps_cap: FpsCap::Fps240,
            vsync: false,
            scale_mode: ScreenScaleMode::AutoFit,
            master_volume: 0.85,
            sfx_volume: 0.90,
            music_volume: 0.55,
            mobile_controls: MobileControlMode::Auto,
            mobile_opacity: 0.84,
            mobile_scale: 1.0,
            mobile_layout: MobileLayout::default(),
            particle_quality: ParticleQuality::High,
            screen_shake: true,
            glow_and_speedlines: true,
            show_fps: false, // Clean screen on first launch!
            difficulty_assist: DifficultyAssist::Standard,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub settings: GameSettings,
    pub level_stars: [u8; 8],
    pub level_best_scores: [u32; 8],
    pub endless_best: u32,
    #[serde(skip)]
    pub save_dir: Option<PathBuf>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            settings: GameSettings::default(),
            level_stars: [0; 8],
            level_best_scores: [0; 8],
            endless_best: 0,
            save_dir: None,
        }
    }
}

impl SaveData {
    fn save_path(dir: Option<&PathBuf>) -> PathBuf {
        match dir {
            Some(d) => d.join("skydash_neo_save.json"),
            None => PathBuf::from("skydash_neo_save.json"),
        }
    }

    pub fn load_from(dir: Option<PathBuf>) -> Self {
        let p = Self::save_path(dir.as_ref());
        let mut data: Self = std::fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        data.save_dir = dir;
        data
    }

    pub fn save(&self) {
        let p = Self::save_path(self.save_dir.as_ref());
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }
}
