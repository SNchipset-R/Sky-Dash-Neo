use bytemuck::{Pod, Zeroable};

/// Texture IDs uploaded into the Vulkan 1.0+ 2D sprite texture array.
pub const TEX_WHITE: u32 = 0;
pub const TEX_GLOW: u32 = 1;
pub const TEX_PLANE: u32 = 2;
pub const TEX_CITY: u32 = 3;
pub const TEX_CLOUD: u32 = 4;
pub const TEX_WALL: u32 = 5;
pub const TEX_LOGO: u32 = 6;
pub const TEX_SN_LOGO: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SpriteVertex {
    pub pos_px: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub tex_id: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Render layer for exact occlusion & fast mobile GPU shader separation:
/// - `Sky`: Drawn FIRST (sky gradient, sun disc/glow, stars) with fast `world.frag` -> occluded cleanly by buildings!
/// - `World`: Drawn SECOND (city skyline, clouds, skyscrapers, plane, particles) with fast `world.frag`!
/// - `Ui`: Drawn LAST (frosted-glass SDF cards, pills, circular touch controls, text) with `sprite.frag`!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Sky,
    World,
    Ui,
}

/// Pack `(w/h, radius_px, mode)` into a negative integer `tex_id` for the SDF UI fragment shader.
/// `mode`: 0 = filled glass, 1 = thin rim border, 2 = soft shadow, 3 = bold rim border.
#[inline]
fn encode_rrect_id(w: f32, h: f32, radius_px: f32, mode: i32) -> f32 {
    let hh = h.max(1.0);
    let aspect_x20 = ((w / hh) * 20.0).round().clamp(1.0, 4000.0) as i32;
    let r_pct = ((radius_px / hh) * 100.0).round().clamp(0.0, 50.0) as i32;
    let code = (aspect_x20 * 51 + r_pct) * 4 + (mode & 3);
    -(10_000 + code) as f32
}

/// High-throughput 2D Vulkan sprite, SDF modern glass UI, & additive glow batcher.
pub struct DrawList {
    pub layer: Layer,
    pub sky_alpha: Vec<SpriteVertex>,
    pub sky_add: Vec<SpriteVertex>,
    pub world_alpha: Vec<SpriteVertex>,
    pub world_add: Vec<SpriteVertex>,
    pub ui_alpha: Vec<SpriteVertex>,
    pub ui_add: Vec<SpriteVertex>,
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            layer: Layer::World,
            sky_alpha: Vec::with_capacity(2048),
            sky_add: Vec::with_capacity(1024),
            world_alpha: Vec::with_capacity(32_768),
            world_add: Vec::with_capacity(16_384),
            ui_alpha: Vec::with_capacity(32_768),
            ui_add: Vec::with_capacity(4096),
        }
    }

    pub fn clear(&mut self) {
        self.layer = Layer::World;
        self.sky_alpha.clear();
        self.sky_add.clear();
        self.world_alpha.clear();
        self.world_add.clear();
        self.ui_alpha.clear();
        self.ui_add.clear();
    }

    #[inline]
    pub fn set_layer(&mut self, layer: Layer) {
        self.layer = layer;
    }

    #[inline]
    fn target(&mut self, additive: bool) -> &mut Vec<SpriteVertex> {
        match (self.layer, additive) {
            (Layer::Sky, false) => &mut self.sky_alpha,
            (Layer::Sky, true) => &mut self.sky_add,
            (Layer::World, false) => &mut self.world_alpha,
            (Layer::World, true) => &mut self.world_add,
            (Layer::Ui, false) => &mut self.ui_alpha,
            (Layer::Ui, true) => &mut self.ui_add,
        }
    }

    #[inline]
    fn push_quad_raw(&mut self, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bot: [f32; 4], tid: f32, additive: bool) {
        self.target(additive).extend_from_slice(&[
            SpriteVertex { pos_px: [x, y], uv: [0.0, 0.0], color: top, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y], uv: [1.0, 0.0], color: top, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y + h], uv: [1.0, 1.0], color: bot, tex_id: tid },
            SpriteVertex { pos_px: [x, y], uv: [0.0, 0.0], color: top, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y + h], uv: [1.0, 1.0], color: bot, tex_id: tid },
            SpriteVertex { pos_px: [x, y + h], uv: [0.0, 1.0], color: bot, tex_id: tid },
        ]);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.quad_uv(x, y, w, h, [0.0, 0.0, 1.0, 1.0], color, TEX_WHITE, false);
    }

    pub fn rect_add(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.quad_uv(x, y, w, h, [0.0, 0.0, 1.0, 1.0], color, TEX_WHITE, true);
    }

    pub fn rect_vgrad(&mut self, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bot: [f32; 4]) {
        self.push_quad_raw(x, y, w, h, top, bot, TEX_WHITE as f32, false);
    }

    pub fn rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: [f32; 4]) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y, t, h, color);
        self.rect(x + w - t, y, t, h, color);
    }

    // ==================== MODERN SDF GLASS UI PRIMITIVES (ALWAYS ON UI LAYER!) ====================

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: [f32; 4]) {
        let tid = encode_rrect_id(w, h, radius, 0);
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(x, y, w, h, color, color, tid, false);
        self.layer = prev;
    }

    pub fn rrect_vgrad(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, top: [f32; 4], bot: [f32; 4]) {
        let tid = encode_rrect_id(w, h, radius, 0);
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(x, y, w, h, top, bot, tid, false);
        self.layer = prev;
    }

    pub fn rrect_border(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, bold: bool, color: [f32; 4]) {
        let tid = encode_rrect_id(w, h, radius, if bold { 3 } else { 1 });
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(x, y, w, h, color, color, tid, false);
        self.layer = prev;
    }

    pub fn rrect_shadow(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, alpha: f32) {
        let pad = 10.0;
        let tid = encode_rrect_id(w + pad * 2.0, h + pad * 2.0, radius + pad * 0.5, 2);
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(
            x - pad,
            y - pad + 5.0,
            w + pad * 2.0,
            h + pad * 2.0,
            [0.0, 0.02, 0.06, alpha],
            [0.0, 0.02, 0.06, alpha],
            tid,
            false,
        );
        self.layer = prev;
    }

    pub fn glass_card(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: [f32; 4],
        bot: [f32; 4],
        rim: [f32; 4],
    ) {
        self.rrect_shadow(x, y, w, h, radius, 0.42);
        self.rrect_vgrad(x, y, w, h, radius, top, bot);
        self.rrect_border(x, y, w, h, radius, false, rim);
    }

    pub fn glass_button(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        selected: bool,
        primary: bool,
        text_scale: f32,
    ) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        let r = h * 0.5;
        let (top, bot, rim, txt_col) = if primary {
            if selected {
                (
                    [1.0, 0.84, 0.28, 0.98],
                    [0.98, 0.56, 0.12, 0.98],
                    [1.0, 0.96, 0.72, 0.95],
                    [0.08, 0.06, 0.02, 1.0],
                )
            } else {
                (
                    [1.0, 0.76, 0.22, 0.96],
                    [0.92, 0.46, 0.10, 0.96],
                    [1.0, 0.90, 0.55, 0.80],
                    [0.10, 0.07, 0.02, 1.0],
                )
            }
        } else if selected {
            (
                [0.16, 0.42, 0.72, 0.94],
                [0.08, 0.22, 0.44, 0.96],
                [0.52, 0.92, 1.0, 0.95],
                [1.0, 1.0, 1.0, 1.0],
            )
        } else {
            (
                [0.06, 0.13, 0.25, 0.86],
                [0.03, 0.07, 0.16, 0.92],
                [0.72, 0.90, 1.0, 0.34],
                [0.94, 0.97, 1.0, 0.98],
            )
        };

        self.rrect_shadow(x, y, w, h, r, if primary { 0.48 } else { 0.35 });
        if selected {
            let glow_col = if primary { [1.0, 0.78, 0.25, 0.24] } else { [0.35, 0.86, 1.0, 0.20] };
            self.glow(x + w * 0.5, y + h * 0.5, w * 0.48, glow_col);
        }
        self.rrect_vgrad(x, y, w, h, r, top, bot);
        self.rrect_border(x, y, w, h, r, selected, rim);

        let ty = y + (h - 7.0 * text_scale) * 0.5;
        if primary {
            self.text(x + w * 0.5, ty + 1.5, text_scale, [1.0, 0.96, 0.75, 0.55], TextAlign::Center, label);
            self.text(x + w * 0.5, ty, text_scale, txt_col, TextAlign::Center, label);
        } else {
            self.text_shadow(x + w * 0.5, ty, text_scale, txt_col, TextAlign::Center, label);
        }
        self.layer = prev;
    }

    pub fn rbar(&mut self, x: f32, y: f32, w: f32, h: f32, frac: f32, fg: [f32; 4], bg: [f32; 4]) {
        let r = h * 0.5;
        self.rrect(x, y, w, h, r, bg);
        let f = frac.clamp(0.0, 1.0);
        let fw = (w * f).max(if f > 0.01 { h } else { 0.0 }).min(w);
        if fw > 1.0 {
            self.rrect(x, y, fw, h, r, fg);
        }
    }

    pub fn circle_fill(&mut self, cx: f32, cy: f32, radius: f32, color: [f32; 4]) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(cx - radius, cy - radius, radius * 2.0, radius * 2.0, color, color, -1.0, false);
        self.layer = prev;
    }

    pub fn circle_vgrad(&mut self, cx: f32, cy: f32, radius: f32, top: [f32; 4], bot: [f32; 4]) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        self.push_quad_raw(cx - radius, cy - radius, radius * 2.0, radius * 2.0, top, bot, -1.0, false);
        self.layer = prev;
    }

    pub fn circle_shadow(&mut self, cx: f32, cy: f32, radius: f32, alpha: f32) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        let r = radius * 1.18;
        let col = [0.0, 0.02, 0.06, alpha];
        self.push_quad_raw(cx - r, cy - r + 5.0, r * 2.0, r * 2.0, col, col, -2.0, false);
        self.layer = prev;
    }

    pub fn circle_arc(&mut self, cx: f32, cy: f32, radius: f32, frac: f32, color: [f32; 4]) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        let pct = (frac.clamp(0.0, 1.0) * 1000.0).round() as i32;
        let tid = -(2000 + pct) as f32;
        self.push_quad_raw(cx - radius, cy - radius, radius * 2.0, radius * 2.0, color, color, tid, false);
        self.layer = prev;
    }

    // ==================== MODERN VECTOR TOUCH ICONS ====================

    pub fn icon_chevron(&mut self, cx: f32, cy: f32, size: f32, angle_rad: f32, thickness: f32, color: [f32; 4]) {
        let prev = self.layer;
        self.layer = Layer::Ui;
        let (s, c) = angle_rad.sin_cos();
        let rot = |lx: f32, ly: f32| -> (f32, f32) { (cx + lx * c - ly * s, cy + lx * s + ly * c) };
        let left = rot(-size * 0.44, size * 0.22);
        let tip = rot(0.0, -size * 0.26);
        let right = rot(size * 0.44, size * 0.22);
        self.line_quad(left.0, left.1, tip.0, tip.1, thickness, color, false);
        self.line_quad(tip.0, tip.1, right.0, right.1, thickness, color, false);
        self.circle_fill(tip.0, tip.1, thickness * 0.52, color);
        self.circle_fill(left.0, left.1, thickness * 0.48, color);
        self.circle_fill(right.0, right.1, thickness * 0.48, color);
        self.layer = prev;
    }

    pub fn icon_double_chevron(&mut self, cx: f32, cy: f32, size: f32, angle_rad: f32, thickness: f32, color: [f32; 4]) {
        let (s, c) = angle_rad.sin_cos();
        let off = size * 0.21;
        let fx = s * off;
        let fy = -c * off;
        self.icon_chevron(cx + fx, cy + fy, size * 0.85, angle_rad, thickness, color);
        let dim = [color[0], color[1], color[2], color[3] * 0.65];
        self.icon_chevron(cx - fx, cy - fy, size * 0.85, angle_rad, thickness * 0.88, dim);
    }

    pub fn icon_bolt(&mut self, cx: f32, cy: f32, size: f32, color: [f32; 4]) {
        let tid = TEX_WHITE as f32;
        let s = size * 0.5;
        let top_tip = [cx + s * 0.20, cy - s * 0.92];
        let mid_left = [cx - s * 0.52, cy + s * 0.08];
        let mid_c1 = [cx + s * 0.06, cy + s * 0.04];

        let mid_right = [cx + s * 0.52, cy - s * 0.08];
        let bot_tip = [cx - s * 0.20, cy + s * 0.92];
        let mid_c2 = [cx - s * 0.06, cy - s * 0.04];

        self.ui_alpha.extend_from_slice(&[
            SpriteVertex { pos_px: top_tip, uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_c1, uv: [1.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_left, uv: [0.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: top_tip, uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_right, uv: [1.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_c1, uv: [0.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_c2, uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: mid_right, uv: [1.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: bot_tip, uv: [0.0, 1.0], color, tex_id: tid },
        ]);
    }

    pub fn glow(&mut self, cx: f32, cy: f32, radius: f32, color: [f32; 4]) {
        self.quad_uv(
            cx - radius,
            cy - radius,
            radius * 2.0,
            radius * 2.0,
            [0.0, 0.0, 1.0, 1.0],
            color,
            TEX_GLOW,
            true,
        );
    }

    pub fn quad_uv(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        uv: [f32; 4],
        color: [f32; 4],
        tex_id: u32,
        additive: bool,
    ) {
        let tid = tex_id as f32;
        let v = [
            SpriteVertex { pos_px: [x, y], uv: [uv[0], uv[1]], color, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y], uv: [uv[2], uv[1]], color, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y + h], uv: [uv[2], uv[3]], color, tex_id: tid },
            SpriteVertex { pos_px: [x, y], uv: [uv[0], uv[1]], color, tex_id: tid },
            SpriteVertex { pos_px: [x + w, y + h], uv: [uv[2], uv[3]], color, tex_id: tid },
            SpriteVertex { pos_px: [x, y + h], uv: [uv[0], uv[3]], color, tex_id: tid },
        ];
        self.target(additive).extend_from_slice(&v);
    }

    pub fn sprite_rot(
        &mut self,
        tex_id: u32,
        cx: f32,
        cy: f32,
        w: f32,
        h: f32,
        angle_rad: f32,
        color: [f32; 4],
        additive: bool,
    ) {
        let (s, c) = angle_rad.sin_cos();
        let hw = w * 0.5;
        let hh = h * 0.5;
        let rot = |lx: f32, ly: f32| -> [f32; 2] { [cx + lx * c - ly * s, cy + lx * s + ly * c] };
        let p0 = rot(-hw, -hh);
        let p1 = rot( hw, -hh);
        let p2 = rot( hw,  hh);
        let p3 = rot(-hw,  hh);
        let tid = tex_id as f32;
        self.target(additive).extend_from_slice(&[
            SpriteVertex { pos_px: p0, uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: p1, uv: [1.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: p2, uv: [1.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: p0, uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: p2, uv: [1.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: p3, uv: [0.0, 1.0], color, tex_id: tid },
        ]);
    }

    pub fn line_quad(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, color: [f32; 4], additive: bool) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let nx = -dy / len * (thickness * 0.5);
        let ny = dx / len * (thickness * 0.5);
        let tid = TEX_WHITE as f32;
        self.target(additive).extend_from_slice(&[
            SpriteVertex { pos_px: [x0 + nx, y0 + ny], uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: [x1 + nx, y1 + ny], uv: [1.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: [x1 - nx, y1 - ny], uv: [1.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: [x0 + nx, y0 + ny], uv: [0.0, 0.0], color, tex_id: tid },
            SpriteVertex { pos_px: [x1 - nx, y1 - ny], uv: [1.0, 1.0], color, tex_id: tid },
            SpriteVertex { pos_px: [x0 - nx, y0 - ny], uv: [0.0, 1.0], color, tex_id: tid },
        ]);
    }

    pub fn ring(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        thickness: f32,
        segs: u32,
        color: [f32; 4],
        additive: bool,
    ) {
        let tid = TEX_WHITE as f32;
        let irx = (rx - thickness).max(0.0);
        let iry = (ry - thickness).max(0.0);
        let target = self.target(additive);
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let o0 = [cx + c0 * rx, cy + s0 * ry];
            let o1 = [cx + c1 * rx, cy + s1 * ry];
            let i0 = [cx + c0 * irx, cy + s0 * iry];
            let i1 = [cx + c1 * irx, cy + s1 * iry];
            target.extend_from_slice(&[
                SpriteVertex { pos_px: o0, uv: [0.0, 0.0], color, tex_id: tid },
                SpriteVertex { pos_px: o1, uv: [1.0, 0.0], color, tex_id: tid },
                SpriteVertex { pos_px: i1, uv: [1.0, 1.0], color, tex_id: tid },
                SpriteVertex { pos_px: o0, uv: [0.0, 0.0], color, tex_id: tid },
                SpriteVertex { pos_px: i1, uv: [1.0, 1.0], color, tex_id: tid },
                SpriteVertex { pos_px: i0, uv: [0.0, 1.0], color, tex_id: tid },
            ]);
        }
    }

    pub fn text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], align: TextAlign, s: &str) {
        let step = 6.0 * scale;
        let width = if s.is_empty() { 0.0 } else { (s.chars().count() as f32) * step - scale };
        let start_x = match align {
            TextAlign::Left => x,
            TextAlign::Center => x - width * 0.5,
            TextAlign::Right => x - width,
        };
        let mut cx = start_x;
        for ch in s.chars() {
            let g = glyph_5x7(ch.to_ascii_uppercase());
            for (row, &bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if (bits >> (4 - col)) & 1 != 0 {
                        self.rect(cx + col as f32 * scale, y + row as f32 * scale, scale, scale, color);
                    }
                }
            }
            cx += step;
        }
    }

    pub fn text_shadow(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], align: TextAlign, s: &str) {
        let sh = (scale * 0.85).max(1.2);
        self.text(x + sh, y + sh, scale, [0.0, 0.02, 0.08, color[3] * 0.65], align, s);
        self.text(x, y, scale, color, align, s);
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '#' => [0x0A, 0x1F, 0x0A, 0x0A, 0x1F, 0x0A, 0x00],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '*' => [0x04, 0x15, 0x0E, 0x1F, 0x0E, 0x15, 0x04],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        _ => [0x00; 7],
    }
}
