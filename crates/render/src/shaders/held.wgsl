// The gun in our own hands. It is in the camera's space, lit by the world's lights, and nearer
// than anything in the world.

struct Held {
    // From the gun to the camera.
    place: mat4x4f,
    // Takes the camera's space to the picture; its near plane is closer.
    project: mat4x4f,
    charge: Charge,
    // How bright the flare at the muzzle is.
    flare: vec4f,
}

@group(1) @binding(0) var<uniform> held: Held;
@group(1) @binding(1) var<uniform> finish: Finish;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) seen: vec3f,
    @location(1) normal: vec3f,
    @location(2) gun: vec3f,
    @location(3) gun_normal: vec3f,
    @location(4) @interpolate(flat) part: i32,
    @location(5) edge_axis: vec2f,
}

@vertex
fn vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) info: vec3f) -> Out {
    let seen = held.place * vec4f(pos, 1.0);
    let n = (held.place * vec4f(normal, 0.0)).xyz;
    return Out(held.project * seen, seen.xyz, n, pos, normal, i32(info.x + 0.5), info.yz);
}

fn to_world(v: vec3f) -> vec3f {
    return frame.right.xyz * v.x + frame.up.xyz * v.y - frame.forward.xyz * v.z;
}

@fragment
fn fragment(v: Out) -> @location(0) vec4f {
    let gx = dpdx(v.gun);
    let gy = dpdy(v.gun);
    let sx = normalize(dpdx(v.seen));
    let sy = normalize(dpdy(v.seen));
    let px = max(length(abs(gx) + abs(gy)), 1e-6);
    let gn = normalize(v.gun_normal);
    var n = normalize(v.normal);
    let eye = normalize(-v.seen);

    let h = gun_height(v.gun, gn, v.part, v.edge_axis.y, px);
    let hx = gun_height(v.gun + gx, gn, v.part, v.edge_axis.y, px) - h;
    let hy = gun_height(v.gun + gy, gn, v.part, v.edge_axis.y, px) - h;
    let slope = clamp(vec2f(hx / max(length(gx), 1e-6), hy / max(length(gy), 1e-6)), vec2f(-1.2), vec2f(1.2));
    let r1 = cross(sy, n);
    let r2 = cross(n, sx);
    let det = dot(sx, r1);
    let flat_n = n;
    n = normalize(abs(det) * n - sign(det) * (slope.x * r1 + slope.y * r2));

    let k = gun_skin(v.gun, gn, v.part, v.edge_axis.x, v.edge_axis.y, abs(dot(flat_n, eye)), px, held.charge);
    let s = surface(k.albedo * mix(1.0, k.ao, 0.55), k.rough, k.metal, flat_n);
    let wn = to_world(n);
    let we = to_world(eye);
    let sun = lamp(s, wn, we, frame.sun_dir.xyz, frame.sun.rgb);
    let fill = lamp(s, wn, we, frame.fill_dir.xyz, frame.fill.rgb);
    // A soft light from the upper left goes with the view, so that its shape always reads.
    let sky = frame.hemi_sky.rgb / max(frame.hemi_sky.w, 1e-3);
    let key = lamp(s, n, eye, normalize(vec3f(-1.2, 1.4, 1.5)), mix(vec3f(1.0), sky, 0.5) * 0.55);
    let strength = max(0.42, frame.range.w);
    var around = ambient(s, wn, we, vec3f(studio_diffuse(wn) * strength), vec3f(studio_gloss(wn, we, s.rough) * strength));
    around.diffuse += hemisphere(wn) * s.diffuse / PI;
    var c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + key.diffuse + key.gloss;
    c += (around.diffuse + around.gloss) * k.ao + k.emit;
    if v.part < GLOW {
        c += k.albedo * gun_bounce(v.gun, gn, held.charge);
    }
    return vec4f(c, 1.0);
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
fn flare_vertex(@builtin(vertex_index) i: u32) -> Flare {
    let strong = held.flare.x;
    let calm = held.flare.z;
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
    let c = cos(held.flare.y);
    let s = sin(held.flare.y);
    let at = MUZZLE + vec3f(vec2f(c * p.x - s * p.y, s * p.x + c * p.y) * size, p.z * sign(size) - 0.01);
    // Paper doesn't glow: the heart is white, not a lamp.
    let color = min(finish.accent_hot.rgb * light, vec3f(1.4));
    return Flare(held.project * held.place * vec4f(at, 1.0), color);
}

@fragment
fn flare_fragment(v: Flare) -> @location(0) vec4f {
    return vec4f(v.color, 1.0);
}
