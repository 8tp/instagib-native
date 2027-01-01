// The railgun's own look, for the one in our hands and the ones in theirs. Its parts carry their
// number; everything on them is worked out from where on the gun a pixel is. Only the plain finish
// yet; the web game's others are patterns on top of this (`src/game/gun/gun-material.ts`).

const BODY = 0;
const METAL = 1;
const METAL_LT = 2;
const RUBBER = 3;
const CARBON = 4;
const GLOW = 5;
const CORE = 6;
const WINDOW = 7;
const CAP = 8;
const COIL = 9;
const BARREL_Y = 0.03;
const MUZZLE = vec3f(0.0, 0.03, -0.9);

struct Finish {
    // w: roughness
    colors: array<vec4f, 8>,
    // x: metalness
    metals: array<vec4f, 8>,
    coil_z: vec4f,
    edge: vec4f,
    accent: vec4f,
    accent_hot: vec4f,
}

// What the energy in one gun does now.
struct Charge {
    coils: array<vec4f, 4>,
    core: vec4f,
    // w: how full
    window: vec4f,
    cap: vec4f,
    // Light of the discharge on the barrel.
    flash: vec4f,
}

fn gun_hash(q: vec3f) -> f32 {
    var p = fract(q * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn gun_hash2(p: vec2f) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn gun_noise(x: vec3f) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    let o = vec2f(0.0, 1.0);
    let low = mix(mix(gun_hash(i), gun_hash(i + o.yxx), f.x), mix(gun_hash(i + o.xyx), gun_hash(i + o.yyx), f.x), f.y);
    let high = mix(mix(gun_hash(i + o.xxy), gun_hash(i + o.yxy), f.x), mix(gun_hash(i + o.xyy), gun_hash(i + o.yyy), f.x), f.y);
    return mix(low, high, f.z);
}

// Around the axis of what was turned on a lathe, else straight onto the nearest side.
fn gun_uv(p: vec3f, n: vec3f, axis: f32) -> vec2f {
    if axis > -9.0 {
        let d = p.xy - vec2f(0.0, axis);
        return vec2f(atan2(d.x, d.y) * max(length(d), 0.03), p.z);
    }
    let a = abs(n);
    if a.x >= a.y && a.x >= a.z {
        return p.zy;
    }
    return select(p.xy, p.xz, a.y >= a.z);
}

// A detail this small fades to its average before it gets smaller than a pixel.
fn gun_fade(cell: f32, px: f32) -> f32 {
    return 1.0 - smoothstep(0.18, 0.45, px / cell);
}

fn gun_line(d: f32, half: f32, px: f32) -> f32 {
    return 1.0 - smoothstep(half - px * 0.75, half + px * 0.75, d);
}

fn gun_seam(p: vec3f, n: vec3f, part: i32, px: f32) -> f32 {
    if part != BODY || p.z < -0.25 || p.z > 0.15 {
        return 0.0;
    }
    var m = max(gun_line(abs(p.z - 0.048), 0.0009, px), gun_line(abs(p.z + 0.155), 0.0009, px));
    if abs(n.x) > 0.7 {
        m = max(m, gun_line(abs(p.y - 0.004), 0.0008, px));
    }
    return m * gun_fade(0.004, px);
}

fn gun_grip(p: vec3f, part: i32) -> bool {
    return part == RUBBER && ((p.y < -0.075 && p.z > 0.02 && p.z < 0.2) || p.z > 0.425);
}

fn gun_stipple(uv: vec2f, px: f32) -> f32 {
    let q = uv / 0.0036;
    let f = fract(q + vec2f(0.5 * (floor(q.y) - 2.0 * floor(q.y * 0.5)), 0.0)) - 0.5;
    return (1.0 - smoothstep(0.22, 0.34, length(f))) * gun_fade(0.0036, px);
}

const TOW = 0.024;

fn gun_twill(uv: vec2f) -> vec2f {
    let q = uv / TOW;
    let c = floor(q);
    let f = fract(q);
    let sum = c.x + c.y;
    let weft = sum - 4.0 * floor(sum * 0.25) < 2.0;
    return vec2f(select(f.x, f.y, weft), select(0.0, 1.0, weft));
}

// Where parts meet little light gets in.
fn gun_ao(p: vec3f, n: vec3f, part: i32) -> f32 {
    if part >= GLOW {
        return 1.0;
    }
    var ao = 0.8 + 0.2 * smoothstep(-0.9, 0.35, n.y);
    let r = length(p.xy - vec2f(0.0, BARREL_Y));
    if p.z < -0.24 && p.z > -0.78 && r < 0.058 {
        for (var i = 0; i < 4; i++) {
            let d = max(abs(p.z - finish.coil_z[i]) - 0.025, 0.0) / 0.014;
            ao *= 1.0 - 0.5 * exp(-d * d);
        }
        let back = max(-0.3 - p.z, 0.0) / 0.02;
        let front = max(p.z + 0.766, 0.0) / 0.02;
        ao *= (1.0 - 0.45 * exp(-back * back)) * (1.0 - 0.45 * exp(-front * front));
    }
    if part == BODY {
        if abs(n.x) > 0.7 {
            ao *= 1.0 - 0.32 * smoothstep(0.058, 0.079, p.y);
        }
        ao *= (1.0 - 0.3 * smoothstep(0.112, 0.14, p.z)) * (1.0 - 0.35 * smoothstep(0.212, 0.245, -p.z));
    }
    if part == METAL_LT && p.y > 0.1 && abs(p.x) < 0.029 && p.z > -0.08 && p.z < 0.1 {
        ao *= mix(0.45, 1.0, smoothstep(0.1005, 0.113, p.y));
    }
    if part == METAL && p.y > 0.098 && p.y < 0.102 && abs(p.x) < 0.029 {
        ao *= 0.55;
    }
    if part == RUBBER && p.y < -0.03 && p.y > -0.12 && p.z > 0.0 && p.z < 0.2 {
        ao *= mix(0.55, 1.0, smoothstep(0.04, 0.085, -p.y));
    }
    return ao;
}

// Metres cut into the surface or standing out of it.
fn gun_height(p: vec3f, n: vec3f, part: i32, axis: f32, px: f32) -> f32 {
    let uv = gun_uv(p, n, axis);
    var h = 0.0;
    if gun_grip(p, part) {
        h -= 0.00035 * gun_stipple(uv, px);
    }
    h -= 0.0007 * gun_seam(p, n, part, px);
    if part == CARBON {
        h += 0.0005 * sin(gun_twill(uv).x * PI) * gun_fade(TOW * 2.0, px);
    }
    return h;
}

struct Skin {
    albedo: vec3f,
    rough: f32,
    metal: f32,
    ao: f32,
    emit: vec3f,
}

fn gun_skin(p: vec3f, n: vec3f, part: i32, edge: f32, axis: f32, nv: f32, px: f32, c: Charge) -> Skin {
    var slot = 5;
    if part <= CARBON {
        slot = part;
    } else if part == CORE {
        slot = 6;
    } else if part == WINDOW {
        slot = 7;
    }
    var s: Skin;
    s.albedo = finish.colors[slot].rgb;
    s.rough = finish.colors[slot].w;
    s.metal = finish.metals[slot].x;
    s.ao = gun_ao(p, n, part);
    let uv = gun_uv(p, n, axis);
    let time = frame.eye.w;

    if part >= COIL {
        let i = part - COIL;
        let crown = smoothstep(0.06, 0.066, length(p.xy - vec2f(0.0, BARREL_Y)));
        let dz = (p.z - finish.coil_z[i]) / 0.0045;
        let wind = mix(0.86, 0.72 + 0.28 * abs(cos(p.z * 785.4)), gun_fade(0.004, px));
        let light = c.coils[i].rgb;
        s.emit = light * (0.5 + 0.38 * crown) * wind + dot(light, vec3f(0.3333)) * 0.28 * exp(-dz * dz) * crown;
        s.rough = 0.22;
        s.metal = 0.85;
    } else if part == GLOW {
        s.emit = finish.accent.rgb * c.core.w;
    } else if part == CAP {
        s.emit = c.cap.rgb * (0.8 + 0.2 * sin(p.z * 90.0 - time * 6.0));
    } else if part == CORE {
        s.emit = c.core.rgb * (0.72 + 0.28 * sin(p.z * 70.0 + time * 16.0) * sin(p.z * 23.0 + time * 5.0 + 1.3));
    } else if part == WINDOW {
        let u = saturate((0.006 - p.z) / 0.142);
        let cell = fract(u * 6.0);
        let gap = smoothstep(0.0, 0.1, cell) * (1.0 - smoothstep(0.9, 1.0, cell));
        let y = abs(p.y - 0.036) / 0.015;
        s.emit = c.window.rgb * (0.08 + 0.92 * (1.0 - smoothstep(-0.02, 0.02, u - c.window.w))) * gap * (1.0 - 0.45 * y * y);
    }
    if part > CARBON {
        return s;
    }

    if part == BODY || part == METAL {
        s.rough += (gun_noise(vec3f(uv.x * 900.0, uv.y * 8.0, 0.0)) - 0.5) * 0.1 * gun_fade(0.004, px);
        s.albedo *= 0.93 + 0.14 * gun_noise(p * 16.0);
    }
    if part == CARBON {
        let t = gun_twill(uv);
        let tow = sin(t.x * PI);
        let fade = gun_fade(TOW * 2.0, px);
        let sheen = mix(0.4, 1.0, t.y) * (0.75 + 0.5 * (1.0 - nv) * (1.0 - nv));
        s.albedo *= 1.4 * mix(0.6, (0.12 + 1.6 * tow) * sheen, fade);
        s.rough = mix(0.22, 0.12 + 0.22 * (1.0 - tow), fade);
        s.metal = 0.3;
    }
    s.rough *= 0.9 + 0.28 * gun_noise(p * 21.0 + 3.1);
    if part == BODY {
        // Each panel is a plate of its own.
        let along = select(select(0.0, 1.0, p.z > -0.155), 2.0, p.z > 0.048);
        let zone = along + select(0.0, 3.0, abs(n.x) > 0.7 && p.y < 0.004);
        s.albedo *= (0.88 + 0.26 * gun_hash2(vec2f(zone, 7.0))) * (0.86 + 0.28 * smoothstep(-0.035, 0.085, p.y));
        s.rough += (gun_hash2(vec2f(zone, 13.0)) - 0.5) * 0.14;
    }
    let seam = gun_seam(p, n, part, px);
    s.albedo *= 1.0 - 0.6 * seam;
    s.rough = mix(s.rough, 0.8, seam);
    if gun_grip(p, part) {
        let dimple = gun_stipple(uv, px);
        s.albedo *= 1.0 + 0.5 * dimple;
        s.rough = mix(0.92, 0.62, dimple);
    }
    if part != RUBBER {
        // Edges are worn to the metal, here more and there less.
        let e = edge * (0.78 + 0.22 * mix(0.55, gun_noise(p * 260.0 + 7.3), gun_fade(0.004, px)));
        s.albedo = mix(s.albedo, finish.edge.rgb, 0.46 * e);
        s.metal = mix(s.metal, 1.0, 0.7 * e);
        s.rough = mix(s.rough, 0.34, 0.6 * e);
    }
    s.rough = clamp(s.rough, 0.06, 1.0);
    return s;
}

// What the energy parts throw on the metal around them.
fn gun_bounce(p: vec3f, n: vec3f, c: Charge) -> vec3f {
    var e = vec3f(0.0);
    let near = 1.0 - smoothstep(0.08, 0.12, length(p.xy - vec2f(0.0, BARREL_Y)));
    for (var i = 0; i < 4; i++) {
        let dz = (p.z - finish.coil_z[i]) / 0.045;
        e += c.coils[i].rgb * exp(-dz * dz);
    }
    e *= 0.07 * near;
    let d = p - MUZZLE;
    let l = normalize(-d + vec3f(0.0, 0.0, -0.05));
    return e + c.flash.rgb * exp(-dot(d, d) / 0.1444) * (0.35 + 0.65 * max(dot(n, l), 0.0));
}
