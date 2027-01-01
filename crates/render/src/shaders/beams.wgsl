// The rail: a flat bar with hard edges, white inside for a blink, that gets thinner and tears
// instead of fading; and a strip of paper wound round it that breaks into curls, turns over and
// shrinks away. It covers what is behind it: light alone can't be seen on a pale wall.
// No buffers; a vertex works out where it is. The original is `src/game/fx/rail-looks.ts`.

struct Beam {
    // w: age in seconds
    start: vec4f,
    // w: life
    end: vec4f,
    // w: 1 for our own
    core: vec4f,
    // w: a number of its own
    glow: vec4f,
}

@group(1) @binding(0) var<storage, read> beams: array<Beam>;

const TAU = 6.2831853;
// Metres of rail for each piece of the strip, and how many it has at most.
const STEP = 0.055;
const MOST = 3200.0;
const WOUND_FROM = 0.3;
// How long our own stays at full strength.
const HOLD = 0.07;

fn pixel_size(p: vec3f) -> f32 {
    return max(dot(p - frame.eye.xyz, frame.forward.xyz), 0.05) * frame.right.w;
}

// To full saturation at the same brightness.
fn neon(c: vec3f) -> vec3f {
    let high = max(c.r, max(c.g, c.b));
    let low = min(c.r, min(c.g, c.b));
    return select((c - low) / max(high - low, 1e-4) * high, c, high - low < 0.04);
}

// Our own is bolder, but not with calm effects.
fn bold(own: f32) -> f32 {
    return own * (1.0 - frame.forward.w);
}

// What leaves our own gun must not stand before the crosshair: its first metres clear at once.
fn near_fade(s: f32, age: f32, own: f32) -> f32 {
    let strong = mix(1.0, exp(-max(0.0, age - HOLD) * 11.0), 1.0 - smoothstep(1.2, 4.5, s));
    let plain = mix(1.0, exp(-age * 16.0), own * (1.0 - smoothstep(1.5, 6.0, s)));
    return mix(plain, strong, bold(own));
}

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.5453);
}

fn bumps(s: f32) -> f32 {
    let i = floor(s);
    var f = fract(s);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash(i), hash(i + 1.0), f);
}

// Two triangles between one pair of points and the next.
fn strip(i: u32) -> vec2f {
    return array(vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0))[i % 6u];
}

struct Core {
    @builtin(position) at: vec4f,
    @location(0) x: f32,
    @location(1) s: f32,
    @location(2) dim: f32,
    @location(3) @interpolate(flat) which: u32,
}

@vertex
fn core_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Core {
    let b = beams[which];
    let q = strip(i);
    let d = b.end.xyz - b.start.xyz;
    let len = max(length(d), 1e-5);
    let axis = d / len;
    // More of them near the gun, where it widens.
    let s = pow((f32(i / 6u) + q.x) / 44.0, 2.2) * len;
    let p = b.start.xyz + axis * s;
    var side = cross(axis, frame.eye.xyz - p);
    let sl = length(side);
    side = select(vec3f(0.0, 1.0, 0.0), side / max(sl, 1e-6), sl > 1e-6);
    let px = pixel_size(p);
    let blink = exp(-max(0.0, b.start.w - 0.035));
    // In half pixels.
    let most = mix(6.0, 11.0, bold(b.core.w));
    // As wide as it is in the world, within what the screen allows; thin at the muzzle.
    let wide = 0.045 * mix(1.0, 1.9, blink) * mix(0.3, 1.0, smoothstep(0.0, 1.6, s));
    let drawn = clamp(wide, px * most * 0.6, px * most);
    let dim = mix(1.0, min(1.0, wide / drawn), 0.35) * smoothstep(0.9, 2.1, length(frame.eye.xyz - p));
    return Core(frame.view_proj * vec4f(p + side * drawn * q.y, 1.0), q.y, s, dim, which);
}

@fragment
fn core_fragment(v: Core) -> @location(0) vec4f {
    let b = beams[v.which];
    let t = b.start.w;
    let own = b.core.w;
    let x = abs(v.x);
    let gone = max(0.0, (t - 0.034) / (b.end.w * 0.17));
    let n = bumps(v.s * 1.3 + b.glow.w * TAU * 7.0) * 0.6 + bumps(v.s * 4.1 + b.glow.w * TAU) * 0.4;
    let w = 0.92 * (1.0 - gone * (0.55 + 0.9 * n));
    let e = max(fwidth(v.x), 0.02);
    let bar = 1.0 - smoothstep(w - e, w + e, x);
    let heart = w * mix(0.62, 0.0, smoothstep(0.03, 0.1, t)) * (1.0 - 0.5 * frame.forward.w);
    let inner = 1.0 - smoothstep(heart - e, heart + e, x);
    let c = mix(neon(b.glow.rgb) * 1.12, vec3f(1.45), inner);
    let show = step(0.0, w) * smoothstep(0.0, 0.2, v.s) * near_fade(v.s, t, own) * v.dim * bar;
    return vec4f(c * show, show * mix(0.7, 0.97, bold(own)));
}

struct Curl {
    @builtin(position) at: vec4f,
    @location(0) color: vec3f,
    // How much of it is there, and how much that covers
    @location(1) show: vec2f,
}

@vertex
fn curl_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Curl {
    let b = beams[which];
    let q = strip(i);
    let own = bold(b.core.w);
    let d = b.end.xyz - b.start.xyz;
    let len = length(d);
    let axis = d / max(len, 1e-5);
    let u = normalize(select(cross(axis, vec3f(0.0, 1.0, 0.0)), vec3f(1.0, 0.0, 0.0), abs(axis.y) > 0.99));
    let v = cross(axis, u);
    let t = b.start.w;
    let k = clamp(t / b.end.w, 0.0, 1.0);
    let phase = b.glow.w * TAU;

    // The strip is cut into pieces about a metre long. Whole steps, so that each ends in a point.
    let pitch = max(STEP, max(0.0, len - WOUND_FROM) / MOST);
    let n = max(5.0, floor(0.95 / pitch + 0.5));
    let cell = n * pitch;
    let segment = f32(i / 6u) + q.x;
    let id = floor(segment / n);
    let f = (segment - id * n) / (n - 1.0) * 2.0 - 1.0;
    let s = clamp(WOUND_FROM + (id + 0.5) * cell + f * 0.5 * cell, WOUND_FROM, max(len, WOUND_FROM));
    let key = id + phase * 13.0;
    let h1 = hash(key);
    let h2 = hash(key + 3.1);
    let h3 = hash(key + 7.7);

    let loose = smoothstep(0.08, 0.8, k);
    let left = 1.0 - smoothstep(0.12 + 0.25 * h3, 0.42 + 0.35 * h3, k) * 1.02;
    let r = (0.05 + 0.22 * (1.0 - exp(-t * 8.0)) + 0.1 * loose * h2) * smoothstep(0.0, 3.0, len - s);
    let th = 8.0 * log(1.0 + s / 2.4) + phase + (h1 - 0.5) * 1.2 * loose;
    let radial = cos(th) * u + sin(th) * v;
    let sweep = -sin(th) * u + cos(th) * v;
    var c = b.start.xyz + axis * s + (u * (h1 - 0.5) + v * (h2 - 0.5)) * 0.5 * loose;
    let eye = normalize(frame.eye.xyz - c);
    let px = pixel_size(c);
    // Pointed at both ends, shorter and thinner until it is gone.
    let shape = smoothstep(1.0, 0.6, abs(f) / max(left, 1e-3)) * step(abs(f), left) * mix(1.0, left, 0.6);

    c += radial * r;
    let tangent = normalize(axis + sweep * (r * 8.0 / (2.4 + s)));
    // Its width lies in the world and turns over as it comes loose.
    let turn = 0.5 * sin(s * 2.1 + phase) + (h3 - 0.5) * 7.0 * loose;
    let wide = normalize(cross(tangent, radial) * cos(turn) + radial * sin(turn));
    let face = normalize(cross(tangent, wide));
    c.y -= 0.3 * loose * loose;

    let hw = clamp(mix(0.03, 0.048, own), px * 1.1, px * mix(4.0, 7.5, own)) * shape;
    // Never a loop larger than a little of the screen, nor one near the eye or what was hit.
    let near = smoothstep(1.2, 3.0, length(frame.eye.xyz - c)) * smoothstep(0.7, 2.6, len - s)
        * (1.0 - smoothstep(mix(12.0, 28.0, own), mix(22.0, 48.0, own), r / px));
    let paint = neon(b.glow.rgb);
    // Light on one side and dark on the other.
    let color = select(paint * 0.42, mix(paint, vec3f(1.0), 0.12) * 1.1, dot(face, eye) >= 0.0);
    let show = near * smoothstep(0.3, 0.8, s) * near_fade(s, t, b.core.w);
    return Curl(frame.view_proj * vec4f(c + wide * hw * q.y, 1.0), color, show * vec2f(1.0, mix(0.7, 0.97, own)));
}

@fragment
fn curl_fragment(v: Curl) -> @location(0) vec4f {
    return vec4f(v.color * v.show.x, v.show.y);
}
