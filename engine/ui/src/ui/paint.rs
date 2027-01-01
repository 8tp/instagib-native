//! Walks the laid-out nodes, records the picture and notes what the pointer can hit.

use super::id::Id;
use super::layout::NONE;
use super::node::{Content, Deco, Fx};
use super::respond::Hit;
use super::{Ghost, Leaving, Level, Place, Side, Ui};
use crate::color::Color;
use crate::draw::Painter;
use crate::draw::list::DrawList;
use crate::geom::{Affine, Corners, Rect, Vec2, rect, vec2};
use crate::motion::{Motion, Transition};
use crate::theme;

/// Where the walk is: what encloses the node being painted.
#[derive(Clone, Copy)]
struct At {
    hit: Option<u32>,
    root: u32,
    level: Level,
    /// The scroll offset of the enclosing scroll boxes, so gliding ignores scrolling.
    scrolled: Vec2,
}

impl Ui {
    pub(super) fn paint(&mut self) {
        std::mem::swap(&mut self.list, &mut self.last_list);
        self.list.clear_with_room();
        self.written.iter_mut().for_each(Vec::clear);
        self.hits.clear();
        self.hit_roots.clear();
        self.modal_root = 0;
        self.modal = None;
        let mut leaving = std::mem::take(&mut self.leaving);
        self.collect_ghosts(&mut leaving);
        leaving.clear();
        self.leaving = leaving;

        let mut order: [Option<usize>; 32] = [None; 32];
        let n = self.sort_roots(&mut order);
        let mut level = Level::Screen;
        for (i, root) in order[..n].iter().flatten().enumerate() {
            let r = self.roots[*root];
            if r.level != level {
                self.paint_ghosts(level, r.level);
                level = r.level;
            }
            let id = self.nodes[r.node as usize].id;
            self.hit_roots.push(id);
            if r.modal {
                self.modal_root = i as u32;
                self.modal = Some(id);
            }
            let origin = self.root_origin(r.node, r.place);
            let at = At {
                hit: None,
                root: i as u32,
                level: r.level,
                scrolled: Vec2::ZERO,
            };
            self.paint_node(r.node, origin, at);
        }
        self.paint_ghosts(level, Level::Tooltip);
        self.paint_ghosts(Level::Tooltip, Level::Tooltip);
    }

    /// Roots by level, in the order they were made within one level. Returns how many.
    fn sort_roots(&self, order: &mut [Option<usize>; 32]) -> usize {
        let mut n = 0;
        for level in [
            Level::Screen,
            Level::Dialog,
            Level::Popover,
            Level::Toast,
            Level::Tooltip,
        ] {
            for (i, _) in self
                .roots
                .iter()
                .enumerate()
                .filter(|(_, r)| r.level == level)
            {
                if n < order.len() {
                    order[n] = Some(i);
                    n += 1;
                }
            }
        }
        n
    }

    fn root_origin(&self, node: u32, place: Place) -> Vec2 {
        let size = self.tree.placed[node as usize].size();
        let win = self.window();
        let free = win - size;
        let keep = |p: Vec2| vec2(p.x.min(free.x).max(0.0), p.y.min(free.y).max(0.0));
        match place {
            Place::Window => Vec2::ZERO,
            Place::At(p) => keep(p),
            Place::Beside {
                anchor,
                side,
                align,
                gap,
            } => {
                let a = self.states.get(&anchor).map_or(Rect::ZERO, |s| s.rect);
                keep(beside(a, size, side, align, gap, win))
            }
        }
    }

    fn painter(&mut self) -> Painter<'_> {
        Painter {
            list: &mut self.list,
            res: &mut self.res,
            scale: self.scale,
            now: self.now,
        }
    }

    fn paint_node(&mut self, i: u32, origin: Vec2, mut at: At) {
        let placed = self.tree.placed[i as usize];
        let r = placed.translate(origin);
        let node = &self.nodes[i as usize];
        let (id, flags, content, cursor, named) =
            (node.id, node.flags, node.content, node.cursor, node.named);
        let deco = node.deco.map(|d| self.decos[d as usize]);
        let fx = node.fx.map(|f| self.fx[f as usize]);
        if fx.is_none() && !flags.any() && !named && self.off_screen(r, i) {
            return;
        }
        let from = self.list.mark();
        let tracked = named || flags.any() || fx.is_some();
        let fresh = tracked && self.track(id, r);
        let pushed = fx.is_some_and(|fx| self.push_fx(id, &fx, r, fresh, at.scrolled));
        let scroll = fx.map_or([false; 2], |f| f.scroll);
        if flags.any() || scroll != [false; 2] {
            let corners = deco.map_or(Corners::SQUARE, |d| d.corners);
            let ctx = self.list.ctx();
            self.hits.push(Hit {
                id,
                parent: at.hit,
                rect: r,
                corners,
                ctx,
                flags,
                scroll,
                cursor,
                root: at.root,
            });
            at.hit = Some(self.hits.len() as u32 - 1);
        }
        if let Some(d) = &deco {
            self.paint_box(r, d);
        }
        self.paint_content(content, r);
        self.note_words(content, r);
        self.paint_children(
            i,
            id,
            r,
            fx.as_ref(),
            deco.map_or(Corners::SQUARE, |d| d.corners),
            at,
        );
        if self.focus == Some(id) && self.focus_ring && !flags.quiet_focus {
            self.paint_ring(r, deco.as_ref(), flags.inner_ring);
        }
        if let Some(fx) = &fx {
            self.pop_fx(fx, r, pushed);
            if let Some(how) = fx.exit {
                let to = self.list.mark();
                self.leaving.push(Leaving {
                    id,
                    from,
                    to,
                    rect: r,
                    how,
                    level: at.level,
                });
            }
        }
    }

    /// For [`Ui::written`].
    fn note_words(&mut self, content: Content, r: Rect) {
        let Some(mut all) = self.written.take() else {
            return;
        };
        let words = match content {
            Content::Text { id, .. } => self.res.text.words(id),
            Content::Number { chars, .. } => &self.chars[chars.0 as usize..chars.1 as usize],
            _ => "",
        };
        let ctx = self.list.ctx();
        let seen = ctx
            .affine()
            .apply_rect(r.scale(self.scale))
            .intersect(ctx.clip_rect());
        if !words.is_empty() && !seen.is_empty() {
            all.push((words.to_string(), seen));
        }
        self.written = Some(all);
    }

    /// Only boxes without floating or absolute children may be skipped as a whole.
    fn off_screen(&self, r: Rect, i: u32) -> bool {
        let clip = self.list.ctx().clip_rect();
        let px = self.list.ctx().affine().apply_rect(r.scale(self.scale));
        let near = clip.inset(-64.0 * self.scale);
        self.tree.links[i as usize].count == 0 && px.intersect(near).is_empty()
    }

    /// Notes where a node is. Returns true when it was not in the last picture.
    fn track(&mut self, id: Id, r: Rect) -> bool {
        let (now, stamp) = (self.now, self.paints);
        let s = self.state_mut(id);
        let fresh = s.painted + 1 < stamp;
        if fresh {
            s.entered = now;
        }
        s.painted = stamp;
        s.rect = r;
        fresh
    }

    // --- effects

    /// Applies transform, opacity, entry and glide. Returns whether a context was pushed.
    fn push_fx(&mut self, id: Id, fx: &Fx, r: Rect, fresh: bool, scrolled: Vec2) -> bool {
        let pivot = vec2(r.x + r.w * fx.pivot.x, r.y + r.h * fx.pivot.y);
        let mut m = Affine::IDENTITY;
        let mut opacity = fx.opacity;
        if fx.offset != Vec2::ZERO || fx.scale != vec2(1.0, 1.0) || fx.rotate != 0.0 {
            m = Affine::translate(fx.offset.x, fx.offset.y)
                * (Affine::rotate(fx.rotate) * Affine::scale(fx.scale.x, fx.scale.y)).around(pivot);
        }
        if let Some((key, motion)) = fx.glide {
            m = m * self.glide(key, motion, r, scrolled);
        }
        if let Some(t) = fx.enter {
            let start = self.states.get(&id).map_or(self.now, |s| s.entered);
            let (tm, to) = self.enter_step(t, start, r);
            m = tm * m;
            opacity *= to;
        }
        if fresh {
            self.ghosts.retain(|g| g.id != id);
        }
        let changes = m != Affine::IDENTITY || opacity != 1.0;
        if fx.layer && opacity < 1.0 {
            self.painter().push_transform(m, 1.0);
            self.painter().begin_layer();
            self.layer_opacity.push(opacity);
        } else if changes {
            self.painter().push_transform(m, opacity);
        }
        changes
    }

    fn pop_fx(&mut self, fx: &Fx, r: Rect, pushed: bool) {
        if !pushed {
            return;
        }
        if fx.layer && !self.layer_opacity.is_empty() && self.list.has_open_layer() {
            let opacity = self.layer_opacity.pop().unwrap_or(1.0);
            // Room for shadows and focus rings around the box.
            self.painter().end_layer(r.inset(-64.0), opacity);
        }
        self.list.pop_ctx();
    }

    fn enter_step(&mut self, t: Transition, start: f64, r: Rect) -> (Affine, f32) {
        let t = if self.reduced_motion { t.reduced() } else { t };
        let (p, done) = progress(t.motion, start, self.now);
        self.animating |= !done;
        if done {
            return (Affine::IDENTITY, 1.0);
        }
        (
            transition_matrix(t, p, r),
            if t.fade { p.clamp(0.0, 1.0) } else { 1.0 },
        )
    }

    /// Draws a node where it used to be and lets it catch up with its new place.
    fn glide(&mut self, key: Id, motion: Motion, r: Rect, scrolled: Vec2) -> Affine {
        if self.reduced_motion || r.is_empty() {
            return Affine::IDENTITY;
        }
        let home = r.translate(scrolled);
        let v = self.animate_array(key, [home.x, home.y, home.w, home.h], motion);
        let shown = rect(v[0], v[1], v[2], v[3]).translate(-scrolled);
        if shown == r {
            return Affine::IDENTITY;
        }
        Affine::translate(shown.x, shown.y)
            * Affine::scale(shown.w / r.w, shown.h / r.h)
            * Affine::translate(-r.x, -r.y)
    }

    // --- one node

    fn paint_box(&mut self, r: Rect, d: &Deco) {
        let glass = d.glass;
        let mut p = self.painter();
        if let Some(s) = d.shadow {
            p.shadow(r, d.corners, s);
        }
        if glass {
            let tint = if let crate::draw::Fill::Solid(c) = d.fill {
                c
            } else {
                Color::TRANSPARENT
            };
            p.backdrop(r, d.corners, tint);
            if tint.a == 0.0 || d.border.is_some() {
                p.shape(r, d.corners, d.fill, d.border);
            }
        } else {
            p.shape(r, d.corners, d.fill, d.border);
        }
        if d.edges.iter().any(Option::is_some) {
            p.clipped_if(!d.corners.is_square(), r, d.corners, |p| {
                for (side, e) in d.edges.iter().enumerate() {
                    if let Some(b) = e {
                        p.edge(r, side, *b);
                    }
                }
            });
        }
    }

    /// White and outside, except inside for rows that touch, and near-black on a light fill.
    fn paint_ring(&mut self, r: Rect, deco: Option<&Deco>, inner: bool) {
        let corners = deco.map_or(Corners::SQUARE, |d| d.corners);
        let light = matches!(deco.map(|d| d.fill), Some(crate::draw::Fill::Solid(c)) if c.a > 0.6 && c.luma() > 0.5);
        let mut p = self.painter();
        let ring = |c| {
            Some(crate::draw::Border {
                width: 2.0,
                color: c,
            })
        };
        if inner && light {
            p.shape(
                r.inset(3.0),
                shrink(corners, -3.0),
                crate::draw::Fill::None,
                ring(theme::on_signal()),
            );
        } else if inner {
            p.shape(r, corners, crate::draw::Fill::None, ring(theme::signal()));
        } else {
            p.shape(
                r.inset(-4.0),
                shrink(corners, 4.0),
                crate::draw::Fill::None,
                ring(theme::signal()),
            );
        }
    }

    fn paint_content(&mut self, content: Content, r: Rect) {
        let mut p = Painter {
            list: &mut self.list,
            res: &mut self.res,
            scale: self.scale,
            now: self.now,
        };
        match content {
            Content::None => {}
            Content::Text {
                id,
                align,
                max_lines,
                colors,
                shadow,
            } => {
                let colors = &self.colors[colors.0 as usize..colors.1 as usize];
                for s in shadow.into_iter().flatten() {
                    p.text_shadow(id, r, align, max_lines, s);
                }
                p.shaped_text(id, r, align, max_lines, colors);
            }
            Content::Number {
                chars,
                style,
                color,
                align,
                shadow,
            } => {
                let s = &self.chars[chars.0 as usize..chars.1 as usize];
                let free = if align > 0.0 {
                    r.w - p.number_width(s, style)
                } else {
                    0.0
                };
                let at = vec2(
                    r.x + free * align,
                    r.y + (r.h - style.size * style.line_height) * 0.5,
                );
                for sh in shadow.into_iter().flatten() {
                    p.number_shadow(s, style, at, sh);
                }
                p.number(s, style, at, color);
            }
            Content::Icon(icon, color) => p.icon(icon, r, color),
            Content::Image { id, corners } => p.image(id, r, corners, 1.0),
            Content::Texture { id, corners } => p.texture(id, r, corners, 1.0),
            Content::Canvas(i) => {
                let at = Affine::translate((r.x * self.scale).round(), (r.y * self.scale).round());
                self.list.append(&self.canvases[i as usize], at, 1.0);
            }
        }
    }

    fn paint_children(
        &mut self,
        i: u32,
        id: Id,
        r: Rect,
        fx: Option<&Fx>,
        corners: Corners,
        mut at: At,
    ) {
        let mut origin = r.origin();
        let clip = fx.filter(|f| f.clip);
        let scrolls = fx.is_some_and(|f| f.scroll != [false; 2]);
        if scrolls {
            let off = self.step_scroll(i, id, r.size());
            origin += -off;
            at.scrolled += off;
        }
        if let Some(f) = clip {
            let px = r.scale(self.scale).round_edges();
            let fade = self.edge_fades(id, f);
            self.list.push_clip(px, corners, fade, self.scale);
        }
        let mut child = self.tree.links[i as usize].first;
        while child != NONE {
            self.paint_node(child, origin, at);
            child = self.tree.links[child as usize].next;
        }
        if clip.is_some() {
            self.list.pop_ctx();
        }
        if scrolls {
            self.paint_scroll_bar(id, r);
        }
    }

    // --- scrolling

    fn step_scroll(&mut self, i: u32, id: Id, view: Vec2) -> Vec2 {
        let content = self.tree.content_size(i);
        let (now, scale) = (self.now, self.scale);
        let s = self.scroll_mut(id);
        s.view = view;
        s.max = vec2((content.x - view.x).max(0.0), (content.y - view.y).max(0.0));
        let moving = s.step(now) || s.offset != s.target;
        let off = s.offset;
        self.animating |= moving;
        // Whole device pixels, so text stays sharp while it moves.
        vec2(
            (off.x * scale).round() / scale,
            (off.y * scale).round() / scale,
        )
    }

    /// A soft edge only where there is more to see.
    fn edge_fades(&self, id: Id, f: &Fx) -> [f32; 4] {
        if f.fade == [0.0; 4] {
            return f.fade;
        }
        let mut k = f.fade.map(|v| v * self.scale);
        if f.scroll != [false; 2] {
            let s = self.scroll_state(id);
            let more = [
                s.offset.x,
                s.offset.y,
                s.max.x - s.offset.x,
                s.max.y - s.offset.y,
            ];
            for (k, more) in k.iter_mut().zip(more) {
                *k = k.min((more * self.scale).max(0.0));
            }
        }
        k
    }

    fn paint_scroll_bar(&mut self, id: Id, r: Rect) {
        let s = self.scroll_state(id);
        if s.max.y <= 0.5 {
            return;
        }
        let over = self.hot.contains(&id);
        let shown = over || self.now - s.moved < 0.8;
        if shown && !over {
            self.wake_at(s.moved + 0.8);
        }
        let a = self.animate(id.child("bar"), if shown { 1.0 } else { 0.0 }, theme::HOVER);
        if a <= 0.0 {
            return;
        }
        let track = r.h - 4.0;
        let h = (track * s.view.y / (s.view.y + s.max.y)).max(24.0);
        let y = r.y + 2.0 + (track - h) * (s.offset.y / s.max.y);
        let bar = rect(r.right() - 5.0, y, 3.0, h);
        self.painter().fill(bar, theme::ink_500().fade(a));
    }

    // --- exits

    /// Turns nodes that were in the last picture but are gone now into playing exits.
    fn collect_ghosts(&mut self, leaving: &mut [Leaving]) {
        self.paints += 1;
        if leaving.is_empty() {
            return;
        }
        let gone = |ui: &Ui, id: Id| !ui.nodes.iter().any(|n| n.id == id);
        let mut covered: Option<(u32, u32)> = None;
        // Outer nodes come later in the list, and take their children with them.
        for l in leaving.iter().rev() {
            let inside = covered.is_some_and(|(a, b)| l.from.instance >= a && l.to.instance <= b);
            if inside || !gone(self, l.id) {
                continue;
            }
            covered = Some((l.from.instance, l.to.instance));
            let list = self.last_list.extract(l.from, l.to);
            let (id, rect, how, level) = (l.id, l.rect, l.how, l.level);
            self.ghosts.push(Ghost {
                id,
                list,
                rect,
                how,
                start: self.now,
                level,
                drawn_at: self.last_paint,
            });
        }
    }

    fn paint_ghosts(&mut self, from: Level, below: Level) {
        if self.ghosts.is_empty() {
            return;
        }
        let ghosts = std::mem::take(&mut self.ghosts);
        for g in ghosts {
            if g.level < from || (g.level >= below && from != below) {
                self.ghosts.push(g);
                continue;
            }
            let how = if self.reduced_motion {
                g.how.reduced()
            } else {
                g.how
            };
            let (p, done) = progress(how.motion, g.start, self.now);
            if done {
                continue;
            }
            self.animating = true;
            let m = transition_matrix(how, 1.0 - p, g.rect);
            let px = Affine {
                tx: m.tx * self.scale,
                ty: m.ty * self.scale,
                ..m
            };
            self.list.append(
                &g.list,
                px,
                if how.fade {
                    (1.0 - p).clamp(0.0, 1.0)
                } else {
                    1.0
                },
            );
            self.ghosts.push(g);
        }
    }
}

/// How far a one-shot transition is, and whether it is over.
fn progress(m: Motion, start: f64, now: f64) -> (f32, bool) {
    let t = ((now - start) * 1000.0) as f32;
    match m {
        Motion::Snap => (1.0, true),
        Motion::Timed {
            ms,
            curve,
            delay_ms,
        } => {
            let t = t - delay_ms;
            (curve.at(t / ms.max(0.001)), t >= ms)
        }
        Motion::Spring { stiffness, damping } => {
            // The exact answer for a spring released from rest, so no state is needed.
            let (w, z) = (stiffness.sqrt(), damping / (2.0 * stiffness.sqrt()));
            let s = t / 1000.0;
            let decay = (-z * w * s).exp();
            let rest = if z < 1.0 {
                let wd = w * (1.0 - z * z).sqrt();
                decay * ((wd * s).cos() + z * w / wd * (wd * s).sin())
            } else {
                decay * (1.0 + w * s)
            };
            (1.0 - rest, decay * (1.0 + w * s) < 0.002)
        }
    }
}

/// The transform at progress `p`, where 1 is in place.
fn transition_matrix(t: Transition, p: f32, r: Rect) -> Affine {
    let k = 1.0 - p;
    let s = t.scale + (1.0 - t.scale) * p;
    Affine::translate(t.offset.x * k, t.offset.y * k) * Affine::scale(s, s).around(r.center())
}

fn beside(a: Rect, size: Vec2, side: Side, align: f32, gap: f32, win: Vec2) -> Vec2 {
    let along_x = a.x + (a.w - size.x) * align;
    let along_y = a.y + (a.h - size.y) * align;
    let (above, below) = (a.y - gap - size.y, a.bottom() + gap);
    let (left, right) = (a.x - gap - size.x, a.right() + gap);
    match side {
        Side::Below if below + size.y > win.y && above >= 0.0 => vec2(along_x, above),
        Side::Below => vec2(along_x, below),
        Side::Above if above < 0.0 && below + size.y <= win.y => vec2(along_x, below),
        Side::Above => vec2(along_x, above),
        Side::Right if right + size.x > win.x && left >= 0.0 => vec2(left, along_y),
        Side::Right => vec2(right, along_y),
        Side::Left if left < 0.0 && right + size.x <= win.x => vec2(right, along_y),
        Side::Left => vec2(left, along_y),
    }
}

/// The corner shape of an outline `d` pixels further out.
fn shrink(c: Corners, d: f32) -> Corners {
    use crate::geom::Corner;
    Corners(c.0.map(|c| match c {
        Corner::Square => Corner::Square,
        Corner::Round(r) => Corner::Round((r + d).max(0.0)),
        // Keeps the gap to the cut edge equal to the gap along the sides.
        Corner::Cut(w) => Corner::Cut((w + d * 0.382).max(0.0)),
    }))
}

impl DrawList {
    pub(crate) fn has_open_layer(&self) -> bool {
        use crate::draw::list::Cmd;
        let open = self.cmds.iter().fold(0i32, |n, c| match c {
            Cmd::BeginLayer => n + 1,
            Cmd::EndLayer { .. } => n - 1,
            Cmd::Draw { .. } | Cmd::Split => n,
        });
        open > 0
    }
}
