//! Glass containers: the glass of several widgets drawn as one surface that
//! merges, splits and morphs.
//!
//! Glass painted inside [`GlassContainer::show`] is collected and drawn when
//! the container ends. Shapes that come closer than the container's spacing
//! blend into each other like drops of liquid, and shapes further apart stay
//! as they are. Glass that joins a [`GlassContainer::union`] becomes one
//! shape around all of its members.
//!
//! Every piece of glass in a container has an identity: [`Glass::id`], else
//! the id its widget measures the backdrop with, else its place in the
//! container. Glass that appears within the spacing of glass that was
//! already there splits off it: it starts tucked inside its neighbour and
//! springs out to its place. Glass that disappears springs back into its
//! nearest neighbour. Glass further away fades in and out by thickening, the
//! way [`Glass::presence`] forms glass. What a widget paints on its glass
//! after it, such as an icon or a label, moves with the glass and fades with
//! it.
//!
//! Glass that comes within half the spacing of its neighbour forms a liquid
//! neck with it. When the two part, the neck stretches the sides that face
//! each other until it snaps, and those sides spring back with a ripple, like
//! two drops of water pulling apart.
//!
//! ```
//! # use rust_glass::prelude::*;
//! # fn f(ui: &mut Ui, editing: bool) {
//! GlassContainer::new("tools").spacing(16.0).show(ui, |ui| {
//!     ui.horizontal(|ui| {
//!         ui.add(Button::new("Share"));
//!         if editing {
//!             ui.add(Button::new("Done"));
//!         }
//!     });
//! });
//! # }
//! ```

use std::hash::Hash;

use crate::animation::{POINTS, Spring, SpringRect, Tuning};
use crate::context::{Context, Id};
use crate::geometry::{Rect, Vec2, vec2, within};
use crate::material::{Glass, GlassShape};
use crate::paint::{Collected, Collector, ImageId, Paint, ShapeInst};
use crate::ui::Ui;

/// Draws the glass of its content as one surface. See the
/// [module](self) for how glass merges and morphs inside it.
pub struct GlassContainer {
    id: Id,
    spacing: f32,
}

impl GlassContainer {
    /// Creates a container. Its id keeps the identity of its glass from frame
    /// to frame.
    pub fn new(id: impl Hash) -> Self {
        Self { id: Id::new(("glass container", Id::new(id).0)), spacing: Glass::DEFAULT_FUSE }
    }

    /// Sets how close shapes come before they start to blend, in points. The
    /// larger it is, the sooner they blend. The default is
    /// [`Glass::DEFAULT_FUSE`].
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing.max(0.0);
        self
    }

    /// Shows the content drawn by `f` and then its glass.
    pub fn show<R>(self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        let mut state: State = ui.ctx.take(self.id);
        let items = std::mem::take(&mut state.items);
        ui.ctx.paint.collect.push(Collector { items, union: None });
        let r = f(ui);
        let items = ui.ctx.paint.collect.pop().map(|c| c.items).unwrap_or_default();
        finish(ui.ctx, self.id, self.spacing, state, items);
        r
    }

    /// Joins the glass that `f` paints into one shape with the other glass of
    /// the same `id` in the enclosing container, at any distance: the shape
    /// of the first member, stretched around all of them. Glass of another
    /// material stays apart. Outside a container it paints as usual.
    pub fn union<R>(ui: &mut Ui, id: impl Hash, f: impl FnOnce(&mut Ui) -> R) -> R {
        let id = Id::new(("glass union", Id::new(id).0)).0;
        let Some(c) = ui.ctx.paint.collect.last_mut() else { return f(ui) };
        let outer = c.union.replace(id);
        let r = f(ui);
        if let Some(c) = ui.ctx.paint.collect.last_mut() {
            c.union = outer;
        }
        r
    }
}

/// What a container remembers of its glass from the frame before.
#[derive(Default)]
struct State {
    frame: u64,
    pieces: Vec<Piece>,
    bonds: Vec<Bond>,
    /// The list the glass of the next frame is collected into.
    items: Vec<Collected>,
    /// Lists kept from frame to frame, so a container that has settled
    /// allocates nothing.
    spare: Spare,
}

/// Working lists of a container, empty between frames.
#[derive(Default)]
struct Spare {
    pieces: Vec<Piece>,
    /// Lists of shape and slot indices for the pieces of the next frame.
    lists: Vec<Vec<u32>>,
    ends: Vec<u32>,
    from: Vec<bool>,
    targets: Vec<(u64, Rect)>,
    held: Vec<[Option<f32>; 4]>,
    bonds: Vec<Bond>,
    group: Vec<usize>,
}

/// One piece of glass in a container.
#[derive(Clone)]
struct Piece {
    key: u64,
    glass: Glass,
    layer: usize,
    clip: Rect,
    mask: u32,
    opacity: f32,
    /// Where the widget puts the glass.
    rect: Rect,
    /// Free slots of the layer's draw list that its glass may go into. Empty
    /// for glass that is leaving.
    slots: Vec<u32>,
    /// Where the glass is while it splits off or flows back into a
    /// neighbour.
    motion: Option<SpringRect>,
    /// How formed the glass is while it fades in or out, from 0 to 1.
    presence: Spring,
    /// Set while the glass is leaving: the neighbour it flows into, if any.
    leaving: Option<Option<u64>>,
    /// Seconds since the glass started to leave.
    gone_for: f32,
    /// How far the left, right, top and bottom sides reach out of the
    /// rectangle: a side stretches after a neighbour it parts from, and
    /// ripples once the neck between them snaps.
    sides: [Spring; 4],
    /// The shapes its widget painted on it this frame, such as its icon, as
    /// indices into the layer's shapes.
    content: Vec<u32>,
    /// A copy of that content, drawn while the glass leaves.
    kept: Vec<(ShapeInst, ImageId)>,
    /// How visible the content is, from 0 to 1, apart from the presence of
    /// the glass.
    shade: Spring,
}

/// Two pieces of glass joined by a neck.
#[derive(Clone, Copy)]
struct Bond {
    a: u64,
    b: u64,
    /// How far apart they were in the frame before, past the thinnest neck.
    apart: f32,
}

impl Piece {
    /// Where the glass is, before its sides stretch.
    fn base(&self) -> Rect {
        self.motion.as_ref().map_or(self.rect, |m| m.rect())
    }

    fn shown(&self) -> Rect {
        stretched(self.base(), &self.sides)
    }

    fn joins(&self, other: &Piece) -> bool {
        self.layer == other.layer
            && self.clip == other.clip
            && self.mask == other.mask
            && self.glass.material == other.glass.material
    }
}

/// The tuning glass fades in and out with.
const FORM: Tuning = Tuning::SMOOTH;

/// Glass that splits off its neighbour moves on this spring, the one Apple's
/// renderer uses for matched glass.
const ARRIVE: Tuning = Tuning::new(0.50, 0.70);

/// Glass that flows back into its neighbour moves on this spring.
const DEPART: Tuning = Tuning::new(0.46, 0.84);

/// Glass that flows back into its neighbour stays formed this long, in
/// seconds, before it fades.
const FADE_AFTER: f32 = 0.16;

/// The content of glass that splits off or flows back fades in and out on
/// this spring, the one Apple's renderer fades matched glass with.
const SHADE: Tuning = Tuning::new(0.28, 1.0);

/// The spring a side settles on once the neck to its neighbour snaps. It
/// bounces, so the side overshoots into the drop and back: the ripple.
const RIPPLE: Tuning = Tuning::new(0.50, 0.40);

/// Two pieces closer than this share of the spacing form a neck: the blend
/// in the shader bridges a gap up to half of its width.
const JOIN: f32 = 0.5;

/// While two pieces part, their sides stretch so the gap between them stays
/// this share of the spacing, which keeps a thin neck between them.
const NECK: f32 = 0.4;

/// A side stretches at most this share of the spacing before the neck snaps.
const STRETCH: f32 = 0.3;

/// Below this, glass that fades out is gone.
const GONE: f32 = 0.01;

fn finish(ctx: &mut Context, id: Id, spacing: f32, mut state: State, mut items: Vec<Collected>) {
    let fresh = state.frame == 0 || state.frame + 1 != ctx.frame;
    let mut s = std::mem::take(&mut state.spare);
    // The lists of the pieces before serve the pieces of this frame.
    for p in &mut state.pieces {
        s.lists.push(std::mem::take(&mut p.slots));
        s.lists.push(std::mem::take(&mut p.content));
    }
    let mut now = std::mem::take(&mut s.pieces);
    pieces(&mut now, &mut items, &ctx.paint, &mut s);

    // Glass that is still there, or new.
    for p in &mut now {
        match state.pieces.iter().position(|old| old.key == p.key) {
            Some(i) => {
                let mut old = state.pieces.swap_remove(i);
                p.motion = old.motion;
                p.presence = old.presence;
                p.sides = old.sides;
                p.shade = old.shade;
                // Reuse the memory of the copy.
                old.kept.clear();
                p.kept = old.kept;
            }
            None if !fresh => p.presence = Spring::new(0.0),
            None => {}
        }
    }
    if !fresh {
        // New glass near glass that was there splits off it. New glass next
        // to new glass that splits off follows it out of the same place.
        let from = &mut s.from;
        from.clear();
        from.extend(now.iter().map(|p| p.presence.value > 0.0 || p.motion.is_some()));
        let mut found = true;
        while found {
            found = false;
            for i in 0..now.len() {
                if from[i] {
                    continue;
                }
                if let Some(j) = nearest(&now, i, spacing, |j| from[j]) {
                    now[i].motion = Some(SpringRect::new(tucked(now[i].rect, now[j].base())));
                    now[i].presence = Spring::new(1.0);
                    now[i].shade = Spring::new(0.0);
                    from[i] = true;
                    found = true;
                }
            }
        }
    }
    // Glass that is gone flows into the nearest glass that stays, through
    // gone neighbours that flow there too, or else fades out.
    let mut leaving = std::mem::take(&mut state.pieces);
    if fresh {
        leaving.clear();
    }
    let mut found = true;
    while found {
        found = false;
        for i in 0..leaving.len() {
            if leaving[i].leaving.is_some() {
                continue;
            }
            let rect = leaving[i].base();
            let stays = now.iter().filter(|o| o.joins(&leaving[i])).map(|o| (o.rect.distance(&rect), o.key));
            let through = leaving
                .iter()
                .filter(|o| o.joins(&leaving[i]))
                .filter_map(|o| Some((o.base().distance(&rect), o.leaving.flatten()?)));
            let into = stays.chain(through).filter(|c| c.0 < spacing).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, key)) = into {
                let p = &mut leaving[i];
                p.motion.get_or_insert_with(|| SpringRect::new(rect));
                p.leaving = Some(Some(key));
                found = true;
            }
        }
    }
    for p in &mut leaving {
        p.leaving.get_or_insert(None);
    }

    // Motion.
    let (arrive, depart) = (ctx.tuning(ARRIVE), ctx.tuning(DEPART));
    let (form, ripple, shade) = (ctx.tuning(FORM), ctx.tuning(RIPPLE), ctx.tuning(SHADE));
    let dt = ctx.dt;
    let mut moving = false;
    for p in &mut now {
        moving |= p.shade.step(1.0, shade, dt);
        if let Some(m) = &mut p.motion {
            if m.step_within(p.rect, arrive, arrive, dt, POINTS) {
                moving = true;
            } else {
                p.motion = None;
            }
        }
        moving |= p.presence.step(1.0, form, dt);
    }
    let targets = &mut s.targets;
    targets.clear();
    targets.extend(now.iter().map(|p| (p.key, p.base())));
    leaving.retain_mut(|p| {
        p.gone_for += dt;
        if p.shade.value > 0.0 {
            moving |= p.shade.step(0.0, shade, dt);
        }
        let into = p.leaving.flatten().and_then(|k| targets.iter().find(|t| t.0 == k).map(|t| t.1));
        match (&mut p.motion, into) {
            (Some(m), Some(to)) => {
                // Springs into the neighbour until it is part of it.
                let going = m.step_within(tucked(p.rect, to), depart, depart, dt, POINTS);
                let formed =
                    p.gone_for < FADE_AFTER || (p.presence.step(0.0, form, dt) && p.presence.value > GONE);
                moving |= going || formed;
                going || formed
            }
            _ => {
                // The neighbour went away too, or there was none: fade out.
                p.leaving = Some(None);
                let going = p.presence.step(0.0, form, dt) && p.presence.value > GONE;
                moving |= going;
                going
            }
        }
    });

    // Necks: the sides of two pieces that part stretch after each other
    // until the neck between them snaps, then ripple back.
    let reach = if ctx.theme.reduce_motion { 0.0 } else { STRETCH * spacing };
    let count = now.len() + leaving.len();
    let (held, bonds) = (&mut s.held, &mut s.bonds);
    held.clear();
    held.resize(count, [None; 4]);
    bonds.clear();
    {
        let n = now.len();
        let at = |i: usize| if i < n { &now[i] } else { &leaving[i - n] };
        for i in 0..count {
            for j in i + 1..count {
                if !at(i).joins(at(j)) {
                    continue;
                }
                let (a, b) = (at(i).base(), at(j).base());
                let gap = a.distance(&b);
                let apart = gap - NECK * spacing;
                let (ka, kb) = (at(i).key, at(j).key);
                let before =
                    state.bonds.iter().find(|o| (o.a == ka && o.b == kb) || (o.a == kb && o.b == ka));
                let bonded = match before {
                    None => gap < JOIN * spacing,
                    // A neck holds while it closes, and while it stretches
                    // no further than the sides reach.
                    Some(o) => apart * 0.5 <= reach && (apart > o.apart + 1e-4 || gap < JOIN * spacing),
                };
                if !bonded {
                    continue;
                }
                bonds.push(Bond { a: ka, b: kb, apart });
                if before.is_some() && apart > 0.0 && reach > 0.0 {
                    for (k, side) in [(i, facing(a, b)), (j, facing(b, a))] {
                        let h = &mut held[k][side];
                        *h = Some(h.unwrap_or(0.0).max(apart * 0.5));
                    }
                }
            }
        }
    }
    for (p, held) in now.iter_mut().chain(leaving.iter_mut()).zip(held.iter()) {
        for (s, h) in p.sides.iter_mut().zip(held) {
            match *h {
                Some(v) => {
                    // Follows the neighbour, and keeps its speed for the snap.
                    s.velocity = if dt > 0.0 { (v - s.value) / dt } else { 0.0 };
                    moving |= v != s.value;
                    s.value = v;
                }
                None => moving |= s.step_within(0.0, ripple, dt, POINTS),
            }
        }
    }
    std::mem::swap(&mut state.bonds, bonds);
    if moving {
        ctx.request_repaint();
    }
    carry_content(ctx, &mut now, &leaving);

    // Glass that comes close blends into one draw.
    let n = now.len();
    let at = |i: usize| if i < n { &now[i] } else { &leaving[i - n] };
    let group = &mut s.group;
    group.clear();
    group.extend(0..count);
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for i in 0..count {
        for j in i + 1..count {
            if at(i).joins(at(j)) && at(i).shown().distance(&at(j).shown()) < spacing {
                let (a, b) = (root(group, i), root(group, j));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    for i in 0..count {
        group[i] = root(group, i);
    }
    let group = &*group;
    for i in (0..count).filter(|&i| group[i] == i) {
        draw(ctx, (i..count).filter(|&j| group[j] == i).map(at), spacing);
    }

    state.frame = ctx.frame;
    now.append(&mut leaving);
    state.pieces = now;
    s.pieces = leaving;
    items.clear();
    state.items = items;
    state.spare = s;
    ctx.set(id, state);
}

/// Moves the content of every piece with its glass and fades it with the
/// glass, and draws the content of glass that is leaving from its copy.
fn carry_content(ctx: &mut Context, now: &mut [Piece], leaving: &[Piece]) {
    let ppp = ctx.paint.ppp;
    let shift = |s: &mut ShapeInst, by: Vec2, alpha: f32| {
        for (i, v) in s.rect.iter_mut().enumerate() {
            *v += if i % 2 == 0 { by.x } else { by.y };
        }
        s.color[3] *= alpha;
        s.color2[3] *= alpha;
    };
    for p in now.iter_mut() {
        let layer = &mut ctx.paint.layers[p.layer];
        p.kept.extend(p.content.iter().map(|&i| (layer.shapes[i as usize], layer.image_of(i))));
        let by = (p.shown().center() - p.rect.center()) * ppp;
        let alpha = (p.shade.value * p.presence.value).clamp(0.0, 1.0);
        if by == Vec2::ZERO && alpha >= 1.0 {
            continue;
        }
        for &i in &p.content {
            shift(&mut layer.shapes[i as usize], by, alpha);
        }
    }
    for p in leaving {
        let alpha = (p.shade.value * p.presence.value).clamp(0.0, 1.0);
        if alpha <= 0.002 || p.kept.is_empty() {
            continue;
        }
        let by = (p.shown().center() - p.rect.center()) * ppp;
        let mut painter = ctx.painter(p.layer, p.clip);
        for &(s, image) in &p.kept {
            let mut s = s;
            shift(&mut s, by, alpha);
            painter.push(s, image);
        }
    }
}

/// The side of `a` that faces `b`: 0 left, 1 right, 2 top, 3 bottom. It is
/// on the axis along which they lie furthest apart.
fn facing(a: Rect, b: Rect) -> usize {
    let gx = (b.min.x - a.max.x).max(a.min.x - b.max.x);
    let gy = (b.min.y - a.max.y).max(a.min.y - b.max.y);
    let d = b.center() - a.center();
    if gx >= gy { usize::from(d.x > 0.0) } else { 2 + usize::from(d.y > 0.0) }
}

/// Where glass of `rect` hides inside its neighbour `into`: no larger than
/// the neighbour, against the side that faces `rect`.
fn tucked(rect: Rect, into: Rect) -> Rect {
    let size = rect.size().min(into.size());
    let half = size * 0.5;
    let c = rect.center();
    let mut at = vec2(
        within(c.x, into.min.x + half.x, into.max.x - half.x),
        within(c.y, into.min.y + half.y, into.max.y - half.y),
    );
    match facing(into, rect) {
        0 => at.x = into.min.x + half.x,
        1 => at.x = into.max.x - half.x,
        2 => at.y = into.min.y + half.y,
        _ => at.y = into.max.y - half.y,
    }
    Rect::from_center_size(at, size)
}

/// `rect` with its sides moved out by `sides`. Like a drop it keeps its
/// area: stretched one way, it gets thinner the other way.
fn stretched(rect: Rect, sides: &[Spring; 4]) -> Rect {
    let [l, r, t, b] = sides.map(|s| s.value);
    if l == 0.0 && r == 0.0 && t == 0.0 && b == 0.0 {
        return rect;
    }
    let out = Rect { min: rect.min - vec2(l, t), max: rect.max + vec2(r, b) };
    let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
    let (ow, oh) = (out.width().max(1.0), out.height().max(1.0));
    Rect::from_center_size(out.center(), vec2(ow * h / oh, oh * w / ow))
}

/// Turns what the container collected into pieces, with unions joined and
/// every piece given its key.
fn pieces(out: &mut Vec<Piece>, items: &mut Vec<Collected>, paint: &Paint, spare: &mut Spare) {
    // Content goes up to the next glass on the same layer, or to the end.
    let ends = &mut spare.ends;
    ends.clear();
    ends.extend((0..items.len()).map(|i| {
        let l = items[i].layer;
        let next = items[i + 1..].iter().find(|o| o.layer == l).map(|o| o.content);
        next.unwrap_or(paint.layers[l].shapes.len() as u32)
    }));
    let mut list = || {
        let mut l = spare.lists.pop().unwrap_or_default();
        l.clear();
        l
    };
    out.clear();
    for (index, c) in items.drain(..).enumerate() {
        // Shapes painted after the glass and inside it belong to it.
        let inside = c.glass.bounds().expand(2.0);
        let ppp = paint.ppp;
        let shapes = &paint.layers[c.layer].shapes;
        let content = (c.content..ends[index]).filter(|&i| {
            let r = shapes[i as usize].rect;
            inside.contains(vec2(r[0] + r[2], r[1] + r[3]) * (0.5 / ppp))
        });
        if let Some(u) = c.union
            && let Some(p) = out
                .iter_mut()
                .find(|p| p.key == u && p.layer == c.layer && p.glass.material == c.glass.material)
        {
            // One shape of the first member's kind around every member.
            let rect = p.rect.union(c.glass.bounds());
            p.rect = rect;
            let first = p.glass.shapes[0];
            p.glass.shapes.clear();
            p.glass.shapes.push(GlassShape { rect, ..first });
            p.slots.push(c.slot);
            p.content.extend(content);
            p.glass.brightness = p.glass.brightness.max(c.glass.brightness);
            p.glass.glow = strongest(p.glass.glow, c.glass.glow);
            continue;
        }
        let mut key = c.union.or(c.glass.id.map(|i| i.0)).or(c.glass.stat_key).unwrap_or(index as u64);
        // The same widget may paint more than one piece.
        while out.iter().any(|p| p.key == key) {
            key = Id(key).with("again").0;
        }
        let mut glass = c.glass;
        if c.union.is_some() {
            let rect = glass.bounds();
            let first = glass.shapes[0];
            glass.shapes.clear();
            glass.shapes.push(GlassShape { rect, ..first });
        }
        let mut slots = list();
        slots.push(c.slot);
        let mut owned = list();
        owned.extend(content);
        out.push(Piece {
            key,
            rect: glass.bounds(),
            glass,
            layer: c.layer,
            clip: c.clip,
            mask: c.mask,
            opacity: c.opacity,
            slots,
            motion: None,
            presence: Spring::new(1.0),
            leaving: None,
            gone_for: 0.0,
            sides: [Spring::new(0.0); 4],
            content: owned,
            kept: Vec::new(),
            shade: Spring::new(1.0),
        });
    }
}

/// The piece nearest to piece `i` within `spacing` that `eligible` allows,
/// measured where the widgets put them.
fn nearest(pieces: &[Piece], i: usize, spacing: f32, eligible: impl Fn(usize) -> bool) -> Option<usize> {
    let r = pieces[i].rect;
    (0..pieces.len())
        .filter(|&j| j != i && eligible(j) && pieces[j].joins(&pieces[i]))
        .map(|j| (j, pieces[j].rect.distance(&r)))
        .filter(|&(_, d)| d < spacing)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(j, _)| j)
}

fn strongest(a: Option<(Vec2, f32)>, b: Option<(Vec2, f32)>) -> Option<(Vec2, f32)> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if y.1 > x.1 { y } else { x }),
        (x, y) => x.or(y),
    }
}

/// The glass of a piece as it is drawn this frame.
fn shown_glass(p: &Piece) -> Glass {
    let mut g = p.glass.clone();
    let shown = p.shown();
    if shown != p.rect {
        // Every shape keeps its place inside the piece as the piece moves.
        let (from, to) = (p.rect, shown);
        let size = from.size().max(Vec2::splat(1.0));
        let scale = vec2(to.width() / size.x, to.height() / size.y);
        let at = |p: Vec2| to.min + vec2((p.x - from.min.x) * scale.x, (p.y - from.min.y) * scale.y);
        for s in g.shapes.iter_mut() {
            let (min, max) = (at(s.rect.min), at(s.rect.max));
            s.rect = Rect { min, max };
        }
    }
    g.presence *= p.presence.value.clamp(0.0, 1.0);
    g
}

/// Draws a group of pieces that blend: one piece as it is, several as one
/// glass element in the earliest slot any of them kept free.
fn draw<'a>(ctx: &mut Context, members: impl Iterator<Item = &'a Piece> + Clone, spacing: f32) {
    let Some(first) = members.clone().next() else { return };
    let lead = members.clone().filter(|p| !p.slots.is_empty()).min_by_key(|p| p.slots[0]).unwrap_or(first);
    let mut glass = shown_glass(lead);
    if members.clone().nth(1).is_some() {
        // Where shapes lie over each other their outlines face the same way,
        // so the blend in the shader leaves them as they are and only
        // bridges the gaps between them.
        glass.fuse = spacing;
        let mut presence = glass.presence;
        for p in members.filter(|p| !std::ptr::eq(*p, lead)) {
            let g = shown_glass(p);
            glass.shapes.extend(g.shapes.iter().copied());
            presence = presence.max(g.presence);
            glass.brightness = glass.brightness.max(g.brightness);
            glass.glow = strongest(glass.glow, g.glow);
        }
        glass.presence = presence;
    }
    let slot = lead.slots.iter().copied().min();
    if let Some(outer) = ctx.paint.collect.last_mut() {
        // Inside another container: hand the result on.
        let slot = match slot {
            Some(s) => s,
            None => ctx.paint.layers[lead.layer].reserve_glass(),
        };
        outer.items.push(Collected {
            glass,
            layer: lead.layer,
            slot,
            clip: lead.clip,
            mask: lead.mask,
            opacity: lead.opacity,
            union: outer.union,
            content: ctx.paint.layers[lead.layer].shapes.len() as u32,
        });
        return;
    }
    let mut painter = ctx.painter(lead.layer, lead.clip);
    painter.mask = lead.mask;
    painter.opacity = lead.opacity;
    match slot {
        Some(s) => painter.glass_into(s, &glass),
        None => painter.glass(&glass),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::geometry::{rect, vec2};
    use crate::material::Corner;
    use crate::widgets::panel::region;

    /// Draws glass at `rects` inside a container of spacing 12, the rects with
    /// a union id joined, and returns the glass draws of the frame as their
    /// shapes and presence.
    fn frame(ctx: &mut Context, rects: &[(u64, Rect, Option<u64>)]) -> Vec<(Vec<Rect>, f32)> {
        let t = ctx.time + 1.0 / 60.0;
        ctx.begin_frame(vec2(800.0, 600.0), 1.0, t, &[]);
        region(ctx, "page", rect(0.0, 0.0, 800.0, 600.0), |ui| {
            GlassContainer::new("c").spacing(12.0).show(ui, |ui| {
                for &(id, r, union) in rects {
                    let m = ui.ctx.theme.regular;
                    let g = Glass::new(r, Corner::Capsule, m).id(id);
                    match union {
                        Some(u) => GlassContainer::union(ui, u, |ui| ui.painter().glass(&g)),
                        None => ui.painter().glass(&g),
                    }
                    // Its content: a dot in the middle.
                    ui.painter().fill(Rect::from_center_size(r.center(), vec2(4.0, 4.0)), 0.0, Color::BLACK);
                }
            });
        });
        ctx.end_frame();
        let d = &ctx.paint.data;
        d.glasses
            .iter()
            .map(|g| {
                let shapes = d.gshapes[g.shape_start as usize..(g.shape_start + g.shape_count) as usize]
                    .iter()
                    .map(|s| {
                        Rect::from_center_size(
                            vec2(s.center[0], s.center[1]),
                            vec2(s.half[0], s.half[1]) * 2.0,
                        )
                    })
                    .collect();
                (shapes, g.opacity)
            })
            .collect()
    }

    fn near(a: Rect, b: Rect) -> bool {
        (a.min - b.min).length() < 0.5 && (a.max - b.max).length() < 0.5
    }

    const A: Rect = rect(100.0, 100.0, 44.0, 44.0);
    const NEXT: Rect = rect(150.0, 100.0, 44.0, 44.0);
    const FAR: Rect = rect(400.0, 100.0, 44.0, 44.0);

    #[test]
    fn far_glass_stays_apart_and_close_glass_blends() {
        let mut ctx = Context::new();
        let drawn = frame(&mut ctx, &[(1, A, None), (2, FAR, None)]);
        assert_eq!(drawn.len(), 2);
        assert!(drawn.iter().all(|d| d.0.len() == 1 && d.1 == 1.0));
        let drawn = frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].0.len(), 2);
    }

    #[test]
    fn a_union_is_one_shape_around_its_members() {
        let mut ctx = Context::new();
        let drawn = frame(&mut ctx, &[(1, A, Some(9)), (2, FAR, Some(9))]);
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].0.len(), 1);
        assert!(near(drawn[0].0[0], A.union(FAR)));
    }

    #[test]
    fn new_glass_splits_off_its_neighbour() {
        let mut ctx = Context::new();
        frame(&mut ctx, &[(1, A, None)]);
        let drawn = frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        // It starts tucked inside the glass it comes from.
        assert_eq!(drawn.len(), 1);
        let b = drawn[0].0[1];
        assert!(A.contains(b.center()));
        for _ in 0..150 {
            frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        }
        let drawn = frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        assert!(near(drawn[0].0[1], NEXT));
        assert!(!ctx.wants_repaint());
    }

    /// The dots drawn in the frame: their centers and opacity.
    fn dots(ctx: &Context) -> Vec<(Vec2, f32)> {
        let shapes = ctx.paint.data.shapes.iter();
        let dots = shapes.filter(|s| (s.rect[2] - s.rect[0] - 4.0).abs() < 0.01);
        dots.map(|s| (vec2(s.rect[0] + s.rect[2], s.rect[1] + s.rect[3]) * 0.5, s.color[3])).collect()
    }

    #[test]
    fn content_moves_and_fades_with_its_glass() {
        let mut ctx = Context::new();
        frame(&mut ctx, &[(1, A, None)]);
        frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        // The dot of the new glass starts inside A, hidden, and follows it out.
        let d = dots(&ctx);
        assert_eq!(d.len(), 2);
        assert!(A.contains(d[1].0) && d[1].1 < 0.5);
        for _ in 0..150 {
            frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        }
        let d = dots(&ctx);
        assert!((d[1].0 - NEXT.center()).length() < 0.01 && d[1].1 == 1.0);
        // Gone: its dot is still drawn while the glass flows back, then not.
        frame(&mut ctx, &[(1, A, None)]);
        assert_eq!(dots(&ctx).len(), 2);
        for _ in 0..150 {
            frame(&mut ctx, &[(1, A, None)]);
        }
        assert_eq!(dots(&ctx).len(), 1);
        // Far glass fades its content in with its glass.
        frame(&mut ctx, &[(1, A, None), (3, FAR, None)]);
        let d = dots(&ctx);
        assert!((d[1].0 - FAR.center()).length() < 0.01 && d[1].1 < 0.5);
    }

    #[test]
    fn glass_at_rest_keeps_its_shape() {
        // Within the spacing but further apart than half of it: no neck and
        // no pull towards each other.
        let mut ctx = Context::new();
        let b = A.translate(vec2(A.width() + 8.0, 0.0));
        for _ in 0..3 {
            let drawn = frame(&mut ctx, &[(1, A, None), (2, b, None)]);
            assert!(near(drawn[0].0[0], A) && near(drawn[0].0[1], b));
        }
        assert!(!ctx.wants_repaint());
    }

    #[test]
    fn parting_glass_stretches_snaps_and_ripples() {
        let mut ctx = Context::new();
        let at = |gap: f32| A.translate(vec2(A.width() + gap, 0.0));
        // The side of the moving glass that faces A, against where it is put.
        let side = |drawn: &[(Vec<Rect>, f32)], b: Rect| {
            let shapes = drawn.iter().flat_map(|d| d.0.iter());
            let s = shapes.min_by(|x, y| {
                (x.center() - b.center()).length().total_cmp(&(y.center() - b.center()).length())
            });
            b.min.x - s.unwrap().min.x
        };
        frame(&mut ctx, &[(1, A, None), (2, at(2.0), None)]);
        let (mut stretched, mut gap) = (0.0f32, 2.0);
        while gap < 20.0 {
            gap += 0.5;
            let drawn = frame(&mut ctx, &[(1, A, None), (2, at(gap), None)]);
            stretched = stretched.max(side(&drawn, at(gap)));
        }
        assert!(stretched > 1.0, "the side follows A while the neck holds");
        let mut rippled = 0.0f32;
        for _ in 0..150 {
            let drawn = frame(&mut ctx, &[(1, A, None), (2, at(gap), None)]);
            rippled = rippled.min(side(&drawn, at(gap)));
        }
        assert!(rippled < -0.1, "the side springs back past its place");
        let drawn = frame(&mut ctx, &[(1, A, None), (2, at(gap), None)]);
        assert_eq!(side(&drawn, at(gap)), 0.0);
        assert!(!ctx.wants_repaint());
    }

    #[test]
    fn far_glass_forms_and_fades() {
        let mut ctx = Context::new();
        frame(&mut ctx, &[(1, A, None)]);
        let drawn = frame(&mut ctx, &[(1, A, None), (2, FAR, None)]);
        assert_eq!(drawn.len(), 2);
        assert!(drawn[1].1 < 0.5);
        for _ in 0..90 {
            frame(&mut ctx, &[(1, A, None), (2, FAR, None)]);
        }
        let drawn = frame(&mut ctx, &[(1, A, None), (2, FAR, None)]);
        assert!(near(drawn[1].0[0], FAR) && drawn[1].1 > 0.99);
        // Gone: it fades where it was, then is no longer drawn.
        let drawn = frame(&mut ctx, &[(1, A, None)]);
        assert_eq!(drawn.len(), 2);
        assert!(near(drawn[1].0[0], FAR) && drawn[1].1 < 1.0);
        for _ in 0..90 {
            frame(&mut ctx, &[(1, A, None)]);
        }
        assert_eq!(frame(&mut ctx, &[(1, A, None)]).len(), 1);
    }

    #[test]
    fn gone_glass_flows_into_its_neighbour() {
        let mut ctx = Context::new();
        for _ in 0..3 {
            frame(&mut ctx, &[(1, A, None), (2, NEXT, None)]);
        }
        let drawn = frame(&mut ctx, &[(1, A, None)]);
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].0.len(), 2);
        let mut frames = 0;
        while frame(&mut ctx, &[(1, A, None)])[0].0.len() == 2 {
            frames += 1;
            assert!(frames < 120, "never merged");
        }
    }

    #[test]
    fn glass_outside_a_container_is_unchanged() {
        let mut ctx = Context::new();
        frame(&mut ctx, &[(1, A, None), (2, FAR, None)]);
        let inside: Vec<_> = ctx.paint.data.glasses.iter().map(|g| bytemuck::bytes_of(g).to_vec()).collect();
        let t = ctx.time + 1.0 / 60.0;
        ctx.begin_frame(vec2(800.0, 600.0), 1.0, t, &[]);
        region(&mut ctx, "page", rect(0.0, 0.0, 800.0, 600.0), |ui| {
            for (id, r) in [(1u64, A), (2, FAR)] {
                let m = ui.ctx.theme.regular;
                ui.painter().glass(&Glass::new(r, Corner::Capsule, m).id(id));
            }
        });
        ctx.end_frame();
        let outside: Vec<_> = ctx.paint.data.glasses.iter().map(|g| bytemuck::bytes_of(g).to_vec()).collect();
        assert_eq!(inside, outside);
    }
}
