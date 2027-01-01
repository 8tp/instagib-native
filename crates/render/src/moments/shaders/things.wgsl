// What only some finishers and spawns throw about: cubes, bowling pins, the sides of a cardboard box,
// rings and columns of light, and lightning. The original is `src/game/fx-pool.ts` and `fx/ribbon.ts`.

struct Thing {
    // Three rows, from the shape to the world.
    place: mat3x4f,
    // w: which shape
    color: vec4f,
}

// Between two points of a bolt.
struct Spark {
    // w: metres wide
    a: vec4f,
    b: vec4f,
    along_a: vec4f,
    along_b: vec4f,
    color_a: vec4f,
    color_b: vec4f,
}

@group(1) @binding(0) var<storage, read> things: array<Thing>;
@group(1) @binding(1) var<storage, read> sparks: array<Spark>;

const CUBE = 0u;
const PIN = 1u;
const PANEL = 2u;
const OUTSIDE = 3u;
const BALL = 4u;
const HOOP = 5u;
const RING = 6u;
const COLUMN = 7u;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) normal: vec3f,
    @location(1) color: vec3f,
    @location(2) uv: vec2f,
    @location(3) to_eye: vec3f,
    @location(4) @interpolate(flat) shape: u32,
    // It is the side with the address on it
    @location(5) @interpolate(flat) to: f32,
}

// The outside of a box is the same thing once more.
override OUTER: bool = false;

@vertex
fn solid_vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f, @builtin(instance_index) i: u32) -> Out {
    let t = &things[i];
    let middle = vec3f((*t).place[0].w, (*t).place[1].w, (*t).place[2].w);
    // They can't fade: right before the eye they shrink instead.
    let near = smoothstep(0.3, 1.2, dot(middle - frame.eye.xyz, frame.forward.xyz));
    let world = vec4f(pos * near, 1.0) * (*t).place;
    let high = length(vec3f((*t).place[0].y, (*t).place[1].y, (*t).place[2].y));
    let deep = length(vec3f((*t).place[0].z, (*t).place[1].z, (*t).place[2].z));
    return Out(frame.view_proj * vec4f(world, 1.0), vec4f(normal, 0.0) * (*t).place, (*t).color.rgb, uv, frame.eye.xyz - world,
        u32((*t).color.w), step(high * 1.1, deep));
}

fn between(x: f32, a: f32, b: f32) -> f32 {
    return step(a, x) * step(x, b);
}

// A strip of tape over the fold, and an address on the side with the longer flap.
fn cardboard(color: vec3f, uv: vec2f, to: f32) -> vec3f {
    let q = (uv - 0.1) / 0.8;
    var c = mix(color, vec3f(0.42, 0.24, 0.1), step(abs(q.x - 0.5), 0.07) * step(0.62, q.y));
    let l = (q - vec2f(0.52, 0.1)) / vec2f(0.4, 0.42);
    let on = to * step(0.0, min(l.x, l.y)) * step(max(l.x, l.y), 1.0);
    let words = between(l.y, 0.14, 0.48) * step(0.45, fract(l.x * 7.0 + 0.3 * sin(l.x * 40.0)));
    let lines = between(l.y, 0.62, 0.7) + between(l.y, 0.8, 0.88) * step(l.x, 0.6);
    let ink = between(l.x, 0.12, 0.88) * max(words, lines);
    return mix(c, mix(vec3f(0.9, 0.88, 0.83), vec3f(0.03), ink), on);
}

@fragment
fn solid_fragment(v: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if v.shape == PANEL && front != OUTER {
        discard;
    }
    let n = normalize(v.normal) * select(-1.0, 1.0, front);
    let sun = max(dot(n, normalize(vec3f(0.35, 0.85, 0.4))), 0.0);
    let light = 0.22 + 0.4 * (0.5 + 0.5 * n.y) + 0.55 * sun;
    let plain = min(v.color, vec3f(1.0));
    if v.shape == CUBE {
        let e = abs(v.uv - 0.5) * 2.0;
        return vec4f(plain * light + v.color * (0.45 + 1.4 * pow(max(e.x, e.y), 9.0)), 1.0);
    }
    if v.shape == PIN {
        // White lacquer with two rings in the robot's colour.
        let ring = between(v.uv.y, 0.535, 0.59) + between(v.uv.y, 0.625, 0.68);
        let c = mix(vec3f(0.95, 0.93, 0.87), plain, min(ring, 1.0));
        return vec4f(c * (light + 0.12) + 0.5 * pow(sun, 24.0), 1.0);
    }
    if OUTER {
        return vec4f(cardboard(v.color, v.uv, v.to) * (light + 0.1), 1.0);
    }
    return vec4f(plain * light + v.color * 0.1, 1.0);
}

// --- light

@vertex
fn light_vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f, @builtin(instance_index) i: u32) -> Out {
    let t = &things[i];
    let world = vec4f(pos, 1.0) * (*t).place;
    return Out(frame.view_proj * vec4f(world, 1.0), vec4f(normal, 0.0) * (*t).place, (*t).color.rgb, uv, frame.eye.xyz - world,
        u32((*t).color.w), 0.0);
}

// Through these values at these places, straight from one to the next.
fn steps(x: f32, at: array<f32, 5>, value: array<f32, 5>) -> f32 {
    for (var i = 1; i < 5; i++) {
        if x < at[i] {
            return mix(value[i - 1], value[i], saturate((x - at[i - 1]) / (at[i] - at[i - 1])));
        }
    }
    return 0.0;
}

@fragment
fn light_fragment(v: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let far = length(v.to_eye);
    // It never fills the picture.
    var light = smoothstep(0.15, 0.6, far);
    if v.shape == RING {
        let r = (length(v.uv - 0.5) - 0.3) / 0.2;
        light *= steps(r, array(0.0, 0.45, 0.62, 0.78, 1.0), array(0.0, 0.25, 1.0, 0.25, 0.0));
    } else if v.shape == COLUMN {
        // Bright at its edges only, with fine streaks, and fading towards its top.
        let facing = abs(dot(normalize(v.normal), v.to_eye / far));
        let rim = pow(1.0 - facing, 2.2);
        let streak = pow(0.5 + 0.5 * sin(v.uv.x * 6.2831853 * 11.0 + v.uv.y * 3.0), 8.0);
        let high = smoothstep(0.0, 0.06, v.uv.y) * pow(max(1.0 - v.uv.y, 0.0), 1.4);
        light *= (rim * 0.85 + streak * 0.3 * (1.0 - facing * 0.5)) * high;
    } else if !front {
        discard;
    }
    return vec4f(v.color * light, 0.0);
}

// --- lightning

struct SparkOut {
    @builtin(position) at: vec4f,
    @location(0) color: vec3f,
    @location(1) side: f32,
}

// Never narrower than this, in pixels; what is narrower is darker instead.
const LEAST = 1.4;

@vertex
fn spark_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> SparkOut {
    let s = &sparks[which];
    let last = array(0u, 0u, 1u, 1u, 0u, 1u)[i % 6u] == 1u;
    let side = array(-1.0, 1.0, -1.0, -1.0, 1.0, 1.0)[i % 6u];
    let p = select((*s).a, (*s).b, last);
    let way = select((*s).along_a.xyz, (*s).along_b.xyz, last);
    let color = select((*s).color_a.rgb, (*s).color_b.rgb, last);
    var c = frame.view_proj * vec4f(p.xyz, 1.0);
    let d = frame.view_proj * vec4f(p.xyz + way * 0.05, 1.0);
    let half = vec2f(frame.sun_dir.w, 1.0) * frame.up.w * 0.5;
    let on = (d.xy / max(d.w, 1e-4) - c.xy / max(c.w, 1e-4)) * half;
    let long = length(on);
    let n = select(vec2f(0.0, 1.0), vec2f(-on.y, on.x) / long, long > 1e-5);
    var px = 0.5 * p.w / (max(c.w, 0.01) * frame.right.w);
    var k = 1.0;
    if px < LEAST * 0.5 && p.w > 0.0 {
        k = max(px / (LEAST * 0.5), 0.3);
        px = LEAST * 0.5;
    }
    c = vec4f(c.xy + n * (px * side) / half * c.w, c.zw);
    return SparkOut(c, color * k, side);
}

@fragment
fn spark_fragment(v: SparkOut) -> @location(0) vec4f {
    let off = abs(v.side);
    let peak = max(v.color.r, max(v.color.g, v.color.b));
    let core = 1.0 - smoothstep(0.0, 0.32, off);
    return vec4f(v.color * pow(max(1.0 - off, 0.0), 1.6) + core * min(peak, 1.6) * 0.55, 0.0);
}
