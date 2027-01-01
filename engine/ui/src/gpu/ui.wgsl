// Draws every UI quad. Colours are sRGB-encoded throughout and blend that way, like a browser.
// Output is premultiplied. Distances are in the context's pixels until `scale` is applied.

struct Frame {
    size: vec2f,
    backdrop: f32,
    _pad: f32,
}

struct Ctx {
    m: vec4f,
    t: vec2f,
    opacity: f32,
    scale: f32,
    clip: vec4f,
    fade: vec4f,
    shape: vec4f,
    shape_corners: vec4f,
    shape_m: vec4f,
    shape_t: vec2f,
    shaped: u32,
    parent: u32,
}

struct Stop {
    color: vec4f,
    at: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> ctxs: array<Ctx>;
@group(0) @binding(2) var<storage, read> stops: array<Stop>;
@group(0) @binding(3) var masks: texture_2d_array<f32>;
@group(0) @binding(4) var colors: texture_2d_array<f32>;
@group(0) @binding(5) var smooth_sampler: sampler;
@group(0) @binding(6) var backdrop: texture_2d<f32>;
@group(1) @binding(0) var picture: texture_2d<f32>;

const ATLAS: f32 = 2048.0;
const TAU: f32 = 6.2831853;

struct In {
    @location(0) rect: vec4f,
    @location(1) uv: vec4f,
    @location(2) corners: vec4f,
    @location(3) params: vec4f,
    @location(4) data: vec4u,
}

struct V {
    @builtin(position) pos: vec4f,
    @location(0) p: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) uv: vec4f,
    @location(3) @interpolate(flat) corners: vec4f,
    @location(4) @interpolate(flat) params: vec4f,
    @location(5) @interpolate(flat) data: vec4u,
    @location(6) @interpolate(flat) origin: vec2f,
}

/// How far a quad must reach past its rectangle to hold its soft or moving edge.
fn margin(kind: u32, params: vec4f, c: Ctx) -> f32 {
    if kind == 1u { return params.x * 3.0 + 1.0; }
    let on_grid = c.scale == 1.0 && all(fract(c.t) == vec2f(0.0));
    if on_grid && kind <= 6u { return 0.0; }
    return 1.0 / max(c.scale, 0.01);
}

@vertex
fn vs(i: In, @builtin(vertex_index) n: u32) -> V {
    let c = ctxs[i.data.w];
    let kind = i.data.z & 255u;
    let corner = vec2f(f32(n & 1u), f32(n >> 1u));
    let pad = margin(kind, i.params, c);
    let p = corner * (i.rect.zw + 2.0 * pad) - pad;
    let at = i.rect.xy + p;
    let target_px = c.m.xy * at.x + c.m.zw * at.y + c.t;
    var o: V;
    o.pos = vec4f(target_px / frame.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    o.p = p;
    o.size = i.rect.zw;
    o.uv = i.uv;
    o.corners = i.corners;
    o.params = i.params;
    o.data = i.data;
    o.origin = i.rect.xy;
    return o;
}

/// Distance past one corner. `q` counts inwards from that corner on both axes.
fn corner(q: vec2f, c: f32) -> f32 {
    if c > 0.0 {
        let k = vec2f(c) - q;
        if k.x > 0.0 && k.y > 0.0 { return length(k) - c; }
        return -1e6;
    }
    // Twice as tall as wide: the line 2x + y = h.
    if c < 0.0 { return (-c - 2.0 * q.x - q.y) * 0.4472136; }
    return -1e6;
}

fn shape_distance(p: vec2f, size: vec2f, c: vec4f) -> f32 {
    let q = size - p;
    let box = max(max(-p.x, -q.x), max(-p.y, -q.y));
    let top = max(corner(p, c.x), corner(vec2f(q.x, p.y), c.y));
    let bottom = max(corner(q, c.z), corner(vec2f(p.x, q.y), c.w));
    return max(box, max(top, bottom));
}

fn cover(d: f32, scale: f32) -> f32 {
    return saturate(0.5 - d * scale);
}

fn clip_cover(index: u32, pos: vec2f) -> f32 {
    var c = ctxs[index];
    let near = pos - c.clip.xy;
    let far = c.clip.zw - pos;
    var a = saturate(near.x + 0.5) * saturate(near.y + 0.5) * saturate(far.x + 0.5) * saturate(far.y + 0.5);
    if any(c.fade > vec4f(0.0)) {
        let f = max(c.fade, vec4f(0.001));
        a *= saturate(near.x / f.x) * saturate(near.y / f.y) * saturate(far.x / f.z) * saturate(far.y / f.w);
    }
    for (var n = 0; n < 6; n++) {
        if c.shaped == 1u {
            let q = c.shape_m.xy * pos.x + c.shape_m.zw * pos.y + c.shape_t - c.shape.xy;
            let k = sqrt(abs(c.shape_m.x * c.shape_m.w - c.shape_m.y * c.shape_m.z));
            a *= cover(shape_distance(q, c.shape.zw, c.shape_corners), 1.0 / max(k, 1e-4));
        }
        if c.parent == 0xffffffffu { break; }
        c = ctxs[c.parent];
    }
    return a;
}

/// Half a step of noise, so dark gradients don't show bands on an 8-bit target.
fn grain(pos: vec2f) -> f32 {
    return (fract(52.9829189 * fract(dot(pos, vec2f(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}

fn gradient(p: vec2f, uv: vec4f, packed: u32) -> vec4f {
    let first = packed & 0xffffu;
    let count = (packed >> 16u) & 255u;
    var t: f32;
    if (packed >> 24u) == 0u {
        let axis = uv.zw - uv.xy;
        t = dot(p - uv.xy, axis) / max(dot(axis, axis), 1e-6);
    } else {
        t = length(p - uv.xy) / max(uv.z, 1e-6);
    }
    var a = stops[first];
    if t <= a.at.x { return a.color; }
    for (var n = 1u; n < count; n++) {
        let b = stops[first + n];
        if t < b.at.x {
            let k = (t - a.at.x) / max(b.at.x - a.at.x, 1e-6);
            // Premultiplied, so a fade to transparent doesn't pass through grey.
            let mixed = mix(vec4f(a.color.rgb * a.color.a, a.color.a), vec4f(b.color.rgb * b.color.a, b.color.a), k);
            return vec4f(mixed.rgb / max(mixed.a, 1e-5), mixed.a);
        }
        a = b;
    }
    return a.color;
}

fn fill_color(v: V) -> vec4f {
    if (v.data.z & 256u) == 0u { return unpack4x8unorm(v.data.x); }
    var c = gradient(v.p, v.uv, v.data.x);
    c = vec4f(c.rgb + grain(v.pos.xy), c.a);
    return c;
}

fn premultiply(c: vec4f) -> vec4f {
    return vec4f(c.rgb * c.a, c.a);
}

fn draw_shape(v: V, scale: f32) -> vec4f {
    let d = shape_distance(v.p, v.size, v.corners);
    var c = premultiply(fill_color(v));
    if v.params.x > 0.0 {
        let line = unpack4x8unorm(v.data.y);
        let ring = 1.0 - cover(d + v.params.x, scale);
        c = premultiply(line) * ring + c * (1.0 - ring * line.a);
    }
    return c * cover(d, scale);
}

fn erf(x: f32) -> f32 {
    let a = abs(x);
    let r = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
    let r2 = r * r;
    return sign(x) * (1.0 - 1.0 / (r2 * r2));
}

/// How far a corner pushes the side in at `y` pixels from its end.
fn corner_inset(y: f32, c: f32) -> f32 {
    if c > 0.0 && y < c { return c - sqrt(max(c * c - (c - y) * (c - y), 0.0)); }
    if c < 0.0 { return max(0.0, (-c - y) * 0.5); }
    return 0.0;
}

/// A Gaussian blur of the shape: exact across, sampled down.
fn draw_shadow(v: V) -> vec4f {
    let sigma = v.params.x;
    let lo = max(0.0, v.p.y - 3.0 * sigma);
    let hi = min(v.size.y, v.p.y + 3.0 * sigma);
    if hi <= lo { return vec4f(0.0); }
    let step = (hi - lo) / 12.0;
    let k = 0.70710678 / sigma;
    var sum = 0.0;
    for (var n = 0; n < 12; n++) {
        let y = lo + (f32(n) + 0.5) * step;
        let left = max(corner_inset(y, v.corners.x), corner_inset(v.size.y - y, v.corners.w));
        let right = v.size.x - max(corner_inset(y, v.corners.y), corner_inset(v.size.y - y, v.corners.z));
        let across = 0.5 * (erf((v.p.x - left) * k) - erf((v.p.x - right) * k));
        let dy = (y - v.p.y) / sigma;
        sum += across * exp(-0.5 * dy * dy);
    }
    let a = sum * step * 0.39894228 / sigma;
    let c = unpack4x8unorm(v.data.x);
    let alpha = saturate(a) * c.a;
    return vec4f(c.rgb * alpha, max(alpha + grain(v.pos.xy) * step_up(alpha), 0.0));
}

fn step_up(a: f32) -> f32 {
    return select(0.0, 1.0, a > 0.002);
}

fn mask_at(v: V, texel: vec2f) -> f32 {
    return textureSampleLevel(masks, smooth_sampler, texel / ATLAS, v.data.z >> 16u, 0.0).r;
}

/// The middle of the texel seen at `at`. The right half mirrors the left.
fn whole_texel(at: vec2i, drawn: vec2i, long: vec2i) -> vec2f {
    let back = drawn - 1 - at;
    let one = (2 * min(at, back) + 1) * long / (2 * drawn);
    return vec2f(select(long - 1 - one, one, at <= back)) + 0.5;
}

fn draw_image(v: V, scale: f32) -> vec4f {
    var texel = clamp(v.uv.xy + v.p / v.size * v.uv.zw, v.uv.xy + 0.5, v.uv.xy + v.uv.zw - 0.5);
    if (v.data.z & 512u) != 0u {
        let drawn = vec2i(v.size + 0.5);
        texel = v.uv.xy + whole_texel(clamp(vec2i(floor(v.p)), vec2i(0), drawn - 1), drawn, vec2i(v.uv.zw + 0.5));
    }
    let c = textureSampleLevel(colors, smooth_sampler, texel / ATLAS, v.data.z >> 16u, 0.0);
    return c * unpack4x8unorm(v.data.x).a * cover(shape_distance(v.p, v.size, v.corners), scale);
}

/// Whether a pixel is the next piece's, where two of a stroke meet at `at` = 0: it is on its side
/// of the joint, and not beyond its end. `dir`: of this piece, `next`: from the joint to the far
/// end of the next. `side`: 1 for the first of the two and -1 for the second.
fn is_the_nexts(at: vec2f, dir: vec2f, next: vec2f, side: f32) -> bool {
    let long = length(next);
    let to = next / long;
    var n = dir + to;
    // It turns right round: each has half of the way they share.
    if length(n) < 1e-3 { n = vec2f(-to.y, to.x) * side; }
    // What lies right between them is the second one's.
    return dot(at, n) + side * 1e-3 > 0.0 && dot(at, to) <= long;
}

fn draw_line(v: V, scale: f32) -> vec4f {
    let at = v.p + v.origin - v.uv.xy;
    let along = v.uv.zw - v.uv.xy;
    let len = max(length(along), 1e-4);
    let dir = along / len;
    let x = dot(at, dir);
    let y = abs(dot(at, vec2f(-dir.y, dir.x)));
    var d = y - v.params.x;
    // The points before and after this piece of a stroke. Its joints are round, and what two
    // pieces share is drawn once.
    let before = v.corners.xy - v.uv.xy;
    let after = v.corners.zw - v.uv.zw;
    if any(before != vec2f(0.0)) {
        if is_the_nexts(at, -dir, before, -1.0) { return vec4f(0.0); }
        if x < 0.0 { d = length(at) - v.params.x; }
    } else {
        d = max(d, -x);
    }
    if any(after != vec2f(0.0)) {
        if is_the_nexts(at - along, dir, after, 1.0) { return vec4f(0.0); }
        if x > len { d = length(at - along) - v.params.x; }
    } else {
        d = max(d, x - len);
    }
    return premultiply(unpack4x8unorm(v.data.x)) * cover(d, scale);
}

fn draw_arc(v: V, scale: f32) -> vec4f {
    let q = v.p - v.size * 0.5;
    let r = length(q);
    let w = v.params.x * 0.5;
    var a = cover(abs(r - (v.size.x * 0.5 - w)) - w, scale);
    let sweep = abs(v.params.z);
    if sweep < 0.9999 {
        let angle = atan2(q.x, -q.y) / TAU;
        let rel = fract((angle - v.params.y) * select(1.0, -1.0, v.params.z < 0.0));
        // Pixels to the nearer end of the arc: negative inside, positive in the gap.
        let gap = min(rel - sweep, 1.0 - rel);
        let inside = min(rel, sweep - rel);
        a *= cover(select(-inside, gap, rel > sweep) * TAU * r, scale);
    }
    return premultiply(unpack4x8unorm(v.data.x)) * a;
}

fn draw_backdrop(v: V, scale: f32) -> vec4f {
    let tint = unpack4x8unorm(v.data.x);
    let inside = cover(shape_distance(v.p, v.size, v.corners), scale);
    let behind = textureSampleLevel(backdrop, smooth_sampler, v.pos.xy / frame.size, 0.0).rgb;
    // Without a picture to blur the tint lies on the scene as it is.
    let c = mix(premultiply(tint), vec4f(mix(behind, tint.rgb, tint.a), 1.0), frame.backdrop);
    return c * inside;
}

@fragment
fn fs(v: V) -> @location(0) vec4f {
    let scale = ctxs[v.data.w].scale;
    var c: vec4f;
    switch v.data.z & 255u {
        case 0u: { c = draw_shape(v, scale); }
        case 1u: { c = draw_shadow(v); }
        case 2u: {
            let ink = unpack4x8unorm(v.data.x);
            // Plain coverage blended in sRGB space weighs within 3% of Chrome's text.
            c = premultiply(ink) * mask_at(v, v.uv.xy + v.p);
        }
        case 3u: { c = premultiply(fill_color(v)) * mask_at(v, v.corners.xy + v.p); }
        case 4u: { c = draw_image(v, scale); }
        case 5u: {
            let t = textureSampleLevel(picture, smooth_sampler, v.uv.xy + v.p / v.size * v.uv.zw, 0.0);
            c = t * unpack4x8unorm(v.data.x).a * cover(shape_distance(v.p, v.size, v.corners), scale);
        }
        case 6u: { c = draw_backdrop(v, scale); }
        case 7u: { c = draw_line(v, scale); }
        case 8u: { c = draw_arc(v, scale); }
        default: { c = textureLoad(picture, vec2i(v.pos.xy), 0); }
    }
    return c * ctxs[v.data.w].opacity * clip_cover(v.data.w, v.pos.xy);
}
