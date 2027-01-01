// The water of a map, for everything that is drawn of it: the surface itself, what it does to the
// building (pool.wgsl) and what runs off the lens. After `src/game/water/shade.ts`, and by its names
// for the numbers.

struct Water {
    // x and z, from and to
    area: vec4f,
    // height of the surface, seconds, 1 while the eye is under it, how bright the pumps' amber light is
    now: vec4f,
    // where the loops of ripples and of light are, and how many frames they have
    phase: vec4f,
    // how far the sun leans; the lowest height that gets wet, and one over how many metres more do
    lean: vec4f,
    // what far water looks like; w: how hard the level moves
    haze: vec4f,
    // half the hall, its ceiling, how high its tiles go
    hall: vec4f,
    // glass in the roof: its height, half a bay, half the length, one pane
    roof: vec4f,
    // where the outer bays are; how much the surface covers, and mirrors
    glass: vec4f,
    // of the ripples: metres to the repeat, slope, height; of the light: metres to the repeat
    loops: vec4f,
    // the brightest light; how far from a wall foam begins; how high a bottom is told apart
    scale: vec4f,
    // foam at its thickest, from above and from below
    foam: vec4f,
    // Rooms under a floor with a hole in it: the ceiling, the floor above and its ceiling
    room: vec4f,
    pit: vec4f,
    damp: vec4f,
    // the block of lamps that is out, and the lamp that buzzes; how bright they are
    block: vec4f,
    buzz: vec4f,
    dim: vec4f,
    // The building in flat colours: its ceiling and its walls. w: 1 when it is.
    flat_ceiling: vec4f,
    flat_walls: vec4f,
}

@group(2) @binding(0) var<uniform> water: Water;
@group(2) @binding(1) var wave_loop: texture_2d_array<f32>;
@group(2) @binding(2) var net_loop: texture_2d_array<f32>;
@group(2) @binding(3) var ripple_map: texture_2d<f32>;
@group(2) @binding(4) var shore_map: texture_2d<f32>;
@group(2) @binding(5) var wet_map: texture_2d<f32>;
@group(2) @binding(6) var looped: sampler;

// More of everything, for a graphics card that can.
override RICH: bool = true;
// In its simplest form, for a computer whose processor draws: a read of the loops costs as much there as a
// whole dry wall. Never with RICH.
override PLAIN: bool = false;
// A floor over tiled rooms, in place of a hall with glass in its roof.
override ROOMS: bool = false;

// The bed that is mirrored in the underside of the surface.
const BED = 2.4;
// What a whole byte means in the map of ripples players make.
const MADE_SLOPE = 0.7;
const MADE_HEIGHT = 0.35;

// How much light is left.
fn fade(x: vec3f) -> vec3f {
    if PLAIN {
        return 1.0 / (1.0 + x * (1.0 + x * (0.5 + x * 0.17)));
    }
    return exp(-x);
}

fn fade1(x: f32) -> f32 {
    return fade(vec3f(x)).x;
}

fn in_area(p: vec2f) -> vec2f {
    return (p - water.area.xy) / (water.area.zw - water.area.xy);
}

fn wave_at(uv: vec2f, frame_at: f32, dx: vec2f, dy: vec2f) -> vec3f {
    return textureSampleGrad(wave_loop, looped, uv, i32(frame_at), dx, dy).rgb;
}

fn net_at(uv: vec2f, frame_at: f32, dx: vec2f, dy: vec2f) -> f32 {
    return textureSampleGrad(net_loop, looped, uv, i32(frame_at), dx, dy).r;
}

// Four crossing swells in place of the loop: as large and as fast, a little less alive.
fn swell_at(p: vec2f) -> vec3f {
    let kx = vec4f(1.7, -1.1, 3.6, -5.2);
    let kz = vec4f(1.0, 2.6, -3.1, -4.4);
    let high = vec4f(0.016, 0.012, 0.007, 0.004);
    let q = p.x * kx + p.y * kz + water.now.y * vec4f(2.6, 3.9, 5.2, 7.9);
    let c = cos(q) * high;
    return vec3f(dot(c, kx), dot(c, kz), dot(sin(q), high));
}

// Slope (xy) and height (z) of the surface at p, with the ripples players make: those are the same
// everywhere, for they show where somebody is.
fn surface_at(p: vec2f, gx: vec2f, gy: vec2f) -> vec3f {
    let made = textureSampleLevel(ripple_map, smooth_clamp, in_area(p), 0.0).rgb * 2.0 - 1.0;
    let pushed = vec3f(made.xy * MADE_SLOPE, made.z * MADE_HEIGHT);
    if PLAIN {
        return swell_at(p) + pushed;
    }
    let a = floor(water.phase.x);
    let b = (a + 1.0) % water.phase.z;
    let k = water.phase.x - a;
    let q = p / water.loops.x;
    let qx = gx / water.loops.x;
    let qy = gy / water.loops.x;
    var w = mix(wave_at(q, a, qx, qy), wave_at(q, b, qx, qy), k) * 2.0 - 1.0;
    if RICH {
        // The same loop again, turned and of another size: no visible repeat.
        let turn = mat2x2f(0.8, 0.6, -0.6, 0.8);
        let r = turn * 2.3;
        let on = r * q + water.now.y * 0.021;
        let c = (b + 1.0) % water.phase.z;
        let w2 = mix(wave_at(on, b, r * qx, r * qy), wave_at(on, c, r * qx, r * qy), k) * 2.0 - 1.0;
        w = vec3f(w.xy * 0.8 + (w2.xy * turn) * 0.55, w.z);
    }
    return vec3f(w.xy * water.loops.y, w.z * water.loops.z) + pushed;
}

// Sunlight gathered by the surface: 1 on average, bright lines up to 4.
fn net(p: vec2f, gx: vec2f, gy: vec2f) -> f32 {
    if PLAIN {
        // Two drifting copies of one picture.
        let q = p / water.loops.w;
        let size = f32(textureDimensions(net_loop).x);
        let level = log2(max(length(gx), length(gy)) * size / water.loops.w + 0.001);
        let t = water.now.y;
        let one = textureSampleLevel(net_loop, looped, q + t * vec2f(0.021, 0.013), 0, level).r;
        let two = textureSampleLevel(net_loop, looped, q.yx * 0.83 - t * vec2f(0.017, 0.023), 0, level).r;
        let c = min(one, two);
        return c * c * water.scale.x * 1.35;
    }
    let a = floor(water.phase.y);
    let b = (a + 1.0) % water.phase.w;
    let k = water.phase.y - a;
    let q = p / water.loops.w;
    let qx = gx / water.loops.w;
    let qy = gy / water.loops.w;
    var c = mix(net_at(q, a, qx, qy), net_at(q, b, qx, qy), k);
    if RICH {
        let r = mat2x2f(0.7431, 0.6691, -0.6691, 0.7431) * 0.71;
        let on = r * q + vec2f(0.37, 0.11) + water.now.y * vec2f(0.007, -0.011);
        let d = (b + 1.0) % water.phase.w;
        c = c * 0.62 + mix(net_at(on, b, r * qx, r * qy), net_at(on, d, r * qx, r * qy), k) * 0.38;
    }
    return c * c * water.scale.x;
}

// How far outside the large hole, below 0 in it.
fn beside_pit(p: vec2f) -> f32 {
    let o = max(water.pit.xy - p, p - water.pit.zw);
    return max(o.x, o.y);
}

// How much of the upper floor's lamps burns at p.
fn lamps_at(p: vec3f) -> f32 {
    if !ROOMS || water.dim.x + water.dim.y > 1.999 || p.y < water.room.x + 0.05 || p.y > water.room.z + 0.1 {
        return 1.0;
    }
    let d = abs(p.xz - water.block.xy) - water.block.zw;
    let k = 1.0 - smoothstep(-1.5, 3.0, max(d.x, d.y));
    let b = 1.0 - smoothstep(0.0, water.buzz.z, distance(p.xz, water.buzz.xy));
    return mix(1.0, water.dim.x, k) * mix(1.0, water.dim.y, b);
}

// How much of the sun comes through the glass of the roof to p, in hard bars.
fn roof_at(p: vec3f) -> f32 {
    if ROOMS {
        // No windows: the same soft light everywhere.
        return 0.34;
    }
    if water.flat_walls.w > 0.5 {
        // No glass and no bars: as much as comes through on average.
        return 0.4;
    }
    let up = water.roof.x - p.y;
    let q = p.xz + water.lean.xy * up;
    let soft = 0.03 + up * 0.007;
    let z = min(abs(abs(q.y) - water.glass.x), abs(q.y));
    let pane = water.roof.w;
    let bar = abs(fract(q.x / pane) - 0.5) * pane;
    let bay = (1.0 - smoothstep(-soft, soft, z - water.roof.y)) * smoothstep(-soft, soft, pane / 2.0 - bar - 0.13);
    return bay * (1.0 - smoothstep(-soft, soft, abs(q.x) - water.roof.z));
}

// Looking up through the surface at something dry at p: a bright, wobbling round window overhead,
// and past its edge only a mirror of the pool's bed. It is part of what lies behind and never a sheet
// in between, so that a player who stands up there is as plain to see as in air.
fn overhead(p: vec3f, seen: vec3f) -> vec3f {
    let eye = frame.eye.xyz;
    let way = p - eye;
    let far = length(way);
    let up = water.now.x - eye.y;
    let t = clamp(up / max(way.y, 0.01), 0.0, 1.0);
    let x = eye.xz + way.xz * t;
    let run = far * t;
    let g = 0.004 + 0.0022 * run * run / max(up, 0.3);
    let s = surface_at(x, vec2f(g, 0.0), vec2f(0.0, g));
    let c = (way.y + dot(s.xy, way.xz) * 1.5) / far;
    let window = smoothstep(0.55, 0.68, c);
    var col = seen * vec3f(0.85, 1.0, 1.0);
    if window < 1.0 {
        let k = way.xz / max(way.y, 0.12 * far) + s.xy * 3.4;
        let h = water.now.x - BED;
        let m = x + k * h;
        let len = h * sqrt(1.0 + dot(k, k));
        let gm = g * 2.0 + 0.004 * len;
        let light = net(m + water.lean.xy * 0.72 * h, vec2f(gm, 0.0), vec2f(0.0, gm));
        let lit = roof_at(vec3f(m.x, BED, m.y));
        var bed = vec3f(0.2, 0.52, 0.52) * (0.3 + 0.3 * light * (0.3 + 0.7 * lit));
        if !ROOMS && water.flat_walls.w < 0.5 && abs(m.y) < 7.9 {
            let l = abs(abs(abs(m.y) - 3.2) - 1.6);
            bed *= mix(vec3f(1.0), vec3f(0.12, 0.34, 0.45), 1.0 - smoothstep(0.1, 0.16 + gm, l));
        }
        let glass = mix(water.haze.rgb, bed, 0.9 * exp(-0.075 * len)) * clamp(1.0 + s.x * 1.1 + s.y * 0.8, 0.55, 1.6);
        col = mix(glass, col, window);
    }
    // The window's edge, where the light gathers.
    col += vec3f(0.5, 0.95, 1.0) * smoothstep(0.5, 0.6, c) * (1.0 - smoothstep(0.62, 0.74, c)) * 0.16;
    return col * fade(vec3f(0.2, 0.055, 0.045) * run) + water.haze.rgb * (1.0 - fade1(0.07 * run));
}

// The way from p along r to the walls at so much on both sides of the middle. Along one of them it never ends.
fn sides(p: vec2f, r: vec2f, most: vec2f) -> vec2f {
    let way = select(r, vec2f(1e-5), abs(r) < vec2f(1e-5));
    return (sign(way) * most - p) / way;
}

// What a ray that leaves the water at p meets, worked out from the plan of the building.
fn hall_at(p: vec3f, r: vec3f) -> vec3f {
    if water.flat_walls.w > 0.5 {
        let t = sides(p.xz, r.xz, water.hall.xy);
        let top = select(water.hall.z, water.room.x, ROOMS);
        return select(water.flat_walls.rgb, water.flat_ceiling.rgb, (top - p.y) / r.y < min(t.x, t.y));
    }
    if ROOMS {
        return rooms_at(p, r);
    }
    let side = sides(p.xz, r.xz, water.hall.xy);
    let t = vec3f(side.x, (water.hall.z - p.y) / r.y, side.y);
    let d = min(t.x, min(t.y, t.z));
    let h = p + r * d;
    if d == t.y {
        let z = min(abs(abs(h.z) - water.glass.x), abs(h.z));
        let pane = water.roof.w;
        let bar = abs(fract(h.x / pane) - 0.5) * pane;
        let glass = (1.0 - smoothstep(-0.06, 0.06, z - water.roof.y)) * step(abs(h.x), water.roof.z)
            * smoothstep(-0.05, 0.05, pane / 2.0 - bar - 0.13);
        let wood = vec3f(0.17, 0.085, 0.04) * (0.7 + 0.3 * step(0.5, fract(h.z * 1.3)));
        return mix(wood, vec3f(1.5, 1.9, 2.15), glass);
    }
    var c = mix(vec3f(0.5, 0.44, 0.36), vec3f(0.3, 0.27, 0.23), clamp((h.y - 8.0) / 17.0, 0.0, 1.0));
    if h.y < water.hall.w {
        c = vec3f(0.03, 0.17, 0.2);
    }
    if h.y < 6.4 {
        c = vec3f(0.3, 0.29, 0.26);
    }
    if d == t.z {
        let w = abs(fract(h.x / 9.0 + 0.5) - 0.5) * 9.0;
        if w < 2.6 && h.y > 11.0 && h.y < 20.0 && abs(h.x) < 22.6 {
            c = vec3f(0.85, 1.12, 1.3);
        }
    }
    return c;
}

fn rooms_at(p: vec3f, r: vec3f) -> vec3f {
    let up = max(r.y, 0.02);
    let t = (water.room.x - p.y) / up;
    var c = mix(vec3f(0.5, 0.58, 0.57), vec3f(0.3, 0.42, 0.43), smoothstep(4.0, 20.0, t));
    let o = beside_pit((p + r * t).xz);
    if o < 0.6 {
        // Through the hole: yellow, and the lamps in rows.
        let h = p + r * ((water.room.z - p.y) / up);
        let far = max(abs(h.x) - 24.0, abs(h.z) - 19.0);
        let apart = vec2f(7.2, 4.8);
        let g = abs(fract(h.xz / apart + vec2f(0.5, 0.0)) - 0.5) * apart;
        let tube = 1.0 - smoothstep(-0.1, 0.1, max(g.x - 1.2, g.y - 0.6));
        var room = mix(vec3f(0.4, 0.33, 0.17), vec3f(0.34, 0.25, 0.09), smoothstep(-0.2, 0.2, far));
        room = mix(room, vec3f(1.7, 1.55, 1.1), tube * step(far, 0.0));
        c = mix(room, c, smoothstep(0.0, 0.6, o));
    }
    return c;
}
