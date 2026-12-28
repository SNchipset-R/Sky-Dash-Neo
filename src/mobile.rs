use crate::draw::{DrawList, Layer, TextAlign};
use crate::settings::{GameSettings, MobileControlMode, MobileLayout};

pub const BTN_LABELS: [&str; 4] = ["CLIMB", "DIVE", "THRUST", "DASH"];

#[derive(Clone, Copy, Debug, Default)]
pub struct TouchControlsState {
    pub climb: bool,
    pub dive: bool,
    pub thrust: bool,
    pub dash_held: bool,
    pub dash_pressed: bool,
    pub pause_tapped: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PointerPoint {
    pub id: u64,
    pub x: f32,
    pub y: f32,
}

/// Interactive drag-and-drop Mobile Control Layout Editor.
pub struct MobileLayoutEditor {
    pub selected: usize,
    pub dragging_idx: Option<usize>,
    pub drag_offset: (f32, f32),
}

impl Default for MobileLayoutEditor {
    fn default() -> Self {
        Self {
            selected: 0,
            dragging_idx: None,
            drag_offset: (0.0, 0.0),
        }
    }
}

/// Responsive high-DPI scale factor (`1.0` at 768p desktop, `~1.59` at 1220p phone like Redmi Note 13 Pro!).
#[inline]
pub fn ui_scale(sh: f32) -> f32 {
    (sh / 768.0).clamp(0.85, 2.35)
}

/// Returns `(center_x, center_y, radius)` for circular modern mobile button `idx`.
pub fn button_circle(
    layout: &MobileLayout,
    global_scale: f32,
    idx: usize,
    sw: f32,
    sh: f32,
) -> (f32, f32, f32) {
    let spec = layout.get(idx);
    // Scales proportionally with screen height so high-DPI phones get big, comfortable thumb pads!
    let base_r = (sh * 0.092).clamp(48.0, 145.0);
    let r = (base_r * global_scale * spec.scale).clamp(36.0, 195.0);
    let pad = (14.0 * ui_scale(sh)).max(12.0);
    let cx = (spec.nx * sw).clamp(r + pad, sw - r - pad);
    let cy = (spec.ny * sh).clamp(r + pad, sh - r - pad);
    (cx, cy, r)
}

/// Returns `(center_x, center_y, radius)` for the sleek circular top-right Pause button.
pub fn pause_button_circle(sw: f32, sh: f32) -> (f32, f32, f32) {
    let s = ui_scale(sh);
    let r = (30.0 * s).clamp(26.0, 66.0);
    (sw - r - 20.0 * s, r + 18.0 * s, r)
}

pub fn evaluate_mobile_controls(
    settings: &GameSettings,
    pointers: &[PointerPoint],
    just_pressed_pt: Option<(f32, f32)>,
    prev_dash_held: bool,
    sw: f32,
    sh: f32,
    any_touch_seen: bool,
) -> TouchControlsState {
    let mut st = TouchControlsState::default();

    // Circular Pause icon is always tappable/clickable during gameplay
    if let Some((px, py)) = just_pressed_pt {
        let (cx, cy, r) = pause_button_circle(sw, sh);
        let dx = px - cx;
        let dy = py - cy;
        if dx * dx + dy * dy <= (r * 1.25).powi(2) {
            st.pause_tapped = true;
            return st;
        }
    }

    let show = match settings.mobile_controls {
        MobileControlMode::AlwaysOn => true,
        MobileControlMode::Auto => any_touch_seen,
        MobileControlMode::Off => false,
    };
    if !show {
        return st;
    }

    // True independent multi-touch evaluation across all currently active fingers!
    for pt in pointers {
        for idx in 0..4 {
            let (cx, cy, r) = button_circle(&settings.mobile_layout, settings.mobile_scale, idx, sw, sh);
            let hit_r = r * 1.18;
            let dx = pt.x - cx;
            let dy = pt.y - cy;
            if dx * dx + dy * dy <= hit_r * hit_r {
                match idx {
                    0 => st.climb = true,
                    1 => st.dive = true,
                    2 => st.thrust = true,
                    3 => st.dash_held = true,
                    _ => {}
                }
            }
        }
    }
    st.dash_pressed = st.dash_held && !prev_dash_held;
    st
}

fn draw_modern_touch_pad(
    dl: &mut DrawList,
    idx: usize,
    cx: f32,
    cy: f32,
    base_r: f32,
    pressed: bool,
    selected_in_editor: bool,
    dash_cd_frac: f32,
    op: f32,
) {
    let prev_layer = dl.layer;
    dl.set_layer(Layer::Ui);

    let is_dash = idx == 3;
    let is_thrust = idx == 2;
    let dash_ready = is_dash && dash_cd_frac <= 0.01;
    let r = if pressed { base_r * 1.07 } else { base_r };

    dl.circle_shadow(cx, cy, r, 0.42 * op);

    if pressed {
        let gcol = if is_dash { [1.0, 0.80, 0.28, 0.36 * op] } else { [0.35, 0.90, 1.0, 0.32 * op] };
        dl.glow(cx, cy, r * 1.50, gcol);
    } else if dash_ready {
        dl.glow(cx, cy, r * 1.32, [1.0, 0.78, 0.25, 0.20 * op]);
    }

    if selected_in_editor {
        dl.circle_arc(cx, cy, r + base_r * 0.14, 1.0, [1.0, 0.85, 0.32, 0.95]);
    }

    let (top_col, bot_col, rim_col, icon_col) = if is_dash {
        if pressed {
            (
                [1.0, 0.82, 0.26, 0.92 * op],
                [0.92, 0.48, 0.10, 0.94 * op],
                [1.0, 0.96, 0.75, op],
                [0.08, 0.05, 0.01, op],
            )
        } else if dash_ready {
            (
                [0.98, 0.68, 0.16, 0.78 * op],
                [0.72, 0.32, 0.08, 0.84 * op],
                [1.0, 0.88, 0.45, 0.95 * op],
                [1.0, 0.97, 0.86, 0.98 * op],
            )
        } else {
            (
                [0.10, 0.18, 0.32, 0.64 * op],
                [0.05, 0.09, 0.18, 0.74 * op],
                [0.45, 0.62, 0.82, 0.35 * op],
                [0.65, 0.75, 0.88, 0.55 * op],
            )
        }
    } else if is_thrust {
        if pressed {
            (
                [0.22, 0.74, 0.95, 0.88 * op],
                [0.10, 0.42, 0.72, 0.92 * op],
                [0.78, 0.98, 1.0, op],
                [1.0, 1.0, 1.0, op],
            )
        } else {
            (
                [0.10, 0.26, 0.44, 0.70 * op],
                [0.05, 0.13, 0.25, 0.78 * op],
                [0.36, 0.84, 1.0, 0.68 * op],
                [0.88, 0.97, 1.0, 0.96 * op],
            )
        }
    } else if pressed {
        (
            [0.24, 0.62, 0.92, 0.88 * op],
            [0.12, 0.34, 0.62, 0.92 * op],
            [0.75, 0.95, 1.0, op],
            [1.0, 1.0, 1.0, op],
        )
    } else {
        (
            [0.08, 0.16, 0.28, 0.64 * op],
            [0.04, 0.08, 0.16, 0.76 * op],
            [0.82, 0.92, 1.0, 0.42 * op],
            [0.95, 0.98, 1.0, 0.96 * op],
        )
    };

    dl.circle_vgrad(cx, cy, r, top_col, bot_col);
    dl.circle_arc(cx, cy, r, 1.0, rim_col);

    if is_dash && dash_cd_frac > 0.01 {
        let charge = (1.0 - dash_cd_frac).clamp(0.0, 1.0);
        dl.circle_arc(cx, cy, r + 2.0, charge, [0.35, 0.92, 1.0, 0.95 * op]);
    }

    let icon_cy = cy - r * 0.11;
    let stroke = (r * 0.12).clamp(4.5, 13.0);
    match idx {
        0 => dl.icon_chevron(cx, icon_cy, r * 0.82, 0.0, stroke, icon_col),
        1 => dl.icon_chevron(cx, icon_cy + r * 0.06, r * 0.82, std::f32::consts::PI, stroke, icon_col),
        2 => dl.icon_double_chevron(cx, icon_cy, r * 0.78, std::f32::consts::FRAC_PI_2, stroke * 0.92, icon_col),
        _ => dl.icon_bolt(cx, icon_cy, r * 0.86, icon_col),
    }

    let lbl_scale = (r / 42.0).clamp(1.15, 2.8);
    let lbl_col = if is_dash && pressed {
        [0.10, 0.06, 0.01, 0.92 * op]
    } else {
        [0.92, 0.96, 1.0, 0.84 * op]
    };
    dl.text(cx, cy + r * 0.42, lbl_scale, lbl_col, TextAlign::Center, BTN_LABELS[idx]);

    dl.set_layer(prev_layer);
}

pub fn draw_mobile_controls(
    dl: &mut DrawList,
    settings: &GameSettings,
    state: &TouchControlsState,
    dash_cd_frac: f32,
    sw: f32,
    sh: f32,
    any_touch_seen: bool,
) {
    let prev_layer = dl.layer;
    dl.set_layer(Layer::Ui);

    let (pcx, pcy, pr) = pause_button_circle(sw, sh);
    dl.circle_shadow(pcx, pcy, pr, 0.35);
    dl.circle_vgrad(pcx, pcy, pr, [0.09, 0.16, 0.28, 0.74], [0.04, 0.08, 0.16, 0.84]);
    dl.circle_arc(pcx, pcy, pr, 1.0, [0.85, 0.93, 1.0, 0.40]);
    let bw = (pr * 0.20).max(4.5);
    let bh = pr * 0.78;
    let gap = pr * 0.18;
    dl.rrect(pcx - gap - bw, pcy - bh * 0.5, bw, bh, bw * 0.45, [1.0, 1.0, 1.0, 0.96]);
    dl.rrect(pcx + gap, pcy - bh * 0.5, bw, bh, bw * 0.45, [1.0, 1.0, 1.0, 0.96]);

    let show = match settings.mobile_controls {
        MobileControlMode::AlwaysOn => true,
        MobileControlMode::Auto => any_touch_seen,
        MobileControlMode::Off => false,
    };
    if !show {
        dl.set_layer(prev_layer);
        return;
    }

    let op = settings.mobile_opacity.clamp(0.2, 1.0);
    let pressed = [state.climb, state.dive, state.thrust, state.dash_held];
    for idx in 0..4 {
        let (cx, cy, r) = button_circle(&settings.mobile_layout, settings.mobile_scale, idx, sw, sh);
        draw_modern_touch_pad(dl, idx, cx, cy, r, pressed[idx], false, dash_cd_frac, op);
    }

    dl.set_layer(prev_layer);
}

impl MobileLayoutEditor {
    /// Update & render high-DPI responsive modern glassmorphic interactive Mobile Layout Editor.
    pub fn update_and_draw(
        &mut self,
        dl: &mut DrawList,
        settings: &mut GameSettings,
        mouse_pos: (f32, f32),
        mouse_down: bool,
        mouse_clicked: bool,
        sw: f32,
        sh: f32,
    ) -> (bool, bool) {
        dl.set_layer(Layer::Ui);
        let mut exit_editor = false;
        let mut click_sfx = false;
        let (mx, my) = mouse_pos;
        let s = ui_scale(sh);

        dl.rect(0.0, 0.0, sw, sh, [0.02, 0.05, 0.11, 0.70]);
        let grid_step = (56.0 * s).max(40.0);
        let mut gx = grid_step;
        while gx < sw {
            dl.rect(gx, 0.0, 1.5, sh, [0.55, 0.82, 1.0, 0.07]);
            gx += grid_step;
        }
        let mut gy = grid_step;
        while gy < sh {
            dl.rect(0.0, gy, sw, 1.5, [0.55, 0.82, 1.0, 0.07]);
            gy += grid_step;
        }

        let tw = (sw - 36.0 * s).min(900.0 * s);
        let th = 132.0 * s;
        let tx = (sw - tw) * 0.5;
        let ty = 16.0 * s;
        dl.glass_card(
            tx,
            ty,
            tw,
            th,
            22.0 * s,
            [0.08, 0.14, 0.25, 0.92],
            [0.04, 0.08, 0.16, 0.95],
            [0.70, 0.88, 1.0, 0.30],
        );
        dl.text_shadow(tx + tw * 0.5, ty + 12.0 * s, 1.9 * s, [1.0, 0.86, 0.36, 1.0], TextAlign::Center, "TOUCH LAYOUT");

        let r1_y = ty + 40.0 * s;
        let r1_h = 38.0 * s;
        let btns_r1 = [
            "DEFAULT",
            "DUAL",
            "LEFT",
            "COMPACT",
            if settings.mobile_layout.snap_to_grid { "SNAP ON" } else { "SNAP OFF" },
            "SAVE",
        ];
        let gap = 10.0 * s;
        let bw1 = (tw - 32.0 * s - gap * (btns_r1.len() as f32 - 1.0)) / btns_r1.len() as f32;
        for (i, label) in btns_r1.iter().enumerate() {
            let bx = tx + 16.0 * s + i as f32 * (bw1 + gap);
            let hov = mx >= bx && mx <= bx + bw1 && my >= r1_y && my <= r1_y + r1_h;
            let is_save = i == 5;
            dl.glass_button(bx, r1_y, bw1, r1_h, label, hov, is_save, 1.38 * s);

            if hov && mouse_clicked {
                click_sfx = true;
                match i {
                    0 => settings.mobile_layout = MobileLayout::preset_default(),
                    1 => settings.mobile_layout = MobileLayout::preset_two_thumb(),
                    2 => settings.mobile_layout = MobileLayout::preset_left_handed(),
                    3 => settings.mobile_layout = MobileLayout::preset_compact(),
                    4 => settings.mobile_layout.snap_to_grid = !settings.mobile_layout.snap_to_grid,
                    5 => exit_editor = true,
                    _ => {}
                }
            }
        }

        let r2_y = ty + 86.0 * s;
        let r2_h = 34.0 * s;
        let sel_spec = settings.mobile_layout.get(self.selected);
        dl.text(
            tx + 18.0 * s,
            r2_y + 11.0 * s,
            1.45 * s,
            [0.92, 0.96, 1.0, 0.94],
            TextAlign::Left,
            &format!("{} {:.0}%", BTN_LABELS[self.selected], sel_spec.scale * 100.0),
        );

        let mini = [
            (tx + tw * 0.34, "SIZE -"),
            (tx + tw * 0.46, "SIZE +"),
            (tx + tw * 0.62, "FADE -"),
            (tx + tw * 0.74, "FADE +"),
        ];
        for (k, &(bx, lbl)) in mini.iter().enumerate() {
            let bw = 92.0 * s;
            let hov = mx >= bx && mx <= bx + bw && my >= r2_y && my <= r2_y + r2_h;
            dl.glass_button(bx, r2_y, bw, r2_h, lbl, hov, false, 1.32 * s);
            if hov && mouse_clicked {
                click_sfx = true;
                match k {
                    0 => {
                        let sp = settings.mobile_layout.get_mut(self.selected);
                        sp.scale = (sp.scale - 0.1).clamp(0.6, 1.6);
                    }
                    1 => {
                        let sp = settings.mobile_layout.get_mut(self.selected);
                        sp.scale = (sp.scale + 0.1).clamp(0.6, 1.6);
                    }
                    2 => settings.mobile_opacity = (settings.mobile_opacity - 0.1).clamp(0.2, 1.0),
                    3 => settings.mobile_opacity = (settings.mobile_opacity + 0.1).clamp(0.2, 1.0),
                    _ => {}
                }
            }
        }
        dl.text(
            tx + tw - 18.0 * s,
            r2_y + 11.0 * s,
            1.40 * s,
            [0.62, 0.90, 1.0, 0.94],
            TextAlign::Right,
            &format!("FADE {:.0}%", settings.mobile_opacity * 100.0),
        );

        let in_toolbar = my <= ty + th + 8.0 * s;
        if mouse_clicked && !in_toolbar {
            for idx in 0..4 {
                let (cx, cy, r) = button_circle(&settings.mobile_layout, settings.mobile_scale, idx, sw, sh);
                let dx = mx - cx;
                let dy = my - cy;
                if dx * dx + dy * dy <= (r * 1.18).powi(2) {
                    self.selected = idx;
                    self.dragging_idx = Some(idx);
                    self.drag_offset = (cx - mx, cy - my);
                    click_sfx = true;
                    break;
                }
            }
        }
        if !mouse_down {
            self.dragging_idx = None;
        }
        if let Some(idx) = self.dragging_idx {
            let mut nx = ((mx + self.drag_offset.0) / sw.max(1.0)).clamp(0.05, 0.95);
            let mut ny = ((my + self.drag_offset.1) / sh.max(1.0)).clamp(0.24, 0.93);
            if settings.mobile_layout.snap_to_grid {
                nx = (nx * 40.0).round() / 40.0;
                ny = (ny * 24.0).round() / 24.0;
            }
            let spec = settings.mobile_layout.get_mut(idx);
            spec.nx = nx;
            spec.ny = ny;
        }

        let op = settings.mobile_opacity.clamp(0.2, 1.0);
        for idx in 0..4 {
            let (cx, cy, r) = button_circle(&settings.mobile_layout, settings.mobile_scale, idx, sw, sh);
            draw_modern_touch_pad(dl, idx, cx, cy, r, self.dragging_idx == Some(idx), idx == self.selected, 0.0, op);
        }

        (exit_editor, click_sfx)
    }
}
