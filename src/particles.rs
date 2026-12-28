use crate::draw::{DrawList, TextAlign, TEX_PLANE};

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [f32; 4],
    pub gravity: f32,
    pub drag: f32,
    pub phase: f32,
    pub glow: bool,
    pub additive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Afterimage {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Shockwave {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct FloatingText {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
    pub scale: f32,
    pub text: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.max(0xCAFE_BABE) }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / ((1u32 << 24) as f32))
    }

    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f32() * (b - a)
    }
}

/// Complete VFX Manager: vapor trails, dash shards, explosions, tower debris, shockwaves,
/// plane afterimages, fireworks, and floating score popups (100% delta-time independent for 240 FPS!).
pub struct FxSystem {
    pub particles: Vec<Particle>,
    pub afterimages: Vec<Afterimage>,
    pub shockwaves: Vec<Shockwave>,
    pub popups: Vec<FloatingText>,
    pub rng: Rng,
}

impl FxSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(2048),
            afterimages: Vec::with_capacity(32),
            shockwaves: Vec::with_capacity(32),
            popups: Vec::with_capacity(32),
            rng: Rng::new(0x5EED_DA54),
        }
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.afterimages.clear();
        self.shockwaves.clear();
        self.popups.clear();
    }

    pub fn emit_flight_trail(&mut self, x: f32, y: f32, hsp: f32, vsp: f32, thrust: bool, dashing: bool, mult: f32) {
        let count = ((if dashing { 3.0 } else if thrust { 2.0 } else { 1.0 }) * mult).round().max(1.0) as usize;
        for _ in 0..count {
            let (color, size, life, additive, glow) = if dashing {
                let c = if self.rng.f32() < 0.5 {
                    [1.0, 0.92, 0.45, 1.0]
                } else {
                    [0.32, 0.92, 1.0, 1.0]
                };
                (c, self.rng.range(10.0, 18.0), self.rng.range(0.18, 0.36), true, true)
            } else if thrust {
                let c = if self.rng.f32() < 0.6 {
                    [0.38, 0.84, 1.0, 0.95]
                } else {
                    [0.82, 0.96, 1.0, 0.95]
                };
                (c, self.rng.range(11.0, 18.0), self.rng.range(0.25, 0.52), true, false)
            } else {
                ([0.82, 0.93, 1.0, 0.72], self.rng.range(8.0, 14.0), self.rng.range(0.28, 0.58), false, false)
            };
            self.particles.push(Particle {
                x: x - self.rng.range(0.0, 26.0),
                y: y + self.rng.range(-5.0, 5.0),
                vx: -self.rng.range(60.0, 240.0) - hsp.max(0.0) * 0.14,
                vy: vsp * 0.45 + self.rng.range(-25.0, 25.0),
                life,
                max_life: life,
                size,
                color,
                gravity: -22.0,
                drag: 2.2,
                phase: self.rng.range(0.0, 6.28),
                glow,
                additive,
            });
        }
    }

    pub fn emit_dash_burst(&mut self, x: f32, y: f32, mult: f32) {
        self.shockwaves.push(Shockwave {
            x,
            y,
            radius: 18.0,
            max_radius: 195.0,
            life: 0.32,
            max_life: 0.32,
            color: [0.35, 0.92, 1.0, 0.95],
        });
        let n = (18.0 * mult).round().max(6.0) as usize;
        for _ in 0..n {
            let ang = self.rng.range(std::f32::consts::PI * 0.65, std::f32::consts::PI * 1.35);
            let spd = self.rng.range(180.0, 560.0);
            let col = if self.rng.f32() < 0.55 {
                [1.0, 0.90, 0.38, 1.0]
            } else {
                [0.40, 0.96, 1.0, 1.0]
            };
            let life = self.rng.range(0.20, 0.44);
            self.particles.push(Particle {
                x,
                y: y + self.rng.range(-12.0, 12.0),
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                life,
                max_life: life,
                size: self.rng.range(10.0, 18.0),
                color: col,
                gravity: 40.0,
                drag: 2.4,
                phase: self.rng.range(0.0, 6.28),
                glow: true,
                additive: true,
            });
        }
    }

    pub fn emit_crash_explosion(&mut self, x: f32, y: f32, ix: f32, iy: f32, hit_building: bool, mult: f32) {
        self.shockwaves.push(Shockwave {
            x: ix,
            y: iy,
            radius: 20.0,
            max_radius: 260.0,
            life: 0.42,
            max_life: 0.42,
            color: [1.0, 0.72, 0.25, 1.0],
        });
        // Original GMS2 sparse pixel fireball blast!
        let n_fire = (44.0 * mult).round().max(18.0) as usize;
        for _ in 0..n_fire {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let spd = self.rng.range(180.0, 780.0);
            let life = self.rng.range(0.55, 1.15);
            let c_pick = self.rng.f32();
            let col = if c_pick < 0.28 {
                [1.0, 0.98, 0.58, 1.0]
            } else if c_pick < 0.60 {
                [1.0, 0.62, 0.22, 1.0]
            } else if c_pick < 0.85 {
                [1.0, 0.24, 0.16, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * spd,
                vy: a.sin() * spd - 90.0,
                life,
                max_life: life,
                size: self.rng.range(16.0, 30.0),
                color: col,
                gravity: 340.0,
                drag: 1.2,
                phase: self.rng.range(0.0, 6.28),
                glow: true,
                additive: true,
            });
        }
        // Dark smoke puffs
        let n_smoke = (18.0 * mult).round().max(8.0) as usize;
        for _ in 0..n_smoke {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let spd = self.rng.range(60.0, 260.0);
            let life = self.rng.range(0.65, 1.25);
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * spd,
                vy: a.sin() * spd - 60.0,
                life,
                max_life: life,
                size: self.rng.range(22.0, 38.0),
                color: [0.16, 0.19, 0.25, 0.85],
                gravity: -55.0,
                drag: 2.0,
                phase: self.rng.range(0.0, 6.28),
                glow: false,
                additive: false,
            });
        }
        // Skyscraper glass & concrete debris shards (faithful to original GMS2 `Collision_obj_wall.gml`!)
        if hit_building {
            let n_deb = (34.0 * mult).round().max(14.0) as usize;
            let palette = [
                [1.0, 0.88, 0.44, 1.0],
                [0.35, 0.86, 1.0, 1.0],
                [0.68, 0.78, 0.84, 1.0],
                [0.28, 0.41, 0.56, 1.0],
            ];
            for _ in 0..n_deb {
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let spd = self.rng.range(110.0, 440.0);
                let life = self.rng.range(0.45, 0.95);
                let col = palette[(self.rng.next_u64() as usize) % palette.len()];
                self.particles.push(Particle {
                    x: ix,
                    y: iy,
                    vx: a.cos() * spd,
                    vy: a.sin() * spd - 110.0,
                    life,
                    max_life: life,
                    size: self.rng.range(8.0, 16.0),
                    color: col,
                    gravity: 520.0,
                    drag: 1.0,
                    phase: self.rng.range(0.0, 6.28),
                    glow: false,
                    additive: false,
                });
            }
        }
    }

    pub fn emit_collect_burst(&mut self, x: f32, y: f32, color: [f32; 4], mult: f32) {
        self.shockwaves.push(Shockwave {
            x,
            y,
            radius: 12.0,
            max_radius: 115.0,
            life: 0.28,
            max_life: 0.28,
            color,
        });
        let n = (16.0 * mult).round().max(6.0) as usize;
        for _ in 0..n {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let spd = self.rng.range(120.0, 420.0);
            let life = self.rng.range(0.25, 0.52);
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * spd,
                vy: a.sin() * spd,
                life,
                max_life: life,
                size: self.rng.range(8.0, 15.0),
                color,
                gravity: 80.0,
                drag: 2.5,
                phase: self.rng.range(0.0, 6.28),
                glow: true,
                additive: true,
            });
        }
    }

    pub fn emit_firework(&mut self, x: f32, y: f32, mult: f32) {
        let cols = [
            [1.0, 0.86, 0.32, 1.0],
            [0.32, 0.94, 1.0, 1.0],
            [1.0, 0.32, 0.72, 1.0],
            [0.42, 1.0, 0.62, 1.0],
        ];
        let col = cols[(self.rng.next_u64() as usize) % cols.len()];
        self.emit_collect_burst(x, y, col, mult * 1.4);
    }

    pub fn add_afterimage(&mut self, x: f32, y: f32, angle: f32, color: [f32; 4]) {
        self.afterimages.push(Afterimage {
            x,
            y,
            angle,
            life: 0.22,
            max_life: 0.22,
            color,
        });
    }

    pub fn add_popup(&mut self, x: f32, y: f32, text: String, color: [f32; 4], scale: f32) {
        self.popups.push(FloatingText {
            x,
            y,
            vy: -115.0,
            life: 0.95,
            max_life: 0.95,
            color,
            scale,
            text,
        });
    }

    pub fn update(&mut self, dt: f32, world_bottom: f32) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            p.phase += dt * 10.0;
            p.vx += (p.phase.sin() * 28.0) * dt;
            p.vy += (p.gravity + (p.phase * 0.73).cos() * 22.0) * dt;
            let damp = (-p.drag * dt).exp();
            p.vx *= damp;
            p.vy *= damp;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.y > world_bottom - 4.0 {
                p.y = world_bottom - 4.0;
                p.vy = -p.vy.abs() * 0.35;
                p.vx *= 0.72;
            }
            i += 1;
        }

        let mut i = 0;
        while i < self.afterimages.len() {
            self.afterimages[i].life -= dt;
            if self.afterimages[i].life <= 0.0 {
                self.afterimages.swap_remove(i);
            } else {
                i += 1;
            }
        }

        let mut i = 0;
        while i < self.shockwaves.len() {
            let s = &mut self.shockwaves[i];
            s.life -= dt;
            if s.life <= 0.0 {
                self.shockwaves.swap_remove(i);
            } else {
                let t = 1.0 - (s.life / s.max_life).clamp(0.0, 1.0);
                s.radius = s.max_radius * (1.0 - (1.0 - t).powi(3));
                i += 1;
            }
        }

        let mut i = 0;
        while i < self.popups.len() {
            let p = &mut self.popups[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.popups.swap_remove(i);
            } else {
                p.y += p.vy * dt;
                p.vy *= (-2.5 * dt).exp();
                i += 1;
            }
        }
    }

    pub fn render<F>(&self, dl: &mut DrawList, world_to_screen: F, scale: f32, plane_w: f32, plane_h: f32, glow_on: bool)
    where
        F: Fn(f32, f32) -> (f32, f32),
    {
        for a in &self.afterimages {
            let f = (a.life / a.max_life).clamp(0.0, 1.0);
            let (sx, sy) = world_to_screen(a.x, a.y);
            dl.sprite_rot(
                TEX_PLANE,
                sx,
                sy,
                plane_w * scale,
                plane_h * scale,
                a.angle,
                [a.color[0], a.color[1], a.color[2], f * 0.45],
                true,
            );
        }

        for sw in &self.shockwaves {
            let f = (sw.life / sw.max_life).clamp(0.0, 1.0);
            let (sx, sy) = world_to_screen(sw.x, sw.y);
            let r = sw.radius * scale;
            dl.ring(
                sx,
                sy,
                r,
                r,
                (14.0 * f * scale).max(2.0),
                28,
                [sw.color[0], sw.color[1], sw.color[2], f * sw.color[3]],
                true,
            );
        }

        for p in &self.particles {
            let f = (p.life / p.max_life).clamp(0.0, 1.0);
            let (sx, sy) = world_to_screen(p.x, p.y);
            let sz = (p.size * (0.65 + 0.65 * f) * scale).max(2.0);
            let col = [p.color[0], p.color[1], p.color[2], p.color[3] * f];
            if glow_on && p.glow && f > 0.35 {
                dl.glow(sx, sy, sz * 1.9, [p.color[0], p.color[1], p.color[2], f * 0.38]);
            }
            if p.additive {
                dl.rect_add(sx - sz * 0.5, sy - sz * 0.5, sz, sz, col);
            } else {
                dl.rect(sx - sz * 0.5, sy - sz * 0.5, sz, sz, col);
            }
        }

        for pop in &self.popups {
            let f = (pop.life / pop.max_life).clamp(0.0, 1.0);
            let (sx, sy) = world_to_screen(pop.x, pop.y);
            dl.text_shadow(
                sx,
                sy,
                (pop.scale * scale * 2.2).max(1.8),
                [pop.color[0], pop.color[1], pop.color[2], f],
                TextAlign::Center,
                &pop.text,
            );
        }
    }
}
