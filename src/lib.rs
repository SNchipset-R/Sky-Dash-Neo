pub mod audio;
pub mod draw;
pub mod game;
pub mod levels;
pub mod mobile;
pub mod particles;
pub mod renderer;
pub mod settings;

use draw::{DrawList, TEX_CITY, TEX_CLOUD, TEX_LOGO, TEX_PLANE, TEX_SN_LOGO, TEX_WALL};
use game::{Input, Screen, SkyDashGame};
use mobile::PointerPoint;
use renderer::Vulkan2D;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

// Embedded original GMS2 pixel sprites -> zero external file issues on Android & Linux!
const PNG_PLANE: &[u8] = include_bytes!("../assets/sprites/plane_idle.png");
const PNG_CITY: &[u8] = include_bytes!("../assets/sprites/city.png");
const PNG_CLOUD: &[u8] = include_bytes!("../assets/sprites/cloud.png");
const PNG_WALL: &[u8] = include_bytes!("../assets/sprites/wall.png");
const PNG_LOGO: &[u8] = include_bytes!("../assets/sprites/logo.png");
const PNG_SN_LOGO: &[u8] = include_bytes!("../assets/sprites/sn_logo.png");

unsafe fn load_embedded_sprites(r: &mut Vulkan2D) -> Result<(), String> {
    r.upload_png_bytes(TEX_PLANE as usize, PNG_PLANE)?;
    r.upload_png_bytes(TEX_CITY as usize, PNG_CITY)?;
    r.upload_png_bytes(TEX_CLOUD as usize, PNG_CLOUD)?;
    r.upload_png_bytes(TEX_WALL as usize, PNG_WALL)?;
    r.upload_png_bytes(TEX_LOGO as usize, PNG_LOGO)?;
    r.upload_png_bytes(TEX_SN_LOGO as usize, PNG_SN_LOGO)?;
    Ok(())
}

struct App {
    game: SkyDashGame,
    input: Input,
    dl: DrawList,
    window: Option<Arc<Window>>,
    renderer: Option<Vulkan2D>,
    last_frame: Instant,
    init_err: Option<String>,
    width: u32,
    height: u32,
}

#[cfg(target_os = "android")]
unsafe fn request_android_high_refresh(win: &Window, hz: f32) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(wh) = win.window_handle() {
        if let RawWindowHandle::AndroidNdk(h) = wh.as_raw() {
            let nw = h.a_native_window.as_ptr();
            let lib = libc::dlopen(c"libandroid.so".as_ptr() as *const std::ffi::c_char, libc::RTLD_NOW);
            if !lib.is_null() {
                let sym = libc::dlsym(lib, c"ANativeWindow_setFrameRate".as_ptr() as *const std::ffi::c_char);
                if !sym.is_null() {
                    let set_fn: unsafe extern "C" fn(*mut std::ffi::c_void, f32, i8) -> i32 =
                        std::mem::transmute(sym);
                    let r = set_fn(nw, hz, 0);
                    log::info!("[SKY DASH NEO] ANativeWindow_setFrameRate({hz}Hz) => {r}");
                }
                libc::dlclose(lib);
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Always tear down any existing Vulkan surface/swapchain BEFORE recreating on Android resume/rotate!
        self.renderer = None;
        self.window = None;

        let attrs = Window::default_attributes()
            .with_title("SKY DASH NEO")
            .with_inner_size(LogicalSize::new(self.width, self.height));
        let win = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("create_window failed: {e}");
                self.init_err = Some(format!("create_window: {e}"));
                event_loop.exit();
                return;
            }
        };
        #[cfg(target_os = "android")]
        unsafe {
            request_android_high_refresh(win.as_ref(), 120.0);
        }
        let sz = win.inner_size();
        let init_res = (|| -> Result<Vulkan2D, String> {
            unsafe {
                let mut r = Vulkan2D::new_windowed(
                    win.as_ref(),
                    sz.width.max(1),
                    sz.height.max(1),
                    self.game.settings().vsync,
                )?;
                load_embedded_sprites(&mut r)?;
                Ok(r)
            }
        })();
        match init_res {
            Ok(r) => {
                log::info!(
                    "[SKY DASH NEO] Vulkan Active on {} ({}x{}, Cap: {})",
                    r.gpu_name,
                    sz.width,
                    sz.height,
                    self.game.settings().fps_cap.label()
                );
                self.renderer = Some(r);
                self.window = Some(win);
                self.last_frame = Instant::now();
            }
            Err(e) => {
                log::error!("Vulkan init failed: {e}");
                self.init_err = Some(e);
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android lifecycle: release Vulkan swapchain & surface cleanly before ANativeWindow disappears!
        log::info!("[SKY DASH NEO] Suspended — releasing Vulkan surface");
        self.game.save.save();
        self.renderer = None;
        self.window = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.game.save.save();
                event_loop.exit();
            }
            WindowEvent::Resized(s) => {
                if let Some(ref mut r) = self.renderer {
                    let _ = unsafe { r.resize(s.width, s.height) };
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.input.mouse_pos = (position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let down = state == ElementState::Pressed;
                if down && !self.input.mouse_down {
                    self.input.mouse_clicked = true;
                }
                self.input.mouse_down = down;
                self.input.real_mouse_down = down;
            }
            WindowEvent::Touch(t) => {
                self.input.any_touch_seen = true;
                let px = t.location.x as f32;
                let py = t.location.y as f32;
                match t.phase {
                    TouchPhase::Started => {
                        self.input.mouse_pos = (px, py);
                        self.input.mouse_clicked = true;
                        self.input.mouse_down = true;
                        self.input.pointers.retain(|p| p.id != t.id);
                        self.input.pointers.push(PointerPoint { id: t.id, x: px, y: py });
                    }
                    TouchPhase::Moved => {
                        if let Some(p) = self.input.pointers.iter_mut().find(|p| p.id == t.id) {
                            p.x = px;
                            p.y = py;
                        }
                        if self.input.pointers.len() == 1 {
                            self.input.mouse_pos = (px, py);
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.input.pointers.retain(|p| p.id != t.id);
                        if let Some(rem) = self.input.pointers.last() {
                            self.input.mouse_pos = (rem.x, rem.y);
                        } else {
                            self.input.mouse_down = false;
                        }
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    // Map Android system Back button cleanly to Escape
                    let mapped = if code == KeyCode::BrowserBack {
                        KeyCode::Escape
                    } else {
                        code
                    };
                    if event.state == ElementState::Pressed {
                        if self.input.held.insert(mapped) {
                            self.input.pressed.insert(mapped);
                        }
                    } else {
                        self.input.held.remove(&mapped);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                // On Desktop apply software FPS cap; on Android let SurfaceFlinger hardware VSync pace 60/120Hz cleanly!
                #[cfg(not(target_os = "android"))]
                if let Some(hz) = self.game.settings().fps_cap.target_hz() {
                    let target = Duration::from_secs_f64(1.0 / hz);
                    let elapsed = self.last_frame.elapsed();
                    if elapsed < target {
                        let rem = target - elapsed;
                        if rem > Duration::from_millis(2) {
                            std::thread::sleep(rem - Duration::from_millis(1));
                        }
                        while self.last_frame.elapsed() < target {
                            std::hint::spin_loop();
                        }
                    }
                }

                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().clamp(0.0002, 0.05);
                self.last_frame = now;
                let inst_fps = 1.0 / dt;
                self.game.fps_smooth += (inst_fps - self.game.fps_smooth) * 0.10;
                self.game.frame_ms = dt * 1000.0;

                let (sw, sh) = match self.renderer {
                    Some(ref r) => (r.extent.width as f32, r.extent.height as f32),
                    None => return,
                };

                self.game.update_and_render(dt, &self.input, sw, sh, &mut self.dl);

                if let Some(v) = self.game.vsync_changed.take() {
                    if let Some(ref mut r) = self.renderer {
                        let _ = unsafe { r.set_vsync(v) };
                    }
                }

                if self.game.request_quit {
                    self.game.save.save();
                    event_loop.exit();
                    return;
                }

                if let Some(ref mut r) = self.renderer {
                    match unsafe { r.render(&self.dl, None) } {
                        Ok(need_resize) => {
                            if need_resize {
                                if let Some(ref w) = self.window {
                                    let s = w.inner_size();
                                    let _ = unsafe { r.resize(s.width, s.height) };
                                }
                            }
                        }
                        Err(e) => {
                            log::error!("[SKY DASH NEO] Render error: {e}");
                            // On Android surface errors, try recreating swapchain instead of aborting
                            if let Some(ref w) = self.window {
                                let s = w.inner_size();
                                let _ = unsafe { r.resize(s.width.max(1), s.height.max(1)) };
                            }
                        }
                    }
                }

                self.input.begin_frame();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(ref w) = self.window {
            w.request_redraw();
        }
    }
}

/// Android NativeActivity Entry Point (`libsky_dash_neo.so` -> `android_main`).
#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("SkyDashNEO"),
    );
    std::panic::set_hook(Box::new(|info| {
        log::error!("[SKY DASH NEO] PANIC: {info}");
    }));
    log::info!("Starting SKY DASH NEO v1.2.0 on Android!");

    let save_dir = app.internal_data_path();
    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("Failed creating Android EventLoop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut game = SkyDashGame::new(false, None, 0, save_dir);
    game.save.settings.mobile_controls = settings::MobileControlMode::AlwaysOn;

    let mut runner = App {
        game,
        input: Input::default(),
        dl: DrawList::new(),
        window: None,
        renderer: None,
        last_frame: Instant::now(),
        init_err: None,
        width: 1920,
        height: 1080,
    };
    let _ = event_loop.run_app(&mut runner);
}

pub fn run_headless(
    width: u32,
    height: u32,
    frames: u32,
    screen: Option<Screen>,
    level: usize,
    screenshot: Option<PathBuf>,
) -> Result<(), String> {
    let mut r = unsafe {
        let mut r = Vulkan2D::new_headless(width, height)?;
        load_embedded_sprites(&mut r)?;
        r
    };
    let mut game = SkyDashGame::new(true, screen, level, None);
    let mut input = Input::default();
    let mut dl = DrawList::new();
    let dt = 1.0 / 240.0;

    let t0 = Instant::now();
    for f in 0..frames.max(1) {
        input.begin_frame();
        if matches!(game.screen, Screen::Playing) {
            if f > 30 && f < frames.saturating_sub(20) {
                input.held.insert(KeyCode::ShiftLeft);
            }
            if f == frames / 2 {
                input.pressed.insert(KeyCode::Space);
            }
            if f > frames / 3 && f < frames / 2 {
                input.held.insert(KeyCode::KeyW);
            } else {
                input.held.remove(&KeyCode::KeyW);
            }
        }
        game.fps_smooth = 240.0;
        game.frame_ms = 4.16;
        game.update_and_render(dt, &input, width as f32, height as f32, &mut dl);
        let shot = if f + 1 == frames { screenshot.as_deref() } else { None };
        unsafe { r.render(&dl, shot)?; }
    }
    let elapsed = t0.elapsed().as_secs_f64();
    println!(
        "[SKY DASH NEO] Headless Vulkan 1.1 on {} ({}x{}): {} frames in {:.3}s => {:.1} FPS ({:.3} ms/f)",
        r.gpu_name, width, height, frames, elapsed, frames as f64 / elapsed.max(1e-6), (elapsed * 1000.0) / frames as f64
    );
    Ok(())
}

pub fn run_desktop() {
    let args: Vec<String> = std::env::args().collect();
    let mut headless = false;
    let mut width = 1366u32;
    let mut height = 768u32;
    let mut frames = 240u32;
    let mut level = 0usize;
    let mut screen: Option<Screen> = None;
    let mut screenshot: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--headless" => { headless = true; i += 1; }
            "--width" if i + 1 < args.len() => { width = args[i + 1].parse().unwrap_or(1366); i += 2; }
            "--height" if i + 1 < args.len() => { height = args[i + 1].parse().unwrap_or(768); i += 2; }
            "--frames" if i + 1 < args.len() => { frames = args[i + 1].parse().unwrap_or(240); i += 2; }
            "--level" if i + 1 < args.len() => { level = args[i + 1].parse::<usize>().unwrap_or(1).saturating_sub(1).min(7); i += 2; }
            "--screen" if i + 1 < args.len() => {
                screen = match args[i + 1].to_lowercase().as_str() {
                    "splash" => Some(Screen::IntroSplash),
                    "menu" => Some(Screen::MainMenu),
                    "levels" => Some(Screen::LevelSelect),
                    "play" => Some(Screen::Playing),
                    "settings" => Some(Screen::Settings { from_pause: false }),
                    "editor" => Some(Screen::MobileEditor { from_pause: false }),
                    _ => None,
                };
                i += 2;
            }
            "--screenshot" if i + 1 < args.len() => { screenshot = Some(PathBuf::from(&args[i + 1])); i += 2; }
            _ => i += 1,
        }
    }

    if headless {
        if let Err(e) = run_headless(width, height, frames, screen, level, screenshot) {
            eprintln!("Fatal error: {e}");
            std::process::exit(1);
        }
        return;
    }

    let event_loop = EventLoop::new().expect("EventLoop failed");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        game: SkyDashGame::new(false, screen, level, None),
        input: Input::default(),
        dl: DrawList::new(),
        window: None,
        renderer: None,
        last_frame: Instant::now(),
        init_err: None,
        width,
        height,
    };
    event_loop.run_app(&mut app).expect("EventLoop run failed");
    if let Some(err) = app.init_err {
        eprintln!("Fatal error: {err}");
        std::process::exit(1);
    }
}
