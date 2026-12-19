use super::*;
use rust_glass::winit::{dpi::LogicalSize, window::WindowLevel};

pub(super) struct Pip {
    placement: WINDOWPLACEMENT,
    fullscreen: bool,
    drag: Option<(i32, i32)>,
    source: (u32, u32),
    edge: f32,
}

fn fit((w, h): (u32, u32), edge: f32, work: RECT, anchor: (i32, i32)) -> RECT {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let scale = (edge / w.max(h))
        .min((work.right - work.left) as f32 / w)
        .min((work.bottom - work.top) as f32 / h);
    let (width, height) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let left = (anchor.0 - width).clamp(work.left, work.right - width);
    let top = (anchor.1 - height).clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

impl Receiver {
    pub(super) fn enter_pip(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if self.hwnd == 0 || self.video_shown.is_none() {
            return;
        }
        let fullscreen = self.fullscreen;
        if fullscreen {
            self.toggle_fullscreen();
        }
        self.remember_placement(true);
        let mut placement = WINDOWPLACEMENT::default();
        placement.length = std::mem::size_of_val(&placement) as u32;
        if unsafe { GetWindowPlacement(self.hwnd as HWND, &mut placement) } == 0 {
            if fullscreen {
                self.toggle_fullscreen();
            }
            return;
        }
        self.pip = Some(Pip {
            placement,
            fullscreen,
            drag: None,
            source: (0, 0),
            edge: 448.0,
        });
        window.set_maximized(false);
        window.set_min_inner_size(None::<LogicalSize<f64>>);
        window.set_resizable(false);
        window.set_decorations(false);
        window.set_window_level(WindowLevel::AlwaysOnTop);
        self.set_cursor_hidden(false);
        self.position_pip(0.0);
    }

    pub(super) fn leave_pip(&mut self) {
        let (Some(pip), Some(window)) = (self.pip.take(), self.window.clone()) else {
            return;
        };
        window.set_window_level(WindowLevel::Normal);
        window.set_decorations(true);
        window.set_resizable(true);
        window.set_min_inner_size(Some(LogicalSize::new(640.0, 560.0)));
        unsafe {
            SetWindowPlacement(self.hwnd as HWND, &pip.placement);
        }
        if pip.fullscreen {
            self.toggle_fullscreen();
        }
    }

    fn position_pip(&mut self, scroll: f32) {
        let (Some(pip), Some(window)) = (&mut self.pip, &self.window) else {
            return;
        };
        let source = {
            let m = lock(&self.model);
            let (w, h) = m.source_size;
            if m.rotation.is_multiple_of(180) {
                (w, h)
            } else {
                (h, w)
            }
        };
        if source.0 == 0 || source.1 == 0 || (source == pip.source && scroll == 0.0) {
            return;
        }
        let hwnd = self.hwnd as HWND;
        unsafe {
            let mut work = MONITORINFO::default();
            work.cbSize = std::mem::size_of_val(&work) as u32;
            let mut r = RECT::default();
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut work) == 0
                || GetWindowRect(hwnd, &mut r) == 0
            {
                return;
            }
            let work = work.rcWork;
            let dpi = window.scale_factor() as f32;
            let margin = (18.0 * dpi).round() as i32;
            let anchor = if pip.source == (0, 0) {
                (work.right - margin, work.bottom - margin)
            } else {
                (r.right, r.bottom)
            };
            pip.edge = (pip.edge + scroll * 0.75).clamp(288.0, 900.0);
            let dst = fit(source, pip.edge * dpi, work, anchor);
            if SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                dst.left,
                dst.top,
                dst.right - dst.left,
                dst.bottom - dst.top,
                SWP_NOACTIVATE,
            ) != 0
            {
                pip.source = source;
            }
        }
    }

    pub(super) fn pip_controls(&mut self, ctx: &mut Context, actions: &mut Vec<Action>) {
        self.position_pip(ctx.input.scroll.y);
        let side = ctx.theme.control_height + 8.0;
        let bar = Rect::from_min_size(vec2(ctx.screen.max.x - side - 8.0, 8.0), vec2(side, side));
        let over = ctx.input.pointer.is_some_and(|p| bar.contains(p));
        let pip = self.pip.as_mut().unwrap();
        let hwnd = self.hwnd as HWND;
        if !ctx.input.down {
            pip.drag = None;
        } else if ctx.input.pressed && !over {
            pip.drag = ctx.input.pointer.map(|p| {
                (
                    (p.x * ctx.pixels_per_point) as i32,
                    (p.y * ctx.pixels_per_point) as i32,
                )
            });
        }
        if let Some((dx, dy)) = pip.drag {
            if ctx.input.delta != Vec2::ZERO {
                let mut pt = POINT::default();
                unsafe {
                    if GetCursorPos(&mut pt) != 0 {
                        SetWindowPos(
                            hwnd,
                            ptr::null_mut(),
                            pt.x - dx,
                            pt.y - dy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                    }
                }
            }
            return;
        }
        if ctx.input.pointer.is_none() {
            return;
        }
        let remaining = CHROME_IDLE - (ctx.time - self.activity);
        if !over && remaining <= 0.0 {
            return;
        }
        if remaining > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(remaining + 0.02));
        }
        Panel::new("pip return", bar)
            .corner(Corner::Capsule)
            .material(ctx.theme.clear)
            .padding(4.0)
            .adaptive()
            .show(ctx, |ui| {
                let button = ui.icon_button(Icon::Window);
                if button.clicked() {
                    actions.push(Action::Pip);
                }
                button.on_hover_text(ui, tr("pip_return"));
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pip_follows_rotation_on_secondary_monitor() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let r = fit((1206, 2622), 448.0, work, (-18, 1022));
        assert_eq!((r.left, r.top, r.right, r.bottom), (-224, 574, -18, 1022));
        let r = fit((2622, 1206), 448.0, work, (-1820, 120));
        assert_eq!((r.left, r.top, r.right, r.bottom), (-1920, 0, -1472, 206));
    }
}
