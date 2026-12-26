//! The receiver window: Liquid Glass controls over the mirrored screen.
//!
//! The landing page, the toolbar, the menus and the settings sheet are drawn
//! by rust-glass on the GPU. Decoded video arrives as RGBA pictures from the
//! presentation worker and is uploaded into one texture that is updated in
//! place. Geist (SIL OFL 1.1) is embedded; no font installation is needed.
use crate::{
    i18n::{self, tr},
    media::{Model, Picture, lock},
    platform::wide,
    settings::{Settings, VideoMode},
};
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::winit::window::{Fullscreen, Window};
use rust_glass::{ImageBytes, Waker, WindowIcon};
use std::{
    io,
    path::PathBuf,
    ptr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicI32, Ordering},
    },
    time::Duration,
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const CLASS: &str = "AirBridge.Rust.Receiver";
const ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/AirBridge.png");
// The landing painter applies the rounded mask and shadow once.
fn landing_icon() -> Option<Picture> {
    let bytes = include_bytes!("../../../assets/icons/AirBridge-landing.png");
    crate::media::decode_image("image/png", bytes, None)
        .map_err(|e| log::warn!("landing icon: {e}"))
        .ok()
}
const FONTS: [&[u8]; 5] = [
    include_bytes!("../../../assets/fonts/Geist-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Geist-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/Geist-Bold.ttf"),
    include_bytes!("../../../assets/fonts/AirBridgeHanSans-Regular.ttf"),
];
/// Exit code for the supervisor: 0 closes the app, 1 is a failure and 2
/// starts the receiver again with the saved settings.
static EXIT: AtomicI32 = AtomicI32::new(0);
static WAKER: OnceLock<Waker> = OnceLock::new();
/// Seconds without pointer movement before the controls over video fade.
const CHROME_IDLE: f64 = 2.6;
const TOP_BAR: f32 = 76.0;

/// Wakes the window from another thread, such as for a new video frame.
pub fn wake() {
    if let Some(w) = WAKER.get() {
        w.wake();
    }
}

pub fn run(model: Arc<Mutex<Model>>, settings: Settings) -> io::Result<i32> {
    let placement = std::env::var_os("LOCALAPPDATA").and_then(|local| {
        Settings::load(PathBuf::from(local).join("AirBridge/window-state.ini"))
            .map_err(|error| log::warn!("cannot load window placement: {error}"))
            .ok()
    });
    let icon = crate::media::decode_image("image/png", ICON_PNG, Some(256))
        .map_err(|e| log::warn!("application icon: {e}"))
        .ok();
    let options = Options {
        title: "AirBridge".into(),
        size: (1000.0, 720.0),
        min_size: Some((640.0, 560.0)),
        vsync: true,
        low_power: false,
        visible: true,
        icon: icon.as_ref().map(|p| WindowIcon {
            width: p.width,
            height: p.height,
            rgba: p.pixels.clone(),
        }),
        title_bar_follows_theme: true,
        title_bar_colors: Some([background(false), background(true)]),
        class_name: Some(CLASS.into()),
    };
    let app = Receiver::new(model, settings, placement, landing_icon().or(icon));
    if let Err(error) = rust_glass::run(options, app) {
        log::error!("receiver window failed: {error}");
        crate::platform::error(&format!("AirBridge: {error}"));
        return Err(io::Error::other(error));
    }
    Ok(EXIT.load(Ordering::Acquire))
}

/// The window background of macOS: plain, so glass stays on the controls
/// that float over content.
fn background(dark: bool) -> Color {
    if dark {
        Color::hex(0x1C1C1E)
    } else {
        Color::hex(0xF5F5F7)
    }
}

fn system_is_dark() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut light = 1u32;
    let mut size = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut light as *mut u32).cast(),
            &mut size,
        );
    }
    light == 0
}
fn resolve_dark(mode: u8) -> bool {
    match mode {
        1 => false,
        2 => true,
        _ => system_is_dark(),
    }
}

/// Settings being edited in the sheet. Theme and language apply at once;
/// the rest is saved by "Save and reconnect".
#[derive(Default)]
struct Draft {
    name: String,
    auto: bool,
    width: String,
    height: String,
    fps: String,
    video_mode: usize,
    hevc: bool,
    theme: usize,
    language: usize,
}
impl Draft {
    fn receiver_changed(&self, saved: &Settings) -> bool {
        let (width, height) = saved.manual_resolution();
        self.name.trim() != saved.name()
            || self.auto != saved.auto_resolution()
            || (!self.auto
                && (self.width != width.to_string() || self.height != height.to_string()))
            || self.fps != saved.max_fps().to_string()
            || self.video_mode != saved.video_mode() as usize
            || self.hevc != saved.flag("hevc_enabled", true)
    }

    fn from(config: &Settings) -> Self {
        let (width, height) = config.manual_resolution();
        Self {
            name: config.name(),
            auto: config.auto_resolution(),
            width: width.to_string(),
            height: height.to_string(),
            fps: config.max_fps().to_string(),
            video_mode: config.video_mode() as usize,
            hevc: config.flag("hevc_enabled", true),
            theme: config.theme_mode() as usize,
            language: i18n::index(),
        }
    }
}

/// Digits only, clamped to `max` while typing; `finalize` also applies the
/// minimum and fills an empty field with the default.
fn numeric_text(old: &str, min: u64, max: u64, default: u64, finalize: bool) -> String {
    let digits: String = old.chars().filter(char::is_ascii_digit).take(6).collect();
    if digits.is_empty() {
        return if finalize {
            default.to_string()
        } else {
            String::new()
        };
    }
    let n = digits.parse::<u64>().unwrap_or(u64::MAX).min(max);
    if finalize { n.max(min) } else { n }.to_string()
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Pip,
    Fullscreen,
    Rotate,
    Scaling(bool),
    Statistics,
    Reconnect,
    Firewall,
    Logs,
    Quit,
    Settings,
}

#[derive(Default)]
struct VideoStats {
    generation: u64,
    start: f64,
    frames: u64,
    uploaded: u64,
    last_frame: u64,
    bytes: u64,
    label: String,
    latency: Vec<f64>,
}

impl VideoStats {
    fn sample(&mut self, now: f64, m: &Model) {
        if self.last_frame != m.frames {
            self.last_frame = m.frames;
            self.uploaded += 1;
        }
        let elapsed = now - self.start;
        if self.generation == m.generation && !self.label.is_empty() && elapsed < 1.0 {
            return;
        }
        let (w, h) = m.source_size;
        self.label = if self.generation != m.generation || self.label.is_empty() {
            format!("{w} × {h}")
        } else {
            let fps = (m.decoded_frames - self.frames) as f64 / elapsed;
            let rate = (m.video_bytes - self.bytes) as f64 * 8.0 / elapsed / 1e6;
            let ui = self.uploaded as f64 / elapsed;
            self.latency.sort_unstable_by(f64::total_cmp);
            let delay = if self.latency.is_empty() {
                String::new()
            } else {
                let ms = self.latency[self.latency.len() / 2];
                let p95 = self.latency[(self.latency.len() - 1) * 95 / 100];
                log::info!(
                    "receiver latency median_ms={ms:.1} p95_ms={p95:.1} samples={}",
                    self.latency.len()
                );
                format!("   PC {ms:.0} ms")
            };
            log::info!(
                "video stats {}x{} decoded_fps={fps:.1} ui_fps={ui:.1} mbps={rate:.1}",
                w,
                h
            );
            format!("{w} × {h}   {fps:.0} → {ui:.0} FPS   {rate:.1} Mb/s{delay}")
        };
        self.latency.clear();
        self.uploaded = 0;
        self.start = now;
        self.generation = m.generation;
        self.frames = m.decoded_frames;
        self.bytes = m.video_bytes;
    }
}

mod pip;

struct Receiver {
    pip: Option<pip::Pip>,
    model: Arc<Mutex<Model>>,
    config: Settings,
    placement: Option<Settings>,
    saved_placement: Option<RECT>,
    window: Option<Arc<Window>>,
    hwnd: isize,
    icon: Option<Picture>,
    icon_image: ImageId,
    /// One texture for every video frame, updated in place.
    video: ImageId,
    /// The picture in the video texture. Holding it keeps its address from
    /// being reused by the next frame, which would then look unchanged.
    video_shown: Option<Arc<Picture>>,
    artwork: ImageId,
    artwork_shown: Option<Arc<Picture>>,
    /// A picture turned on this thread right after a rotation, until the
    /// worker delivers frames that are turned already: source and result.
    oriented: Option<(Arc<Picture>, Arc<Picture>)>,
    fullscreen: bool,
    cursor_hidden: bool,
    /// Time of the last pointer movement or press.
    activity: f64,
    last_poll: f64,
    mode: u8,
    dark: bool,
    /// Popup ids of the toolbar menus, to keep the bar shown while one is open.
    menus: Vec<Id>,
    settings_open: bool,
    draft: Draft,
    stats: VideoStats,
    bridge: Option<crate::gpu_video::Bridge>,
    imported: Option<rust_glass::wgpu::Texture>,
    presentation: Option<std::time::Instant>,
}

impl Receiver {
    fn new(
        model: Arc<Mutex<Model>>,
        config: Settings,
        placement: Option<Settings>,
        icon: Option<Picture>,
    ) -> Self {
        let mode = config.theme_mode();
        Self {
            model,
            config,
            placement,
            saved_placement: None,
            window: None,
            hwnd: 0,
            icon,
            icon_image: ImageId::default(),
            video: ImageId::default(),
            video_shown: None,
            artwork: ImageId::default(),
            artwork_shown: None,
            oriented: None,
            fullscreen: false,
            pip: None,
            cursor_hidden: false,
            activity: 0.0,
            last_poll: -1.0,
            mode,
            dark: resolve_dark(mode),
            menus: Vec::new(),
            settings_open: false,
            draft: Draft::default(),
            stats: VideoStats::default(),
            bridge: None,
            imported: None,
            presentation: None,
        }
    }
}

impl App for Receiver {
    fn graphics_ready(
        &mut self,
        device: &rust_glass::wgpu::Device,
        queue: &rust_glass::wgpu::Queue,
    ) {
        if self.config.video_mode() != VideoMode::Cpu {
            self.bridge = crate::gpu_video::Bridge::new(device, queue);
        }
        let mut m = lock(&self.model);
        m.graphics_ready = true;
        m.adapter_index = self.bridge.as_ref().map(|b| b.index);
        m.gpu_path = self.bridge.is_some();
    }
    fn external_image(&mut self) -> Option<(ImageId, rust_glass::wgpu::Texture)> {
        self.imported.take().map(|t| (self.video, t))
    }
    fn presented(&mut self) {
        if let Some(start) = self.presentation.take() {
            self.stats
                .latency
                .push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn setup(&mut self, ctx: &mut Context) {
        for font in FONTS {
            ctx.text.add_font(font.to_vec());
        }
        ctx.text.sans = "Geist".into();
        ctx.theme.dark = self.dark;
        ctx.theme.body_size = 14.0;
        ctx.clear_color = background(self.dark);
        if let Some(waker) = ctx.waker() {
            WAKER.set(waker).ok();
        }
        self.images_lost(ctx);
    }

    fn images_lost(&mut self, ctx: &mut Context) {
        self.imported = None;
        self.video_shown = None;
        self.artwork_shown = None;
        if let Some(icon) = &self.icon {
            self.icon_image = ctx.add_image(icon.width, icon.height, icon.pixels.clone());
        }
        self.video = ctx.add_image(1, 1, vec![0, 0, 0, 255]);
        self.artwork = ctx.add_image(1, 1, vec![0, 0, 0, 255]);
    }

    fn window_created(&mut self, window: &Window) {
        use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            self.hwnd = h.hwnd.get();
        }
        if self.restore_placement() {
            window.set_maximized(true);
        }
    }

    fn window_shared(&mut self, window: Arc<Window>) {
        self.window = Some(window);
    }

    fn close_requested(&mut self, _ctx: &mut Context) -> bool {
        self.remember_placement(true);
        true
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        self.poll(ctx);
        if ctx.input.delta != Vec2::ZERO || ctx.input.pressed || !ctx.input.keys.is_empty() {
            self.activity = ctx.time;
        }
        let screen = ctx.screen;
        let (picture, artwork, audio, metadata, rotation, unfiltered, resized) = {
            let mut m = lock(&self.model);
            let size = (
                (screen.width() * ctx.pixels_per_point).round().max(1.0) as u32,
                (screen.height() * ctx.pixels_per_point).round().max(1.0) as u32,
            );
            let bounds = if m.rotation.is_multiple_of(180) {
                size
            } else {
                (size.1, size.0)
            };
            if m.picture.is_some() && self.config.flag("show_stats", false) {
                if self.stats.last_frame != m.frames {
                    self.presentation = m.received;
                }
                self.stats.sample(ctx.time, &m);
            }
            let resized = m.display_size != bounds;
            m.display_size = bounds;
            (
                m.picture.clone(),
                m.artwork.clone(),
                m.audio_active,
                m.metadata.clone(),
                m.rotation,
                m.unfiltered_scaling,
                resized,
            )
        };
        if resized {
            crate::video_display::refresh(&self.model);
        }
        let mut actions = Vec::new();
        let playing = picture.is_some();
        if !playing && self.pip.is_some() {
            self.leave_pip();
        }
        if let Some(p) = picture {
            let p = self.orient(p, rotation);
            if !self
                .video_shown
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(s, &p))
            {
                self.video_shown = Some(p.clone());
                if let Some(surface) = &p.gpu {
                    if let Some(bridge) = &mut self.bridge {
                        match bridge.convert(surface, p.width, p.height) {
                            Ok(t) => self.imported = Some(t),
                            Err(err) => {
                                log::warn!(
                                    "GPU texture sharing failed, using CPU conversion: {err}"
                                );
                                lock(&self.model).gpu_path = false;
                                self.bridge = None;
                                crate::video_display::refresh(&self.model);
                            }
                        }
                    }
                } else {
                    self.imported = None;
                    ctx.update_image(self.video, p.width, p.height, p.clone() as ImageBytes);
                }
            }
            self.video_page(ctx, &p, unfiltered, &mut actions);
        } else {
            ctx.clear_color = background(self.dark);
            self.video_shown = None;
            self.stats = VideoStats::default();
            if artwork.is_none() {
                self.artwork_shown = None;
                self.oriented = None;
            }
            let art = artwork.map(|a| self.orient(a, rotation));
            if let Some(a) = &art
                && !self
                    .artwork_shown
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(s, a))
            {
                self.artwork_shown = Some(a.clone());
                ctx.update_image(self.artwork, a.width, a.height, a.clone() as ImageBytes);
            }
            self.landing(ctx, art.as_deref(), audio, &metadata);
        }
        if self.pip.is_some() {
            self.pip_controls(ctx, &mut actions);
        } else {
            self.toolbar(ctx, playing, &mut actions);
        }
        self.settings_sheet(ctx);
        self.keys(ctx, playing, &mut actions);
        for action in actions {
            self.run(ctx, action);
        }
        // Status, theme and failures are polled, so the window wakes now and
        // then even with nothing on screen moving.
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl Receiver {
    fn poll(&mut self, ctx: &mut Context) {
        if crate::RECEIVER_FAILED.load(Ordering::Acquire) {
            EXIT.store(1, Ordering::Release);
            ctx.host_commands
                .push(rust_glass::context::HostCommand::Close);
            return;
        }
        if ctx.time - self.last_poll < 0.45 {
            return;
        }
        self.last_poll = ctx.time;
        let dark = resolve_dark(self.mode);
        if dark != self.dark {
            self.dark = dark;
        }
        ctx.theme.dark = self.dark;
        ctx.clear_color = background(self.dark);
        if !ctx.input.down {
            self.remember_placement(false);
        }
    }

    /// Turns a picture to the chosen rotation. Frames from the worker are
    /// turned already; this covers the frame on screen when the rotation
    /// changes, and cover art.
    fn orient(&mut self, p: Arc<Picture>, rotation: u32) -> Arc<Picture> {
        if p.rotation == rotation || p.gpu.is_some() {
            self.oriented = None;
            return p;
        }
        if let Some((source, turned)) = &self.oriented
            && Arc::ptr_eq(source, &p)
            && turned.rotation == rotation
        {
            return turned.clone();
        }
        let turned = Arc::new(crate::media::rotate(
            &p,
            (rotation + 360 - p.rotation) % 360,
        ));
        self.oriented = Some((p, turned.clone()));
        turned
    }

    fn landing(&mut self, ctx: &mut Context, art: Option<&Picture>, audio: bool, metadata: &str) {
        let screen = ctx.screen;
        let mut bg = ctx.background();
        bg.fill(screen.expand(64.0), 0.0, background(self.dark));
        if let Some(a) = art {
            // The cover, blurred into the window, is the only color on the page.
            let scale = (screen.width() / a.width as f32).max(screen.height() / a.height as f32);
            let r = Rect::from_center_size(
                screen.center(),
                vec2(a.width as f32 * scale, a.height as f32 * scale),
            )
            .expand(96.0);
            bg.image(r, 0.0, self.artwork, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            bg.blur(screen.expand(64.0), 0.0, 60.0);
            bg.fill(
                screen.expand(64.0),
                0.0,
                Color::black(if self.dark { 0.5 } else { 0.3 }),
            );
        }
        let name = self.config.name();
        // The name the phone lists, and where to find it. Nothing else.
        let (title, hint) = if audio {
            let track = if metadata.is_empty() {
                tr("audio_playing")
            } else {
                metadata
            };
            (track.to_string(), name)
        } else {
            (
                name,
                format!("{} → {}", tr("control_center"), tr("screen_mirroring")),
            )
        };
        let id = Id::new("landing height");
        let height: f32 = ctx.try_get(id).unwrap_or(200.0);
        let block = Rect::from_center_size(
            screen.center(),
            vec2((screen.width() - 48.0).min(520.0), height),
        );
        let on_art = art.is_some();
        let icon = if on_art {
            self.artwork
        } else {
            self.icon_image
        };
        let used = region(ctx, "landing", block, |ui| {
            ui.align = Align::Center;
            ui.spacing = 0.0;
            let start = ui.next_pos().y;
            let side = if on_art { 160.0 } else { 96.0 };
            let corner = side * 0.225;
            let r = ui.allocate(vec2(side, side));
            let mut p = ui.painter();
            p.shadow(
                r.translate(vec2(0.0, 8.0)),
                corner,
                20.0,
                Color::black(0.16),
            );
            p.image(r, corner, icon, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            ui.space(22.0);
            let (ink, soft) = if on_art {
                (Color::WHITE, Color::white(0.7))
            } else {
                (ui.surface.text_color(), ui.surface.secondary_color())
            };
            ui.styled_text(
                &title,
                TextStyle::new(24.0)
                    .weight(Weight::Semibold)
                    .align(TextAlign::Center),
                ink,
            );
            ui.space(6.0);
            ui.styled_text(&hint, TextStyle::new(14.0).align(TextAlign::Center), soft);
            ui.next_pos().y - start
        });
        if (used - height).abs() > 0.5 {
            ctx.set(id, used);
            ctx.request_relayout();
        }
    }

    fn video_page(
        &mut self,
        ctx: &mut Context,
        p: &Picture,
        unfiltered: bool,
        actions: &mut Vec<Action>,
    ) {
        let screen = ctx.screen;
        let ppp = ctx.pixels_per_point;
        let (w, h) = (p.width as f32 / ppp, p.height as f32 / ppp);
        let scale = (screen.width() / w).min(screen.height() / h);
        let shown = Rect::from_center_size(screen.center(), vec2(w * scale, h * scale)).snap(ppp);
        ctx.clear_color = Color::hex(0x0B0B0D);
        let mut bg = ctx.background();
        if unfiltered {
            bg.image_nearest(shown, self.video);
        } else {
            bg.image(
                shown,
                0.0,
                self.video,
                rect(0.0, 0.0, 1.0, 1.0),
                Color::WHITE,
            );
        }
        if self.pip.is_none() && self.config.flag("show_stats", false) {
            let layout = ctx.text.layout(
                &self.stats.label,
                &TextStyle::new(13.0).weight(Weight::Medium),
            );
            let badge = Rect::from_min_size(
                screen.min + vec2(16.0, 16.0),
                layout.size + vec2(24.0, 14.0),
            );
            let mut bg = ctx.background();
            bg.fill(badge, Corner::Capsule, Color::black(0.65));
            bg.text_centered(badge, &layout, Color::WHITE, 1.0);
        }
        region(ctx, "video", screen, |ui| {
            let r = ui.interact(Id::new("video surface"), screen, Sense::Click);
            if r.double_clicked {
                actions.push(if self.pip.is_some() {
                    Action::Pip
                } else {
                    Action::Fullscreen
                });
            }
        });
    }

    fn chrome_visible(&self, ctx: &Context, playing: bool) -> bool {
        if !playing || self.settings_open || self.menus.iter().any(|id| ctx.popup_open(*id)) {
            return true;
        }
        let near_top = ctx.input.pointer.is_some_and(|p| p.y < TOP_BAR + 24.0);
        near_top || ctx.time - self.activity < CHROME_IDLE
    }

    fn toolbar(&mut self, ctx: &mut Context, playing: bool, actions: &mut Vec<Action>) {
        let visible = self.chrome_visible(ctx, playing);
        if playing && visible {
            // Fade once the pointer has rested, without waiting for input.
            let left = CHROME_IDLE - (ctx.time - self.activity);
            if left > 0.0 {
                ctx.request_repaint_after(Duration::from_secs_f64(left + 0.02));
            }
        }
        let k = ctx.animate_bool(Id::new("chrome"), visible, Tuning::SMOOTH);
        self.set_cursor_hidden(playing && k < 0.05);
        if k < 0.01 {
            return;
        }
        // One piece of glass holds the three controls, as a toolbar group.
        let h = ctx.theme.control_height;
        let size = vec2(3.0 * h + 2.0 * 4.0 + 12.0, h + 12.0);
        let bar = Rect::from_min_size(vec2(ctx.screen.max.x - 18.0 - size.x, 18.0), size);
        let material = if playing {
            ctx.theme.clear
        } else {
            ctx.theme.regular
        };
        let mut menus = Vec::new();
        Panel::new("toolbar", bar)
            .corner(Corner::Capsule)
            .material(material)
            .padding(6.0)
            .adaptive()
            .show(ctx, |ui| {
                ui.opacity = k;
                ui.enabled = k > 0.5;
                ui.horizontal(|ui| {
                    ui.spacing = 4.0;
                    let view = menu_button(ui, Icon::Window, 250.0, |ui, close| {
                        let unfiltered = lock(&self.model).unfiltered_scaling;
                        let (label, key) = split_shortcut(tr("fullscreen"));
                        if ui
                            .add(MenuItem::new(label).shortcut(key).checked(self.fullscreen))
                            .clicked()
                        {
                            actions.push(Action::Fullscreen);
                            *close = true;
                        }
                        if playing {
                            let (label, key) = split_shortcut(tr("pip"));
                            if ui.add(MenuItem::new(label).shortcut(key)).clicked() {
                                actions.push(Action::Pip);
                                *close = true;
                            }
                        }
                        let (label, key) = split_shortcut(tr("rotate"));
                        if ui.add(MenuItem::new(label).shortcut(key)).clicked() {
                            actions.push(Action::Rotate);
                            *close = true;
                        }
                        ui.separator();
                        for (nearest, key) in
                            [(false, "scaling_standard"), (true, "scaling_unfiltered")]
                        {
                            if ui
                                .add(MenuItem::new(tr(key)).checked(nearest == unfiltered))
                                .clicked()
                            {
                                actions.push(Action::Scaling(nearest));
                                *close = true;
                            }
                        }
                        ui.separator();
                        if ui
                            .add(
                                MenuItem::new(tr("show_stats"))
                                    .checked(self.config.flag("show_stats", false)),
                            )
                            .clicked()
                        {
                            actions.push(Action::Statistics);
                            *close = true;
                        }
                    });
                    menus.push(view.id);
                    view.on_hover_text(ui, tr("view"));
                    let settings = ui.icon_button(Icon::Gear);
                    if settings.clicked() {
                        actions.push(Action::Settings);
                    }
                    settings.on_hover_text(ui, tr("settings"));
                    let more = menu_button(ui, Icon::Ellipsis, 260.0, |ui, close| {
                        for (action, key) in [
                            (Action::Reconnect, "reconnect"),
                            (Action::Firewall, "allow_network"),
                            (Action::Logs, "open_logs"),
                        ] {
                            if ui.add(MenuItem::new(tr(key))).clicked() {
                                actions.push(action);
                                *close = true;
                            }
                        }
                        ui.separator();
                        if ui.add(MenuItem::new(tr("exit"))).clicked() {
                            actions.push(Action::Quit);
                            *close = true;
                        }
                    });
                    menus.push(more.id);
                });
            });
        self.menus = menus;
    }

    fn settings_sheet(&mut self, ctx: &mut Context) {
        let screen = ctx.screen;
        let width = (screen.width() - 32.0).min(540.0);
        // The sheet is as tall as its content, and scrolls in a short window.
        let id = Id::new("settings content");
        let content = ctx.try_get::<f32>(id).unwrap_or(470.0);
        let chrome = 34.0 + ctx.theme.control_height + 12.0 + 22.0;
        let height = (content + chrome).min(screen.height() - 40.0);
        let scroll = height - chrome;
        let mut open = self.settings_open;
        let (mut save, mut close) = (false, false);
        let (mut theme, mut language) = (None, None);
        let draft = &mut self.draft;
        let mut used = 0.0;
        sheet(ctx, Id::new("settings"), &mut open, width, height, |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - ui.spacing - ui.ctx.theme.control_height;
                ui.vertical(w, |ui| {
                    ui.heading(tr("settings"));
                });
                close = ui.icon_button(Icon::Close).clicked();
            });
            ui.space(12.0);
            ScrollArea::new()
                .id("settings scroll")
                .height(scroll)
                .show(ui, |ui| {
                    let start = ui.next_pos().y;
                    ui.spacing = 12.0;
                    ui.card(|ui| {
                        ui.spacing = 4.0;
                        SettingsRow::new(tr("receiver_name")).show(ui, |ui| {
                            ui.add(
                                TextEdit::new(&mut draft.name)
                                    .hint("AirBridge")
                                    .width(210.0),
                            );
                        });
                        ui.separator();
                        SettingsRow::new(tr("theme")).show(ui, |ui| {
                            let labels = [tr("system"), tr("light"), tr("dark")];
                            if ui
                                .add(Segmented::new(&mut draft.theme, &labels).width(240.0))
                                .changed()
                            {
                                theme = Some(draft.theme as u8);
                            }
                        });
                        ui.separator();
                        SettingsRow::new(tr("language")).show(ui, |ui| {
                            let names: Vec<&str> = i18n::LANGUAGES.iter().map(|l| l.1).collect();
                            if ComboBox::new(&mut draft.language, &names)
                                .width(180.0)
                                .show(ui)
                            {
                                language = Some(draft.language);
                            }
                        });
                    });
                    ui.card(|ui| {
                        ui.spacing = 4.0;
                        SettingsRow::new(tr("auto_resolution")).show(ui, |ui| {
                            ui.add(Toggle::new(&mut draft.auto));
                        });
                        if !draft.auto {
                            ui.separator();
                            SettingsRow::new(tr("resolution")).show(ui, |ui| {
                                ui.add(
                                    TextEdit::new(&mut draft.width)
                                        .hint("1920")
                                        .width(76.0)
                                        .align(TextAlign::Center),
                                );
                                ui.secondary("×");
                                ui.add(
                                    TextEdit::new(&mut draft.height)
                                        .hint("1080")
                                        .width(76.0)
                                        .align(TextAlign::Center),
                                );
                            });
                        }
                        ui.separator();
                        SettingsRow::new(tr("frame_rate")).show(ui, |ui| {
                            ui.add(
                                TextEdit::new(&mut draft.fps)
                                    .hint("60")
                                    .width(60.0)
                                    .align(TextAlign::Center),
                            );
                            ui.secondary("FPS");
                        });
                    });
                    ui.card(|ui| {
                        ui.spacing = 4.0;
                        SettingsRow::new(tr("video_processing")).show(ui, |ui| {
                            ui.add(
                                Segmented::new(
                                    &mut draft.video_mode,
                                    &[tr("mode_auto"), "GPU", "CPU"],
                                )
                                .width(210.0),
                            );
                        });
                        ui.separator();
                        SettingsRow::new(tr("hevc_video")).show(ui, |ui| {
                            ui.add(Toggle::new(&mut draft.hevc));
                        });
                    });
                    ui.space(4.0);
                    let w = ui.available_width();
                    save = ui
                        .add(
                            Button::new(if draft.receiver_changed(&self.config) {
                                tr("save_reconnect")
                            } else {
                                tr("done")
                            })
                            .prominent()
                            .large()
                            .width(w),
                        )
                        .clicked();
                    used = ui.next_pos().y - start;
                });
        });
        if used > 0.0 && (used - content).abs() > 0.5 {
            ctx.set(id, used);
            ctx.request_relayout();
        }
        for field in [&mut draft.width, &mut draft.height] {
            *field = numeric_text(field, 320, 8192, 0, false);
        }
        draft.fps = numeric_text(&draft.fps, 1, 60, 0, false);
        self.settings_open = open && !close;
        if let Some(mode) = theme {
            self.apply_theme(ctx, mode);
        }
        if let Some(index) = language {
            self.apply_language(ctx, index);
        }
        if save {
            self.save_settings(ctx);
        }
    }

    fn keys(&mut self, ctx: &mut Context, playing: bool, actions: &mut Vec<Action>) {
        if ctx.input.take_key(Key::F(11)) {
            actions.push(Action::Fullscreen);
        }
        if self.settings_open {
            return;
        }
        if self.fullscreen && ctx.input.take_key(Key::Escape) {
            actions.push(Action::Fullscreen);
        }
        let ctrl = ctx.input.modifiers.ctrl || ctx.input.modifiers.alt;
        if playing
            && ((!ctrl
                && ['p', 'з', 'З']
                    .into_iter()
                    .any(|c| ctx.input.take_key(Key::Char(c))))
                || (self.pip.is_some() && ctx.input.take_key(Key::Escape)))
        {
            actions.push(Action::Pip);
        }
        if !ctrl && ctx.input.take_key(Key::Char('r')) {
            actions.push(Action::Rotate);
        }
        if playing && ctx.input.modifiers.alt && ctx.input.take_key(Key::Enter) {
            actions.push(Action::Fullscreen);
        }
    }

    fn run(&mut self, ctx: &mut Context, action: Action) {
        match action {
            Action::Pip => {
                if self.pip.is_some() {
                    self.leave_pip();
                } else {
                    self.enter_pip();
                }
            }
            Action::Fullscreen => {
                let actions_from_pip = self.pip.is_some();
                if actions_from_pip {
                    self.leave_pip();
                }
                if !self.fullscreen || !actions_from_pip {
                    self.toggle_fullscreen();
                }
            }
            Action::Rotate => {
                let mut m = lock(&self.model);
                m.rotation = (m.rotation + 90) % 360;
                drop(m);
                crate::video_display::refresh(&self.model);
                ctx.request_repaint();
            }
            Action::Scaling(nearest) => {
                if lock(&self.model).unfiltered_scaling == nearest {
                    return;
                }
                let mut next = self.config.clone();
                next.set("mirror_unfiltered_scaling", u8::from(nearest));
                next.set("mirror_smooth_scaling", 0);
                if let Err(error) = next.save() {
                    ctx.toast(
                        Some(Icon::Warning),
                        format!("{}: {error}", tr("error_save")),
                    );
                    return;
                }
                self.config = next;
                lock(&self.model).unfiltered_scaling = nearest;
                crate::video_display::refresh(&self.model);
                ctx.request_repaint();
            }
            Action::Statistics => {
                let mut next = self.config.clone();
                next.set(
                    "show_stats",
                    u8::from(!self.config.flag("show_stats", false)),
                );
                if let Err(error) = next.save() {
                    ctx.toast(
                        Some(Icon::Warning),
                        format!("{}: {error}", tr("error_save")),
                    );
                    return;
                }
                self.config = next;
                self.stats = VideoStats::default();
                ctx.request_repaint();
            }
            Action::Reconnect => self.close(ctx, 2),
            Action::Quit => self.close(ctx, 0),
            Action::Logs => crate::ui::open_logs(),
            Action::Firewall => {
                if !crate::ui::allow_firewall(self.hwnd as HWND) {
                    ctx.toast(Some(Icon::Warning), tr("firewall_error"));
                }
            }
            Action::Settings => {
                if !self.settings_open {
                    self.draft = Draft::from(&self.config);
                    self.settings_open = true;
                }
            }
        }
    }

    #[cfg(test)]
    fn run_settings(&mut self) {
        self.draft = Draft::from(&self.config);
        self.settings_open = true;
    }

    fn close(&mut self, ctx: &mut Context, code: i32) {
        self.remember_placement(true);
        EXIT.store(code, Ordering::Release);
        ctx.host_commands
            .push(rust_glass::context::HostCommand::Close);
    }

    fn apply_theme(&mut self, ctx: &mut Context, mode: u8) {
        let mut next = self.config.clone();
        next.set(
            "theme_mode",
            match mode {
                1 => "light",
                2 => "dark",
                _ => "system",
            },
        );
        if let Err(error) = next.save() {
            ctx.toast(
                Some(Icon::Warning),
                format!("{}: {error}", tr("error_theme")),
            );
            self.draft.theme = self.mode as usize;
            return;
        }
        self.config = next;
        self.mode = mode;
        self.dark = resolve_dark(mode);
        ctx.theme.dark = self.dark;
        ctx.clear_color = background(self.dark);
    }

    fn apply_language(&mut self, ctx: &mut Context, index: usize) {
        let mut next = self.config.clone();
        next.set("language", i18n::LANGUAGES[index].0);
        if let Err(error) = next.save() {
            ctx.toast(
                Some(Icon::Warning),
                format!("{}: {error}", tr("error_language")),
            );
            self.draft.language = i18n::index();
            return;
        }
        self.config = next;
        i18n::set(index);
        crate::ui::notify_language(index);
        ctx.request_relayout();
    }

    fn save_settings(&mut self, ctx: &mut Context) {
        let d = &mut self.draft;
        d.width = numeric_text(&d.width, 320, 8192, 1920, true);
        d.height = numeric_text(&d.height, 320, 8192, 1080, true);
        d.fps = numeric_text(&d.fps, 1, 60, 60, true);
        if !d.auto
            && d.width.parse::<u64>().unwrap_or_default()
                * d.height.parse::<u64>().unwrap_or_default()
                > crate::settings::MAX_VIDEO_PIXELS
        {
            ctx.toast(Some(Icon::Warning), tr("pixel_limit"));
            return;
        }
        let name = d.name.trim();
        if name.is_empty() || name.len() > 50 || name.contains(['.', '\\', '\r', '\n']) {
            ctx.toast(Some(Icon::Warning), tr("invalid_settings"));
            return;
        }
        if !d.receiver_changed(&self.config) {
            self.settings_open = false;
            return;
        }
        let mut next = self.config.clone();
        next.set("receiver_name", name);
        next.set("mirror_auto_resolution", if d.auto { "1" } else { "0" });
        next.set("mirror_width", &d.width);
        next.set("mirror_height", &d.height);
        next.set("max_fps", &d.fps);
        let mode = VideoMode::from_index(d.video_mode);
        next.set("video_mode", mode.key());
        next.set("mirror_hwaccel", u8::from(mode != VideoMode::Cpu));
        next.set("hevc_enabled", if d.hevc { "1" } else { "0" });
        match next.save() {
            Ok(()) => {
                self.config = next;
                self.close(ctx, 2);
            }
            Err(e) => ctx.toast(Some(Icon::Warning), format!("{}: {e}", tr("error_save"))),
        }
    }

    fn toggle_fullscreen(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if !self.fullscreen {
            self.remember_placement(true);
        }
        self.fullscreen = !self.fullscreen;
        window.set_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
    }

    fn set_cursor_hidden(&mut self, hidden: bool) {
        if hidden != self.cursor_hidden
            && let Some(w) = &self.window
        {
            self.cursor_hidden = hidden;
            w.set_cursor_visible(!hidden);
        }
    }

    /// Puts the window where it was last time, inside a monitor's work area.
    /// Returns whether it was maximized.
    fn restore_placement(&mut self) -> bool {
        let (Some(state), false) = (&self.placement, self.hwnd == 0) else {
            return false;
        };
        let hwnd = self.hwnd as HWND;
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            let (Some(x), Some(y)) = (state.signed("main_x"), state.signed("main_y")) else {
                return false;
            };
            let mut w = state
                .signed("main_width")
                .unwrap_or(r.right - r.left)
                .clamp(640, 16384);
            let mut h = state
                .signed("main_height")
                .unwrap_or(r.bottom - r.top)
                .clamp(560, 16384);
            r.left = x.clamp(-100000, 100000);
            r.top = y.clamp(-100000, 100000);
            r.right = r.left + w;
            r.bottom = r.top + h;
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of_val(&info) as u32;
            if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
                let work = info.rcWork;
                w = w.min((work.right - work.left).max(640));
                h = h.min((work.bottom - work.top).max(560));
                r.left = r.left.clamp(work.left, (work.right - w).max(work.left));
                r.top = r.top.clamp(work.top, (work.bottom - h).max(work.top));
            }
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                r.left,
                r.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            self.saved_placement = Some(RECT {
                left: r.left,
                top: r.top,
                right: r.left + w,
                bottom: r.top + h,
            });
        }
        state.flag("main_maximized", false)
    }

    /// Saves position, normal size and maximized state when they changed.
    /// Fullscreen does not overwrite the normal placement.
    fn remember_placement(&mut self, force: bool) {
        if self.fullscreen || self.pip.is_some() || self.hwnd == 0 {
            return;
        }
        let Some(state) = &mut self.placement else {
            return;
        };
        let hwnd = self.hwnd as HWND;
        unsafe {
            let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
            placement.length = std::mem::size_of_val(&placement) as u32;
            if GetWindowPlacement(hwnd, &mut placement) == 0 || IsIconic(hwnd) != 0 && !force {
                return;
            }
            let maximized = IsZoomed(hwnd) != 0 || placement.flags & WPF_RESTORETOMAXIMIZED != 0;
            // The normal position is in workspace coordinates; turn it into
            // screen coordinates like the rectangle of a normal window.
            let mut r = placement.rcNormalPosition;
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of_val(&info) as u32;
            if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
                let dx = info.rcWork.left - info.rcMonitor.left;
                let dy = info.rcWork.top - info.rcMonitor.top;
                r.left += dx;
                r.right += dx;
                r.top += dy;
                r.bottom += dy;
            }
            let key = RECT {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom + if maximized { 1 << 20 } else { 0 },
            };
            let same = self.saved_placement.is_some_and(|s| {
                (s.left, s.top, s.right, s.bottom) == (key.left, key.top, key.right, key.bottom)
            });
            if same {
                return;
            }
            self.saved_placement = Some(key);
            for (suffix, value) in [
                ("x", r.left),
                ("y", r.top),
                ("width", r.right - r.left),
                ("height", r.bottom - r.top),
                ("maximized", i32::from(maximized)),
            ] {
                state.set(&format!("main_{suffix}"), value);
            }
            if let Err(error) = state.save() {
                log::warn!("cannot save window placement: {error}");
            }
        }
    }
}

/// "Fullscreen    F11" in the catalog: the label and its shortcut.
fn split_shortcut(text: &str) -> (&str, &str) {
    match text.split_once("    ") {
        Some((label, key)) => (label.trim(), key.trim()),
        None => (text, ""),
    }
}

fn menu_button(
    ui: &mut Ui,
    icon: Icon,
    width: f32,
    f: impl FnOnce(&mut Ui, &mut bool),
) -> Response {
    let mut close = false;
    let r = MenuButton::new("")
        .icon(icon)
        .menu_width(width)
        .show(ui, |ui| f(ui, &mut close));
    if close {
        ui.ctx.set_popup(r.id, false);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stats_reset_on_a_new_connection() {
        let mut stats = VideoStats::default();
        let mut m = Model {
            source_size: (1920, 1080),
            ..Default::default()
        };
        stats.sample(10.0, &m);
        m.decoded_frames = 60;
        m.video_bytes = 1_000_000;
        stats.sample(11.0, &m);
        assert_eq!(stats.label, "1920 × 1080   60 → 0 FPS   8.0 Mb/s");
        m.generation += 1;
        stats.sample(11.1, &m);
        assert_eq!(stats.label, "1920 × 1080");
    }
    #[test]
    fn instant_preferences_do_not_restart_the_receiver() {
        let config = Settings::load(PathBuf::from("")).unwrap();
        let mut draft = Draft::from(&config);
        draft.theme = 2;
        draft.language = 3;
        assert!(!draft.receiver_changed(&config));
        draft.fps = "30".into();
        assert!(draft.receiver_changed(&config));
        draft.fps = "60".into();
        draft.auto = false;
        assert!(draft.receiver_changed(&config));
    }
    #[test]
    fn numeric_fields_keep_digits_and_clamp_on_save() {
        assert_eq!(numeric_text("12a3", 320, 8192, 1920, false), "123");
        assert_eq!(numeric_text("99999", 320, 8192, 1920, false), "8192");
        assert_eq!(numeric_text("12", 320, 8192, 1920, true), "320");
        assert_eq!(numeric_text("", 320, 8192, 1920, true), "1920");
        assert_eq!(numeric_text("", 1, 60, 60, false), "");
        assert_eq!(numeric_text("0", 1, 60, 60, true), "1");
        assert_eq!(numeric_text("144", 1, 60, 60, false), "60");
    }
    #[test]
    fn catalog_shortcuts_split_from_labels() {
        assert_eq!(split_shortcut("Fullscreen    F11"), ("Fullscreen", "F11"));
        assert_eq!(split_shortcut("Reconnect"), ("Reconnect", ""));
    }

    /// Renders the pages offscreen for review: set `AIRBRIDGE_QA_DIR` and run
    /// `cargo test render_pages -- --ignored`. Writes raw RGBA files.
    #[test]
    #[ignore = "needs a GPU; writes images for visual review"]
    fn render_pages() {
        use rust_glass::headless::Headless;
        use rust_glass::input::Event;
        let Some(dir) = std::env::var_os("AIRBRIDGE_QA_DIR").map(PathBuf::from) else {
            return;
        };
        ffmpeg_next::init().unwrap();
        let icon = landing_icon();
        fn phone(w: u32, h: u32) -> Picture {
            Picture {
                gpu: None,
                width: w,
                height: h,
                pixels: (0..w * h)
                    .flat_map(|i| {
                        let (x, y) = (i % w, i / w);
                        [(x * 255 / w) as u8, (y * 180 / h) as u8, 200, 255]
                    })
                    .collect(),
                rotation: 0,
            }
        }
        type Page = (
            &'static str,
            &'static str,
            u8,
            fn(&mut Receiver, &Arc<Mutex<Model>>),
            bool,
        );
        let pages: &[Page] = &[
            ("landing-light", "en", 1, |_, _| {}, false),
            ("landing-dark", "en", 2, |_, _| {}, false),
            ("landing-ru", "ru", 0, |_, _| {}, false),
            ("settings-zh", "zh", 1, |r, _| r.run_settings(), false),
            ("menu-zh", "zh", 1, |_, _| {}, true),
            (
                "video-stats",
                "zh",
                2,
                |r, m| {
                    r.config.set("show_stats", 1);
                    let mut m = lock(m);
                    m.source_size = (320, 180);
                    m.unfiltered_scaling = true;
                    let mut pattern = phone(320, 180);
                    for (i, pixel) in pattern.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        pixel[2] = if i % 2 == 0 { 0 } else { 255 };
                    }
                    m.picture = Some(Arc::new(pattern));
                },
                false,
            ),
            ("settings-light", "en", 1, |r, _| r.run_settings(), false),
            ("settings-dark", "en", 2, |r, _| r.run_settings(), false),
            (
                "settings-manual",
                "en",
                1,
                |r, _| {
                    r.run_settings();
                    r.draft.auto = false;
                },
                false,
            ),
            ("menu-view", "en", 1, |_, _| {}, true),
            (
                "view-mirroring",
                "en",
                2,
                |_, m| lock(m).picture = Some(Arc::new(phone(590, 1280))),
                true,
            ),
            (
                "video",
                "en",
                2,
                |_, m| lock(m).picture = Some(Arc::new(phone(590, 1280))),
                false,
            ),
            (
                "audio",
                "en",
                2,
                |_, m| {
                    let mut m = lock(m);
                    m.audio_active = true;
                    m.metadata = "Glass Harbor — Ana Vell".into();
                    let cover =
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cover.png");
                    m.artwork = crate::media::artwork("image/png", &std::fs::read(cover).unwrap())
                        .ok()
                        .map(Arc::new);
                },
                false,
            ),
        ];
        for &(name, language, theme, prepare, open_menu) in pages {
            let path = dir.join(format!("{name}.ini"));
            let _ = std::fs::remove_file(&path);
            let mut config = Settings::load(path).unwrap();
            config.set("theme_mode", ["system", "light", "dark"][theme as usize]);
            i18n::set(i18n::choose(Some(language), "en"));
            let model = Arc::new(Mutex::new(Model::default()));
            let mut app = Receiver::new(
                model.clone(),
                config,
                None,
                icon.as_ref().map(|p| Picture {
                    gpu: None,
                    width: p.width,
                    height: p.height,
                    pixels: p.pixels.clone(),
                    rotation: 0,
                }),
            );
            let mut h = Headless::new(1000, 720, 1.0).unwrap();
            app.setup(&mut h.ctx);
            prepare(&mut app, &model);
            h.settle(&mut app, 3.0);
            if open_menu {
                let at = vec2(1000.0 - 18.0 - 128.0 + 6.0 + 18.0, 18.0 + 6.0 + 18.0);
                h.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(at)]);
                h.step(&mut app, 1.0 / 60.0, &[Event::PointerDown]);
                h.step(&mut app, 1.0 / 60.0, &[Event::PointerUp]);
                h.step(
                    &mut app,
                    1.0 / 60.0,
                    &[Event::PointerMoved(vec2(600.0, 300.0))],
                );
                h.settle(&mut app, 3.0);
            }
            let pixels = h.pixels();
            if name == "video-stats" {
                // Magnified test pattern alternates between two blue values.
                // A linear sampler would invent intermediate shades at the edges.
                let row = &pixels[360 * 4000..361 * 4000];
                // Ignore the outer AA border. The output pass dithers by one level.
                for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate().take(999).skip(1) {
                    let center = (2 * x + 1) * 320;
                    // At a texel boundary either neighbor is equally near.
                    if center.is_multiple_of(2000) {
                        assert!(pixel[2] <= 1 || pixel[2] >= 254);
                        continue;
                    }
                    let source_x = center / 2000;
                    let expected = if source_x % 2 == 0 { 0 } else { 255 };
                    assert!(
                        pixel[2].abs_diff(expected) <= 1,
                        "x={x}: {pixel:?}, expected blue={expected}"
                    );
                }
            }
            std::fs::write(dir.join(format!("{name}.1000x720.rgba")), pixels).unwrap();
        }
    }
}
