//! Feeds numbers and texts no app means to pass, such as `NaN` from a
//! division by zero, to everything that takes one. Nothing may panic.

use std::panic::{AssertUnwindSafe, catch_unwind};

use rust_glass::headless::Headless;
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;
use rust_glass::widgets::scroll::set_scroll_offset;

const NUMBERS: [f32; 11] =
    [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.0, -5.0, 0.3, 1e-20, 1e9, f32::MAX, f32::MIN];

const TEXTS: [&str; 9] = [
    "",
    " ",
    "\r",
    "one\rtwo\n\rthree\r\nfour\n",
    "\u{0}\u{7}\u{1b}[31m\u{202e}abc",
    "👨‍👩‍👧‍👦🇹🇷e\u{301}\u{301}\u{301}",
    "ﷺ\u{200f}שלום abc مرحبا",
    "\u{fffd}\u{feff}\u{200b}",
    "\t\ttabs\tand a long line that has to wrap or end in an ellipsis somewhere",
];

type Case = (&'static str, fn(&mut Ui, f32));

/// Everything that takes a number, one case each, so a failure names it.
const CASES: &[Case] = &[
    ("fill", |ui, n| {
        ui.painter().fill(rect(10.0, 10.0, n, 20.0), n, Color::RED);
        ui.painter().fill(rect(n, 10.0, 20.0, 20.0), 4.0, Color::RED);
        ui.painter().fill(rect(10.0, n, 20.0, n), Corner::Capsule, Color::rgb(n, n, n).alpha(n));
    }),
    ("stroke and lines", |ui, n| {
        ui.painter().stroke(rect(10.0, 10.0, 50.0, 20.0), n, n, Color::RED);
        ui.painter().line(vec2(n, 1.0), vec2(5.0, n), n, Color::RED);
        ui.painter().arc(vec2(50.0, 50.0), n, n, n, n, Color::RED, Color::BLUE);
        ui.painter().arc(vec2(n, 50.0), 20.0, 4.0, 0.0, 3.0, Color::RED, Color::BLUE);
    }),
    ("glass", |ui, n| {
        let m = ui.ctx.theme.regular;
        ui.glass(Id::new("a"), rect(n, 10.0, 60.0, 60.0), n, m, true);
        ui.glass(Id::new("b"), rect(10.0, 10.0, n, n), Corner::Capsule, m, true);
        let mut odd = m;
        (odd.refraction, odd.depth, odd.blur, odd.shadow_radius) = (n, n, n, n);
        ui.glass(Id::new("c"), rect(10.0, 10.0, 60.0, 60.0), 9.0, odd, false);
        let shapes = vec![
            GlassShape::new(rect(10.0, 10.0, 40.0, 40.0), n),
            GlassShape::new(rect(n, 10.0, 40.0, 40.0), Corner::Capsule),
        ];
        ui.painter().glass(&Glass::group(shapes, m).fuse(n));
    }),
    ("blur and masks", |ui, n| {
        let mut p = ui.painter();
        p.blur(rect(10.0, 10.0, 60.0, 60.0), n, n);
        p.blur(rect(n, 10.0, 60.0, n), 4.0, 6.0);
        let m = p.add_mask(rect(n, n, 40.0, 40.0), n, true, Default::default());
        p.with_mask(m, |p| p.fill(rect(0.0, 0.0, 90.0, 90.0), 0.0, Color::RED));
    }),
    ("icons", |ui, n| {
        ui.painter().icon(vec2(30.0, 30.0), n, Icon::Heart, Color::RED);
        ui.painter().icon(vec2(n, 30.0), 20.0, Icon::Heart, Color::RED);
        ui.painter().icon_with_stroke(vec2(30.0, 30.0), 20.0, Icon::Heart, Color::RED, n);
    }),
    ("text size", |ui, n| {
        ui.styled_text("Text", TextStyle::new(n), Color::RED);
        ui.styled_text("Text that wraps", TextStyle::new(14.0).wrap(n), Color::RED);
        ui.styled_text("Text that is cut", TextStyle::new(14.0).truncate(n), Color::RED);
    }),
    ("text scale", |ui, n| {
        let l = ui.layout_text("Text", &TextStyle::new(14.0));
        ui.painter().text(vec2(n, 5.0), &l, Color::RED);
        ui.painter().text_centered(rect(5.0, 5.0, 50.0, 20.0), &l, Color::RED, n);
        ui.painter().text_blurred(vec2(5.0, 5.0), &l, Color::RED, n);
    }),
    ("allocate", |ui, n| {
        ui.allocate(vec2(n, n));
        ui.allocate_response(vec2(20.0, n), Sense::Click);
        ui.allocate_min(vec2(n, 10.0), vec2(20.0, n));
        ui.space(n);
        ui.label("after");
    }),
    ("rows and columns", |ui, n| {
        ui.vertical(n, |ui| ui.label("in"));
        ui.with_max_width(n, |ui| ui.label("in"));
        ui.padded(vec2(n, n), |ui| ui.label("in"));
        ui.grid(3, n, |ui, _| {
            ui.label("in");
        });
        ui.in_rect("r", rect(n, n, n, n), |ui| ui.button("in"));
        ui.horizontal(|ui| {
            Fill::new().min(n).show(ui, |_| {});
            Fill::new().max(n).show(ui, |_| {});
            ui.spacer();
        });
    }),
    ("spacing", |ui, n| {
        ui.spacing = n;
        ui.horizontal(|ui| {
            ui.button("one");
            ui.button("two");
        });
    }),
    ("slider", |ui, n| {
        let mut v = n;
        ui.slider(&mut v, 0.0..=1.0);
        v = 0.5;
        ui.slider(&mut v, 0.0..=n);
        ui.slider(&mut v, n..=1.0);
        ui.slider(&mut v, n..=n);
        ui.add(Slider::new(&mut v, 0.0..=1.0).step(n));
        ui.add(Slider::new(&mut v, 0.0..=1.0).ticks(n as usize));
        ui.add(Slider::new(&mut v, 0.0..=1.0).width(n).ticks(3));
        ui.add(Slider::new(&mut v, 0.0..=1.0).scale(n));
    }),
    ("drag value", |ui, n| {
        let mut v = n;
        ui.add(DragValue::new(&mut v));
        ui.add(DragValue::new(&mut v).range(n..=1.0).speed(n));
        ui.add(DragValue::new(&mut v).range(5.0..=n));
    }),
    ("progress", |ui, n| {
        ui.progress(n);
        ui.add(ProgressBar::new(0.5).height(n));
        ui.add(Gauge::new(n, "%"));
        ui.add(Gauge::new(0.5, "50").size(n));
        ui.add(Gauge::new(0.5, "50").thickness(n).label_size(n).label_padding(n));
        ui.add(Spinner::new().size(n));
        let (mut row, mut none) = (usize::MAX, 3);
        let picker = WheelPicker::new().column(WheelColumn::new(&mut row, 5, |i| i.to_string()));
        ui.add(picker.column(WheelColumn::new(&mut none, 0, |i| i.to_string()).wraps()));
        let mut date = Date { year: i32::MAX, month: 0, day: 99 };
        let years = std::ops::RangeInclusive::new(9, 2);
        ui.add(DatePicker::new(&mut date).years(years));
        ui.add(TimePicker::new(&mut Time { hour: 99, minute: 99 }).minute_step(0));
    }),
    ("buttons", |ui, n| {
        ui.add(Button::new("b").width(n));
        ui.add(Button::new("b").min_width(n).corner(n));
        let mut on = true;
        ui.add(Toggle::new(&mut on).scale(n));
        ui.add(Segmented::new(&mut 0, &["a", "b"]).width(n));
        ui.add(Segmented::new(&mut 0, &["a", "b"]).scale(n).fit());
    }),
    ("scroll area", |ui, n| {
        ScrollArea::new().id("a").height(n).show(ui, |ui| ui.label("in"));
        ScrollArea::new().id("b").height(50.0).content_width(n).show(ui, |ui| ui.label("in"));
        ScrollArea::new()
            .id("c")
            .height(50.0)
            .fade(n, n)
            .insets(n, n)
            .bar_inset(n)
            .show(ui, |ui| ui.label("in"));
        ScrollArea::horizontal().id("d").width(n).height(40.0).show(ui, |ui| ui.label("in"));
        set_scroll_offset(ui, "e", vec2(n, n));
        ScrollArea::new().id("e").height(50.0).show(ui, |ui| ui.allocate(vec2(10.0, 500.0)));
        ScrollArea::new().id("f").height(50.0).show_rows(ui, n, 1000, |ui, rows| {
            for _ in rows.take(100) {
                ui.label("in");
            }
        });
    }),
    ("menus", |ui, n| {
        let r = MenuButton::new("m").menu_width(n).min_width(n).show(ui, |ui| {
            ui.add(MenuItem::new("in"));
        });
        ui.ctx.set_popup(r.id, true);
        ComboBox::new(&mut 7, &["a"]).width(n).show(ui);
        popup(ui.ctx, Id::new("p"), rect(n, 5.0, 20.0, 20.0), n, |ui| {
            ui.label("in");
        });
        ui.ctx.set_popup(Id::new("p"), true);
    }),
    ("windows", |ui, n| {
        let area = ui.ctx.screen;
        Window::new("a").pos(vec2(n, n)).width(n).show(ui.ctx, |ui| {
            ui.label("in");
        });
        Panel::new("p", rect(n, 5.0, n, 50.0)).padding(n).corner(n).show(ui.ctx, |ui| {
            ui.label("in");
        });
        Sheet::new("s").size(n, n).gap(n).corner(n).within(area).show(ui.ctx, &mut true, |ui| {
            ui.label("in");
        });
        let stops = [Detent::Height(n), Detent::Medium];
        Sheet::new("d").size(n, n).within(rect(0.0, 0.0, n, n)).detents(&stops, &mut 9).show(
            ui.ctx,
            &mut true,
            |ui| {
                ui.label("in");
            },
        );
        Sheet::new("e").detents(&stops, &mut 0).show(ui.ctx, &mut true, |ui| {
            ui.label("in");
        });
        modal(ui.ctx, Id::new("m"), &mut true, n, |ui| {
            ui.label("in");
        });
    }),
    ("bars", |ui, n| {
        let screen = ui.ctx.screen;
        let odd = rect(0.0, 0.0, n, 200.0);
        let items = [BarItem::Icon(Icon::Filter), BarItem::Spacer, BarItem::Search("s"), BarItem::Text("t")];
        for area in [screen, odd] {
            NavigationBar::new("n")
                .title("T")
                .trailing(&items)
                .top_inset(n)
                .screen_corner(n)
                .show(ui.ctx, area);
            Toolbar::new("t", &items).max_width(n).show(ui.ctx, area);
        }
        let tabs = [(Icon::Heart, "a"), (Icon::Search, "b")];
        let mut tab = 9;
        TabBar::new(&mut tab, &tabs).max_width(n).accessory(n).show(
            ui.ctx,
            Id::new("tb"),
            vec2(200.0, 200.0),
        );
        TabBar::new(&mut tab, &tabs).minimize_on_scroll(n).search_tab().show(
            ui.ctx,
            Id::new("tc"),
            vec2(n, n),
        );
    }),
    ("theme", |ui, n| {
        let old = ui.ctx.theme.clone();
        (ui.ctx.theme.body_size, ui.ctx.theme.control_height, ui.ctx.theme.glass_tint) = (n, n, n);
        ui.label("in");
        ui.button("in");
        ui.toggle(&mut true, "in");
        ui.ctx.theme = old;
    }),
];

fn screen(ctx: &mut Context, f: impl FnOnce(&mut Ui)) {
    let area = ctx.screen;
    region(ctx, "page", area, f);
}

/// A click, a drag, the wheel and the keys, spread over some frames.
fn script(i: usize) -> Vec<Event> {
    match i {
        2 => vec![Event::PointerMoved(vec2(20.0, 20.0)), Event::PointerDown],
        3 => vec![Event::PointerMoved(vec2(90.0, 25.0)), Event::Scroll(vec2(3.0, -40.0))],
        4 => vec![Event::PointerUp, Event::Key(Key::Tab)],
        5 => vec![Event::Key(Key::Right), Event::Key(Key::Tab)],
        6 => vec![Event::Key(Key::Left), Event::Key(Key::Enter), Event::Key(Key::Space)],
        _ => Vec::new(),
    }
}

struct Page<'a>(&'a dyn Fn(&mut Ui));

impl App for Page<'_> {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        screen(ctx, |ui| (self.0)(ui));
    }
}

/// Runs `page` for some frames, with a renderer if the machine has a GPU.
fn survives(name: &str, failed: &mut Vec<String>, gpu: bool, page: &dyn Fn(&mut Ui)) {
    let run = || {
        let mut host = gpu.then(|| Headless::new(320, 240, 1.5).ok()).flatten();
        let mut ctx = Context::new();
        for i in 0..8 {
            match &mut host {
                Some(host) => {
                    host.step(&mut Page(page), 1.0 / 60.0, &script(i));
                }
                None => {
                    ctx.begin_frame(vec2(320.0, 240.0), 1.5, i as f64 / 60.0, &script(i));
                    screen(&mut ctx, page);
                    ctx.end_frame();
                }
            }
        }
    };
    // The Windows runner of CI takes about 4 seconds for a page it draws.
    let limit = if gpu { 20 } else { 5 };
    let start = std::time::Instant::now();
    if catch_unwind(AssertUnwindSafe(run)).is_err() {
        failed.push(name.to_string());
    } else if start.elapsed().as_secs() >= limit {
        failed.push(format!("{name} took {:?}", start.elapsed()));
    }
}

#[test]
fn no_number_panics() {
    let mut failed = Vec::new();
    for (name, case) in CASES {
        for n in NUMBERS {
            survives(&format!("{name} with {n}"), &mut failed, false, &|ui| case(ui, n));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn no_number_panics_the_renderer() {
    if Headless::new(16, 16, 1.0).is_err() {
        return;
    }
    let mut failed = Vec::new();
    for n in NUMBERS {
        survives(&format!("all with {n}"), &mut failed, true, &|ui| {
            for (name, case) in CASES {
                ui.in_rect(name, rect(0.0, 0.0, 320.0, 240.0), |ui| case(ui, n));
            }
        });
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn no_text_panics() {
    let mut failed = Vec::new();
    for text in TEXTS {
        survives(&format!("{text:?}"), &mut failed, false, &|ui| {
            ui.label(text);
            ui.button(text);
            ui.heading(text);
            for w in [0.0, 1.0, 9.0, 40.0] {
                ui.styled_text(text, TextStyle::new(14.0).truncate(w), Color::RED);
                ui.styled_text(text, TextStyle::new(14.0).wrap(w), Color::RED);
            }
            ui.add(Segmented::new(&mut 0, &[text, text]).width(30.0));
            let mut value = text.to_string();
            let r = ui.add(TextEdit::new(&mut value).hint(text));
            ui.ctx.set_focus(Some(r.id));
            ui.add(TextEdit::new(&mut value).rows(3));
            ui.add(TextEdit::new(&mut value).password());
            ui.collapsing(text, |ui| {
                ui.label(text);
            });
        });
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn empty_lists_do_not_panic() {
    let mut failed = Vec::new();
    survives("empty lists", &mut failed, false, &|ui| {
        ui.segmented(&mut 3, &[]);
        ui.add(Segmented::new(&mut 0, &[]).fit());
        ui.grid(0, 8.0, |_, _| {});
        ComboBox::new(&mut 2, &[]).show(ui);
        ButtonGroup::new(&[]).show(ui);
        SplitButton::new(Icon::Plus, &[]).show(ui);
        nav_list(ui, &mut 4, &[]);
        table(ui, &[], &[Vec::new(), vec!["more cells than columns".into(); 3]]);
        ui.reorder("list", &mut Vec::<u32>::new(), |_, _| {});
        Toolbar::new("t", &[]).show(ui.ctx, rect(0.0, 0.0, 300.0, 200.0));
        for minimized in [false, true] {
            let id = Id::new(("tabs", minimized));
            TabBar::new(&mut 1, &[]).search_tab().minimized(minimized).show(ui.ctx, id, vec2(100.0, 100.0));
        }
        alert(ui.ctx, Id::new("a"), &mut true, "", "", &[]);
    });
    survives("whole numbers", &mut failed, false, &|ui| {
        let mut v = i32::MIN;
        ui.add(Stepper::new(&mut v, i32::MIN..=i32::MAX));
        #[allow(clippy::reversed_empty_ranges)]
        ui.add(Stepper::new(&mut v, 5..=1));
    });
    assert!(failed.is_empty(), "{failed:#?}");
}
