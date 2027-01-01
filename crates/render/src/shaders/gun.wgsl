// The standard gun: one body whose parts move by their number.

const BARREL = vec3f(0.0, 0.03, 0.0);
const MUZZLE = vec3f(0.0, 0.03, -0.9);
const COILS = 4;
const METAL = 1;
const GLOW = 5;
const CORE = 6;
const WINDOW = 7;
const CAP = 8;
const COIL = 9;
const PAINT = 13;

// On a slow machine nothing stands out of the surface, and the coils light nothing.
override FINE: bool = true;

struct Gun {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    // part, edge, axis
    @location(2) info: vec3f,
    // 1 breech, 2 pump, 3 trigger, 4 heat sinks, 5 prongs, and the coils from 6
    @location(3) moves: f32,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) gun: vec3f,
    @location(3) gun_normal: vec3f,
    @location(4) info: vec3f,
    @location(5) @interpolate(flat) gun_of: u32,
}

fn spun(v: vec3f, id: f32) -> vec3f {
    if id < 5.5 {
        return v;
    }
    let a = guns[which].spin[i32(id - 5.5)];
    let c = cos(a);
    let s = sin(a);
    return vec3f(c * v.x - s * v.y, s * v.x + c * v.y, v.z);
}

fn moved(v: Gun) -> vec3f {
    var p = v.pos;
    let m = guns[which].moves;
    if v.moves < 0.5 {
        return p;
    }
    if v.moves < 1.5 {
        p.z += m.x * 0.056;
    } else if v.moves < 2.5 {
        p.z += m.y * 0.05;
    } else if v.moves < 3.5 {
        p.z += m.z * 0.007;
    } else if v.moves < 4.5 {
        p.y += m.w * 0.007;
    } else if v.moves < 5.5 {
        p += vec3f(normalize(p.xy - BARREL.xy + 1e-5) * m.w * 0.007 * (1.0 - smoothstep(-0.92, -0.79, p.z)), 0.0);
    } else {
        p = spun(p - BARREL, v.moves) + BARREL;
    }
    return p;
}

@vertex
fn vertex(v: Gun, @builtin(instance_index) gun: u32) -> Out {
    take(gun);
    let m = guns[gun].place;
    let world = (m * vec4f(moved(v), 1.0)).xyz;
    let n = (m * vec4f(spun(v.normal, v.moves), 0.0)).xyz;
    return Out(frame.view_proj * vec4f(world, 1.0), world, n, v.pos, v.normal, v.info, gun);
}

@vertex
fn shadow(v: Gun, @builtin(instance_index) gun: u32) -> @builtin(position) vec4f {
    return frame.view_proj * guns[gun].place * vec4f(v.pos, 1.0);
}

fn skin_of(v: Out, n: vec3f, gn: vec3f) -> GunSurf {
    gPx = max(length(fwidth(v.gun)), 1e-6);
    return gunSurface(v.gun, gn, v.info, n, normalize(frame.eye.xyz - v.world));
}

// Close enough to see every screw: ours, and one that is looked at.
@fragment
fn near(v: Out) -> @location(0) vec4f {
    take(v.gun_of);
    let gx = dpdx(v.gun);
    let gy = dpdy(v.gun);
    let sx = dpdx(v.world);
    let sy = dpdy(v.world);
    let gn = normalize(v.gun_normal);
    let flat_n = normalize(v.normal);
    let k = skin_of(v, flat_n, gn);
    var n = flat_n;
    let lit = guns[v.gun_of].flare.w;
    var emit = k.emit + finishes[wears].accent_hot.rgb * select(0.8, lit, lit > 0.0) * k.glow;
    if FINE {
        let h = gunHeight(v.gun, gn, v.info);
        let hx = gunHeight(v.gun + gx, gn, v.info) - h;
        let hy = gunHeight(v.gun + gy, gn, v.info) - h;
        let slope = clamp(vec2f(hx / max(length(gx), 1e-6), hy / max(length(gy), 1e-6)), vec2f(-1.2), vec2f(1.2));
        let r1 = cross(normalize(sy), n);
        let r2 = cross(n, normalize(sx));
        let det = dot(normalize(sx), r1);
        n = normalize(abs(det) * n - sign(det) * (slope.x * r1 + slope.y * r2));
        if v.info.x < 4.5 || v.info.x > 12.5 {
            emit += k.lit * gunBounce(v.gun, gn);
        }
    }
    let c = lit_gun(Stuff(k.albedo * mix(1.0, k.ao, 0.55), k.rough, k.metal, k.ao, emit), n, flat_n, v.world, v.at.xy);
    return vec4f(fogged(sheened(c, flat_n, v.world), v.world), solid());
}

// What glows on somebody else's gun is calm but for the pulse of a shot at its muzzle.
fn energy(part: i32, z: f32) -> vec3f {
    let fill = guns[which].window.w;
    var k = 0.9;
    var hot = 0.0;
    if part >= COIL {
        let p = clamp(fill * f32(COILS) - f32(COILS - 1 - (part - COIL)), 0.0, 1.0);
        k = mix(0.08, 1.0, p * p * (3.0 - 2.0 * p));
    } else if part == CORE {
        k = mix(0.12, 0.9, fill);
    } else if part == WINDOW {
        k = 0.3 + 0.5 * fill;
    } else if part == CAP {
        k = 0.25 + 0.45 * fill;
    } else {
        hot = 0.25;
    }
    let front = 1.0 - smoothstep(-0.86, -0.5, z);
    let rail = guns[which].rail;
    let pulse = rail.w * front * select(2.2, 5.0, part == GLOW);
    return mix(finishes[wears].accent.rgb, finishes[wears].accent_hot.rgb, hot) * k * guns[which].pace.w + rail.rgb * pulse;
}

@fragment
fn far(v: Out) -> @location(0) vec4f {
    take(v.gun_of);
    let n = normalize(v.normal);
    let part = i32(v.info.x + 0.5);
    let gn = normalize(v.gun_normal);
    let px = max(length(fwidth(v.gun)), 1e-6);
    if part >= GLOW && part < PAINT {
        return vec4f(fogged(energy(part, v.gun.z), v.world), solid());
    }
    gPx = px;
    let k = gunSurface(v.gun, gn, v.info, n, normalize(frame.eye.xyz - v.world));
    let emit = k.emit + finishes[wears].accent_hot.rgb * 0.8 * k.glow;
    let c = lit_gun(Stuff(k.albedo * mix(1.0, k.ao, 0.55), k.rough, k.metal, k.ao, emit), n, n, v.world, v.at.xy);
    return vec4f(fogged(sheened(c, n, v.world), v.world), solid());
}

struct Flare {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) color: vec3f,
}

// A flat, uneven star with a white heart, and two darts down the bore. It is there in one frame,
// then it folds up; it never turns see-through. Nothing of it reaches the crosshair.
const ARMS = array(0.17, 0.09, 0.14, 0.11, 0.18, 0.08, 0.13);

fn star_corner(i: u32) -> vec2f {
    let arm = i / 6u;
    let middle = f32(arm) / 7.0 * 2.0 * PI;
    let half = PI / 7.0;
    let corner = i % 6u;
    if corner == 0u || corner == 3u {
        return vec2f(0.0);
    }
    if corner == 2u || corner == 4u {
        return ARMS[arm] * vec2f(cos(middle), sin(middle));
    }
    let at = middle + select(half, -half, corner == 1u);
    return 0.055 * vec2f(cos(at), sin(at));
}

@vertex
fn flare_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) gun: u32) -> Flare {
    take(gun);
    let strong = guns[gun].flare.x;
    let calm = frame.forward.w;
    var p = vec3f(0.0);
    var light = 1.15;
    if i < 42u {
        p = vec3f(star_corner(i), 0.0);
    } else if i < 84u {
        p = vec3f(star_corner(i - 42u) * 0.55 * (1.0 - calm), 0.002);
        light = 9.0;
    } else {
        let wide = array(0.022, -0.022, 0.0, 0.022, -0.022, 0.0)[i % 6u] * (1.0 - calm);
        let along = array(-0.06, -0.06, -0.42, -0.06, -0.06, 0.0)[i % 6u];
        p = vec3f(select(vec2f(0.0, wide), vec2f(wide, 0.0), i < 90u), along);
    }
    let size = select(0.0, min(strong / 0.6, 1.0) * mix(1.0, 0.6, calm), strong > 0.06);
    let c = cos(guns[gun].flare.y);
    let s = sin(guns[gun].flare.y);
    let at = MUZZLE + vec3f(vec2f(c * p.x - s * p.y, s * p.x + c * p.y) * size, p.z * sign(size) - 0.01);
    // Paper doesn't glow: the heart is white, not a lamp.
    let color = min(finishes[wears].accent_hot.rgb * light, vec3f(1.4));
    return Flare(frame.view_proj * guns[gun].place * vec4f(at, 1.0), color);
}

@fragment
fn flare_fragment(v: Flare) -> @location(0) vec4f {
    return vec4f(v.color, 1.0);
}

struct Claw {
    @builtin(position) at: vec4f,
    @location(0) q: vec2f,
    @location(1) @interpolate(flat) light: vec3f,
}

// The flash at somebody else's muzzle: a small ring, gone in a tenth of a second.
@vertex
fn claw_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) gun: u32) -> Claw {
    let q = array(vec2f(-1.0), vec2f(1.0, -1.0), vec2f(1.0), vec2f(-1.0), vec2f(1.0), vec2f(-1.0, 1.0))[i];
    let k = guns[gun].flare.z;
    let m = guns[gun].place;
    var p = frame.view * m * vec4f(MUZZLE - vec3f(0.0, 0.0, 0.02), 1.0);
    p += vec4f(q * 0.2 * length(m[0].xyz) * sign(k), 0.0, 0.0);
    return Claw(frame.proj * p, q, guns[gun].rail.rgb * k);
}

@fragment
fn claw_fragment(v: Claw) -> @location(0) vec4f {
    let r = length(v.q);
    let ring = exp(-pow((r - 0.55) / 0.14, 2.0));
    return vec4f(v.light * (ring * 1.5 + exp(-r * r * 16.0) * 2.0) * max(1.0 - r, 0.0), 0.0);
}
