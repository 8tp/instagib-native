//! The recorded frame: one instance per quad, plus the transforms, clips and gradients they use.

use crate::geom::{Affine, Corners, Rect};
use bytemuck::{Pod, Zeroable};

/// What the shader draws in a quad. The numbers match `ui.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Kind {
    Shape = 0,
    Shadow = 1,
    Glyph = 2,
    Mask = 3,
    Image = 4,
    Texture = 5,
    Backdrop = 6,
    Line = 7,
    Arc = 8,
    Layer = 9,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub(crate) struct Instance {
    /// x, y, width, height in the context's device pixels.
    pub rect: [f32; 4],
    /// Atlas texels, texture coordinates, or a gradient's geometry relative to the rectangle.
    pub uv: [f32; 4],
    /// Radius when positive, cut height when negative; clockwise from the top left.
    pub corners: [f32; 4],
    pub params: [f32; 4],
    /// Packed RGBA, or for a gradient: first stop | stop count << 16 | gradient kind << 24.
    pub color: u32,
    pub border: u32,
    /// Kind | gradient flag << 8 | whole pixels flag << 9 | atlas page << 16.
    pub kind: u32,
    pub ctx: u32,
}

pub(crate) const GRADIENT: u32 = 1 << 8;
/// Of an image: its pixels are repeated, never blurred.
pub(crate) const WHOLE: u32 = 1 << 9;

/// A transform, an opacity and a clip shared by many quads.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Ctx {
    pub m: [f32; 4],
    pub t: [f32; 2],
    pub opacity: f32,
    pub scale: f32,
    /// Left, top, right, bottom in target pixels.
    pub clip: [f32; 4],
    /// Width of a soft edge on each side of the clip.
    pub fade: [f32; 4],
    /// A cut or rounded clip in its own space, reached through `shape_m` and `shape_t`.
    pub shape: [f32; 4],
    pub shape_corners: [f32; 4],
    pub shape_m: [f32; 4],
    pub shape_t: [f32; 2],
    /// 1 when this context has a shaped clip.
    pub shaped: u32,
    /// Another context whose shaped clip also applies, or `NO_PARENT`.
    pub parent: u32,
}

pub(crate) const NO_PARENT: u32 = u32::MAX;

impl Ctx {
    pub const ROOT: Ctx = Ctx {
        m: [1.0, 0.0, 0.0, 1.0],
        t: [0.0, 0.0],
        opacity: 1.0,
        scale: 1.0,
        clip: [-1e6, -1e6, 1e6, 1e6],
        fade: [0.0; 4],
        shape: [0.0; 4],
        shape_corners: [0.0; 4],
        shape_m: [1.0, 0.0, 0.0, 1.0],
        shape_t: [0.0, 0.0],
        shaped: 0,
        parent: NO_PARENT,
    };
    pub fn affine(&self) -> Affine {
        let [a, b, c, d] = self.m;
        Affine {
            a,
            b,
            c,
            d,
            tx: self.t[0],
            ty: self.t[1],
        }
    }
    pub fn set_affine(&mut self, m: Affine) {
        self.m = [m.a, m.b, m.c, m.d];
        self.t = [m.tx, m.ty];
        self.scale = m.det().abs().sqrt();
    }
    pub fn clip_rect(&self) -> Rect {
        Rect::from_edges(self.clip[0], self.clip[1], self.clip[2], self.clip[3])
    }
    fn set_clip(&mut self, r: Rect) {
        self.clip = [r.x, r.y, r.right(), r.bottom()];
    }
    /// A side that a clip shares with the one around it goes on fading as that one does.
    fn keep_fade(&mut self, (clip, fade): ([f32; 4], [f32; 4])) {
        for side in 0..4 {
            if self.fade[side] == 0.0 && (self.clip[side] - clip[side]).abs() < 0.01 {
                self.fade[side] = fade[side];
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Stop {
    pub color: [f32; 4],
    pub at: [f32; 4],
}

/// A texture owned by someone else, such as the live scene in a preview tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(pub(crate) u32);

/// A pipeline made from a custom shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectId(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cmd {
    Draw {
        effect: Option<EffectId>,
        texture: Option<TextureId>,
        start: u32,
        end: u32,
    },
    /// Everything up to the matching `EndLayer` is drawn into a texture of its own.
    BeginLayer,
    /// The instance composites the finished texture.
    EndLayer { instance: u32 },
    /// Something that is not of this crate is drawn between what came before and what follows.
    Split,
}

#[derive(Default, Clone)]
pub(crate) struct DrawList {
    pub instances: Vec<Instance>,
    pub ctxs: Vec<Ctx>,
    pub stops: Vec<Stop>,
    pub cmds: Vec<Cmd>,
    /// The contexts being drawn into, innermost last.
    pub stack: Vec<u32>,
}

/// A position in the list, to cut a part out later.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mark {
    pub instance: u32,
}

impl DrawList {
    /// The first gradient makes room for those of a whole list of names, so that none is made while
    /// a run is on.
    pub(crate) fn room_for_stops(&mut self, more: usize) {
        if more > 0 && self.stops.capacity() == 0 {
            self.stops.reserve(more.max(128));
        }
    }

    pub fn clear(&mut self) {
        self.instances.clear();
        self.ctxs.clear();
        self.ctxs.push(Ctx::ROOT);
        self.stops.clear();
        self.cmds.clear();
        self.stack.clear();
        self.stack.push(0);
    }

    /// `clear` for the list of a whole picture, with contexts and shapes to spare: a box takes one
    /// when it starts to move, a row has more to show when it comes in, and in a run that is no
    /// time to allocate.
    pub fn clear_with_room(&mut self) {
        const SPARE: usize = 8;
        const SHAPES: usize = 256;
        let (last, shapes) = (self.ctxs.len(), self.instances.len());
        self.clear();
        if self.instances.capacity() < shapes + SHAPES {
            self.instances.reserve(shapes + 16 * SHAPES);
        }
        if self.ctxs.capacity() < last + SPARE {
            self.ctxs.reserve(last + 4 * SPARE);
        }
    }

    pub fn mark(&self) -> Mark {
        Mark {
            instance: self.instances.len() as u32,
        }
    }

    pub fn ctx_index(&self) -> u32 {
        // The stack always holds the root: `clear` puts it there and `pop` leaves it.
        self.stack.last().copied().unwrap_or(0)
    }
    pub fn ctx(&self) -> Ctx {
        self.ctxs[self.ctx_index() as usize]
    }

    pub fn push_ctx(&mut self, ctx: Ctx) {
        self.ctxs.push(ctx);
        self.stack.push(self.ctxs.len() as u32 - 1);
    }
    pub fn pop_ctx(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    /// Narrows the clip to a rectangle in the current context's space.
    pub fn push_clip(&mut self, r: Rect, corners: Corners, fade: [f32; 4], px: f32) {
        let index = self.ctx_index();
        let mut ctx = self.ctx();
        let affine = ctx.affine();
        let outer = (ctx.clip, ctx.fade);
        ctx.set_clip(ctx.clip_rect().intersect(affine.apply_rect(r)));
        ctx.fade = fade;
        ctx.keep_fade(outer);
        if !affine.is_axis_aligned() || !corners.is_square() {
            let inv = affine.inverse();
            ctx.parent = if ctx.shaped == 1 { index } else { ctx.parent };
            ctx.shaped = 1;
            ctx.shape = [r.x, r.y, r.w, r.h];
            ctx.shape_corners = corners.encode(px, r.w, r.h);
            ctx.shape_m = [inv.a, inv.b, inv.c, inv.d];
            ctx.shape_t = [inv.tx, inv.ty];
        }
        self.push_ctx(ctx);
    }

    pub fn push(&mut self, mut i: Instance, effect: Option<EffectId>, texture: Option<TextureId>) {
        i.ctx = self.ctx_index();
        self.instances.push(i);
        let end = self.instances.len() as u32;
        if let Some(Cmd::Draw {
            effect: e,
            texture: t,
            end: last,
            ..
        }) = self.cmds.last_mut()
        {
            let same_texture = texture.is_none() || t.is_none() || *t == texture;
            if *e == effect && same_texture && *last == end - 1 {
                *last = end;
                *t = t.or(texture);
                return;
            }
        }
        self.cmds.push(Cmd::Draw {
            effect,
            texture,
            start: end - 1,
            end,
        });
    }

    /// Copies the part drawn since `from` up to `to`, as a list of its own.
    pub fn extract(&self, from: Mark, to: Mark) -> DrawList {
        let mut out = DrawList {
            ctxs: self.ctxs.clone(),
            stops: self.stops.clone(),
            ..DrawList::default()
        };
        out.stack.push(0);
        let (a, b) = (from.instance, to.instance);
        out.instances
            .extend_from_slice(&self.instances[a as usize..b as usize]);
        for cmd in &self.cmds {
            match *cmd {
                Cmd::Draw {
                    effect,
                    texture,
                    start,
                    end,
                } => {
                    let (s, e) = (start.max(a), end.min(b));
                    if s < e {
                        out.cmds.push(Cmd::Draw {
                            effect,
                            texture,
                            start: s - a,
                            end: e - a,
                        });
                    }
                }
                Cmd::EndLayer { instance } if instance >= a && instance < b => {
                    out.cmds.push(Cmd::EndLayer {
                        instance: instance - a,
                    });
                }
                _ => {}
            }
        }
        out.balance_layers(self, a, b);
        out
    }

    /// Puts back the `BeginLayer` marks that belong to the copied `EndLayer`s.
    fn balance_layers(&mut self, src: &DrawList, a: u32, b: u32) {
        if !self.cmds.iter().any(|c| matches!(c, Cmd::EndLayer { .. })) {
            return;
        }
        self.cmds.clear();
        let mut open = Vec::new();
        for cmd in &src.cmds {
            match *cmd {
                Cmd::BeginLayer => {
                    open.push(self.cmds.len());
                    self.cmds.push(Cmd::BeginLayer);
                }
                Cmd::EndLayer { instance } => {
                    let begin = open.pop().unwrap_or(0);
                    if instance >= a && instance < b {
                        self.cmds.push(Cmd::EndLayer {
                            instance: instance - a,
                        });
                    } else if begin < self.cmds.len() {
                        self.cmds.remove(begin);
                    }
                }
                Cmd::Draw {
                    effect,
                    texture,
                    start,
                    end,
                } => {
                    let (s, e) = (start.max(a), end.min(b));
                    if s < e {
                        self.cmds.push(Cmd::Draw {
                            effect,
                            texture,
                            start: s - a,
                            end: e - a,
                        });
                    }
                }
                Cmd::Split => {}
            }
        }
    }

    /// Draws a recorded list inside the current context, moved by `m`.
    pub fn append(&mut self, sub: &DrawList, m: Affine, opacity: f32) {
        let outer = self.ctx();
        let outer_index = self.ctx_index();
        let base = self.ctxs.len() as u32;
        let to_target = outer.affine() * m;
        for ctx in &sub.ctxs {
            self.ctxs
                .push(nest(ctx, &outer, outer_index, to_target, opacity, base));
        }
        let first_stop = self.stops.len() as u32;
        self.room_for_stops(sub.stops.len());
        self.stops.extend_from_slice(&sub.stops);
        let first = self.instances.len() as u32;
        self.instances.extend(sub.instances.iter().map(|i| {
            let color = if i.kind & GRADIENT != 0 {
                i.color + first_stop
            } else {
                i.color
            };
            Instance {
                ctx: i.ctx + base,
                color,
                ..*i
            }
        }));
        for cmd in &sub.cmds {
            self.append_cmd(*cmd, first);
        }
    }

    fn append_cmd(&mut self, cmd: Cmd, first: u32) {
        let Cmd::Draw {
            effect,
            texture,
            start,
            end,
        } = cmd
        else {
            self.cmds.push(match cmd {
                Cmd::EndLayer { instance } => Cmd::EndLayer {
                    instance: instance + first,
                },
                other => other,
            });
            return;
        };
        if let Some(Cmd::Draw {
            effect: e,
            texture: t,
            end: last,
            ..
        }) = self.cmds.last_mut()
            && *e == effect
            && *last == start + first
            && (texture.is_none() || t.is_none() || *t == texture)
        {
            *last = end + first;
            *t = t.or(texture);
            return;
        }
        self.cmds.push(Cmd::Draw {
            effect,
            texture,
            start: start + first,
            end: end + first,
        });
    }
}

/// Rewrites a recorded context so that it lives inside another one.
fn nest(ctx: &Ctx, outer: &Ctx, outer_index: u32, m: Affine, opacity: f32, base: u32) -> Ctx {
    let mut out = *ctx;
    out.set_affine(m * ctx.affine());
    out.opacity = ctx.opacity * outer.opacity * opacity;
    out.set_clip(m.apply_rect(ctx.clip_rect()).intersect(outer.clip_rect()));
    if ctx.clip == Ctx::ROOT.clip {
        out.clip = outer.clip;
    }
    out.keep_fade((outer.clip, outer.fade));
    if ctx.shaped == 1 {
        let inv = Affine {
            a: ctx.shape_m[0],
            b: ctx.shape_m[1],
            c: ctx.shape_m[2],
            d: ctx.shape_m[3],
            tx: ctx.shape_t[0],
            ty: ctx.shape_t[1],
        } * m.inverse();
        out.shape_m = [inv.a, inv.b, inv.c, inv.d];
        out.shape_t = [inv.tx, inv.ty];
    }
    let outer_link = if outer.shaped == 1 {
        outer_index
    } else {
        outer.parent
    };
    out.parent = if ctx.parent == NO_PARENT {
        outer_link
    } else {
        ctx.parent + base
    };
    out
}
