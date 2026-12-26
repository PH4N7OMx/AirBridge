//! Drives widgets with scripted input. No GPU needed.

use std::cell::Cell;

use rust_glass::input::{Event, Key, Modifiers};
use rust_glass::prelude::*;

type Draw<'a> = &'a mut dyn FnMut(&mut Context);

/// Runs UI code frame by frame.
struct Rig {
    ctx: Context,
    t: f64,
}

impl Rig {
    fn new() -> Self {
        Self { ctx: Context::new(), t: 0.0 }
    }

    fn frame(&mut self, ev: &[Event], f: Draw) {
        self.t += 1.0 / 60.0;
        self.ctx.begin_frame(vec2(800.0, 600.0), 1.0, self.t, ev);
        f(&mut self.ctx);
        self.ctx.end_frame();
        for _ in 0..3 {
            if !self.ctx.wants_relayout() {
                break;
            }
            self.ctx.begin_frame(vec2(800.0, 600.0), 1.0, self.t, &[]);
            f(&mut self.ctx);
            self.ctx.end_frame();
        }
    }

    fn idle(&mut self, n: usize, f: Draw) {
        for _ in 0..n {
            self.frame(&[], f);
        }
    }

    fn click(&mut self, p: Vec2, f: Draw) {
        self.frame(&[Event::PointerMoved(p)], f);
        self.frame(&[Event::PointerDown], f);
        self.frame(&[Event::PointerUp], f);
        self.frame(&[], f);
    }

    fn drag(&mut self, a: Vec2, b: Vec2, f: Draw) {
        self.frame(&[Event::PointerMoved(a)], f);
        self.frame(&[Event::PointerDown], f);
        for i in 1..=20 {
            self.frame(&[Event::PointerMoved(a.lerp(b, i as f32 / 20.0))], f);
        }
        self.idle(30, f);
        self.frame(&[Event::PointerUp], f);
        self.frame(&[], f);
    }
}

fn page(ctx: &mut Context, f: impl FnOnce(&mut Ui)) {
    region(ctx, "page", rect(50.0, 50.0, 600.0, 500.0), f);
}

#[test]
fn button_clicks_only_when_released_inside() {
    let mut rig = Rig::new();
    let (mut n, mut r) = (0, Rect::default());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let b = ui.button("Press");
            r = b.rect;
            n += b.clicked() as u32;
        })
    };
    rig.idle(2, &mut ui);
    rig.click(vec2(60.0, 60.0), &mut ui);
    rig.drag(vec2(60.0, 60.0), vec2(500.0, 400.0), &mut ui);
    assert_eq!(n, 1);
    assert!(r.width() > 40.0);
}

#[test]
fn a_click_asks_for_the_next_frame() {
    // Content that changes on click without any animation still shows the
    // change at once, without waiting for the pointer to move.
    let mut rig = Rig::new();
    let mut open = false;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            if !open && ui.allocate_response(vec2(120.0, 40.0), Sense::Click).clicked() {
                open = true;
            }
        })
    };
    rig.idle(2, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(100.0, 70.0))], &mut ui);
    rig.frame(&[Event::PointerDown], &mut ui);
    rig.frame(&[Event::PointerUp], &mut ui);
    assert!(open);
    assert!(rig.ctx.wants_repaint());
}

#[test]
fn disabled_button_does_nothing() {
    let mut rig = Rig::new();
    let mut n = 0;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let r = ui.add_enabled(false, |ui| ui.button("Press"));
            n += r.clicked() as u32;
        })
    };
    rig.idle(2, &mut ui);
    rig.click(vec2(60.0, 60.0), &mut ui);
    assert_eq!(n, 0);
}

#[test]
fn slider_drags_to_both_ends_and_clamps() {
    let mut rig = Rig::new();
    let mut v = 0.5;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.add(Slider::new(&mut v, 0.0..=1.0).width(300.0));
        })
    };
    rig.idle(2, &mut ui);
    rig.drag(vec2(200.0, 66.0), vec2(780.0, 66.0), &mut ui);
    rig.idle(40, &mut ui);
    let _ = &ui;
    assert_eq!(v, 1.0);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.add(Slider::new(&mut v, 0.0..=1.0).width(300.0));
        })
    };
    rig.drag(vec2(331.0, 66.0), vec2(0.0, 66.0), &mut ui);
    assert_eq!(v, 0.0);
}

#[test]
fn stepped_slider_snaps() {
    let mut rig = Rig::new();
    let mut v = 0.0;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.add(Slider::new(&mut v, 0.0..=10.0).step(2.5).width(300.0));
        })
    };
    rig.idle(2, &mut ui);
    rig.drag(vec2(68.0, 66.0), vec2(210.0, 66.0), &mut ui);
    assert_eq!(v, 5.0);
}

#[test]
fn toggle_by_tap_and_by_drag() {
    let mut rig = Rig::new();
    let mut on = false;
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.horizontal(|ui| ui.add(Toggle::new(&mut on)));
            })
        };
        rig.idle(3, &mut ui);
        rig.click(vec2(65.0, 65.0), &mut ui);
        rig.idle(60, &mut ui);
    }
    assert!(on);
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.horizontal(|ui| ui.add(Toggle::new(&mut on)));
            })
        };
        rig.drag(vec2(92.0, 65.0), vec2(40.0, 65.0), &mut ui);
    }
    assert!(!on);
}

#[test]
fn segmented_tap_drag_and_keys() {
    let mut rig = Rig::new();
    let mut sel = 0;
    let mut step = |rig: &mut Rig, act: &mut dyn FnMut(&mut Rig, Draw)| {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.add(Segmented::new(&mut sel, &["A", "B", "C"]).width(300.0));
            })
        };
        act(rig, &mut ui);
        rig.idle(60, &mut ui);
        sel
    };
    step(&mut rig, &mut |r, ui| r.idle(3, ui));
    assert_eq!(step(&mut rig, &mut |r, ui| r.click(vec2(300.0, 66.0), ui)), 2);
    assert_eq!(step(&mut rig, &mut |r, ui| r.drag(vec2(300.0, 66.0), vec2(200.0, 66.0), ui)), 1);
    assert_eq!(
        step(&mut rig, &mut |r, ui| {
            r.frame(&[Event::Key(Key::Tab)], ui);
            r.frame(&[Event::Key(Key::Left)], ui);
        }),
        0
    );
}

#[test]
fn tab_bar_follows_a_drag() {
    let mut rig = Rig::new();
    let mut sel = 0;
    let mut ui = |ctx: &mut Context| {
        TabBar::new(
            &mut sel,
            &[(Icon::Home, "A"), (Icon::Star, "B"), (Icon::Heart, "C"), (Icon::Search, "D")],
        )
        .show_at(ctx, Id::new("t"), vec2(400.0, 500.0));
    };
    rig.idle(3, &mut ui);
    rig.drag(vec2(285.0, 500.0), vec2(285.0 + 77.0 * 2.0, 500.0), &mut ui);
    assert_eq!(sel, 2);
}

#[test]
fn typing_selecting_and_replacing() {
    let mut rig = Rig::new();
    let mut s = String::new();
    let mut copied = Vec::new();
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.add(TextEdit::new(&mut s).width(300.0));
            })
        };
        rig.idle(2, &mut ui);
        rig.click(vec2(120.0, 66.0), &mut ui);
        rig.frame(&[Event::Text("Hello glass".into())], &mut ui);
        let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
        rig.frame(&[Event::Modifiers(ctrl), Event::Key(Key::Char('a')), Event::Key(Key::Char('c'))], &mut ui);
        copied.append(&mut rig.ctx.host_commands);
        rig.frame(&[Event::Modifiers(Modifiers::default()), Event::Text("X".into())], &mut ui);
        rig.frame(&[Event::Text("YZ".into())], &mut ui);
        rig.frame(&[Event::Key(Key::Left), Event::Key(Key::Backspace)], &mut ui);
    }
    assert_eq!(s, "XZ");
    assert!(format!("{copied:?}").contains("Hello glass"));
}

#[test]
fn menu_opens_picks_and_closes() {
    let mut rig = Rig::new();
    let mut sel = 0;
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ComboBox::new(&mut sel, &["One", "Two", "Three"]).width(160.0).show(ui);
            })
        };
        rig.idle(2, &mut ui);
        rig.click(vec2(100.0, 66.0), &mut ui);
        rig.idle(60, &mut ui);
        // Second row of the open menu.
        rig.click(vec2(100.0, 50.0 + 8.0 + 38.0 + 18.0), &mut ui);
        rig.idle(60, &mut ui);
        // Closed again: this click must not pick anything.
        rig.click(vec2(100.0, 50.0 + 8.0 + 76.0 + 18.0), &mut ui);
        rig.idle(30, &mut ui);
    }
    assert_eq!(sel, 1);
}

#[test]
fn menu_closes_on_outside_press_and_escape() {
    let mut rig = Rig::new();
    let mut open = false;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let r = MenuButton::new("Menu").show(ui, |ui| {
                ui.add(MenuItem::new("Item"));
            });
            open = ui.ctx.popup_open(r.id);
        })
    };
    rig.idle(2, &mut ui);
    rig.click(vec2(70.0, 66.0), &mut ui);
    rig.idle(40, &mut ui);
    rig.click(vec2(600.0, 500.0), &mut ui);
    rig.idle(40, &mut ui);
    rig.click(vec2(70.0, 66.0), &mut ui);
    rig.idle(40, &mut ui);
    rig.frame(&[Event::Key(Key::Escape)], &mut ui);
    rig.idle(2, &mut ui);
    assert!(!open);
}

#[test]
fn submenu_opens_picks_and_goes_back() {
    #[derive(Clone, Copy, Default)]
    struct Seen {
        menu: bool,
        row: Rect,
        behind: Rect,
        item: Rect,
        picks: u32,
        wrong: u32,
    }
    let seen = Cell::new(Seen::default());
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let mut s = seen.get();
            s.item = Rect::default();
            let r = MenuButton::new("Menu").show(ui, |ui| {
                for name in ["One", "Two", "Three"] {
                    let r = ui.add(MenuItem::new(name));
                    s.wrong += r.clicked() as u32;
                    s.behind = r.rect;
                }
                let row = MenuItem::new("More").submenu(ui, |ui| {
                    let r = ui.add(MenuItem::new("Inner"));
                    s.picks += r.clicked() as u32;
                    s.item = r.rect;
                });
                s.row = row.rect;
            });
            s.menu = ui.ctx.popup_open(r.id);
            seen.set(s);
        })
    };
    let inside = |s: Seen| s.item != Rect::default();
    rig.idle(2, &mut ui);
    rig.click(vec2(70.0, 66.0), &mut ui);
    rig.idle(60, &mut ui);
    assert!(!inside(seen.get()), "closed at first");

    // A press on the menu behind the submenu goes back, and picks nothing.
    rig.click(seen.get().row.center(), &mut ui);
    rig.idle(60, &mut ui);
    assert!(inside(seen.get()));
    rig.click(vec2(seen.get().behind.center().x, 60.0), &mut ui);
    rig.idle(60, &mut ui);
    let s = seen.get();
    assert!(s.menu && !inside(s) && s.wrong == 0);

    // So does its header, and Escape closes one menu at a time.
    for key in [false, true] {
        rig.click(seen.get().row.center(), &mut ui);
        rig.idle(60, &mut ui);
        let s = seen.get();
        assert!(inside(s));
        if key {
            rig.frame(&[Event::Key(Key::Escape)], &mut ui);
        } else {
            rig.click(vec2(s.item.center().x, s.item.min.y - 24.0), &mut ui);
        }
        rig.idle(60, &mut ui);
        let s = seen.get();
        assert!(s.menu && !inside(s), "key {key}");
    }

    // The keyboard goes in with Right and picks the first row.
    for key in [Key::End, Key::Right] {
        rig.frame(&[Event::Key(key)], &mut ui);
        rig.idle(60, &mut ui);
    }
    assert!(inside(seen.get()));
    for key in [Key::End, Key::Enter] {
        rig.frame(&[Event::Key(key)], &mut ui);
        rig.idle(2, &mut ui);
    }
    assert_eq!(seen.get().picks, 1, "picked by key");
    rig.click(seen.get().item.center(), &mut ui);
    let s = seen.get();
    assert_eq!((s.picks, s.wrong), (2, 0), "picked by click");

    // A press outside of both closes everything.
    rig.click(vec2(600.0, 500.0), &mut ui);
    rig.idle(90, &mut ui);
    assert!(!seen.get().menu);
}

#[test]
fn context_menu_asked_for_elsewhere_closes_and_opens_there() {
    let mut rig = Rig::new();
    // Left edges of the first item of every menu drawn in the last frame.
    let items = std::cell::RefCell::new(Vec::<f32>::new());
    let mut ui = |ctx: &mut Context| {
        items.borrow_mut().clear();
        page(ctx, |ui| {
            let card = ui.allocate(vec2(560.0, 460.0));
            let r = ui.interact(ui.make_id("card"), card, Sense::Click);
            context_menu(ui.ctx, &r, 200.0, |ui| {
                items.borrow_mut().push(ui.add(MenuItem::new("Open")).rect.min.x);
                ui.add(MenuItem::new("Rename"));
            });
        })
    };
    let right_click = |p: Vec2| [Event::PointerMoved(p), Event::SecondaryDown];
    rig.idle(2, &mut ui);
    rig.frame(&right_click(vec2(100.0, 100.0)), &mut ui);
    rig.idle(60, &mut ui);
    assert_eq!(*items.borrow(), [108.0]);
    // A second right click away from the menu: the first menu stays where
    // it is while it leaves, and a new one grows at the new place.
    rig.frame(&right_click(vec2(300.0, 400.0)), &mut ui);
    let mut both = false;
    for _ in 0..4 {
        rig.idle(1, &mut ui);
        let items = items.borrow();
        both |=
            items.iter().any(|x| (x - 108.0).abs() < 12.0) && items.iter().any(|x| (x - 308.0).abs() < 20.0);
    }
    assert!(both, "the old menu jumped instead of closing where it was");
    rig.idle(60, &mut ui);
    assert_eq!(*items.borrow(), [308.0]);
    // A right click outside the card closes it.
    rig.frame(&right_click(vec2(700.0, 580.0)), &mut ui);
    rig.idle(60, &mut ui);
    assert!(items.borrow().is_empty(), "{:?}", items.borrow());
}

#[test]
fn scroll_moves_content_and_returns_from_the_end() {
    let mut rig = Rig::new();
    let mut y = 0.0;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ScrollArea::new().height(200.0).show(ui, |ui| {
                for i in 0..30 {
                    let r = ui.label(&format!("Row {i}"));
                    if i == 0 {
                        y = r.rect.min.y;
                    }
                }
            });
        })
    };
    rig.idle(3, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(100.0, 120.0))], &mut ui);
    rig.frame(&[Event::Scroll(vec2(0.0, -100.0))], &mut ui);
    rig.idle(60, &mut ui);
    let _ = &ui;
    assert!((y - (50.0 - 100.0)).abs() < 1.0, "{y}");
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ScrollArea::new().height(200.0).show(ui, |ui| {
                for i in 0..30 {
                    let r = ui.label(&format!("Row {i}"));
                    if i == 0 {
                        y = r.rect.min.y;
                    }
                }
            });
        })
    };
    for _ in 0..10 {
        rig.frame(&[Event::Scroll(vec2(0.0, 500.0))], &mut ui);
    }
    rig.idle(120, &mut ui);
    assert!((y - 50.0).abs() < 0.6, "{y}");
}

#[test]
fn content_behind_a_modal_is_out_of_reach() {
    let mut rig = Rig::new();
    let (mut n, mut open) = (0, true);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| n += ui.button("Behind").clicked() as u32);
        alert(ctx, Id::new("a"), &mut open, "Title", "Message", &["Cancel", "OK"]);
    };
    rig.idle(40, &mut ui);
    rig.click(vec2(60.0, 60.0), &mut ui);
    assert_eq!(n, 0);
}

#[test]
fn the_keyboard_stays_in_a_modal_and_returns_to_what_opened_it() {
    let mut rig = Rig::new();
    let (opened, behind) = (Cell::new(0), Cell::new(0));
    let open = Cell::new(false);
    let mut picked = Vec::new();
    let mut ui = |ctx: &mut Context| {
        let mut now = open.get();
        page(ctx, |ui| {
            if ui.button("Open").clicked() {
                opened.set(opened.get() + 1);
                now = true;
            }
            behind.set(behind.get() + ui.button("Behind").clicked() as u32);
        });
        picked.extend(alert(ctx, Id::new("a"), &mut now, "Title", "Message", &["Cancel", "OK"]));
        open.set(now);
    };
    let key = |k: Key| [Event::Key(k)];
    rig.idle(2, &mut ui);
    rig.frame(&key(Key::Tab), &mut ui);
    rig.frame(&key(Key::Enter), &mut ui);
    rig.idle(40, &mut ui);
    assert_eq!(opened.get(), 1);
    // The button that opened the alert is below it now.
    rig.frame(&key(Key::Space), &mut ui);
    assert_eq!((opened.get(), open.get()), (1, true));
    // Tab only meets the two buttons of the alert.
    for _ in 0..5 {
        rig.frame(&key(Key::Tab), &mut ui);
    }
    rig.frame(&key(Key::Enter), &mut ui);
    assert!(!open.get());
    rig.idle(40, &mut ui);
    // Back on the button that opened it.
    rig.frame(&key(Key::Enter), &mut ui);
    assert_eq!((opened.get(), behind.get(), open.get()), (2, 0, true));
    assert_eq!(picked.len(), 1);
}

#[test]
fn everything_comes_to_rest() {
    let mut rig = Rig::new();
    let (mut v, mut on, mut sel, mut tab) = (0.5, false, 0, 0);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.button("Press");
            ui.slider(&mut v, 0.0..=1.0);
            ui.toggle(&mut on, "Toggle");
            ui.segmented(&mut sel, &["A", "B"]);
            ui.progress(0.4);
        });
        TabBar::new(&mut tab, &[(Icon::Home, "A"), (Icon::Star, "B")]).show_at(
            ctx,
            Id::new("t"),
            vec2(400.0, 560.0),
        );
    };
    rig.idle(2, &mut ui);
    rig.drag(vec2(120.0, 110.0), vec2(300.0, 110.0), &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(790.0, 10.0))], &mut ui);
    rig.idle(240, &mut ui);
    assert!(!rig.ctx.wants_repaint(), "an idle window must not keep drawing");
}

#[test]
fn window_folds_moves_and_closes() {
    let mut rig = Rig::new();
    let mut open = true;
    let mut ui = |ctx: &mut Context| {
        Window::new("W").pos(vec2(100.0, 100.0)).width(240.0).open(&mut open).show(ctx, |ui| {
            ui.label("Body");
        });
    };
    rig.idle(60, &mut ui);
    rig.drag(vec2(220.0, 120.0), vec2(320.0, 220.0), &mut ui);
    rig.idle(60, &mut ui);
    // The close button moved along: 24 points in from the left edge.
    rig.click(vec2(224.0, 223.0), &mut ui);
    assert!(!open);
}

#[test]
fn screen_reader_sees_and_operates_widgets() {
    use rust_glass::accessibility::{Action, Role};
    let mut rig = Rig::new();
    rig.ctx.set_accessibility(true);
    let (mut n, mut v, mut on, mut text) = (0, 0.5, false, String::new());
    let ids = std::cell::RefCell::new(Vec::new());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let b = ui.button("Save");
            n += b.clicked() as u32;
            let s = ui.add(Slider::new(&mut v, 0.0..=1.0).step(0.1));
            ui.ctx.access_label(s.id, "Volume");
            let t = ui.toggle(&mut on, "Wi-Fi");
            let f = ui.text_edit(&mut text, "Name");
            *ids.borrow_mut() = vec![b.id, s.id, t.id, f.id];
        })
    };
    rig.idle(2, &mut ui);
    let nodes = rig.ctx.access_nodes().to_vec();
    let find = |role: Role| nodes.iter().find(|n| n.role == role).unwrap().clone();
    assert_eq!(find(Role::Button).label, "Save");
    assert_eq!(find(Role::Slider).label, "Volume");
    assert_eq!(find(Role::Switch).toggled, Some(false));
    assert!(find(Role::TextInput).focusable);
    let ids = ids.borrow().clone();
    let (b, s, t, f) = (ids[0], ids[1], ids[2], ids[3]);
    rig.frame(&[Event::Access(b, Action::Click)], &mut ui);
    rig.frame(&[Event::Access(s, Action::Increment)], &mut ui);
    rig.frame(&[Event::Access(t, Action::Click)], &mut ui);
    rig.frame(&[Event::Access(f, Action::SetValue("Ada".into()))], &mut ui);
    rig.idle(2, &mut ui);
    let tree = rig.ctx.access_update("Test");
    let _ = &ui;
    assert_eq!(n, 1);
    assert!((v - 0.6).abs() < 1e-5, "{v}");
    assert!(on);
    assert_eq!(text, "Ada");
    assert!(tree.nodes.len() >= 5);
}

#[test]
fn no_tree_is_built_without_a_screen_reader() {
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.button("Save");
        })
    };
    rig.idle(2, &mut ui);
    assert!(rig.ctx.access_nodes().is_empty());
}

fn cards(ui: &mut Ui, n: usize, first: &Cell<f32>) {
    for i in 0..n {
        let r = ui.button(&format!("Card {i}"));
        if i == 0 {
            first.set(r.rect.min.x);
        }
    }
}

#[test]
fn horizontal_scroll_takes_sideways_input_and_leaves_vertical_to_the_page() {
    let mut rig = Rig::new();
    let (xc, yc) = (Cell::new(0.0), Cell::new(0.0));
    let (x, y) = (|| xc.get(), || yc.get());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ScrollArea::new().id("page").height(300.0).show(ui, |ui| {
                yc.set(ui.label("Top").rect.min.y);
                ScrollArea::horizontal().id("row").height(60.0).show(ui, |ui| cards(ui, 40, &xc));
                for i in 0..30 {
                    ui.label(&format!("Row {i}"));
                }
            });
        })
    };
    rig.idle(3, &mut ui);
    let (x0, y0) = (x(), y());
    // Over the row: a sideways swipe moves it, a vertical wheel moves the page.
    rig.frame(&[Event::PointerMoved(vec2(200.0, 100.0))], &mut ui);
    rig.frame(&[Event::Scroll(vec2(-150.0, 0.0))], &mut ui);
    rig.idle(60, &mut ui);
    assert!((x() - (x0 - 150.0)).abs() < 1.0, "{x0} {}", x());
    assert!((y() - y0).abs() < 0.5);
    // Shift turns the wheel sideways.
    let shift = Modifiers { shift: true, ..Default::default() };
    rig.frame(&[Event::Modifiers(shift), Event::Scroll(vec2(0.0, -100.0))], &mut ui);
    rig.frame(&[Event::Modifiers(Modifiers::default())], &mut ui);
    rig.idle(60, &mut ui);
    assert!((x() - (x0 - 250.0)).abs() < 1.0, "{x0} {}", x());
    rig.frame(&[Event::Scroll(vec2(0.0, -80.0))], &mut ui);
    rig.idle(60, &mut ui);
    let _ = &ui;
    assert!((y() - (y0 - 80.0)).abs() < 1.0, "{y0} {}", y());
    assert!((x() - (x0 - 250.0)).abs() < 1.0);
}

#[test]
fn long_lists_lay_out_only_visible_rows() {
    let mut rig = Rig::new();
    let cell = std::cell::RefCell::new(0..0);
    let drawn = || cell.borrow().clone();
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ScrollArea::new().height(300.0).show_rows(ui, 24.0, 100_000, |ui, rows| {
                *cell.borrow_mut() = rows.clone();
                for i in rows {
                    ui.label(&format!("Row {i}"));
                }
            });
        })
    };
    rig.idle(3, &mut ui);
    assert_eq!(drawn().start, 0);
    assert!(drawn().len() < 20, "{:?}", drawn());
    rig.frame(&[Event::PointerMoved(vec2(200.0, 200.0))], &mut ui);
    for _ in 0..50 {
        rig.frame(&[Event::Scroll(vec2(0.0, -2000.0))], &mut ui);
    }
    rig.idle(90, &mut ui);
    let _ = &ui;
    let stride = 24.0 + Theme::default().spacing;
    assert!(drawn().start as f32 >= 90_000.0 / stride, "{:?}", drawn());
    assert!(drawn().len() < 20);
}

#[test]
fn drag_and_drop_moves_a_payload() {
    let mut rig = Rig::new();
    let mut left = vec!["a".to_string(), "b".to_string()];
    let mut right: Vec<String> = Vec::new();
    let second = Cell::new(Vec2::ZERO);
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(200.0, |ui| {
                        for (i, s) in left.iter().enumerate() {
                            let r = ui.drag_source(("item", s.as_str()), i, |ui| {
                                ui.button(s);
                            });
                            if i == 1 {
                                second.set(r.rect.center());
                            }
                        }
                    });
                    let (_, got) = ui.drop_zone::<usize, _>("right", vec2(200.0, 200.0), |ui| {
                        for s in &right {
                            ui.label(s);
                        }
                    });
                    if let Some(i) = got {
                        right.push(left.remove(i));
                    }
                });
            })
        };
        rig.idle(3, &mut ui);
        // Second item of the left column onto the right zone.
        rig.drag(second.get(), vec2(400.0, 120.0), &mut ui);
        rig.idle(30, &mut ui);
    }
    assert_eq!(left, ["a"]);
    assert_eq!(right, ["b"]);
}

#[test]
fn reorder_moves_an_item_down() {
    let mut rig = Rig::new();
    let mut items = vec![1, 2, 3, 4];
    let rects = std::cell::RefCell::new(Vec::new());
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                rects.borrow_mut().clear();
                ui.reorder("list", &mut items, |ui, i| {
                    let r = ui.button(&format!("Item {i}")).rect;
                    rects.borrow_mut().push(r);
                });
            })
        };
        rig.idle(3, &mut ui);
        let (a, b) = (rects.borrow()[0].center(), rects.borrow()[2].max);
        rig.drag(a, vec2(a.x, b.y - 4.0), &mut ui);
        rig.idle(10, &mut ui);
    }
    assert_eq!(items, [2, 3, 1, 4]);
}

#[test]
fn reorder_makes_room_for_the_dragged_item() {
    let mut rig = Rig::new();
    let mut items = vec![1, 2, 3, 4];
    let tops = std::cell::RefCell::new(std::collections::HashMap::new());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.reorder("list", &mut items, |ui, i| {
                let r = ui.button(&format!("Item {i}")).rect;
                tops.borrow_mut().insert(*i, r.min.y);
            });
        })
    };
    rig.idle(3, &mut ui);
    let rest = tops.borrow().clone();
    let start = vec2(100.0, rest[&1] + 10.0);
    let end = vec2(100.0, rest[&3] + 30.0);
    rig.frame(&[Event::PointerMoved(start)], &mut ui);
    rig.frame(&[Event::PointerDown], &mut ui);
    for i in 1..=20 {
        rig.frame(&[Event::PointerMoved(start.lerp(end, i as f32 / 20.0))], &mut ui);
    }
    rig.idle(40, &mut ui);
    let held = tops.borrow().clone();
    // Items 2 and 3 move up into the place of item 1. Item 4 stays below
    // the gap that opened for item 1.
    assert!((held[&2] - rest[&1]).abs() < 1.0, "{held:?} {rest:?}");
    assert!((held[&3] - rest[&2]).abs() < 1.0, "{held:?} {rest:?}");
    assert!((held[&4] - rest[&4]).abs() < 1.0, "{held:?} {rest:?}");
}

/// Twenty buttons in a scroll area 200 points high. Returns the rectangle
/// of every button in the last frame.
fn scrolled_buttons(rig: &mut Rig, events: &[Event]) -> Vec<Rect> {
    let rects = std::cell::RefCell::new(Vec::new());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            rects.borrow_mut().clear();
            ScrollArea::new().height(200.0).show(ui, |ui| {
                for i in 0..20 {
                    let r = ui.button(&format!("Button {i}")).rect;
                    rects.borrow_mut().push(r);
                }
            });
        })
    };
    rig.frame(events, &mut ui);
    rig.idle(60, &mut ui);
    rects.into_inner()
}

#[test]
fn tab_scrolls_the_focused_widget_into_view() {
    let mut rig = Rig::new();
    let view = rect(50.0, 50.0, 600.0, 200.0);
    let rest = scrolled_buttons(&mut rig, &[]);
    assert!(rest[14].min.y > view.max.y, "button 14 starts out of view");
    let mut rects = rest;
    for _ in 0..15 {
        rects = scrolled_buttons(&mut rig, &[Event::Key(Key::Tab)]);
    }
    assert!(rects[14].min.y >= view.min.y && rects[14].max.y <= view.max.y, "{:?}", rects[14]);
}

#[test]
fn screen_reader_focus_scrolls_into_view() {
    let mut rig = Rig::new();
    let view = rect(50.0, 50.0, 600.0, 200.0);
    rig.ctx.set_accessibility(true);
    scrolled_buttons(&mut rig, &[]);
    let target =
        rig.ctx.access_nodes().iter().find(|n| n.label == "Button 17").map(|n| n.id).expect("button 17");
    let rects =
        scrolled_buttons(&mut rig, &[Event::Access(target, rust_glass::accessibility::Action::Focus)]);
    assert!(rects[17].min.y >= view.min.y && rects[17].max.y <= view.max.y, "{:?}", rects[17]);
}

#[test]
fn undo_and_redo_in_a_text_field() {
    let mut rig = Rig::new();
    let mut s = String::new();
    let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
    let ctrl_shift = Modifiers { shift: true, ..ctrl };
    let none = Modifiers::default();
    let mut states = Vec::new();
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.add(TextEdit::new(&mut s).width(300.0));
            })
        };
        rig.idle(2, &mut ui);
        rig.click(vec2(120.0, 66.0), &mut ui);
        for c in ["o", "n", "e", " ", "t", "w", "o", "o"] {
            rig.frame(&[Event::Text(c.into())], &mut ui);
        }
        rig.frame(&[Event::Key(Key::Backspace)], &mut ui);
        let z = Key::Char('z');
        for m in [ctrl, ctrl, ctrl, ctrl, ctrl_shift, ctrl_shift] {
            rig.frame(&[Event::Modifiers(m), Event::Key(z), Event::Modifiers(none)], &mut ui);
            rig.ctx.set_accessibility(true);
            rig.frame(&[], &mut ui);
            states.push(rig.ctx.access_nodes().iter().find_map(|n| n.value.clone()).unwrap_or_default());
            rig.ctx.set_accessibility(false);
        }
    }
    // The backspace is a step of its own, typing undoes a word at a time.
    assert_eq!(states, ["one twoo", "one ", "", "", "one ", "one twoo"]);
}

#[test]
fn input_method_composes_before_it_commits() {
    let mut rig = Rig::new();
    let mut s = String::from("ab");
    let mut changed = 0;
    {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                changed += ui.add(TextEdit::new(&mut s).width(300.0)).changed() as u32;
            })
        };
        rig.idle(2, &mut ui);
        rig.click(vec2(300.0, 66.0), &mut ui);
        rig.frame(&[Event::Preedit("にほ".into(), Some((6, 6)))], &mut ui);
        // Keys belong to the input method while it composes.
        rig.frame(&[Event::Key(Key::Backspace)], &mut ui);
        assert!(rig.ctx.ime_area.is_some(), "the caret is reported to the input method");
        rig.frame(&[Event::Preedit(String::new(), None), Event::Text("日本".into())], &mut ui);
    }
    assert_eq!(s, "ab日本");
    assert_eq!(changed, 1);
}

#[test]
fn sidebar_selects_on_press_and_the_page_follows_in_the_same_frame() {
    let mut rig = Rig::new();
    let selected = Cell::new(0usize);
    // The page is drawn before the sidebar, as in most apps.
    let shown = Cell::new(usize::MAX);
    let mut ui = |ctx: &mut Context| {
        region(ctx, "page", rect(300.0, 0.0, 800.0, 600.0), |ui| {
            shown.set(selected.get());
            ui.label(&format!("Page {}", selected.get()));
        });
        region(ctx, "sidebar", rect(0.0, 0.0, 280.0, 600.0), |ui| {
            let mut s = selected.get();
            nav_list(ui, &mut s, &[(Icon::Home, "Home"), (Icon::Star, "Starred")]);
            selected.set(s);
        });
    };
    rig.idle(2, &mut ui);
    // The second row, while the button is still down.
    rig.frame(&[Event::PointerMoved(vec2(100.0, 60.0))], &mut ui);
    rig.frame(&[Event::PointerDown], &mut ui);
    assert_eq!(selected.get(), 1, "a sidebar row is selected on press");
    assert_eq!(shown.get(), 1, "the page drawn before the sidebar already shows it");
}

#[test]
fn hidden_content_keeps_state_but_draws_and_takes_nothing() {
    let mut rig = Rig::new();
    let clicked = Cell::new(false);
    let mut ui = |ctx: &mut Context| {
        ctx.hidden(|ctx| {
            region(ctx, "page", rect(0.0, 0.0, 400.0, 300.0), |ui| {
                ctx_focusable_button(ui, &clicked);
                ScrollArea::new().height(100.0).show(ui, |ui| {
                    for i in 0..20 {
                        ui.label(&format!("Row {i}"));
                    }
                });
            });
        });
    };
    rig.idle(2, &mut ui);
    rig.click(vec2(40.0, 15.0), &mut ui);
    rig.frame(&[Event::Key(Key::Tab), Event::Key(Key::Enter)], &mut ui);
    assert!(!clicked.get(), "hidden widgets do not react");
    assert!(!rig.ctx.wants_repaint(), "hidden content asks for no frames");
    // The text was shaped, so the page is warm when it is shown.
    assert!(rig.ctx.text.cached_layouts() > 10);
}

fn ctx_focusable_button(ui: &mut Ui, clicked: &Cell<bool>) {
    if ui.button("Press").clicked() {
        clicked.set(true);
    }
}

#[test]
fn a_focused_field_sleeps_between_blinks() {
    let mut rig = Rig::new();
    let mut text = String::from("Hello");
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.add(TextEdit::new(&mut text));
        });
    };
    rig.idle(2, &mut ui);
    rig.click(vec2(80.0, 62.0), &mut ui);
    rig.idle(60, &mut ui);
    assert!(!rig.ctx.wants_repaint(), "a blinking caret does not draw every frame");
    let at = rig.ctx.repaint_deadline().expect("the next blink is scheduled");
    assert!(at > rig.ctx.time && at - rig.ctx.time <= 0.56, "{at} {}", rig.ctx.time);
}

#[test]
fn state_outlives_many_frames_of_a_busy_window() {
    let mut rig = Rig::new();
    let id = Id::new("remembered");
    rig.frame(&[], &mut |ctx: &mut Context| ctx.set(id, 42u32));
    // Two thousand frames in about 33 seconds: more than the frame limit,
    // less than the time limit.
    for _ in 0..2000 {
        rig.frame(&[], &mut |_: &mut Context| {});
    }
    let kept = Cell::new(None);
    rig.frame(&[], &mut |ctx: &mut Context| kept.set(ctx.try_get::<u32>(id)));
    assert_eq!(kept.get(), Some(42));
}

#[test]
fn bars_follow_the_measured_layout() {
    // iOS 27 Mail at 3x: 44 point bar buttons 16 from the edges and 11
    // apart, and a toolbar 48 tall, 28 from the sides and bottom, whose
    // search field takes the room the round buttons leave.
    let screen = Rect::from_min_size(Vec2::ZERO, vec2(393.0, 600.0));
    let mut rig = Rig::new();
    let (mut bar, mut tools) = (None, None);
    let trailing = [BarItem::Text("Select"), BarItem::Icon(Icon::Ellipsis)];
    let items = [BarItem::Icon(Icon::Filter), BarItem::Search("Search"), BarItem::Icon(Icon::Compose)];
    let mut clicked = None;
    rig.frame(&[], &mut |ctx| {
        bar = Some(NavigationBar::new("bar").back(true).trailing(&trailing).show(ctx, screen));
        tools = Some(Toolbar::new("tools", &items).show(ctx, screen));
    });
    let (bar, tools) = (bar.unwrap(), tools.unwrap());
    let more = bar.item(1).unwrap();
    assert_eq!(more.size(), vec2(44.0, 44.0));
    assert_eq!(more.max.x, 393.0 - 16.0);
    assert_eq!(bar.item(0).unwrap().max.x, more.min.x - 11.0);
    assert_eq!(bar.edge, 16.0 + 44.0 + 10.0);
    let (filter, search, compose) = (tools.item(0).unwrap(), tools.item(1).unwrap(), tools.item(2).unwrap());
    assert_eq!(filter.min, vec2(28.0, 600.0 - 28.0 - 48.0));
    assert_eq!(compose.max.x, 393.0 - 28.0);
    assert_eq!(search.min.x, filter.max.x + 11.0);
    assert_eq!(search.max.x, compose.min.x - 11.0);
    rig.click(search.center(), &mut |ctx| {
        clicked = Toolbar::new("tools", &items).show(ctx, screen).clicked.or(clicked);
    });
    assert_eq!(clicked, Some(1));
}

#[test]
fn toolbar_search_opens_edits_and_closes() {
    let screen = Rect::from_min_size(Vec2::ZERO, vec2(393.0, 600.0));
    let items = [BarItem::Icon(Icon::Filter), BarItem::Search("Search"), BarItem::Icon(Icon::Compose)];
    let mut rig = Rig::new();
    let query = std::cell::RefCell::new(String::new());
    let last = Cell::new(None::<BarResponse>);
    let mut draw = |ctx: &mut Context| {
        last.set(Some(Toolbar::new("tools", &items).search(&mut query.borrow_mut()).show(ctx, screen)));
    };
    rig.idle(2, &mut draw);
    let search = last.get().unwrap().item(1).unwrap();
    rig.click(search.center(), &mut draw);
    rig.idle(40, &mut draw);
    assert!(last.get().unwrap().searching);
    rig.frame(&[Event::Text("rail".into())], &mut draw);
    assert_eq!(*query.borrow(), "rail");
    // The close button sits at the end of the row, where compose was.
    let close = vec2(393.0 - 28.0 - 24.0, 600.0 - 28.0 - 24.0);
    rig.click(close, &mut draw);
    rig.idle(40, &mut draw);
    assert!(!last.get().unwrap().searching);
    assert!(query.borrow().is_empty());
}

/// Counts clicks and secondary clicks on a 120 by 40 point area at (50, 50).
fn press_area(rig: &mut Rig, events: &[Event], hold: usize) -> (u32, u32) {
    let (mut clicks, mut secondary) = (0, 0);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let r = ui.allocate_response(vec2(120.0, 40.0), Sense::Click);
            clicks += r.clicked() as u32;
            secondary += r.secondary_clicked as u32;
        })
    };
    rig.idle(2, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(100.0, 70.0))], &mut ui);
    rig.frame(events, &mut ui);
    rig.idle(hold, &mut ui);
    rig.frame(&[Event::PointerUp], &mut ui);
    rig.idle(2, &mut ui);
    (clicks, secondary)
}

#[test]
fn a_long_touch_opens_the_context_menu_instead_of_clicking() {
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Desktop;
    // 0.5 seconds at 60 frames a second.
    assert_eq!(press_area(&mut rig, &[Event::TouchDown], 40), (0, 1));
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Desktop;
    assert_eq!(press_area(&mut rig, &[Event::TouchDown], 5), (1, 0));
}

#[test]
fn a_long_mouse_press_opens_the_context_menu_only_with_the_touch_idiom() {
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Desktop;
    assert_eq!(press_area(&mut rig, &[Event::PointerDown], 40), (1, 0));
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Touch;
    assert_eq!(press_area(&mut rig, &[Event::PointerDown], 40), (0, 1));
}

#[test]
fn a_held_long_press_asks_for_a_frame_when_it_is_due() {
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.allocate_response(vec2(120.0, 40.0), Sense::Click);
        })
    };
    rig.idle(2, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(100.0, 70.0))], &mut ui);
    rig.frame(&[Event::TouchDown], &mut ui);
    let due = rig.ctx.repaint_deadline().expect("a frame for the long press");
    assert!((due - (rig.t + Theme::DEFAULT_LONG_PRESS as f64)).abs() < 1e-6);
}

#[test]
fn touch_idiom_grows_small_targets() {
    let n = Cell::new(0);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.space(30.0);
            n.set(n.get() + ui.allocate_response(vec2(16.0, 16.0), Sense::Click).clicked() as u32);
        })
    };
    // The 16 point area starts at (50, 80); 64 points is 6 points below it.
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Desktop;
    rig.idle(2, &mut ui);
    rig.click(vec2(58.0, 102.0), &mut ui);
    assert_eq!(n.get(), 0);
    let mut rig = Rig::new();
    rig.ctx.theme.idiom = Idiom::Touch;
    rig.idle(2, &mut ui);
    rig.click(vec2(58.0, 102.0), &mut ui);
    assert_eq!(n.get(), 1);
}

#[test]
fn set_platform_follows_its_button_order() {
    let mut theme = Theme::default();
    theme.set_platform(Platform::Windows);
    assert_eq!(theme.button_order, ButtonOrder::PrimaryFirst);
    theme.set_platform(Platform::Linux);
    assert_eq!(theme.button_order, ButtonOrder::PrimaryLast);
}

#[test]
fn a_spacer_pushes_the_rest_of_a_row_to_its_end() {
    let mut rig = Rig::new();
    let (mut first, mut last) = (Rect::default(), Rect::default());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.horizontal(|ui| {
                first = ui.allocate(vec2(40.0, 30.0));
                ui.spacer();
                last = ui.allocate(vec2(40.0, 30.0));
            });
        })
    };
    rig.idle(2, &mut ui);
    // The page runs from 50 to 650.
    assert!((first.min.x - 50.0).abs() < 0.5);
    assert!((last.max.x - 650.0).abs() < 0.5, "{last:?}");
    assert!(!rig.ctx.wants_relayout());
}

#[test]
fn a_row_with_a_spacer_goes_back_to_one_line() {
    let mut rig = Rig::new();
    let (mut first, mut last) = (Rect::default(), Rect::default());
    let mut show = |rig: &mut Rig, width: f32| {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                ui.horizontal(|ui| {
                    first = ui.allocate(vec2(width, 30.0));
                    ui.spacer();
                    last = ui.allocate(vec2(200.0, 30.0));
                });
            })
        };
        rig.idle(4, &mut ui);
        (first, last)
    };
    show(&mut rig, 100.0);
    // Too wide for one line of 600 points, then narrow again.
    let (first, last) = show(&mut rig, 500.0);
    assert!(last.min.y >= first.max.y, "{first:?} {last:?}");
    for width in [100.0, 300.0] {
        let (first, last) = show(&mut rig, width);
        assert_eq!(first.min.y, last.min.y, "the row stays wrapped at {width}");
        assert!((last.max.x - 650.0).abs() < 0.5, "{last:?}");
    }
    assert!(!rig.ctx.wants_relayout());
}

#[test]
fn fills_share_the_room_within_their_limits() {
    let mut rig = Rig::new();
    let (mut a, mut b) = (Rect::default(), Rect::default());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.spacing = 0.0;
            ui.horizontal(|ui| {
                ui.spacing = 0.0;
                ui.allocate(vec2(100.0, 20.0));
                a = Fill::new().max(150.0).show(ui, |ui| ui.allocate(vec2(10.0, 20.0)));
                b = Fill::new().show(ui, |ui| ui.allocate(vec2(10.0, 20.0)));
            });
        })
    };
    rig.idle(2, &mut ui);
    // 600 points, 100 taken: the first fill stops at 150, the second takes
    // the other 350.
    assert!((a.min.x - 150.0).abs() < 0.5, "{a:?}");
    assert!((b.min.x - 300.0).abs() < 0.5, "{b:?}");
}

#[test]
fn a_fill_in_a_growing_column_takes_its_minimum() {
    let mut rig = Rig::new();
    let mut after = Rect::default();
    let mut ui = |ctx: &mut Context| {
        region(ctx, "page", rect(50.0, 50.0, 600.0, 1e6), |ui| {
            ui.spacing = 0.0;
            Fill::new().min(24.0).show(ui, |_| {});
            after = ui.allocate(vec2(10.0, 10.0));
        })
    };
    rig.idle(2, &mut ui);
    assert!((after.min.y - 74.0).abs() < 0.5, "{after:?}");
}

#[test]
fn concentric_corners_follow_their_container() {
    let mut rig = Rig::new();
    let mut corners = Vec::new();
    let mut ui = |ctx: &mut Context| {
        Panel::new("p", rect(100.0, 100.0, 300.0, 200.0)).corner(Corner::Radius(28.0)).padding(14.0).show(
            ctx,
            |ui| {
                let r = ui.available();
                corners.push(ui.concentric(Rect::from_min_size(r.min, vec2(80.0, 40.0)), 0.0));
                corners.push(
                    ui.concentric(Rect::from_min_size(r.min + vec2(40.0, 40.0), vec2(80.0, 40.0)), 6.0),
                );
                // A row across the top: round where it meets the panel's
                // corners, the minimum at the bottom.
                corners.push(ui.concentric(Rect::from_min_size(r.min, vec2(r.width(), 30.0)), 4.0));
            },
        );
        page(ctx, |ui| corners.push(ui.concentric(rect(60.0, 60.0, 10.0, 10.0), 6.0)));
    };
    rig.idle(1, &mut ui);
    assert_eq!(
        corners[..4],
        [
            Corner::Each([14.0, 0.0, 0.0, 0.0]),
            Corner::Radius(6.0),
            Corner::Each([14.0, 14.0, 4.0, 4.0]),
            Corner::Radius(6.0)
        ]
    );
}

#[test]
fn equal_items_in_a_reordered_list_keep_their_own_state() {
    let mut rig = Rig::new();
    let mut items = vec!["a", "b", "a", "a"];
    let mut ids = Vec::new();
    let mut ui = |ctx: &mut Context| {
        ids.clear();
        page(ctx, |ui| {
            ui.reorder("list", &mut items, |ui, _| {
                ids.push(ui.id);
                ui.allocate(vec2(100.0, 20.0));
            });
        })
    };
    rig.idle(2, &mut ui);
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

/// Lays out `f` in a region `width` points wide at the top left.
fn narrow(ctx: &mut Context, width: f32, f: impl FnOnce(&mut Ui)) {
    region(ctx, "narrow", Rect::from_min_size(vec2(10.0, 10.0), vec2(width, 580.0)), f);
}

#[test]
fn a_row_that_runs_out_of_width_goes_on_in_a_new_line() {
    let mut rig = Rig::new();
    let rects = std::cell::RefCell::new(Vec::new());
    let mut f = |ctx: &mut Context| {
        narrow(ctx, 200.0, |ui| {
            ui.horizontal(|ui| {
                let mut r = rects.borrow_mut();
                r.clear();
                for label in ["One", "Two", "Three", "Four", "Five"] {
                    r.push(ui.add(Button::new(label)).rect);
                }
            });
        });
    };
    rig.idle(3, &mut f);
    let rects = rects.borrow();
    assert!(rects.iter().all(|r| r.min.x >= 9.5 && r.max.x <= 210.5), "{rects:?}");
    assert!(rects.last().unwrap().min.y > rects[0].max.y, "never wrapped: {rects:?}");
}

#[test]
fn a_widget_gets_at_most_the_width_of_its_layout() {
    let mut rig = Rig::new();
    let rect = Cell::new(Rect::NOTHING);
    let mut value = 0.5;
    let mut f = |ctx: &mut Context| {
        narrow(ctx, 120.0, |ui| {
            rect.set(ui.add(Slider::new(&mut value, 0.0..=1.0).width(300.0)).rect);
        });
    };
    rig.idle(2, &mut f);
    assert!(rect.get().width() <= 120.5, "{:?}", rect.get());
}

#[test]
fn settings_row_puts_controls_that_do_not_fit_under_the_title() {
    let mut rig = Rig::new();
    let (row, segments) = (Cell::new(Rect::NOTHING), Cell::new(Rect::NOTHING));
    let mut pick = 0;
    let mut f = |ctx: &mut Context, width: f32| {
        narrow(ctx, width, |ui| {
            let ((), r) = ui.scope(|ui| {
                SettingsRow::new("Conventions").show(ui, |ui| {
                    segments.set(ui.add(Segmented::new(&mut pick, &["Windows", "macOS", "Linux"])).rect);
                });
            });
            row.set(r);
        });
    };
    rig.idle(3, &mut |ctx| f(ctx, 600.0));
    assert!(row.get().height() < 45.0, "{:?}", row.get());
    rig.idle(3, &mut |ctx| f(ctx, 260.0));
    assert!(row.get().height() > 60.0, "{:?}", row.get());
    assert!(segments.get().min.y >= row.get().min.y + 39.0);
    assert!(segments.get().max.x <= 270.5);
}

#[test]
fn text_ends_in_an_ellipsis_when_it_is_too_long() {
    let mut ctx = Context::new();
    let style = TextStyle::new(15.0);
    let full = ctx.text.layout("A rather long line of text", &style);
    let short = ctx.text.layout("A rather long line of text", &style.truncate(80.0));
    assert!(full.size.x > 80.0);
    assert!(short.size.x <= 80.5 && short.size.x > 40.0, "{}", short.size.x);
}

#[test]
fn bar_items_that_do_not_fit_go_into_an_overflow_menu() {
    let mut rig = Rig::new();
    let items = [BarItem::Text("Phone"), BarItem::Text("Select"), BarItem::Icon(Icon::Ellipsis)];
    let picked = Cell::new(None);
    let more = Cell::new(Rect::NOTHING);
    let mut f = |ctx: &mut Context| {
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(200.0, 600.0));
        let bar = NavigationBar::new("bar").back(true).trailing(&items).show(ctx, screen);
        more.set(bar.item(0).unwrap());
        if bar.clicked.is_some() {
            picked.set(bar.clicked);
        }
    };
    rig.idle(2, &mut f);
    // The two text items share the overflow button.
    let r = more.get();
    assert!(r.width() < 50.0 && r.min.x > 60.0, "{r:?}");
    rig.click(r.center(), &mut f);
    rig.idle(40, &mut f);
    // Second row of the open menu.
    rig.click(vec2(r.min.x + 60.0, r.min.y + 8.0 + 38.0 + 18.0), &mut f);
    assert_eq!(picked.get(), Some(1));
}

#[test]
fn the_window_minimum_keeps_every_container_at_its_minimum() {
    let mut ctx = Context::new();
    let mut t = 0.0;
    let mut frame = |ctx: &mut Context, w: f32, h: f32| {
        t += 1.0 / 60.0;
        ctx.begin_frame(vec2(w, h), 1.0, t, &[]);
        // A sidebar of a fixed width, as tall as the window.
        Panel::new("side", rect(10.0, 10.0, 200.0, h - 20.0)).padding(10.0).show(ctx, |ui| {
            ui.min_size(vec2(150.0, 300.0));
        });
        // A page beside it that grows with the window.
        region(ctx, "page", Rect { min: vec2(220.0, 0.0), max: vec2(w, h) }, |ui| {
            ui.min_size(vec2(300.0, 100.0));
        });
        // A bar of a fixed height pinned to the bottom.
        Panel::new("bar", Rect { min: vec2(220.0, h - 70.0), max: vec2(w - 10.0, h - 10.0) })
            .padding(10.0)
            .show(ctx, |ui| ui.min_size(vec2(100.0, 40.0)));
        ctx.end_frame();
        ctx.min_window_size().unwrap()
    };
    // Before the window changed size, the guess leaves room to shrink.
    let first = frame(&mut ctx, 800.0, 600.0);
    assert_eq!(first, vec2(520.0, 592.0));
    // Once it has, every container is followed as it is: the page needs 220
    // + 300 points across, the sidebar 10 + 300 + 20 + 10 down, and the bar
    // moves with the bottom edge.
    let learned = frame(&mut ctx, 780.0, 560.0);
    assert_eq!(learned, vec2(520.0, 340.0));
}

#[test]
fn content_reports_the_smallest_size_it_takes() {
    let mut rig = Rig::new();
    let mut least = Vec2::ZERO;
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(Button::new("Share"));
                ui.add(Slider::new(&mut 0.5, 0.0..=1.0));
            });
            ui.label("A label that wraps at its longest word");
            ScrollArea::new().id("list").show(ui, |ui| {
                for i in 0..40 {
                    ui.label(&format!("Row {i}"));
                }
            });
            least = ui.minimum();
        });
    };
    rig.idle(3, &mut ui);
    // The button ends in an ellipsis, the slider shortens to 80 points, and
    // a row wraps: the widest child counts.
    assert!(least.x > 60.0 && least.x < 140.0, "{least:?}");
    // The scroll area needs room for a row, not for its forty rows.
    assert!(least.y < 200.0, "{least:?}");
}

#[test]
fn sheet_takes_the_glass_of_its_button_and_hands_it_back() {
    let mut rig = Rig::new();
    let open = Cell::new(false);
    let source = Cell::new(None::<GlassSource>);
    let items = [BarItem::Search("Search"), BarItem::Icon(Icon::Compose)];
    let mut draw = |ctx: &mut Context| {
        let screen = ctx.screen;
        let bar = Toolbar::new("tools", &items).show(ctx, screen);
        if bar.clicked == Some(1) {
            open.set(true);
        }
        source.set(bar.source(1));
        let mut shown = open.get();
        let mut sheet = Sheet::new("compose").size(400.0, 500.0);
        if let Some(s) = bar.source(1) {
            sheet = sheet.from(s);
        }
        sheet.show(ctx, &mut shown, |ui| {
            ui.label("New Message");
        });
        open.set(shown);
    };
    rig.idle(2, &mut draw);
    let button = source.get().expect("the compose button has glass").rect.center();
    let id = source.get().unwrap().id;
    assert!(!rig.ctx.glass_taken(id));
    rig.click(button, &mut draw);
    assert!(open.get(), "the click opens the sheet");
    rig.idle(4, &mut draw);
    assert!(rig.ctx.glass_taken(id), "the sheet holds the glass of the button while it is shown");
    rig.idle(60, &mut draw);
    assert!(rig.ctx.glass_taken(id));
    rig.frame(&[Event::Key(Key::Escape)], &mut draw);
    assert!(!open.get(), "Escape closes the sheet");
    rig.idle(90, &mut draw);
    assert!(!rig.ctx.glass_taken(id), "the button has its glass back once the sheet has landed");
    assert!(!rig.ctx.wants_repaint(), "nothing moves once the sheet is back");
}

#[test]
fn toolbar_spacers_spread_the_buttons() {
    let mut rig = Rig::new();
    let items = [
        BarItem::Icon(Icon::Mail),
        BarItem::Spacer,
        BarItem::Icon(Icon::Folder),
        BarItem::Spacer,
        BarItem::Icon(Icon::Trash),
    ];
    let rects = Cell::new([Rect::NOTHING; 3]);
    rig.idle(2, &mut |ctx: &mut Context| {
        let screen = ctx.screen;
        let bar = Toolbar::new("tools", &items).show(ctx, screen);
        rects.set([bar.item(0).unwrap(), bar.item(2).unwrap(), bar.item(4).unwrap()]);
    });
    let [first, middle, last] = rects.get();
    assert!((first.min.x - 28.0).abs() < 0.5, "the first button sits at the start: {first:?}");
    assert!((last.max.x - (800.0 - 28.0)).abs() < 0.5, "the last button sits at the end: {last:?}");
    assert!((middle.center().x - 400.0).abs() < 0.5, "the middle button sits in the middle: {middle:?}");
}

#[test]
fn confirmation_grows_out_of_a_toolbar_button_and_reports_the_action() {
    let mut rig = Rig::new();
    let items = [BarItem::Icon(Icon::Share), BarItem::Icon(Icon::Trash)];
    let id = Id::new("delete");
    let picked = Cell::new(None);
    let trash = Cell::new(None::<GlassSource>);
    let mut draw = |ctx: &mut Context| {
        let screen = ctx.screen;
        let bar = Toolbar::new("photo", &items).show(ctx, screen);
        if bar.clicked == Some(1) {
            ctx.set_popup(id, true);
        }
        trash.set(bar.source(1));
        if let Some(source) = bar.source(1)
            && let Some(i) =
                confirmation(ctx, id, source, "Delete this photo?", &[Action::destructive("Delete Photo")])
        {
            picked.set(Some(i));
        }
    };
    rig.idle(2, &mut draw);
    let button = trash.get().unwrap();
    rig.click(button.rect.center(), &mut draw);
    rig.idle(40, &mut draw);
    assert!(rig.ctx.glass_taken(button.id), "the panel holds the glass of the trash button");
    // The action button is the lowest part of the panel, which ends at the
    // bottom of the trash button and runs from its left edge, since the
    // button is on the left half of the window.
    rig.click(vec2(button.rect.min.x + 100.0, button.rect.max.y - 30.0), &mut draw);
    assert_eq!(picked.get(), Some(0), "clicking the action reports it");
    rig.idle(90, &mut draw);
    assert!(!rig.ctx.glass_taken(button.id), "the trash button has its glass back");
}

#[test]
fn tab_bar_minimizes_on_scroll_and_brings_its_accessory_into_the_row() {
    let mut rig = Rig::new();
    let tabs = [(Icon::Home, "Home"), (Icon::Music, "Library"), (Icon::Search, "Search")];
    let mut selected = 0;
    let offset = Cell::new(0.0f32);
    let out = Cell::new(None::<TabBarResponse>);
    let mut draw = |ctx: &mut Context| {
        let r = TabBar::new(&mut selected, &tabs)
            .search_tab()
            .accessory(48.0)
            .minimize_on_scroll(offset.get())
            .show(ctx, Id::new("tabs"), vec2(400.0, 540.0));
        out.set(Some(r));
    };
    rig.idle(3, &mut draw);
    let open = out.get().unwrap();
    assert_eq!(open.minimized, 0.0);
    let above = open.accessory.unwrap();
    assert!(above.max.y < 540.0 - 25.0, "the accessory rides above the bar: {above:?}");
    // Scrolling down a little does nothing, further minimizes.
    for y in [20.0, 40.0] {
        offset.set(y);
        rig.idle(20, &mut draw);
        assert_eq!(out.get().unwrap().minimized, 0.0, "a short scroll leaves the bar open");
    }
    offset.set(200.0);
    rig.idle(60, &mut draw);
    let min = out.get().unwrap();
    assert!(min.minimized > 0.99, "a long scroll down minimizes the bar");
    let row = min.accessory.unwrap();
    assert!((row.center().y - 540.0).abs() < 0.5, "the accessory sits in the row of the bar: {row:?}");
    assert!(row.width() < above.width(), "and is narrower there");
    // Scrolling back up expands it again.
    offset.set(100.0);
    rig.idle(60, &mut draw);
    assert_eq!(out.get().unwrap().minimized, 0.0, "scrolling up expands the bar");
    assert!(!rig.ctx.wants_repaint(), "nothing moves once it is open");
}

#[test]
fn context_menu_with_a_preview_lifts_its_target_and_drops_it_back() {
    let mut rig = Rig::new();
    let shown = Cell::new(false);
    let picked = Cell::new(None::<usize>);
    let target = Cell::new(Rect::NOTHING);
    let palette = [(Icon::Copy, "Copy"), (Icon::Share, "Share"), (Icon::Trash, "Delete")];
    let mut draw = |ctx: &mut Context| {
        page(ctx, |ui| {
            let r = ui.allocate_response(vec2(120.0, 120.0), Sense::Click);
            target.set(r.rect);
            shown.set(ContextMenu::shown(ui.ctx, &r));
            let mut done = false;
            ContextMenu::new(&r).preview(vec2(200.0, 260.0), |_, _| {}).show(ui.ctx, |ui| {
                if let Some(i) = MenuPalette::new(&palette).show(ui) {
                    picked.set(Some(i));
                    done = true;
                }
            });
            if done {
                ContextMenu::close(ui.ctx, &r);
            }
        });
    };
    rig.idle(2, &mut draw);
    rig.frame(&[Event::PointerMoved(vec2(60.0, 60.0)), Event::SecondaryDown], &mut draw);
    rig.idle(40, &mut draw);
    assert!(shown.get(), "the preview holds the target while the menu is open");
    // The preview fits next to the target, kept 16 points inside the
    // window with room for the menu, which hangs 17 points under it. The
    // palette is the first row of the menu, 8 points in.
    let t = target.get();
    let menu_height = 66.0 + 16.0;
    let top = (t.center().y - 130.0).min(600.0 - 16.0 - (260.0 + 17.0 + menu_height)).max(16.0);
    let left = t.min.x.max(16.0);
    let first = vec2(left + 8.0 + (250.0 - 16.0) / 6.0, top + 260.0 + 17.0 + 8.0 + 18.0);
    rig.click(first, &mut draw);
    assert_eq!(picked.get(), Some(0), "the first palette button reports its index");
    rig.idle(60, &mut draw);
    assert!(!shown.get(), "the target draws itself again once the preview is back");
    assert!(!rig.ctx.wants_repaint());
}

#[test]
fn a_lifted_target_grows_in_place_with_its_menu_beside_it() {
    let mut rig = Rig::new();
    // At the top of the window the menu goes below, at the bottom above.
    for (top, above) in [(100.0, false), (552.0, true)] {
        let (shown, drawn, clicks) = (Cell::new(false), Cell::new(0), Cell::new(0));
        let row = Cell::new(Rect::NOTHING);
        let bar = rect(300.0, top, 200.0, 48.0);
        let mut draw = |ctx: &mut Context| {
            region(ctx, "page", rect(0.0, 0.0, 800.0, 600.0), |ui| {
                let r = ui.interact(Id::new(("bar", above)), bar, Sense::Click);
                shown.set(ContextMenu::shown(ui.ctx, &r));
                let lifted = |_: &mut rust_glass::paint::Painter, at: Rect| {
                    assert_eq!(at, bar, "the menu scales the target, so it is drawn in place");
                    drawn.set(drawn.get() + 1);
                };
                ContextMenu::new(&r).lift(lifted).show(ui.ctx, |ui| {
                    let r = ui.add(MenuItem::new("Copy"));
                    row.set(r.rect);
                    clicks.set(clicks.get() + r.clicked as i32);
                });
            });
        };
        rig.idle(2, &mut draw);
        rig.frame(&[Event::PointerMoved(bar.center()), Event::SecondaryDown], &mut draw);
        rig.idle(40, &mut draw);
        assert!(shown.get() && drawn.get() > 30, "the target is drawn by its menu meanwhile");
        // 1.12 times larger, 16 points inside the window, 17 from the menu.
        let edge = if above { 584.0 - 48.0 * 1.12 - 17.0 - 8.0 } else { 124.0 + 24.0 * 1.12 + 17.0 + 8.0 };
        let near = if above { row.get().max.y } else { row.get().min.y };
        assert!((near - edge).abs() < 0.6, "the menu hangs next to the target: {near} for {edge}");
        assert!((row.get().center().x - 400.0).abs() < 0.6, "and is centered on it");
        rig.click(row.get().center(), &mut draw);
        assert_eq!(clicks.get(), 1);
        rig.frame(&[Event::Key(Key::Escape)], &mut draw);
        rig.idle(60, &mut draw);
        assert!(!shown.get());
        assert!(!rig.ctx.wants_repaint());
    }
}

#[test]
fn the_target_or_its_preview_shows_in_every_frame() {
    let mut rig = Rig::new();
    let missing = Cell::new(0);
    let previews = Cell::new(0);
    let mut draw = |ctx: &mut Context| {
        page(ctx, |ui| {
            let r = ui.allocate_response(vec2(120.0, 120.0), Sense::Click);
            // The widget leaves itself out while its preview shows.
            let target = !ContextMenu::shown(ui.ctx, &r);
            let before = previews.get();
            ContextMenu::new(&r).preview(vec2(200.0, 260.0), |_, _| previews.set(previews.get() + 1)).show(
                ui.ctx,
                |ui| {
                    ui.label("Copy");
                },
            );
            if !target && previews.get() == before {
                missing.set(missing.get() + 1);
            }
        });
    };
    rig.idle(2, &mut draw);
    rig.frame(&[Event::PointerMoved(vec2(60.0, 60.0)), Event::SecondaryDown], &mut draw);
    rig.idle(40, &mut draw);
    assert!(previews.get() > 0, "the preview shows");
    rig.click(vec2(780.0, 20.0), &mut draw);
    rig.idle(60, &mut draw);
    assert!(!rig.ctx.wants_repaint());
    assert_eq!(missing.get(), 0, "frames with neither the target nor its preview");
}

#[test]
fn a_menu_left_with_its_page_is_closed_when_the_page_returns() {
    // A menu button with a submenu, and a context menu with a preview.
    for preview in [false, true] {
        let mut rig = Rig::new();
        let (away, rows, inner, target) = (Cell::new(false), Cell::new(0), Cell::new(0), Cell::new(0));
        let mut draw = |ctx: &mut Context| {
            rows.set(0);
            inner.set(0);
            target.set(0);
            page(ctx, |ui| {
                if away.get() {
                    ui.label("Another page");
                } else if preview {
                    let r = ui.allocate_response(vec2(120.0, 120.0), Sense::Click);
                    target.set(!ContextMenu::shown(ui.ctx, &r) as u32);
                    ContextMenu::new(&r)
                        .preview(vec2(200.0, 260.0), |_, _| target.set(1))
                        .show(ui.ctx, |_| rows.set(rows.get() + 1));
                } else {
                    target.set(1);
                    MenuButton::new("Menu").show(ui, |ui| {
                        rows.set(rows.get() + 1);
                        MenuItem::new("More").submenu(ui, |_| inner.set(inner.get() + 1));
                    });
                }
            });
        };
        let at = vec2(70.0, 66.0);
        let open = |rig: &mut Rig, draw: Draw| {
            if preview {
                rig.frame(&[Event::PointerMoved(at), Event::SecondaryDown], draw);
            } else {
                rig.click(at, draw);
            }
            rig.idle(60, draw);
        };
        rig.idle(2, &mut draw);
        open(&mut rig, &mut draw);
        assert!(rows.get() > 0, "open, preview {preview}");
        if !preview {
            for key in [Key::End, Key::Right] {
                rig.frame(&[Event::Key(key)], &mut draw);
                rig.idle(60, &mut draw);
            }
            assert!(inner.get() > 0, "the submenu is open");
        }

        // Left while open, then while it closes.
        for closing in [false, true] {
            if closing {
                open(&mut rig, &mut draw);
                assert!(rows.get() > 0 && inner.get() == 0, "opens again, preview {preview}");
                rig.frame(&[Event::Key(Key::Escape)], &mut draw);
                rig.idle(2, &mut draw);
                assert!(rows.get() > 0, "still closing");
            }
            away.set(true);
            rig.idle(60, &mut draw);
            assert!(!rig.ctx.wants_repaint());
            away.set(false);
            for _ in 0..5 {
                rig.idle(1, &mut draw);
                let state = (rows.get(), inner.get(), target.get());
                assert_eq!(state, (0, 0, 1), "back, preview {preview}, closing {closing}");
            }
        }
    }
}

/// How far a list is from its top after the wheel pulled it past it, every
/// 30th of a second for a third of a second, at `rate` frames per second.
fn pulled_past_the_top(rate: f64) -> Vec<f32> {
    let mut ctx = Context::new();
    let mut out = Vec::new();
    let run = |ctx: &mut Context, t: f64, ev: &[Event]| {
        let mut y = 0.0;
        ctx.begin_frame(vec2(800.0, 600.0), 1.0, t, ev);
        page(ctx, |ui| {
            ScrollArea::new().height(200.0).show(ui, |ui| {
                for i in 0..30 {
                    let r = ui.label(&format!("Row {i}"));
                    if i == 0 {
                        y = r.rect.min.y;
                    }
                }
            });
        });
        ctx.end_frame();
        y
    };
    let mut rest = 0.0;
    for i in 0..3 {
        rest = run(&mut ctx, i as f64 / rate, &[Event::PointerMoved(vec2(100.0, 120.0))]);
    }
    let start = 3.0 / rate;
    run(&mut ctx, start, &[Event::Scroll(vec2(0.0, 90.0))]);
    let steps = (rate / 30.0) as usize;
    for i in 1..=10 * steps {
        let y = run(&mut ctx, start + i as f64 / rate, &[]);
        if i % steps == 0 {
            out.push(y - rest);
        }
    }
    out
}

#[test]
fn content_returns_from_the_end_alike_at_any_frame_rate() {
    let slow = pulled_past_the_top(60.0);
    assert!(slow.iter().any(|y| *y > 2.0), "it gives: {slow:?}");
    for rate in [120.0, 240.0] {
        let fast = pulled_past_the_top(rate);
        for (a, b) in slow.iter().zip(&fast) {
            assert!((a - b).abs() <= 2.0, "at {rate}: {fast:?} against {slow:?}");
        }
    }
}

#[test]
fn a_tooltip_waits_without_drawing_frames() {
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.label("Rest here").on_hover_text(ui, "More about it");
        })
    };
    rig.idle(3, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(60.0, 58.0))], &mut ui);
    rig.idle(2, &mut ui);
    assert!(!rig.ctx.wants_repaint());
    let wait = rig.ctx.repaint_deadline().expect("it wakes up to show the tooltip") - rig.t;
    assert!(wait > 0.3 && wait < 0.46, "{wait}");
}

/// Presses `keys` one after the other, with time for what they open.
fn press(rig: &mut Rig, keys: &[Key], ui: Draw) {
    for &k in keys {
        rig.frame(&[Event::Key(k)], ui);
        rig.idle(30, ui);
    }
}

#[test]
fn a_combo_box_works_from_the_keyboard() {
    let mut rig = Rig::new();
    let picked = Cell::new(1);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let mut sel = picked.get();
            ComboBox::new(&mut sel, &["Alpha", "Beta", "Gamma", "Golf"]).show(ui);
            picked.set(sel);
            let mut after = true;
            ui.add(Toggle::new(&mut after));
        })
    };
    rig.idle(2, &mut ui);
    // It opens at the selected row.
    press(&mut rig, &[Key::Tab, Key::Enter, Key::Down, Key::Enter], &mut ui);
    assert_eq!(picked.get(), 2);
    // An arrow opens it as well, and the last row leads on to the first.
    press(&mut rig, &[Key::Down, Key::End, Key::Down, Key::Space], &mut ui);
    assert_eq!(picked.get(), 0);
    // Typing goes to a row, one letter again to the next with that letter.
    press(&mut rig, &[Key::Enter], &mut ui);
    rig.frame(&[Event::Text("g".into())], &mut ui);
    rig.frame(&[Event::Text("g".into())], &mut ui);
    press(&mut rig, &[Key::Enter], &mut ui);
    assert_eq!(picked.get(), 3);
    press(&mut rig, &[Key::Enter], &mut ui);
    rig.frame(&[Event::Text("ga".into())], &mut ui);
    press(&mut rig, &[Key::Enter], &mut ui);
    assert_eq!(picked.get(), 2);
    // Escape leaves the choice and gives the focus back to the button.
    press(&mut rig, &[Key::Enter, Key::Up, Key::Escape, Key::Enter, Key::Up, Key::Enter], &mut ui);
    assert_eq!(picked.get(), 1);
}

#[test]
fn a_menu_opened_with_the_pointer_takes_the_arrow_keys() {
    let mut rig = Rig::new();
    let picked = Cell::new(9);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let mut pick = None;
            let r = MenuButton::new("Menu").show(ui, |ui| {
                pick = MenuPalette::new(&[(Icon::Star, "One"), (Icon::Heart, "Two")]).show(ui);
                if ui.add(MenuItem::new("Three")).clicked() {
                    pick = Some(2);
                }
            });
            if let Some(i) = pick {
                picked.set(i);
                ui.ctx.set_popup(r.id, false);
            }
        })
    };
    rig.idle(2, &mut ui);
    let button = vec2(70.0, 66.0);
    rig.click(button, &mut ui);
    rig.idle(40, &mut ui);
    // The pointer rests on nothing: the first key goes to the first row.
    rig.frame(&[Event::PointerMoved(vec2(700.0, 10.0))], &mut ui);
    press(&mut rig, &[Key::Down, Key::Right, Key::Enter], &mut ui);
    assert_eq!(picked.get(), 1);
    rig.click(button, &mut ui);
    rig.idle(40, &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(700.0, 10.0))], &mut ui);
    press(&mut rig, &[Key::Down, Key::Down, Key::Enter], &mut ui);
    assert_eq!(picked.get(), 2);
}

#[test]
fn suggestions_leave_the_keyboard_to_the_text_field() {
    let mut rig = Rig::new();
    let text = std::cell::RefCell::new(String::new());
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            let id = Id::new("suggestions");
            let r = ui.add(TextEdit::new(&mut text.borrow_mut()));
            ui.ctx.set_popup(id, r.focused);
            popup(ui.ctx, id, r.rect, 200.0, |ui| {
                ui.add(MenuItem::new("Suggestion"));
            });
        })
    };
    rig.idle(2, &mut ui);
    rig.frame(&[Event::Key(Key::Tab)], &mut ui);
    for c in ["a", "b", "c"] {
        rig.idle(5, &mut ui);
        rig.frame(&[Event::Text(c.into())], &mut ui);
    }
    assert_eq!(*text.borrow(), "abc");
}

#[test]
fn enter_presses_the_primary_button_of_an_alert() {
    let mut rig = Rig::new();
    let open = Cell::new(false);
    let answers = std::cell::RefCell::new(Vec::new());
    let mut ui = |ctx: &mut Context| {
        let mut now = open.get();
        page(ctx, |ui| now |= ui.button("Open").clicked());
        answers.borrow_mut().extend(alert(ctx, Id::new("a"), &mut now, "T", "M", &["Cancel", "OK"]));
        open.set(now);
    };
    rig.idle(2, &mut ui);
    rig.frame(&[Event::Key(Key::Tab)], &mut ui);
    rig.frame(&[Event::Key(Key::Enter)], &mut ui);
    // The key that opened the alert, held on, does not answer it.
    for _ in 0..30 {
        rig.frame(&[Event::KeyRepeat(Key::Enter)], &mut ui);
    }
    assert!(open.get() && answers.borrow().is_empty());
    press(&mut rig, &[Key::Enter], &mut ui);
    assert_eq!(*answers.borrow(), [1]);
    // With the focus on another button, Enter presses that one.
    press(&mut rig, &[Key::Enter, Key::Tab], &mut ui);
    let cancel = usize::from(rig.ctx.theme.button_order.layout(2).next() == Some(1));
    press(&mut rig, &[Key::Enter], &mut ui);
    assert_eq!(*answers.borrow(), [1, cancel]);
}

#[test]
fn a_disabled_widget_is_out_of_reach_of_the_keyboard() {
    let mut rig = Rig::new();
    let on = Cell::new(true);
    let (clicks, mut value, mut toggled) = (Cell::new(0), 0.5, false);
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            // It takes the focus first, and is disabled then.
            ui.add_enabled(on.get(), |ui| {
                clicks.set(clicks.get() + ui.button("Off").clicked() as u32);
                ui.add(Slider::new(&mut value, 0.0..=1.0));
                ui.add(Toggle::new(&mut toggled));
            });
        })
    };
    rig.idle(2, &mut ui);
    press(&mut rig, &[Key::Tab], &mut ui);
    on.set(false);
    press(&mut rig, &[Key::Enter, Key::Tab, Key::Right, Key::Space, Key::Tab, Key::Space], &mut ui);
    assert_eq!((clicks.get(), value, toggled), (0, 0.5, false));
}

#[test]
fn every_part_of_a_control_is_in_reach_of_the_keyboard() {
    let mut rig = Rig::new();
    let (mut count, mut picked, open) = (5, None, Cell::new(true));
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| {
            ui.add(Stepper::new(&mut count, 0..=10));
            let items = [(Icon::Star, Color::RED), (Icon::Heart, Color::BLUE)];
            picked = SplitButton::new(Icon::Plus, &items).show(ui).or(picked);
        });
        let mut now = open.get();
        Window::new("W").pos(vec2(400.0, 100.0)).width(240.0).open(&mut now).show(ctx, |ui| {
            ui.label("Body");
        });
        open.set(now);
    };
    rig.idle(30, &mut ui);
    press(&mut rig, &[Key::Tab, Key::Up, Key::Up, Key::Down, Key::Tab, Key::Enter], &mut ui);
    press(&mut rig, &[Key::Tab, Key::Tab, Key::Enter, Key::Tab], &mut ui);
    for _ in 0..4 {
        if open.get() {
            press(&mut rig, &[Key::Enter, Key::Tab], &mut ui);
        }
    }
    assert!(!open.get());
    assert_eq!((count, picked), (6, Some(1)));
}

#[test]
fn losing_the_window_lets_go_of_a_button_without_a_click() {
    let mut rig = Rig::new();
    let mut n = 0;
    let mut ui = |ctx: &mut Context| page(ctx, |ui| n += ui.button("Press").clicked() as u32);
    rig.idle(2, &mut ui);
    for end in [Event::Focus(false), Event::PointerCancel] {
        rig.frame(&[Event::PointerMoved(vec2(60.0, 60.0))], &mut ui);
        rig.frame(&[Event::PointerDown], &mut ui);
        rig.frame(&[end], &mut ui);
        rig.frame(&[Event::Focus(true), Event::PointerUp], &mut ui);
        rig.idle(3, &mut ui);
    }
    assert_eq!(n, 0);
}

#[test]
fn a_drag_that_ends_outside_the_window_leaves_nothing_hovered() {
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| page(ctx, |_| {});
    rig.frame(&[Event::PointerMoved(vec2(60.0, 60.0))], &mut ui);
    rig.frame(&[Event::PointerDown], &mut ui);
    rig.frame(&[Event::PointerLeft], &mut ui);
    rig.frame(&[Event::PointerMoved(vec2(-40.0, 60.0))], &mut ui);
    assert!(rig.ctx.input.pointer.is_some());
    rig.frame(&[Event::PointerUp], &mut ui);
    rig.idle(2, &mut ui);
    assert!(rig.ctx.input.pointer.is_none());
}

/// Where a sheet with stops rests on a screen of 800 by 600 points, and how
/// it answers flicks, clicks and Escape.
#[test]
fn sheet_stops_at_its_sizes_and_follows_a_flick() {
    const STOPS: [Detent; 3] = [Detent::Height(62.0), Detent::Medium, Detent::Large];
    let mut rig = Rig::new();
    let (mut open, mut stop, mut behind) = (true, 1, 0);
    let mut shape = Rect::NOTHING;
    macro_rules! ui {
        ($keep:expr) => {
            &mut |ctx: &mut Context| {
                let mut page = Panel::new("page", rect(0.0, 0.0, 200.0, 100.0));
                page = page.padding(10.0);
                page.show(ctx, |ui| behind += ui.button("Behind").clicked() as usize);
                let mut sheet = Sheet::new("s").size(2000.0, 0.0).detents(&STOPS, &mut stop);
                if $keep {
                    sheet = sheet.persistent();
                }
                sheet.show(ctx, &mut open, |ui| shape = ui.clip);
            }
        };
    }
    let flick = |rig: &mut Rig, from: Vec2, by: f32, f: Draw| {
        rig.frame(&[Event::PointerMoved(from)], f);
        rig.frame(&[Event::PointerDown], f);
        for i in 1..=5 {
            rig.frame(&[Event::PointerMoved(from + vec2(0.0, by * i as f32 / 5.0))], f);
        }
        rig.frame(&[Event::PointerUp], f);
        rig.idle(90, f);
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1.0;

    rig.idle(90, ui!(false));
    assert!(near(shape.min.y, 600.0 * 0.559), "medium starts at {}", shape.min.y);
    assert!(near(shape.min.x, 8.0) && near(shape.max.y, 592.0), "medium floats: {shape:?}");
    rig.click(vec2(40.0, 30.0), ui!(false));
    assert_eq!(behind, 1, "the page takes input behind a medium sheet");

    // A short flick goes on to the next size.
    flick(&mut rig, vec2(400.0, 450.0), -60.0, ui!(false));
    assert_eq!(stop, 2);
    assert!(near(shape.min.x, 0.0) && near(shape.max.y, 600.0), "large meets the edges: {shape:?}");
    assert!(near(shape.min.y, 600.0 * 0.069), "large starts at {}", shape.min.y);
    rig.click(vec2(40.0, 30.0), ui!(false));
    rig.idle(90, ui!(false));
    assert_eq!((behind, stop), (1, 1), "a click beside a large sheet only lowers it");

    flick(&mut rig, vec2(400.0, 450.0), 60.0, ui!(false));
    assert_eq!(stop, 0);
    assert!(near(shape.height(), 62.0) && near(shape.min.x, 28.0), "small is a bar: {shape:?}");

    // A slow drag lands on the closest size.
    rig.drag(vec2(400.0, 550.0), vec2(400.0, 370.0), ui!(false));
    rig.idle(90, ui!(false));
    assert_eq!(stop, 1);

    // Below the smallest size it closes, or stays when it is persistent.
    flick(&mut rig, vec2(400.0, 450.0), 60.0, ui!(true));
    flick(&mut rig, vec2(400.0, 550.0), 40.0, ui!(true));
    rig.frame(&[Event::Key(Key::Escape)], ui!(true));
    rig.idle(90, ui!(true));
    assert!(near(shape.height(), 62.0), "a persistent sheet comes back: {shape:?}");
    flick(&mut rig, vec2(400.0, 550.0), 40.0, ui!(false));
    assert!(!open, "a flick down closes the smallest sheet");
    assert!(!rig.ctx.wants_repaint(), "nothing moves once the sheet has left");
}

#[test]
fn grouped_items_share_one_glass_and_lend_it_to_a_menu() {
    let mut rig = Rig::new();
    let items = [
        BarItem::Icon(Icon::Filter),
        BarItem::Icon(Icon::Search),
        BarItem::Icon(Icon::Plus),
        BarItem::Icon(Icon::Trash),
    ];
    let id = Id::new("menu");
    let (bar, clicked) = (Cell::new(None::<BarResponse>), Cell::new(None));
    let mut draw = |ctx: &mut Context| {
        let screen = ctx.screen;
        let r = NavigationBar::new("bar").trailing(&items).group(0..3).show(ctx, screen);
        if r.clicked.is_some() {
            clicked.set(r.clicked);
            ctx.set_popup(id, true);
        }
        bar.set(Some(r));
        popup_from(ctx, id, r.source(0).unwrap().into(), 200.0, |ui| {
            ui.label("Compact");
        });
    };
    rig.idle(2, &mut draw);
    let r = bar.get().unwrap();
    let [a, b, c, alone] = [0, 1, 2, 3].map(|i| r.source(i).unwrap());
    assert!(a.id == b.id && b.id == c.id && c.id != alone.id);
    assert_eq!(a.icons.iter().flatten().count(), 3);
    // The sizes of iOS 27: icons 57 points apart, 25 from the ends.
    let at = [a, b, c].map(|s| s.rect.center().x + s.start.x);
    assert!((at[1] - at[0] - 57.0).abs() < 0.5 && (at[2] - at[1] - 57.0).abs() < 0.5, "{at:?}");
    assert!((at[0] - a.rect.min.x - 25.0).abs() < 0.5 && (a.rect.max.x - at[2] - 25.0).abs() < 0.5);
    assert!((alone.rect.min.x - a.rect.max.x - 11.0).abs() < 0.5, "the next button keeps its gap");

    rig.click(vec2(at[0], a.rect.center().y), &mut draw);
    assert_eq!(clicked.get(), Some(0));
    rig.idle(40, &mut draw);
    assert!(rig.ctx.glass_taken(a.id), "the menu holds the glass of the whole group");
    assert!(!rig.ctx.glass_taken(alone.id));
    rig.frame(&[Event::Key(Key::Escape)], &mut draw);
    rig.idle(90, &mut draw);
    assert!(!rig.ctx.glass_taken(a.id), "the group has its glass back");
}

#[test]
fn a_group_cut_off_by_a_narrow_bar_goes_into_the_overflow_menu() {
    let items = [BarItem::Icon(Icon::Filter), BarItem::Icon(Icon::Search), BarItem::Text("Select")];
    let mut rig = Rig::new();
    for width in [120.0, 160.0, 200.0, 260.0, 400.0] {
        rig.idle(2, &mut |ctx: &mut Context| {
            let area = rect(0.0, 0.0, width, 600.0);
            let nav = NavigationBar::new("nav").back(true).trailing(&items).group(0..9).show(ctx, area);
            let tools = Toolbar::new("tools", &items).group(0..2).group(7..20).show(ctx, area);
            for bar in [nav, tools] {
                for i in 0..3 {
                    let r = bar.item(i).unwrap();
                    assert!(r.min.x > 0.0 && r.max.x < width, "item {i} at {r:?} in {width}");
                }
            }
        });
    }
}

#[test]
fn a_finger_scrolls_throws_and_refreshes() {
    type Run<'a> = dyn FnMut(&mut Rig, &[Event], usize, bool) -> (f32, u32, bool) + 'a;
    let mut rig = Rig::new();
    let (mut clicks, mut top, mut refreshing) = (0, 0.0, false);
    let mut run = |rig: &mut Rig, events: &[Event], frames: usize, done: bool| {
        let mut ui = |ctx: &mut Context| {
            page(ctx, |ui| {
                refreshing &= !done;
                ui.spacing = 0.0;
                ScrollArea::new().refresh(&mut refreshing).show(ui, |ui| {
                    top = 50.0 - ui.cursor.y;
                    for i in 0..40 {
                        let rect = ui.allocate(vec2(500.0, 50.0));
                        clicks += ui.interact(ui.id.with(i), rect, Sense::Click).clicked() as u32;
                    }
                });
            })
        };
        rig.frame(events, &mut ui);
        rig.idle(frames, &mut ui);
        (top, clicks, refreshing)
    };
    let at = |y: f32| Event::PointerMoved(vec2(300.0, y));
    run(&mut rig, &[], 3, false);

    // A mouse drags nothing.
    run(&mut rig, &[at(400.0), Event::PointerDown], 1, false);
    run(&mut rig, &[at(300.0)], 1, false);
    assert_eq!(run(&mut rig, &[Event::PointerUp], 5, false).0, 0.0);

    // A finger does, without a click, and a throw goes on.
    run(&mut rig, &[at(400.0), Event::TouchDown], 1, false);
    run(&mut rig, &[at(390.0)], 0, false);
    let start = run(&mut rig, &[at(380.0)], 0, false).0;
    let held = run(&mut rig, &[at(330.0)], 0, false).0;
    assert!((held - start - 50.0).abs() < 1.0, "follows the finger: {start} to {held}");
    let after = run(&mut rig, &[Event::PointerUp], 60, false);
    assert!(after.0 > held + 100.0, "glides on: {held} to {}", after.0);
    assert_eq!(after.1, 0, "a drag is no click");

    // A press stops the glide, and picks nothing either.
    let stopped = run(&mut rig, &[Event::TouchDown], 0, false).0;
    let rest = run(&mut rig, &[Event::PointerUp], 30, false);
    assert!((rest.0 - stopped).abs() < 4.0 && rest.1 == 0, "{stopped} to {}", rest.0);

    // Back to the top and pulled past it.
    let pull = |rig: &mut Rig, run: &mut Run, to: f32| {
        run(rig, &[at(100.0), Event::TouchDown], 1, false);
        for i in 1..=20 {
            run(rig, &[at(100.0 + (to - 100.0) * i as f32 / 20.0)], 0, false);
        }
        run(rig, &[], 10, false)
    };
    for _ in 0..4 {
        pull(&mut rig, &mut run, 500.0);
        run(&mut rig, &[Event::PointerUp], 90, true);
    }
    let short = pull(&mut rig, &mut run, 200.0);
    assert!(short.0 < -30.0 && !short.2, "gives and waits: {}", short.0);
    assert_eq!(run(&mut rig, &[Event::PointerUp], 90, false).0, 0.0);
    let long = pull(&mut rig, &mut run, 500.0);
    assert!(long.2, "refreshes at {}", long.0);
    // It stays down until the app is done.
    assert_eq!(run(&mut rig, &[Event::PointerUp], 120, false), (-60.0, 0, true));
    assert_eq!(run(&mut rig, &[], 30, true), (0.0, 0, false));
}

#[test]
fn the_search_circle_opens_into_a_field_and_closes() {
    let mut rig = Rig::new();
    let (mut tab, mut query) = (0, String::new());
    let mut run = |rig: &mut Rig, events: &[Event], frames: usize| {
        let mut searching = false;
        let mut ui = |ctx: &mut Context| {
            let tabs = [(Icon::Photo, "Library"), (Icon::Layers, "Collections")];
            let bar = TabBar::new(&mut tab, &tabs).search(&mut query, "Search");
            searching = bar.show(ctx, Id::new("tabs"), vec2(400.0, 300.0)).searching;
        };
        rig.frame(events, &mut ui);
        rig.idle(frames, &mut ui);
        (searching, tab, query.clone())
    };
    // The row is 352 wide: tabs from 224, the circle up to 576.
    let click = |rig: &mut Rig, run: &mut Run, x: f32| {
        run(rig, &[Event::PointerMoved(vec2(x, 300.0)), Event::PointerDown], 3);
        run(rig, &[Event::PointerUp], 60)
    };
    type Run<'a> = dyn FnMut(&mut Rig, &[Event], usize) -> (bool, usize, String) + 'a;
    run(&mut rig, &[], 3);
    assert_eq!(click(&mut rig, &mut run, 345.0), (false, 1, String::new()));
    assert!(click(&mut rig, &mut run, 545.0).0, "the circle opens the search");

    // The field has the keyboard, and covers the tabs.
    assert_eq!(run(&mut rig, &[Event::Text("sea".into())], 1).2, "sea");
    assert_eq!(click(&mut rig, &mut run, 265.0), (true, 1, "sea".into()));

    // The close button is where the circle was. Escape closes it as well.
    assert_eq!(click(&mut rig, &mut run, 552.0), (false, 1, String::new()));
    assert!(click(&mut rig, &mut run, 545.0).0);
    assert!(!run(&mut rig, &[Event::Key(Key::Escape)], 60).0);
    assert_eq!(click(&mut rig, &mut run, 265.0).1, 0, "the tabs are back");
}

#[test]
fn wheels_drag_throw_click_and_step() {
    let mut rig = Rig::new();
    let (mut hour, mut size) = (17, 0);
    let mut run = |rig: &mut Rig, events: &[Event], frames: usize| {
        let mut ui = |ctx: &mut Context| {
            region(ctx, "picker", rect(50.0, 50.0, 300.0, 400.0), |ui| {
                let picker = WheelPicker::new()
                    .column(WheelColumn::new(&mut hour, 24, |i| format!("{i:02}")).wraps())
                    .column(WheelColumn::new(&mut size, 3, |i| format!("{i:02}")));
                ui.add(picker);
            })
        };
        rig.frame(events, &mut ui);
        rig.idle(frames, &mut ui);
        (hour, size)
    };
    // The wheel is 216 high from 50 down, its columns meet in the middle.
    let at = |x: f32, y: f32| Event::PointerMoved(vec2(x, 158.0 + y));
    run(&mut rig, &[], 3);

    // A click brings the row below to the band.
    run(&mut rig, &[at(120.0, 31.0), Event::PointerDown], 1);
    assert_eq!(run(&mut rig, &[Event::PointerUp], 40).0, 18);

    // A slow drag by three rows, let go a little short of the third.
    run(&mut rig, &[at(120.0, 40.0), Event::PointerDown], 1);
    for i in 1..=30 {
        run(&mut rig, &[at(120.0, 40.0 - 3.0 * i as f32)], 0);
    }
    run(&mut rig, &[], 30);
    assert_eq!(run(&mut rig, &[Event::PointerUp], 60).0, 21);

    // A throw goes on past midnight and ends on a row.
    run(&mut rig, &[at(120.0, 60.0), Event::PointerDown], 1);
    for i in 1..=8 {
        run(&mut rig, &[at(120.0, 60.0 - 14.0 * i as f32)], 0);
    }
    let thrown = run(&mut rig, &[Event::PointerUp], 300).0;
    assert!((3..16).contains(&thrown), "{thrown}");

    // A list that does not wrap ends at its last row.
    run(&mut rig, &[at(280.0, 60.0), Event::PointerDown], 1);
    for i in 1..=8 {
        run(&mut rig, &[at(280.0, 60.0 - 14.0 * i as f32)], 0);
    }
    assert_eq!(run(&mut rig, &[Event::PointerUp], 200), (thrown, 2));

    // The arrow keys turn the wheel that has the focus.
    run(&mut rig, &[Event::Key(Key::Tab)], 1);
    run(&mut rig, &[Event::Key(Key::Tab)], 1);
    assert_eq!(run(&mut rig, &[Event::Key(Key::Up)], 60).1, 1);
}

#[test]
fn a_date_row_opens_a_calendar_and_wheels() {
    let mut rig = Rig::new();
    let (mut date, mut time) = (Date::new(2026, 12, 22), Time::new(17, 0));
    let mut end = 0.0;
    let mut run = |rig: &mut Rig, events: &[Event], frames: usize| {
        let mut ui = |ctx: &mut Context| {
            region(ctx, "row", rect(50.0, 50.0, 320.0, 500.0), |ui| {
                DateTimeRow::new("Starts").date(&mut date).time(&mut time).minute_step(5).show(ui);
                end = ui.next_pos().y;
            })
        };
        rig.frame(events, &mut ui);
        rig.idle(frames, &mut ui);
        (date, time, end)
    };
    let click = |rig: &mut Rig, run: &mut Run, x: f32, y: f32| {
        run(rig, &[Event::PointerMoved(vec2(x, y)), Event::PointerDown], 1);
        run(rig, &[Event::PointerUp], 60)
    };
    type Run<'a> = dyn FnMut(&mut Rig, &[Event], usize) -> (Date, Time, f32) + 'a;
    let closed = run(&mut rig, &[], 3).2;

    // The date opens a calendar below the row.
    let open = click(&mut rig, &mut run, 280.0, 70.0).2;
    assert!(open > closed + 250.0, "{closed} to {open}");
    let top = open - 74.0 - 44.6 * 5.0 - 10.0;
    let day =
        |column: f32, week: f32| (50.0 + (column + 0.5) * 320.0 / 7.0, top + 74.0 + (week + 0.5) * 44.6);
    let (x, y) = day(3.0, 1.0);
    assert_eq!(click(&mut rig, &mut run, x, y).0, Date::new(2026, 12, 10));

    // The month turns into wheels: the row below December is January.
    click(&mut rig, &mut run, 100.0, top + 22.0);
    assert_eq!(click(&mut rig, &mut run, 150.0, top + 170.0 + 31.0).0, Date::new(2026, 1, 10));

    // The time opens its wheels in place of the calendar.
    let clock = click(&mut rig, &mut run, 345.0, 70.0).2;
    assert!(clock > closed + 200.0 && clock < open - 40.0, "{clock}");
    assert_eq!(click(&mut rig, &mut run, 345.0, 70.0).2, closed);
}

#[test]
fn page_dots_step_and_follow_a_drag() {
    let mut rig = Rig::new();
    let (mut page, mut dots) = (0, Rect::default());
    let step = |rig: &mut Rig, page: &mut usize, dots: &mut Rect, from: f32, to: f32| {
        let mut ui = |ctx: &mut Context| self::page(ctx, |ui| *dots = ui.add(PageDots::new(page, 4)).rect);
        rig.idle(2, &mut ui);
        // Pages are 18 points apart, the first one 25 from the end.
        let at = |i: f32| vec2(50.0 + 25.0 + 18.0 * i, 74.0);
        if from == to { rig.click(at(from), &mut ui) } else { rig.drag(at(from), at(to), &mut ui) }
    };
    // A click goes one page, however far away it is.
    for want in [1, 2, 3, 3] {
        step(&mut rig, &mut page, &mut dots, 3.6, 3.6);
        assert_eq!(page, want);
    }
    step(&mut rig, &mut page, &mut dots, 0.0, 0.0);
    assert_eq!(page, 2);
    step(&mut rig, &mut page, &mut dots, 3.0, 1.0);
    assert_eq!(page, 1);
    step(&mut rig, &mut page, &mut dots, 1.0, 9.0);
    assert_eq!(page, 3);
    assert_eq!(dots.size(), vec2(104.0, 48.0));
}

#[test]
fn swipe_rows_keep_the_spacing_of_their_layout() {
    let mut rig = Rig::new();
    let mut rows = Vec::new();
    let mut ui = |ctx: &mut Context| {
        rows.clear();
        page(ctx, |ui| {
            ui.spacing = 12.0;
            for i in 0..3 {
                SwipeActions::new(i).show(ui, |ui, _| {
                    rows.push(ui.allocate(vec2(200.0, 40.0)));
                });
            }
            rows.push(ui.allocate(vec2(200.0, 40.0)));
        });
    };
    rig.idle(3, &mut ui);
    for (i, row) in rows.iter().enumerate() {
        assert!((row.min.y - rows[0].min.y - 52.0 * i as f32).abs() < 0.5, "row {i} is at {row:?}");
    }
}

#[test]
fn swipe_uncovers_actions_and_deletes_a_row() {
    #[derive(Default)]
    struct Seen {
        rows: Vec<u32>,
        tops: Vec<f32>,
        clicks: u32,
        read: u32,
        flags: u32,
    }
    let seen = std::cell::RefCell::new(Seen { rows: vec![1, 2, 3], ..Seen::default() });
    let mut rig = Rig::new();
    let mut ui = |ctx: &mut Context| {
        let mut s = seen.borrow_mut();
        let s = &mut *s;
        s.tops.clear();
        let mut deleted = None;
        page(ctx, |ui| {
            ui.spacing = 0.0;
            for &key in &s.rows {
                let leading = [SwipeAction::new(Icon::Mail, "Read")];
                let trailing = [
                    SwipeAction::new(Icon::Trash, "Trash").destructive(),
                    SwipeAction::new(Icon::Flag, "Flag"),
                ];
                let row = SwipeActions::new(key).leading(&leading).trailing(&trailing);
                let picked = row.show(ui, |ui, _| {
                    let rect = ui.allocate(vec2(600.0, 100.0));
                    s.tops.push(rect.min.y);
                    s.clicks += ui.interact(ui.id.with("row"), rect, Sense::Click).clicked() as u32;
                });
                s.read += (picked.leading == Some(0)) as u32;
                s.flags += (picked.trailing == Some(1)) as u32;
                if picked.trailing == Some(0) {
                    deleted = Some(key);
                }
            }
        });
        s.rows.retain(|&r| Some(r) != deleted);
    };
    rig.idle(3, &mut ui);
    let y = 200.0;
    rig.click(vec2(300.0, y), &mut ui);
    assert_eq!(seen.borrow().clicks, 1, "a click reaches the row");

    // A swipe opens the row. The next click only closes it.
    rig.drag(vec2(500.0, y), vec2(400.0, y), &mut ui);
    rig.idle(60, &mut ui);
    rig.click(vec2(300.0, y), &mut ui);
    rig.idle(60, &mut ui);
    assert_eq!(seen.borrow().clicks, 1);
    rig.click(vec2(300.0, y), &mut ui);
    assert_eq!(seen.borrow().clicks, 2, "closed again");

    // The second button from the edge, then a swipe that is taken back.
    rig.drag(vec2(500.0, y), vec2(400.0, y), &mut ui);
    rig.idle(60, &mut ui);
    rig.click(vec2(650.0 - 95.0, y - 9.0), &mut ui);
    rig.idle(60, &mut ui);
    assert_eq!(seen.borrow().flags, 1);
    rig.drag(vec2(500.0, y), vec2(490.0, y), &mut ui);
    rig.idle(60, &mut ui);

    // An upright drag leaves the row alone.
    rig.drag(vec2(300.0, 180.0), vec2(320.0, 240.0), &mut ui);
    assert_eq!((seen.borrow().read, seen.borrow().rows.len()), (0, 3));

    // Long swipes pick the action at the edge. The rows below move up.
    rig.drag(vec2(100.0, y), vec2(400.0, y), &mut ui);
    rig.idle(60, &mut ui);
    assert_eq!(seen.borrow().read, 1);
    rig.drag(vec2(640.0, y), vec2(60.0, y), &mut ui);
    assert_eq!(seen.borrow().rows, [1, 3]);
    let top = seen.borrow().tops[1];
    assert!(top > 160.0 && top <= 250.0, "moving up at {top}");
    rig.idle(60, &mut ui);
    assert_eq!(seen.borrow().tops, [50.0, 150.0]);

    // A touchpad opens a row too.
    rig.frame(&[Event::PointerMoved(vec2(300.0, y))], &mut ui);
    for _ in 0..10 {
        rig.frame(&[Event::Scroll(vec2(12.0, 0.0))], &mut ui);
    }
    rig.idle(60, &mut ui);
    rig.click(vec2(50.0 + 35.0, y - 9.0), &mut ui);
    assert_eq!(seen.borrow().read, 2);
}

#[test]
fn a_value_changed_out_of_sight_shows_in_place() {
    // A page that comes back shows what its controls are set to. Only a change
    // that can be seen moves.
    type Control = fn(&mut Ui, usize);
    let controls: [(&str, Control); 8] = [
        ("switch", |ui, v| _ = ui.toggle(&mut (v == 1), "Switch")),
        ("slider", |ui, v| _ = ui.slider(&mut (v as f32), 0.0..=1.0)),
        ("segments", |ui, v| _ = ui.segmented(&mut { v }, &["One", "Two"])),
        ("checkbox", |ui, v| _ = ui.checkbox(&mut (v == 1), "Box")),
        ("radio", |ui, v| _ = ui.radio(&mut { v }, 1, "Radio")),
        ("list", |ui, v| _ = nav_list(ui, &mut { v }, &[(Icon::Home, "One"), (Icon::Star, "Two")])),
        ("dots", |ui, v| _ = ui.add(PageDots::new(&mut { v }, 3))),
        ("progress", |ui, v| _ = ui.progress(v as f32)),
    ];
    for (name, control) in controls {
        let mut rig = Rig::new();
        rig.idle(5, &mut |ctx| page(ctx, |ui| control(ui, 0)));
        rig.idle(5, &mut |_| {});
        rig.idle(2, &mut |ctx| page(ctx, |ui| control(ui, 1)));
        assert!(!rig.ctx.wants_repaint(), "the {name} still moves when it comes back");
        rig.frame(&[], &mut |ctx| page(ctx, |ui| control(ui, 0)));
        assert!(rig.ctx.wants_repaint(), "the {name} jumps when it changes in sight");
    }
}

#[test]
fn a_switch_dragged_there_and_back_keeps_its_value() {
    let mut rig = Rig::new();
    let (mut on, at) = (true, Cell::new(Rect::default()));
    let mut ui = |ctx: &mut Context| {
        page(ctx, |ui| at.set(ui.toggle(&mut on, "").rect));
        on
    };
    let mut draw = |ctx: &mut Context| _ = ui(ctx);
    rig.idle(2, &mut draw);
    let (home, away) = (at.get().center(), at.get().center() - vec2(40.0, 0.0));
    rig.frame(&[Event::PointerMoved(home)], &mut draw);
    rig.frame(&[Event::PointerDown], &mut draw);
    for p in [away, home] {
        rig.frame(&[Event::PointerMoved(p)], &mut draw);
        rig.idle(30, &mut draw);
    }
    rig.frame(&[Event::PointerUp], &mut draw);
    rig.idle(30, &mut draw);
    assert!(ui(&mut rig.ctx), "the drag ended where it began");
}

#[test]
fn a_wheel_held_still_is_not_thrown() {
    // Frames stop while nothing moves, as in a window that waits for input.
    let mut rig = Rig::new();
    let (mut row, at) = (20, Cell::new(Rect::default()));
    let mut draw = |ctx: &mut Context| {
        page(ctx, |ui| {
            let picker = WheelPicker::new().column(WheelColumn::new(&mut row, 100, |i| i.to_string()));
            at.set(ui.add(picker).rect);
        });
    };
    rig.idle(3, &mut draw);
    let from = at.get().center();
    rig.frame(&[Event::PointerMoved(from)], &mut draw);
    rig.frame(&[Event::PointerDown], &mut draw);
    for i in 1..=8 {
        rig.frame(&[Event::PointerMoved(from - vec2(0.0, 12.0 * i as f32))], &mut draw);
    }
    let mut frames = 0;
    while rig.ctx.wants_repaint() && frames < 120 {
        rig.frame(&[], &mut draw);
        frames += 1;
    }
    assert!(frames < 120, "a wheel held still lets the window sleep");
    rig.t += 1.0;
    rig.frame(&[Event::PointerUp], &mut draw);
    rig.idle(240, &mut draw);
    assert_eq!(row, 23, "96 points are 3 rows");
}

#[test]
fn a_short_flick_closes_a_sheet_and_a_slow_pull_does_not() {
    for (speed, closes) in [(18.0, true), (1.0, false)] {
        let mut rig = Rig::new();
        let mut open = true;
        let mut draw = |ctx: &mut Context| {
            sheet(ctx, Id::new("sheet"), &mut open, 400.0, 400.0, |ui| _ = ui.label("Sheet"));
        };
        rig.idle(90, &mut draw);
        // The grip at the top of a sheet 400 points tall, 14 from the bottom.
        let grip = vec2(400.0, 600.0 - 14.0 - 400.0 + 12.0);
        rig.frame(&[Event::PointerMoved(grip)], &mut draw);
        rig.frame(&[Event::PointerDown], &mut draw);
        // 72 points down, well under a quarter of its height.
        for i in 1..=(72.0 / speed) as usize {
            rig.frame(&[Event::PointerMoved(grip + vec2(0.0, speed * i as f32))], &mut draw);
        }
        rig.frame(&[Event::PointerUp], &mut draw);
        rig.idle(60, &mut draw);
        assert_eq!(!open, closes, "at {} points per second", speed * 60.0);
    }
}

#[test]
fn a_minimized_tab_bar_is_in_reach_of_the_keyboard() {
    let mut rig = Rig::new();
    let tabs = [(Icon::Home, "Home"), (Icon::Music, "Library"), (Icon::Search, "Search")];
    let mut selected = 0;
    let mut draw = |ctx: &mut Context| {
        TabBar::new(&mut selected, &tabs).search_tab().minimized(true).show_at(
            ctx,
            Id::new("tabs"),
            vec2(400.0, 540.0),
        );
    };
    rig.idle(60, &mut draw);
    press(&mut rig, &[Key::Tab], &mut draw);
    press(&mut rig, &[Key::Tab], &mut draw);
    press(&mut rig, &[Key::Enter], &mut draw);
    assert_eq!(selected, 2);
}

#[test]
fn a_new_width_moves_no_thumb() {
    // A control that gets wider or narrower keeps its thumb in its place. A
    // layout is not a motion, so nothing trails behind the edge of a window.
    type Control = fn(&mut Ui);
    let controls: [(&str, Control); 3] = [
        ("slider", |ui| _ = ui.slider(&mut 0.8, 0.0..=1.0)),
        ("segments", |ui| {
            _ = ui.add(Segmented::new(&mut 2, &["One", "Two", "Three"]).width(ui.available_width()))
        }),
        ("tabs", |ui| {
            let tabs = [(Icon::Home, "Home"), (Icon::Music, "Library"), (Icon::Search, "Search")];
            let width = ui.available_width();
            TabBar::new(&mut 2, &tabs).max_width(width).show_at(ui.ctx, Id::new("tabs"), vec2(400.0, 540.0));
        }),
    ];
    for (name, control) in controls {
        let mut rig = Rig::new();
        let at = |rig: &mut Rig, width: f32, n: usize| {
            rig.idle(n, &mut |ctx| region(ctx, "page", rect(50.0, 50.0, width, 400.0), control));
        };
        at(&mut rig, 380.0, 60);
        assert!(!rig.ctx.wants_repaint());
        at(&mut rig, 190.0, 2);
        assert!(!rig.ctx.wants_repaint(), "the {name} trails behind its new width");
    }
}

#[test]
fn a_rising_sheet_caught_on_its_way_stays_under_the_finger() {
    let mut rig = Rig::new();
    let (mut open, top) = (true, Cell::new(0.0));
    let mut draw = |ctx: &mut Context| {
        sheet(ctx, Id::new("sheet"), &mut open, 400.0, 400.0, |ui| top.set(ui.clip.min.y));
    };
    rig.idle(9, &mut draw);
    let caught = top.get();
    assert!(caught > 250.0 && caught < 550.0, "it is on its way: {caught}");
    let grip = vec2(400.0, caught + 12.0);
    rig.frame(&[Event::PointerMoved(grip), Event::PointerDown], &mut draw);
    let mut last = top.get();
    // The finger moves up a point per frame, and the sheet with it.
    for i in 1..=30 {
        rig.frame(&[Event::PointerMoved(grip - vec2(0.0, i as f32))], &mut draw);
        assert!((top.get() - last).abs() < 25.0, "from {last} to {}", top.get());
        last = top.get();
    }
    assert!((last - (caught - 30.0)).abs() < 30.0, "{last}, caught at {caught}");
    // Let go it goes on to its place, although it is far below it.
    rig.frame(&[Event::PointerUp], &mut draw);
    rig.idle(90, &mut draw);
    assert!((top.get() - 186.0).abs() < 1.0, "{}", top.get());
    assert!(open);
}

#[test]
fn the_color_area_takes_the_arrow_keys() {
    let mut rig = Rig::new();
    let color = Cell::new(Color::from_hsv(0.6, 0.5, 0.5));
    let mut draw = |ctx: &mut Context| {
        page(ctx, |ui| {
            let mut c = color.get();
            ui.color_picker(&mut c);
            color.set(c);
        })
    };
    rig.idle(2, &mut draw);
    // To the swatch, into the picker, and to the color area.
    press(&mut rig, &[Key::Tab, Key::Enter], &mut draw);
    rig.idle(60, &mut draw);
    press(&mut rig, &[Key::Tab], &mut draw);
    press(&mut rig, &[Key::Right, Key::Right, Key::Up], &mut draw);
    let (h, s, v) = color.get().to_hsv();
    assert!((h - 0.6).abs() < 0.01 && (s - 0.55).abs() < 0.01 && (v - 0.525).abs() < 0.01, "{h} {s} {v}");
    // Black keeps the saturation for the way back.
    press(&mut rig, &[Key::Down; 30], &mut draw);
    assert_eq!(color.get().to_hex(), 0);
    press(&mut rig, &[Key::Up; 4], &mut draw);
    let (h, s, v) = color.get().to_hsv();
    assert!((h - 0.6).abs() < 0.01 && (s - 0.55).abs() < 0.01 && (v - 0.1).abs() < 0.01, "{h} {s} {v}");
}

#[test]
fn a_twelve_hour_clock_has_a_wheel_for_the_half_of_the_day() {
    let mut rig = Rig::new();
    rig.ctx.theme.dates.twelve_hour = true;
    let time = Cell::new(Time::new(17, 5));
    let mut draw = |ctx: &mut Context| {
        region(ctx, "clock", rect(50.0, 50.0, 320.0, 300.0), |ui| {
            let mut t = time.get();
            ui.add(TimePicker::new(&mut t));
            time.set(t);
        })
    };
    rig.idle(3, &mut draw);
    assert_eq!(time.get(), Time::new(17, 5));
    // The hour keeps its half of the day, and the last wheel changes it.
    press(&mut rig, &[Key::Tab, Key::Down], &mut draw);
    rig.idle(90, &mut draw);
    assert_eq!(time.get(), Time::new(18, 5));
    press(&mut rig, &[Key::Tab, Key::Tab, Key::Up], &mut draw);
    rig.idle(90, &mut draw);
    assert_eq!(time.get(), Time::new(6, 5));
}
