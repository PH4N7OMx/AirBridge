//! Renders without a window. Each test returns early on a machine without a
//! graphics adapter.

use rust_glass::headless::Headless;
use rust_glass::input::Event;
use rust_glass::paint::{Feather, Painter};
use rust_glass::prelude::*;

/// Paints `count` small adaptive glass elements on a black background, or
/// all of them on the same spot when `stacked`, and keeps the surface of the
/// last one.
struct Many {
    count: usize,
    stacked: bool,
    last: Option<Surface>,
}

impl App for Many {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let screen = ctx.screen;
        ctx.background().fill(screen.expand(64.0), 0.0, Color::BLACK);
        let (count, stacked) = (self.count, self.stacked);
        let mut last = None;
        region(ctx, "page", screen, |ui| {
            for i in 0..count {
                let at = if stacked {
                    vec2(40.0, 40.0)
                } else {
                    vec2((i % 40) as f32 * 8.0, (i / 40) as f32 * 8.0)
                };
                let r = Rect::from_min_size(at, vec2(6.0, 6.0));
                let m = ui.ctx.theme.regular;
                last = Some(ui.glass(Id::new(("glass", i)), r, Corner::Capsule, m, true));
            }
        });
        self.last = last;
    }
}

fn host() -> Option<Headless> {
    Headless::new(320, 240, 1.0).ok()
}

#[test]
fn more_adaptive_glass_than_the_first_buffers_hold() {
    let Some(mut host) = host() else { return };
    host.ctx.theme.adaptive = true;
    let mut app = Many { count: 1200, stacked: false, last: None };
    for _ in 0..60 {
        host.step(&mut app, 1.0 / 60.0, &[]);
    }
    // The last element measured the black behind it and turned dark.
    let dark = app.last.map_or(0.0, |s| s.darkness());
    assert!(dark > 0.5, "the last glass element was not measured: darkness {dark}");
}

#[test]
fn more_levels_of_glass_than_the_first_buffers_hold() {
    let Some(mut host) = host() else { return };
    host.ctx.theme.adaptive = true;
    let mut app = Many { count: 80, stacked: true, last: None };
    for _ in 0..4 {
        host.step(&mut app, 1.0 / 60.0, &[]);
    }
    // One pass under the glass, then one per level.
    assert_eq!(host.info.gpu.passes, 81);
}

/// Paints a white square with `corner` on black, as a fill or as glass.
struct Square {
    corner: Corner,
    glass: bool,
}

impl App for Square {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let screen = ctx.screen;
        ctx.background().fill(screen.expand(64.0), 0.0, Color::BLACK);
        let (corner, glass) = (self.corner, self.glass);
        region(ctx, "page", screen, |ui| {
            let r = Rect::from_min_size(vec2(20.0, 20.0), vec2(100.0, 100.0));
            if glass {
                let m = Material::REGULAR.tinted(Color::WHITE);
                ui.painter().glass(&Glass::new(r, corner, m));
            } else {
                ui.painter().fill(r, corner, Color::WHITE);
            }
        });
    }
}

#[test]
fn each_corner_takes_its_own_radius() {
    let Some(mut host) = host() else { return };
    for glass in [false, true] {
        let mut app = Square { corner: Corner::Each([40.0, 0.0, 20.0, 0.0]), glass };
        host.step(&mut app, 1.0 / 60.0, &[]);
        let px = host.pixels();
        let at = |x: usize, y: usize| px[(y * 320 + x) * 4] as f32;
        // 3 points in from each corner of the square.
        let (tl, tr, br, bl) = (at(23, 23), at(116, 23), at(116, 116), at(23, 116));
        assert!(tl < 40.0, "top left should be cut by its radius of 40 (glass {glass}): {tl}");
        assert!(br < 40.0, "bottom right should be cut by its radius of 20 (glass {glass}): {br}");
        assert!(tr > 120.0 && bl > 120.0, "square corners should be filled (glass {glass}): {tr} {bl}");
    }
}

/// Two blurred glass panels side by side over stripes, and a square under the
/// left one that changes color every frame while the right one stays the same.
struct Neighbors {
    frame: u32,
}

impl App for Neighbors {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let screen = ctx.screen;
        ctx.background().fill(screen.expand(64.0), 0.0, Color::BLACK);
        let frame = self.frame;
        region(ctx, "page", screen, |ui| {
            for i in 0..40 {
                let r = Rect::from_min_size(vec2(i as f32 * 8.0, 0.0), vec2(4.0, 240.0));
                ui.painter().fill(r, Corner::Radius(0.0), Color::rgb(1.0, 0.3 + i as f32 * 0.015, 0.15));
            }
            let shade = (frame % 6) as f32 / 5.0;
            ui.painter().fill(
                Rect::from_min_size(vec2(30.0, 100.0), vec2(30.0, 30.0)),
                Corner::Radius(0.0),
                Color::rgb(shade, 1.0 - shade, 0.5),
            );
            // Plain blur: no lens, edge light or shadow to widen what it reads.
            let m = Material {
                refraction: 0.0,
                outer_refraction: 0.0,
                dispersion: 0.0,
                blur: 8.0,
                light_spill: 0.0,
                dark_edge: 0.0,
                shadow: 0.0,
                shadow_tint: 0.0,
                ..Material::REGULAR
            };
            for x in [20.0, 170.0] {
                let r = Rect::from_min_size(vec2(x, 20.0), vec2(130.0, 180.0));
                ui.painter().glass(&Glass::new(r, Corner::Radius(20.0), m));
            }
        });
        self.frame += 1;
    }
}

#[test]
fn frames_drawn_in_part_match_frames_drawn_in_full() {
    let Some(mut host) = host() else { return };
    let mut app = Neighbors { frame: 0 };
    for _ in 0..6 {
        host.step(&mut app, 1.0 / 60.0, &[]);
    }
    assert!(host.last_frame_partial(), "the change should be drawn in part");
    let partial = host.pixels();
    // The same frame again, drawn in full.
    app.frame -= 1;
    host.set_full_redraw(true);
    host.step(&mut app, 0.0, &[]);
    let full = host.pixels();
    let differ = partial.chunks(4).zip(full.chunks(4)).filter(|(a, b)| a[..3] != b[..3]).count();
    assert_eq!(differ, 0, "{differ} pixels differ between the frame drawn in part and in full");
}

/// One glass element over a background that `paint` draws.
struct Over<P: Fn(&mut Context), G: Fn() -> Glass> {
    paint: P,
    glass: G,
}

impl<P: Fn(&mut Context), G: Fn() -> Glass> App for Over<P, G> {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        (self.paint)(ctx);
        let screen = ctx.screen;
        let glass = (self.glass)();
        region(ctx, "page", screen, |ui| ui.painter().glass(&glass));
    }
}

/// Glass that only bends, so a test sees nothing but the bend.
fn bend(refraction: f32, depth: f32, dispersion: f32) -> Material {
    Material { refraction, depth, dispersion, ..Material::blur(0.0) }
}

/// The green of the pixels from `x0` to `x1` in row `y` of a 320 wide frame.
fn row(host: &Headless, y: usize, x0: usize, x1: usize) -> Vec<i32> {
    let p = host.pixels();
    (x0..x1).map(|x| p[(y * 320 + x) * 4 + 1] as i32).collect()
}

fn largest_step(row: &[i32]) -> i32 {
    row.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap_or(0)
}

#[test]
fn the_bend_is_smooth_through_the_neck_of_two_drops() {
    let Some(mut host) = host() else { return };
    // Two drops joined by a neck, over a gradient from left to right. The
    // directions of the two sides cancel out in the middle of the neck.
    let mut app = Over {
        paint: |ctx: &mut Context| {
            let r = ctx.screen;
            ctx.background().gradient(r, 0.0, Color::BLACK, Color::WHITE, vec2(1.0, 0.0));
        },
        glass: || {
            let drop = |x| GlassShape::new(Rect::from_center_size(vec2(x, 120.0), vec2(100.0, 100.0)), 50.0);
            Glass::group([drop(98.0), drop(222.0)], bend(40.0, 40.0, 0.0)).fuse(80.0)
        },
    };
    host.step(&mut app, 1.0 / 60.0, &[]);
    for y in [114, 120, 126] {
        let step = largest_step(&row(&host, y, 120, 200));
        assert!(step < 14, "the picture jumps by {step} in row {y} of the neck");
    }
}

#[test]
fn a_wide_rainbow_has_no_steps() {
    let Some(mut host) = host() else { return };
    // A white bar behind an edge that spreads its colors over many pixels.
    let mut app = Over {
        paint: |ctx: &mut Context| {
            let r = ctx.screen;
            let mut p = ctx.background();
            p.fill(r.expand(64.0), 0.0, Color::BLACK);
            p.fill(Rect::from_min_size(vec2(130.0, 0.0), vec2(190.0, 240.0)), 0.0, Color::WHITE);
        },
        glass: || {
            let r = Rect::from_min_size(vec2(20.0, 20.0), vec2(280.0, 200.0));
            Glass::new(r, Corner::Radius(10.0), bend(120.0, 90.0, 0.5))
        },
    };
    host.step(&mut app, 1.0 / 60.0, &[]);
    let step = largest_step(&row(&host, 120, 22, 60));
    assert!(step < 28, "the rainbow has a step of {step}");
}

/// A sheet in the right half of a white window.
struct Half {
    open: bool,
}

impl App for Half {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let screen = ctx.screen;
        ctx.background().fill(screen.expand(64.0), 0.0, Color::WHITE);
        let right = Rect { min: vec2(160.0, 0.0), max: screen.max };
        Sheet::new("half").size(100.0, 90.0).within(right).show(ctx, &mut self.open, |ui| {
            ui.label("Half");
        });
    }
}

#[test]
fn a_sheet_dims_only_its_own_area() {
    let Some(mut host) = host() else { return };
    let mut app = Half { open: true };
    host.settle(&mut app, 2.0);
    let line = row(&host, 20, 0, 320);
    assert!(
        line[..159].iter().all(|v| *v == 255),
        "the dimming reaches out of the area: {:?}",
        &line[90..160]
    );
    assert!(line[170..].iter().all(|v| *v < 240), "the area is not dimmed: {:?}", &line[160..180]);
}

/// The colors iOS 27 shows through its glass, read from screen recordings:
/// Mail, Music, Safari and Maps. Each line is the content behind the glass
/// and what the glass turns it into.
#[test]
fn glass_shows_the_colors_that_ios_27_shows() {
    let Some(mut host) = host() else { return };
    let (bar, sheet) = (Material::REGULAR, Material::THICK);
    let cases = [
        (bar, true, [0, 0, 0], [29, 29, 29]),
        (bar, true, [11, 11, 11], [37, 37, 37]),
        (bar, true, [26, 26, 26], [51, 51, 51]),
        (bar, true, [63, 45, 62], [92, 70, 91]),
        (bar, true, [242, 68, 116], [255, 71, 124]),
        (bar, true, [137, 104, 218], [140, 107, 217]),
        (bar, true, [97, 123, 142], [107, 129, 141]),
        (bar, true, [221, 164, 0], [191, 139, 0]),
        (sheet, true, [52, 71, 95], [65, 86, 111]),
        (bar, false, [255, 255, 255], [253, 253, 253]),
        (bar, false, [200, 200, 200], [229, 229, 229]),
        (bar, false, [15, 15, 15], [129, 129, 129]),
        (sheet, false, [22, 22, 22], [136, 136, 136]),
        (bar, false, [101, 195, 251], [114, 228, 255]),
        (sheet, false, [101, 195, 251], [114, 228, 255]),
        (sheet, false, [77, 150, 192], [109, 201, 253]),
        (sheet, false, [188, 225, 153], [199, 241, 162]),
    ];
    let preset = Theme::DEFAULT_GLASS_TINT;
    assert_shows(&mut host, cases.map(|(material, dark, back, want)| (material, dark, preset, back, want)));
}

/// A press lights glass like an exposure, read from the page dots, a round
/// button and the search field of iOS 27 Weather. Each line is the size of the
/// glass, how far from the touch it was read, and how much brighter it is.
#[test]
fn a_press_lights_glass_as_on_ios_27() {
    let Some(mut host) = host() else { return };
    host.ctx.theme.dark = true;
    let cases = [
        (vec2(121.0, 55.0), 0.0, 2.62),
        (vec2(121.0, 55.0), 30.0, 2.34),
        (vec2(121.0, 55.0), 50.0, 1.98),
        (vec2(56.0, 56.0), 0.0, 2.70),
        (vec2(300.0, 48.0), 0.0, 1.63),
        (vec2(300.0, 48.0), 70.0, 1.31),
    ];
    for (size, away, gain) in cases {
        let mut read = |glow: f32| {
            let mut app = Over {
                paint: |ctx: &mut Context| {
                    let r = ctx.screen;
                    ctx.background().fill(r, 0.0, Color::hex(0x282828));
                },
                glass: || {
                    let r = Rect::from_center_size(vec2(160.0, 120.0), size);
                    Glass::new(r, Corner::Capsule, Material::REGULAR).glow(vec2(160.0 - away, 120.0), glow)
                },
            };
            host.step(&mut app, 1.0 / 60.0, &[]);
            row(&host, 120, 160, 161)[0] as f32
        };
        let got = read(1.0) / read(0.0);
        assert!((got - gain).abs() < 0.08, "{size:?} at {away}: {got} instead of {gain}");
    }
}

/// Glass has the appearance of the theme over any backdrop, as on iOS 27:
/// dark glass over white, light glass over black, for a button and for glass
/// an app draws itself.
#[test]
fn glass_follows_the_theme_over_any_backdrop() {
    struct Plain;
    impl App for Plain {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let screen = ctx.screen;
            let back = if ctx.theme.dark { Color::WHITE } else { Color::BLACK };
            ctx.background().fill(screen, 0.0, back);
            let own = Rect::from_center_size(vec2(80.0, 120.0), vec2(120.0, 60.0));
            let glass = Glass::new(own, Corner::Capsule, ctx.theme.regular);
            ctx.background().glass(&glass);
            let button = Rect::from_center_size(vec2(240.0, 120.0), vec2(120.0, 60.0));
            region(ctx, "button", button, |ui| {
                let m = ui.ctx.theme.regular;
                ui.glass(Id::new("button"), button, Corner::Capsule, m, true);
            });
        }
    }
    let Some(mut host) = host() else { return };
    for (dark, range) in [(true, 120..175), (false, 100..150)] {
        host.ctx.theme.dark = dark;
        host.settle(&mut Plain, 1.0);
        let line = row(&host, 120, 0, 320);
        for x in [80, 240] {
            assert!(range.contains(&line[x]), "dark {dark} at {x}: {}", line[x]);
        }
    }
}

/// The same at the tinted end of the setting, read from the Liquid Glass page
/// of Settings.
#[test]
fn tinted_glass_shows_the_colors_that_ios_27_shows() {
    let Some(mut host) = host() else { return };
    let cases = [
        (false, [34, 22, 10], [194, 180, 167]),
        (false, [51, 59, 26], [190, 193, 174]),
        (false, [135, 167, 208], [212, 230, 253]),
        (false, [178, 197, 218], [222, 235, 250]),
        (false, [228, 224, 219], [243, 242, 240]),
        (true, [17, 17, 17], [41, 41, 41]),
        (true, [52, 52, 52], [52, 52, 52]),
        (true, [112, 112, 112], [68, 68, 68]),
    ];
    assert_shows(&mut host, cases.map(|(dark, back, want)| (Material::REGULAR, dark, 1.0, back, want)));
}

/// A material, dark or light, the transparency setting, the backdrop and what
/// the glass turns it into.
type Shown = (Material, bool, f32, [u8; 3], [i32; 3]);

/// Checks what glass turns an even backdrop into.
fn assert_shows<const N: usize>(host: &mut Headless, cases: [Shown; N]) {
    let mut wrong = String::new();
    for (material, dark, setting, back, want) in cases {
        let mut app = Over {
            paint: move |ctx: &mut Context| {
                ctx.theme.glass_tint = setting;
                let [r, g, b] = back.map(|v| v as f32 / 255.0);
                let screen = ctx.screen;
                ctx.background().fill(screen, 0.0, Color::rgb(r, g, b));
            },
            glass: move || {
                let r = Rect::from_center_size(vec2(160.0, 120.0), vec2(200.0, 60.0));
                let glass = Glass::new(r, Corner::Capsule, material);
                glass.darkness(dark as u32 as f32)
            },
        };
        // The setting applies from the frame after it changes.
        host.step(&mut app, 1.0 / 60.0, &[]);
        host.step(&mut app, 1.0 / 60.0, &[]);
        let at = (120 * 320 + 160) * 4;
        let got = &host.pixels()[at..at + 3];
        let off = got.iter().zip(want).map(|(a, b)| (*a as i32 - b).abs()).max().unwrap_or(0);
        if off > 12 {
            wrong += &format!("{back:?} dark {dark} setting {setting}: {got:?}, iOS shows {want:?}\n");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// A gray slider on a card, as on the Audio page of iOS 27 Settings.
struct Balance {
    value: f32,
    dark: bool,
}

impl App for Balance {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        ctx.theme.dark = self.dark;
        let screen = ctx.screen;
        let card = if self.dark { 0x19191B } else { 0xFFFFFF };
        ctx.background().fill(screen, 0.0, Color::hex(card));
        let r = Rect::from_center_size(screen.center(), vec2(294.0, 32.0));
        region(ctx, "balance", r, |ui| {
            let slider = Slider::new(&mut self.value, 0.0..=1.0).ticks(3).width(294.0);
            let slider = slider.tint(Color::hex(0x9D9D9D));
            // The dark track has the color of iOS 27 on its own.
            ui.add(if self.dark { slider } else { slider.track_color(Color::hex(0xE0E0E0)) });
        });
    }
}

/// The held thumb of a slider and its first tick mark, read from a recording
/// of iOS 27 Settings: how bright they are at points measured from the center.
#[test]
fn held_slider_thumb_matches_ios_27() {
    let points = [(13, -25), (13, -12), (13, -9), (13, 0), (13, 10), (13, 14), (13, 24), (-15, 0), (-122, 8)];
    let shown = [
        (false, [255, 238, 230, 226, 255, 255, 233, 166, 191]),
        (true, [25, 40, 35, 60, 44, 45, 22, 165, 49]),
    ];
    for (dark, want) in shown {
        let Some(mut host) = host() else { return };
        let mut app = Balance { value: 0.5, dark };
        host.settle(&mut app, 1.0);
        host.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(vec2(160.0, 120.0))]);
        host.step(&mut app, 1.0 / 60.0, &[Event::PointerDown]);
        host.settle(&mut app, 2.0);
        let px = host.pixels();
        let got = points.map(|(x, y): (i32, i32)| px[((120 + y) * 320 + 160 + x) as usize * 4 + 1] as i32);
        let far = got.iter().zip(want).any(|(a, b)| (a - b).abs() > 8);
        assert!(!far, "dark {dark}: {got:?}, iOS shows {want:?}");
    }
}

/// A segmented control on a page of one color.
struct Groups {
    selected: usize,
    dark: bool,
    page: [u8; 3],
}

impl App for Groups {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        ctx.theme.dark = self.dark;
        let [r, g, b] = self.page.map(|v| v as f32 / 255.0);
        let screen = ctx.screen;
        ctx.background().fill(screen, 0.0, Color::rgb(r, g, b));
        let r = Rect::from_center_size(screen.center(), vec2(200.0, 34.0));
        region(ctx, "groups", r, |ui| {
            ui.add(Segmented::new(&mut self.selected, &["A", "B"]).width(200.0));
        });
    }
}

/// The dark segmented control is as clear as the tab groups of iOS 27 Safari:
/// the page shows through its track and its thumb, and the held thumb is as
/// dark as the track, as in iOS 27 Calendar.
#[test]
fn a_dark_segmented_control_is_clear_as_on_ios_27() {
    let (track, thumb) = (vec2(68.0, 120.0), vec2(170.0, 120.0));
    let at = |host: &Headless, p: Vec2| {
        let i = (p.y as usize * 320 + p.x as usize) * 4;
        [0, 1, 2].map(|c| host.pixels()[i + c] as i32)
    };
    let near = |a: [i32; 3], b: [i32; 3], by: i32| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by);
    // Track and thumb over the page of the recording, and over a color.
    let cases = [
        (true, [26, 29, 33], [42, 47, 51], [66, 71, 76]),
        (true, [90, 20, 30], [104, 40, 49], [121, 64, 72]),
        (false, [220, 220, 220], [201, 201, 201], [255, 255, 255]),
    ];
    for (dark, page, on_track, on_thumb) in cases {
        let Some(mut host) = host() else { return };
        let mut app = Groups { selected: 1, dark, page };
        host.settle(&mut app, 1.0);
        let (a, b) = (at(&host, track), at(&host, thumb));
        assert!(
            near(a, on_track, 6) && near(b, on_thumb, 6),
            "{page:?} dark {dark}: track {a:?}, thumb {b:?}"
        );
        if dark {
            host.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(vec2(210.0, 120.0))]);
            host.step(&mut app, 1.0 / 60.0, &[Event::PointerDown]);
            host.settle(&mut app, 2.0);
            let held = at(&host, vec2(185.0, 120.0));
            assert!(near(held, a, 10), "{page:?}: the held thumb shows {held:?} on a track of {a:?}");
        }
    }
}

/// Draws `image` over the whole window, on white.
struct Picture {
    size: (u32, u32),
    remove: bool,
    image: Option<ImageId>,
}

impl App for Picture {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let (w, h) = self.size;
        let image = *self
            .image
            .get_or_insert_with(|| ctx.add_image(w, h, [255, 0, 0, 255].repeat(w as usize * h as usize)));
        if std::mem::take(&mut self.remove) {
            ctx.remove_image(image);
        }
        let screen = ctx.screen;
        let mut p = ctx.background();
        p.fill(screen, 0.0, Color::WHITE);
        p.image(screen, 0.0, image, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    }
}

#[test]
fn images_of_any_size_are_drawn() {
    let Some(mut host) = host() else { return };
    let middle = |host: &Headless| <[u8; 3]>::try_from(&host.pixels()[(120 * 320 + 160) * 4..][..3]).unwrap();
    // Red where there are pixels. One side is larger than any GPU takes.
    for (size, color) in [((1, 1), [255, 0, 0]), ((70_000, 2), [255, 0, 0]), ((0, 9), [255, 255, 255])] {
        let mut app = Picture { size, remove: false, image: None };
        host.step(&mut app, 1.0 / 60.0, &[]);
        assert_eq!(middle(&host), color, "{size:?}");
        app.remove = true;
        host.step(&mut app, 1.0 / 60.0, &[]);
        assert_eq!(middle(&host), [255, 255, 255], "{size:?} removed");
    }
}

/// Fills the window white inside `depth` masks, where only the outermost one
/// leaves something out: the right half.
struct Nested {
    depth: usize,
}

impl App for Nested {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        fn nest(p: &mut Painter, screen: Rect, depth: usize) {
            if depth == 0 {
                p.fill(screen, 0.0, Color::WHITE);
                return;
            }
            let mask = p.add_mask(screen.expand(8.0), 0.0, false, Feather::default());
            p.with_mask(mask, |p| nest(p, screen, depth - 1));
        }
        let screen = ctx.screen;
        let mut p = ctx.background();
        p.fill(screen, 0.0, Color::BLACK);
        let left = Rect::from_min_size(screen.min, vec2(screen.width() * 0.5, screen.height()));
        let mask = p.add_mask(left, 0.0, false, Feather::default());
        p.with_mask(mask, |p| nest(p, screen, self.depth - 1));
    }
}

#[test]
fn masks_nested_deeply_all_apply() {
    let Some(mut host) = host() else { return };
    host.step(&mut Nested { depth: 20 }, 1.0 / 60.0, &[]);
    let row = row(&host, 120, 80, 241);
    assert!(row[0] > 200, "the left half is painted: {}", row[0]);
    assert!(row[160] < 30, "the outermost mask hides the right half: {}", row[160]);
}

/// A thrown wheel runs out evenly: its text moves one way only until it
/// stops, without a step back or a hop onto the row.
#[test]
fn a_thrown_wheel_stops_without_shaking() {
    struct Wheel(usize);
    impl App for Wheel {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            ctx.theme.dark = false;
            ctx.clear_color = Color::WHITE;
            region(ctx, "wheel", Rect::from_min_size(vec2(100.0, 12.0), vec2(120.0, 216.0)), |ui| {
                ui.add(WheelPicker::new().column(WheelColumn::new(&mut self.0, 40, |_| "0000".into())));
            });
        }
    }
    let Some(mut host) = host() else { return };
    let mut app = Wheel(10);
    host.settle(&mut app, 1.0);
    // The height of the middle of the text in the band, in pixels.
    let middle = |host: &Headless| {
        let px = host.pixels();
        let (mut sum, mut weight) = (0.0, 0.0);
        for y in 106..134 {
            for x in 135..185 {
                let ink = 242.0 - (px[(y * 320 + x) * 4] as f32).min(242.0);
                sum += ink * y as f32;
                weight += ink;
            }
        }
        sum / f32::max(weight, 1.0)
    };
    let dt = 1.0 / 60.0;
    let at = |i: usize| vec2(160.0, 160.0 - 10.0 * i as f32);
    host.step(&mut app, dt, &[Event::PointerMoved(at(0)), Event::PointerDown]);
    for i in 1..=6 {
        host.step(&mut app, dt, &[Event::PointerMoved(at(i))]);
    }
    host.step(&mut app, dt, &[Event::PointerUp]);
    let mut heights = Vec::new();
    for _ in 0..200 {
        host.step(&mut app, dt, &[]);
        heights.push(middle(&host));
    }
    assert!(app.0 > 13, "the throw should pass several rows: {}", app.0);
    let rest = heights[199];
    // The last quarter of a row, where the text is whole in the band.
    let start = heights.iter().rposition(|y| (y - rest).abs() > 5.0).unwrap_or(0) + 1;
    let tail = &heights[start..];
    for pair in tail.windows(2) {
        let step = pair[0] - pair[1];
        assert!((-0.06..1.0).contains(&step), "the text moves by {step} pixels: {tail:?}");
    }
}

/// Light bars keep their outline over a white page, at rest and while the
/// selection is held, at every scale of a desktop screen. Read from iOS 27
/// Phone and App Store: the line takes 88 of 255 at the sides, the shade
/// inside the resting bar 8 and the shade inside the held selection 17.
#[test]
fn a_light_tab_bar_keeps_its_outline_over_white() {
    struct Bar(usize);
    impl App for Bar {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            (ctx.theme.dark, ctx.theme.glass_tint) = (false, 0.0);
            ctx.clear_color = Color::WHITE;
            let tabs = [(Icon::Home, ""), (Icon::Grid, ""), (Icon::Search, "")];
            TabBar::new(&mut self.0, &tabs).show_at(ctx, Id::new("bar"), vec2(160.0, 60.0));
        }
    }
    for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
        let (w, h) = ((320.0 * scale) as u32, (120.0 * scale) as u32);
        let Ok(mut host) = Headless::new(w, h, scale) else { return };
        let mut app = Bar(1);
        host.settle(&mut app, 1.0);
        let line = |host: &Headless, from: f32, to: f32| {
            let (px, y) = (host.pixels(), (60.0 * scale) as usize);
            let range = (from * scale) as usize..(to * scale) as usize;
            range.map(|x| px[(y * w as usize + x) * 4 + 1] as i32).collect::<Vec<_>>()
        };
        let darkest = |row: &[i32]| row.iter().copied().min().unwrap_or(0);
        let rest = line(&host, 20.0, 60.0);
        assert!((160..200).contains(&darkest(&rest)), "resting at {scale}: {rest:?}");
        assert!(
            (245..250).contains(&rest[rest.len() - (20.0 * scale) as usize]),
            "shade at {scale}: {rest:?}"
        );
        host.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(vec2(160.0, 60.0)), Event::PointerDown]);
        host.settle(&mut app, 1.5);
        let held = line(&host, 20.0, 60.0);
        assert!((160..200).contains(&darkest(&held)), "held at {scale}: {held:?}");
        let blob = line(&host, 113.0, 122.0);
        assert!((232..246).contains(&darkest(&blob)), "blob at {scale}: {blob:?}");
    }
}
