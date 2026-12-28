use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

const SAMPLE_RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug)]
pub enum Sfx {
    Dash,
    Star(u32),
    BoostRing,
    NearMiss,
    Crash,
    Victory,
    UiMove,
    UiClick,
    UiBack,
    Pause,
    Thunder,
}

struct ActiveVoice {
    samples: Vec<[f32; 2]>,
    pos: usize,
}

/// Lush, warm, dreamy stereo ambient Rhodes + celesta harp + analog sky pad with stereo reverb!
/// Plays cleanly in menus & victory; smoothly fades out to silence during gameplay.
struct SkyHorizonBgm {
    sample_idx: u64,
    fade: f32,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_idx: usize,
    lp_l: f32,
    lp_r: f32,
}

impl SkyHorizonBgm {
    fn new() -> Self {
        // Stereo ping-pong ambient reverb/echo (~340ms L, ~410ms R)
        Self {
            sample_idx: 0,
            fade: 1.0,
            delay_l: vec![0.0; (SAMPLE_RATE as f32 * 0.34) as usize],
            delay_r: vec![0.0; (SAMPLE_RATE as f32 * 0.41) as usize],
            delay_idx: 0,
            lp_l: 0.0,
            lp_r: 0.0,
        }
    }

    #[inline]
    fn next_stereo(&mut self, target_gain: f32) -> [f32; 2] {
        // Smooth click-free fade in/out (~0.45s)
        let alpha = 1.0 / (SAMPLE_RATE as f32 * 0.40);
        self.fade += (target_gain - self.fade) * alpha;
        if self.fade < 0.0005 && target_gain < 0.0005 {
            self.sample_idx = self.sample_idx.wrapping_add(1);
            return [0.0, 0.0];
        }

        let t = self.sample_idx as f32 / SAMPLE_RATE as f32;
        self.sample_idx = self.sample_idx.wrapping_add(1);

        // 80 BPM chill aviation sky progression: Fmaj9 -> Em7 -> Dm9 -> Cmaj9 (4 bars each = 12s cycle)
        let beat_dur = 60.0 / 80.0; // 0.75s per beat
        let bar_dur = beat_dur * 4.0; // 3.0s per chord
        let bar_f = t / bar_dur;
        let bar = (bar_f as usize) % 4;
        let bar_t = bar_f.fract() * bar_dur;

        // Warm 4-note voicings (Hz): gentle, emotional, zero harsh dissonance
        let chords: [[f32; 4]; 4] = [
            [174.61, 261.63, 329.63, 392.00], // Fmaj9 (F3 C4 E4 G4)
            [164.81, 246.94, 293.66, 392.00], // Em7   (E3 B3 D4 G4)
            [146.83, 220.00, 261.63, 329.63], // Dm9   (D3 A3 C4 E4)
            [130.81, 196.00, 246.94, 293.66], // Cmaj9 (C3 G3 B3 D4)
        ];
        let roots = [87.31f32, 82.41, 73.42, 65.41]; // Soft warm sub bass
        let chord = chords[bar];

        // 1. Warm Rhodes electric piano chord (soft attack, bell-like decay, subtle tremolo)
        let env_ep = (1.0 - (-bar_t * 26.0).exp()) * (-bar_t * 0.85).exp();
        let trem = 0.88 + 0.12 * (t * 3.8 * TAU).sin();
        let mut ep_l = 0.0f32;
        let mut ep_r = 0.0f32;
        for (i, &hz) in chord.iter().enumerate() {
            let p = t * hz * TAU;
            // Warm Rhodes timbre: pure sine + gentle 2nd harmonic + tiny tine shimmer
            let tine = (-bar_t * 7.5).exp() * 0.14 * (p * 3.0).sin();
            let note = (p.sin() * 0.76 + (p * 2.0).sin() * 0.16 + tine) * env_ep;
            let pan = 0.35 + (i as f32 / 3.0) * 0.30;
            ep_l += note * (1.0 - pan) * 0.16;
            ep_r += note * pan * 0.16;
        }
        ep_l *= trem;
        ep_r *= trem;

        // 2. Lush detuned breathing sky pad (warm stereo wash)
        let pad_env = (1.0 - (-bar_t * 2.2).exp()) * (1.0 - (bar_t / bar_dur).powi(4) * 0.25);
        let pad_hz1 = chord[1];
        let pad_hz2 = chord[2];
        let pad_l = ((t * (pad_hz1 * 0.998) * TAU).sin() + (t * (pad_hz2 * 1.002) * TAU).sin() * 0.7) * pad_env * 0.055;
        let pad_r = ((t * (pad_hz1 * 1.002) * TAU).sin() + (t * (pad_hz2 * 0.998) * TAU).sin() * 0.7) * pad_env * 0.055;

        // 3. Soft warm sub bass
        let sub_env = (1.0 - (-bar_t * 14.0).exp()) * (-bar_t * 0.45).exp();
        let sub = (t * roots[bar] * TAU).sin() * sub_env * 0.13;

        // 4. Delicate celesta / sky-harp arpeggio notes (8th notes, gentle stereo shimmer)
        let eighth = beat_dur * 0.5;
        let step_f = t / eighth;
        let step = step_f as usize;
        let st = step_f.fract() * eighth;
        // Sparse melodic pattern so it breathes beautifully
        let play_note = matches!(step % 8, 0 | 2 | 3 | 5 | 6);
        let (arp_l, arp_r) = if play_note {
            let melody_idx = [3, 2, 1, 3, 2, 3, 1, 0][step % 8];
            let hz = chord[melody_idx] * 2.0;
            let a_env = (1.0 - (-st * 85.0).exp()) * (-st * 5.2).exp();
            let v = ((t * hz * TAU).sin() * 0.78 + (t * hz * 2.0 * TAU).sin() * 0.18) * a_env * 0.095;
            if step % 2 == 0 { (v * 0.72, v * 0.35) } else { (v * 0.35, v * 0.72) }
        } else {
            (0.0, 0.0)
        };

        let dry_l = ep_l + pad_l + sub + arp_l;
        let dry_r = ep_r + pad_r + sub + arp_r;

        // 5. Warm low-passed stereo ping-pong reverb/delay tail
        let dl_len = self.delay_l.len();
        let dr_len = self.delay_r.len();
        let wet_l = self.delay_l[self.delay_idx % dl_len];
        let wet_r = self.delay_r[self.delay_idx % dr_len];

        // Gentle warm low-pass filter on reverb feedback so highs stay silky
        self.lp_l += (wet_r * 0.42 + dry_l * 0.38 - self.lp_l) * 0.18;
        self.lp_r += (wet_l * 0.42 + dry_r * 0.38 - self.lp_r) * 0.18;
        self.delay_l[self.delay_idx % dl_len] = self.lp_l;
        self.delay_r[self.delay_idx % dr_len] = self.lp_r;
        self.delay_idx = self.delay_idx.wrapping_add(1);

        let out_l = (dry_l + wet_l * 0.45) * self.fade;
        let out_r = (dry_r + wet_r * 0.45) * self.fade;
        [out_l.clamp(-0.85, 0.85), out_r.clamp(-0.85, 0.85)]
    }
}

struct MixerState {
    bgm: SkyHorizonBgm,
    voices: Vec<ActiveVoice>,
    music_gain: f32,
    music_active: bool,
    sfx_gain: f32,
}

impl MixerState {
    fn new() -> Self {
        Self {
            bgm: SkyHorizonBgm::new(),
            voices: Vec::with_capacity(16),
            music_gain: 0.45,
            music_active: true,
            sfx_gain: 0.85,
        }
    }

    fn mix_stereo_frame(&mut self) -> [f32; 2] {
        let target_bgm = if self.music_active { self.music_gain } else { 0.0 };
        let [mut l, mut r] = self.bgm.next_stereo(target_bgm);

        let mut i = 0;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            if v.pos < v.samples.len() {
                let s = v.samples[v.pos];
                l += s[0];
                r += s[1];
                v.pos += 1;
                i += 1;
            } else {
                self.voices.swap_remove(i);
            }
        }
        // Soft analog limiter so overlapping explosions + rings never clip harshly
        [(l).tanh().clamp(-0.95, 0.95), (r).tanh().clamp(-0.95, 0.95)]
    }
}

// ==================== DESKTOP BACKEND (RODIO STEREO) ====================
#[cfg(not(target_os = "android"))]
mod backend {
    use super::{MixerState, SAMPLE_RATE};
    use rodio::{OutputStream, Sink, Source};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    struct LiveStereoSource {
        mixer: Arc<Mutex<MixerState>>,
        pending_r: Option<f32>,
    }

    impl Iterator for LiveStereoSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if let Some(r) = self.pending_r.take() {
                return Some(r);
            }
            let [l, r] = self
                .mixer
                .lock()
                .map(|mut m| m.mix_stereo_frame())
                .unwrap_or([0.0, 0.0]);
            self.pending_r = Some(r);
            Some(l)
        }
    }

    impl Source for LiveStereoSource {
        fn current_frame_len(&self) -> Option<usize> { None }
        fn channels(&self) -> u16 { 2 }
        fn sample_rate(&self) -> u32 { SAMPLE_RATE }
        fn total_duration(&self) -> Option<Duration> { None }
    }

    pub struct AudioBackend {
        _stream: Option<OutputStream>,
        _sink: Option<Sink>,
    }

    impl AudioBackend {
        pub fn new(mixer: Arc<Mutex<MixerState>>) -> Self {
            match OutputStream::try_default() {
                Ok((stream, handle)) => {
                    let sink = Sink::try_new(&handle).ok();
                    if let Some(ref s) = sink {
                        s.append(LiveStereoSource { mixer, pending_r: None });
                    }
                    Self { _stream: Some(stream), _sink: sink }
                }
                Err(_) => Self { _stream: None, _sink: None },
            }
        }
    }
}

// ==================== ANDROID BACKEND (DIRECT NATIVE `libaaudio.so`, ZERO OBOE/JNI PANICS!) ====================
#[cfg(target_os = "android")]
mod backend {
    use super::{MixerState, SAMPLE_RATE};
    use std::ffi::{c_char, c_int, c_void};
    use std::sync::{Arc, Mutex};

    type AAudioStreamBuilder = c_void;
    type AAudioStream = c_void;
    type AAudioDataCallback = extern "C" fn(*mut AAudioStream, *mut c_void, *mut c_void, i32) -> i32;

    const AAUDIO_OK: i32 = 0;
    const AAUDIO_DIRECTION_OUTPUT: i32 = 0;
    const AAUDIO_FORMAT_PCM_FLOAT: i32 = 2;
    const AAUDIO_SHARING_MODE_SHARED: i32 = 1;
    const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
    const AAUDIO_CALLBACK_RESULT_CONTINUE: i32 = 0;

    extern "C" fn aaudio_callback(
        _stream: *mut AAudioStream,
        user_data: *mut c_void,
        audio_data: *mut c_void,
        num_frames: i32,
    ) -> i32 {
        if user_data.is_null() || audio_data.is_null() || num_frames <= 0 {
            return AAUDIO_CALLBACK_RESULT_CONTINUE;
        }
        let mixer = unsafe { &*(user_data as *const Mutex<MixerState>) };
        let out = unsafe { std::slice::from_raw_parts_mut(audio_data as *mut f32, (num_frames as usize) * 2) };
        if let Ok(mut guard) = mixer.try_lock() {
            for frame in out.chunks_exact_mut(2) {
                let [l, r] = guard.mix_stereo_frame();
                frame[0] = l;
                frame[1] = r;
            }
        } else {
            out.fill(0.0);
        }
        AAUDIO_CALLBACK_RESULT_CONTINUE
    }

    pub struct AudioBackend {
        lib: *mut c_void,
        stream: *mut AAudioStream,
        stop_fn: Option<unsafe extern "C" fn(*mut AAudioStream) -> i32>,
        close_fn: Option<unsafe extern "C" fn(*mut AAudioStream) -> i32>,
        _mixer_pin: Option<Arc<Mutex<MixerState>>>,
    }

    unsafe impl Send for AudioBackend {}

    impl AudioBackend {
        pub fn new(mixer: Arc<Mutex<MixerState>>) -> Self {
            unsafe {
                let lib = libc::dlopen(c"libaaudio.so".as_ptr() as *const c_char, libc::RTLD_NOW);
                if lib.is_null() {
                    log::warn!("[SKY DASH NEO] libaaudio.so unavailable — continuing silently");
                    return Self::empty();
                }

                macro_rules! sym {
                    ($name:literal, $ty:ty) => {{
                        let p = libc::dlsym(lib, concat!($name, "\0").as_ptr() as *const c_char);
                        if p.is_null() {
                            log::warn!("[SKY DASH NEO] Missing AAudio symbol {}", $name);
                            libc::dlclose(lib);
                            return Self::empty();
                        }
                        std::mem::transmute::<*mut c_void, $ty>(p)
                    }};
                }

                let create_builder: unsafe extern "C" fn(*mut *mut AAudioStreamBuilder) -> i32 =
                    sym!("AAudio_createStreamBuilder", _);
                let set_dir: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setDirection", _);
                let set_sr: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setSampleRate", _);
                let set_ch: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setChannelCount", _);
                let set_fmt: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setFormat", _);
                let set_share: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setSharingMode", _);
                let set_perf: unsafe extern "C" fn(*mut AAudioStreamBuilder, i32) =
                    sym!("AAudioStreamBuilder_setPerformanceMode", _);
                let set_cb: unsafe extern "C" fn(*mut AAudioStreamBuilder, AAudioDataCallback, *mut c_void) =
                    sym!("AAudioStreamBuilder_setDataCallback", _);
                let open_stream: unsafe extern "C" fn(*mut AAudioStreamBuilder, *mut *mut AAudioStream) -> i32 =
                    sym!("AAudioStreamBuilder_openStream", _);
                let delete_builder: unsafe extern "C" fn(*mut AAudioStreamBuilder) -> i32 =
                    sym!("AAudioStreamBuilder_delete", _);
                let req_start: unsafe extern "C" fn(*mut AAudioStream) -> i32 =
                    sym!("AAudioStream_requestStart", _);
                let req_stop: unsafe extern "C" fn(*mut AAudioStream) -> i32 =
                    sym!("AAudioStream_requestStop", _);
                let close_stream: unsafe extern "C" fn(*mut AAudioStream) -> i32 =
                    sym!("AAudioStream_close", _);

                let mut builder: *mut AAudioStreamBuilder = std::ptr::null_mut();
                if create_builder(&mut builder) != AAUDIO_OK || builder.is_null() {
                    libc::dlclose(lib);
                    return Self::empty();
                }

                let user_ptr = Arc::as_ptr(&mixer) as *mut c_void;
                set_dir(builder, AAUDIO_DIRECTION_OUTPUT);
                set_sr(builder, SAMPLE_RATE as c_int);
                set_ch(builder, 2);
                set_fmt(builder, AAUDIO_FORMAT_PCM_FLOAT);
                set_share(builder, AAUDIO_SHARING_MODE_SHARED);
                set_perf(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
                set_cb(builder, aaudio_callback, user_ptr);

                let mut stream: *mut AAudioStream = std::ptr::null_mut();
                let res = open_stream(builder, &mut stream);
                let _ = delete_builder(builder);
                if res != AAUDIO_OK || stream.is_null() {
                    log::warn!("[SKY DASH NEO] AAudio openStream returned {res} — continuing silently");
                    libc::dlclose(lib);
                    return Self::empty();
                }

                if req_start(stream) != AAUDIO_OK {
                    let _ = close_stream(stream);
                    libc::dlclose(lib);
                    return Self::empty();
                }

                log::info!("[SKY DASH NEO] Native Android AAudio stereo 48kHz active!");
                Self {
                    lib,
                    stream,
                    stop_fn: Some(req_stop),
                    close_fn: Some(close_stream),
                    _mixer_pin: Some(mixer),
                }
            }
        }

        fn empty() -> Self {
            Self {
                lib: std::ptr::null_mut(),
                stream: std::ptr::null_mut(),
                stop_fn: None,
                close_fn: None,
                _mixer_pin: None,
            }
        }
    }

    impl Drop for AudioBackend {
        fn drop(&mut self) {
            unsafe {
                if !self.stream.is_null() {
                    if let Some(stop) = self.stop_fn { let _ = stop(self.stream); }
                    if let Some(close) = self.close_fn { let _ = close(self.stream); }
                }
                if !self.lib.is_null() {
                    libc::dlclose(self.lib);
                }
            }
        }
    }
}

/// Complete Studio-Grade Stereo Audio & Real-Sounding Foley SFX Engine.
pub struct AudioEngine {
    mixer: Arc<Mutex<MixerState>>,
    _backend: Option<backend::AudioBackend>,
}

impl AudioEngine {
    pub fn new(headless: bool) -> Self {
        let mixer = Arc::new(Mutex::new(MixerState::new()));
        let b = if headless {
            None
        } else {
            Some(backend::AudioBackend::new(mixer.clone()))
        };
        Self { mixer, _backend: b }
    }

    pub fn update_volumes(&mut self, master: f32, sfx: f32, music: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.sfx_gain = (master * sfx).clamp(0.0, 1.0);
            m.music_gain = (master * music).clamp(0.0, 1.0);
        }
    }

    /// Enable music ONLY on Menus/Victory; cleanly fades out during gameplay!
    pub fn set_music_active(&mut self, active: bool) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music_active = active;
        }
    }

    pub fn play(&self, sfx: Sfx) {
        if self._backend.is_none() {
            return;
        }
        let gain = self.mixer.lock().map(|m| m.sfx_gain).unwrap_or(0.0);
        if gain < 0.005 {
            return;
        }
        let samples = synth_real_sfx(sfx, SAMPLE_RATE, gain);
        if let Ok(mut m) = self.mixer.lock() {
            if m.voices.len() >= 14 {
                m.voices.remove(0);
            }
            m.voices.push(ActiveVoice { samples, pos: 0 });
        }
    }
}

#[inline]
fn hash_noise(i: usize, seed: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(747_796_405).wrapping_add(seed);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    x ^= x >> 22;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Real-sounding multi-layered stereo Foley & acoustic sound effects (filtered air rush,
/// sub-bass jet punches, crystal chimes, realistic explosions & rolling thunder!).
fn synth_real_sfx(sfx: Sfx, sr: u32, gain: f32) -> Vec<[f32; 2]> {
    let dur = match sfx {
        Sfx::Dash => 0.42,
        Sfx::Star(_) => 0.36,
        Sfx::BoostRing => 0.52,
        Sfx::NearMiss => 0.34,
        Sfx::Crash => 0.85,
        Sfx::Victory => 1.15,
        Sfx::UiMove => 0.045,
        Sfx::UiClick => 0.075,
        Sfx::UiBack => 0.085,
        Sfx::Pause => 0.12,
        Sfx::Thunder => 1.10,
    };
    let n = (dur * sr as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let sr_f = sr as f32;

    // Filter state variables for realistic acoustic air/impact shaping
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut bp_prev = 0.0f32;
    let mut ph1 = 0.0f32;
    let mut ph2 = 0.0f32;

    for i in 0..n {
        let t = i as f32 / sr_f;
        let u = t / dur;
        let wn_l = hash_noise(i, 2_891_336_453);
        let wn_r = hash_noise(i, 1_597_334_677);

        let (sl, sr_v) = match sfx {
            Sfx::Dash => {
                // Authentic Jet Afterburner Ignition: deep sonic sub-thump + swept turbine air rush!
                let sub_hz = 115.0 * (-u * 11.0).exp() + 34.0;
                ph1 += sub_hz * TAU / sr_f;
                let thump = ph1.sin() * (-u * 9.5).exp() * 0.52;

                // Resonant turbine spool whine (subtle)
                let turb_hz = 620.0 + 980.0 * (1.0 - (-u * 8.0).exp()) - 460.0 * u;
                ph2 += turb_hz * TAU / sr_f;
                let turb = ph2.sin() * (1.0 - u).powf(1.8) * 0.10;

                // Swept filtered jet whoosh (band-pass air rush)
                let cut = (0.04 + 0.32 * (u * PI).sin()).clamp(0.02, 0.5);
                lp1 += (wn_l - lp1) * cut;
                lp2 += (wn_r - lp2) * (cut * 0.92);
                let whoosh_env = (1.0 - (-u * 28.0).exp()) * (1.0 - u).powf(1.4);
                let wl = (lp1 - bp_prev * 0.55) * whoosh_env * 0.55;
                let wr = (lp2 - bp_prev * 0.55) * whoosh_env * 0.55;
                bp_prev = lp1 * 0.7;

                ((thump + turb + wl) * 0.75, (thump + turb + wr) * 0.75)
            }
            Sfx::NearMiss => {
                // Realistic Doppler Jet Flyby Swoosh panning smoothly left -> right!
                let cut = (0.38 * (1.0 - u * 0.78)).clamp(0.03, 0.45);
                lp1 += (wn_l - lp1) * cut;
                lp2 += (wn_r - lp2) * cut;
                let env = (u * PI).sin().powf(1.3);
                let pan_r = 0.25 + u * 0.55;
                let pan_l = 1.0 - pan_r;
                let rush_l = (lp1 - bp_prev * 0.4) * env * 0.65 * pan_l;
                let rush_r = (lp2 - bp_prev * 0.4) * env * 0.65 * pan_r;
                bp_prev = lp1 * 0.6;
                (rush_l, rush_r)
            }
            Sfx::Star(combo) => {
                // Warm acoustic crystal bell / kalimba chime climbing a major pentatonic scale!
                let penta = [523.25f32, 587.33, 659.25, 783.99, 880.00, 1046.50, 1174.66, 1318.51];
                let base = penta[(combo as usize) % penta.len()];
                let env = (1.0 - (-t * 140.0).exp()) * (-t * 7.5).exp();
                let shimmer = (-t * 14.0).exp();
                let fund = (t * base * TAU).sin();
                let fifth = (t * base * 1.498 * TAU).sin() * 0.28 * shimmer;
                let oct = (t * base * 2.0 * TAU).sin() * 0.34 * shimmer;
                let v = (fund * 0.65 + fifth + oct) * env * 0.36;
                (v * 0.94, v * 1.06)
            }
            Sfx::BoostRing => {
                // Lush turbine wind rush + uplifting open-fifth harmonic chord swell
                let cut = (0.08 + 0.28 * u).clamp(0.04, 0.45);
                lp1 += (wn_l - lp1) * cut;
                let air = lp1 * (u * PI).sin() * 0.28;
                let f = 392.0 * (1.0 + u * 0.35);
                let env = (1.0 - (-t * 45.0).exp()) * (1.0 - u).powf(1.5);
                let ch = ((t * f * TAU).sin() * 0.5 + (t * f * 1.5 * TAU).sin() * 0.35 + (t * f * 2.0 * TAU).sin() * 0.22) * env * 0.28;
                (air + ch * 0.92, air * 0.85 + ch * 1.08)
            }
            Sfx::Crash => {
                // Realistic layered explosion: sub-bass shockwave + low-pass blast rumble + debris crackle!
                let sub_hz = 88.0 * (-u * 9.0).exp() + 24.0;
                ph1 += sub_hz * TAU / sr_f;
                let blast = ph1.sin() * (-u * 4.2).exp() * 0.65;

                // Heavy low-passed explosion body
                lp1 += (wn_l - lp1) * (0.24 * (1.0 - u * 0.72)).max(0.03);
                lp2 += (wn_r - lp2) * (0.22 * (1.0 - u * 0.72)).max(0.03);
                let rumble_l = lp1 * (-u * 3.0).exp() * 0.72;
                let rumble_r = lp2 * (-u * 3.0).exp() * 0.72;

                // Metallic impact transient + crisp debris crackle
                let crackle_gate = if hash_noise(i / 64, 9991) > 0.72 { 1.0 } else { 0.15 };
                let crackle = wn_l * (-u * 6.5).exp() * crackle_gate * 0.28;

                ((blast + rumble_l + crackle) * 0.72, (blast + rumble_r - crackle * 0.7) * 0.72)
            }
            Sfx::Thunder => {
                // Deep rolling storm thunderclap with realistic multi-swell decay
                let swell = ((-u * 2.4).exp() + 0.45 * (-(u - 0.28).abs() * 7.0).exp()).min(1.0);
                lp1 += (wn_l - lp1) * 0.045;
                lp2 += (wn_r - lp2) * 0.042;
                let sub = (t * 42.0 * TAU).sin() * (-u * 3.2).exp() * 0.28;
                ((lp1 * 1.35 + sub) * swell * 0.55, (lp2 * 1.35 + sub) * swell * 0.55)
            }
            Sfx::Victory => {
                // Lush warm acoustic bell-chord maj9 fanfare
                let notes = [523.25f32, 659.25, 783.99, 987.77, 1174.66];
                let mut sum_l = 0.0f32;
                let mut sum_r = 0.0f32;
                for (k, &hz) in notes.iter().enumerate() {
                    let start = k as f32 * 0.09;
                    if t >= start {
                        let lt = t - start;
                        let env = (1.0 - (-lt * 90.0).exp()) * (-lt * 2.6).exp();
                        let v = ((lt * hz * TAU).sin() * 0.72 + (lt * hz * 2.0 * TAU).sin() * 0.20) * env * 0.20;
                        let pan = 0.25 + (k as f32 / 4.0) * 0.50;
                        sum_l += v * (1.0 - pan);
                        sum_r += v * pan;
                    }
                }
                (sum_l, sum_r)
            }
            Sfx::UiMove => {
                // Soft modern tactile tick (gentle filtered wood/glass tap)
                let env = (1.0 - (-t * 320.0).exp()) * (-t * 68.0).exp();
                let v = (t * 920.0 * TAU).sin() * env * 0.14;
                (v, v)
            }
            Sfx::UiClick => {
                // Crisp modern warm UI pop
                let hz = 540.0 + 380.0 * (-u * 12.0).exp();
                ph1 += hz * TAU / sr_f;
                let env = (1.0 - (-t * 280.0).exp()) * (-t * 38.0).exp();
                let v = (ph1.sin() * 0.78 + (ph1 * 2.0).sin() * 0.18) * env * 0.22;
                (v, v)
            }
            Sfx::UiBack => {
                let hz = 420.0 - 150.0 * u;
                ph1 += hz * TAU / sr_f;
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 32.0).exp();
                let v = ph1.sin() * env * 0.20;
                (v, v)
            }
            Sfx::Pause => {
                let hz = if u < 0.5 { 480.0 } else { 360.0 };
                ph1 += hz * TAU / sr_f;
                let env = (1.0 - u).powf(1.8);
                let v = ph1.sin() * env * 0.18;
                (v, v)
            }
        };

        out.push([(sl * gain).clamp(-0.95, 0.95), (sr_v * gain).clamp(-0.95, 0.95)]);
    }
    out
}
