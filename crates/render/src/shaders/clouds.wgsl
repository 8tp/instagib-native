// What hangs in the air around somebody: sprites that always face us, and strips of light
// (`fx/unusual-core.ts` and `fx/ribbon.ts` of the web game). Both add light and also cover a little
// of what is behind them, so that they are seen against a bright wall too.

struct Sprite {
    at: vec3f,
    // Across, in metres.
    size: f32,
    color: vec4f,
    cell: f32,
    turn: f32,
    covers: f32,
    pad: f32,
}

struct Knot {
    at: vec3f,
    wide: f32,
    way: vec3f,
    // The fewest pixels it is wide; below 0 on the last of a strip.
    thin: f32,
    color: vec3f,
    covers: f32,
}

@group(1) @binding(0) var<storage, read> sprites: array<Sprite>;
@group(1) @binding(1) var<storage, read> knots: array<Knot>;
@group(1) @binding(2) var sheet: texture_2d<f32>;
@group(1) @binding(3) var sheet_smooth: sampler;

const SMALLEST = 1.5;
const LARGEST = 360.0;

// Pixels a metre covers at that depth.
fn metre(deep: f32) -> f32 {
    return 1.0 / (frame.right.w * max(deep, 0.01));
}

fn half_view() -> vec2f {
    return vec2f(frame.sun_dir.w, 1.0) * frame.up.w * 0.5;
}

fn clear(deep: f32) -> f32 {
    return 1.0 - smoothstep(frame.range.x, frame.range.y, deep);
}

struct SpriteAt {
    @builtin(position) clip: vec4f,
    @location(0) color: vec4f,
    // From its middle, y down.
    @location(1) off: vec2f,
    @location(2) @interpolate(flat) cell: vec2f,
    @location(3) @interpolate(flat) turn: vec2f,
    @location(4) @interpolate(flat) covers: f32,
}

const CORNERS = array(vec2f(-0.5, -0.5), vec2f(0.5, -0.5), vec2f(-0.5, 0.5), vec2f(-0.5, 0.5), vec2f(0.5, -0.5), vec2f(0.5, 0.5));

@vertex
fn sprite(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> SpriteAt {
    let s = sprites[which];
    var corners = CORNERS;
    let corner = corners[i];
    var v: SpriteAt;
    v.clip = frame.view_proj * vec4f(s.at, 1.0);
    let deep = v.clip.w;
    let px = s.size * metre(deep);
    // It never gets smaller than a pixel or so: it gets fainter.
    let shown = clamp(px, SMALLEST, LARGEST);
    v.color = vec4f(s.color.rgb, s.color.a * min(px / SMALLEST, 1.0) * clear(deep));
    v.clip = vec4f(v.clip.xy + corner * vec2f(1.0, -1.0) * shown / half_view() * deep, v.clip.zw);
    v.off = corner;
    v.cell = vec2f(s.cell % 4.0, floor(s.cell / 4.0 + 0.001));
    v.turn = vec2f(cos(s.turn), sin(s.turn));
    v.covers = s.covers;
    return v;
}

@fragment
fn sprite_light(v: SpriteAt) -> @location(0) vec4f {
    let p = vec2f(v.turn.x * v.off.x - v.turn.y * v.off.y, v.turn.y * v.off.x + v.turn.x * v.off.y) + 0.5;
    let t = textureSample(sheet, sheet_smooth, (v.cell + clamp(p, vec2f(0.02), vec2f(0.98))) * 0.25);
    let a = t.a * v.color.a;
    if a < 0.004 {
        discard;
    }
    return vec4f(v.color.rgb * t.rgb * a, pow(a, 0.75) * v.covers);
}

struct StripAt {
    @builtin(position) clip: vec4f,
    @location(0) color: vec3f,
    @location(1) side: f32,
    @location(2) deep: f32,
    @location(3) @interpolate(flat) covers: f32,
}

// Which end of a piece, and which side of it.
const PIECE = array(vec2f(0.0, -1.0), vec2f(0.0, 1.0), vec2f(1.0, -1.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0), vec2f(1.0, -1.0));

@vertex
fn strip(@builtin(vertex_index) i: u32) -> StripAt {
    var piece = PIECE;
    let corner = piece[i % 6u];
    let first = i / 6u;
    let k = knots[first + u32(corner.x)];
    var v: StripAt;
    if knots[first].thin < 0.0 {
        // Nothing between two strips.
        v.clip = vec4f(2.0, 2.0, 2.0, 1.0);
        return v;
    }
    let here = frame.view_proj * vec4f(k.at, 1.0);
    let there = frame.view_proj * vec4f(k.at + k.way * 0.05, 1.0);
    let hv = half_view();
    let way = (there.xy / max(there.w, 1e-4) - here.xy / max(here.w, 1e-4)) * hv;
    let long = length(way);
    let across = select(vec2f(0.0, 1.0), vec2f(-way.y, way.x) / long, long > 1e-5);
    var px = 0.5 * k.wide * metre(here.w);
    var faint = 1.0;
    let least = 0.5 * abs(k.thin);
    if px < least && k.wide > 0.0 {
        faint = max(px / least, 0.3);
        px = least;
    }
    // One that covers is a little wider: its rim is a dark edge, not light.
    let rim = select(1.0, 1.45, k.covers > 0.0);
    v.clip = vec4f(here.xy + across * (px * corner.y * rim) / hv * here.w, here.zw);
    v.color = k.color * faint;
    v.side = corner.y * rim;
    v.deep = here.w;
    v.covers = k.covers;
    return v;
}

@fragment
fn strip_light(v: StripAt) -> @location(0) vec4f {
    let side = abs(v.side);
    let glow = pow(max(1.0 - side, 0.0), 1.6);
    let core = 1.0 - smoothstep(0.0, 0.32, side);
    let peak = max(v.color.r, max(v.color.g, v.color.b));
    let light = v.color * glow + vec3f(core * min(peak, 1.6) * 0.55);
    let cover = (1.0 - smoothstep(0.75, 1.45, side)) * min(peak * 1.5, 1.0) * v.covers;
    return vec4f(light, cover) * clear(v.deep);
}
