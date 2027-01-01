// The big screen, and all that its film shines on or is mirrored in; and the marks on the ground, which
// make it lighter or darker. The film's bytes are as in its file: f * f is near enough to light where
// only a shine of it is wanted.

struct Film {
    // The middle of the screen, x and y, and half its width and height
    rect: vec4f,
    // z of the screen, how much of the light somebody in the way takes, whether the hall is lit, and how
    // many rows of lamps the puddles mirror
    plane: vec4f,
    top: vec4f,
    mid: vec4f,
    low: vec4f,
    neon: vec4f,
    // w: how bright
    beam: vec4f,
    // From one end to the other. w: how far it hangs through, and how many lamps it has
    rows: array<array<vec4f, 2>, 24>,
}

@group(1) @binding(0) var<uniform> film: Film;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var shade: texture_depth_2d;
@group(1) @binding(3) var marks: texture_2d<f32>;
@group(1) @binding(4) var fine: sampler;

// ── The screen ──

struct Seen {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn screen(@builtin(vertex_index) i: u32) -> Seen {
    let corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let c = corners[i];
    return Seen(frame.view_proj * vec4f(film.rect.xy + c * film.rect.zw, film.plane.x, 1.0), vec2f(c.x, -c.y) * 0.5 + 0.5);
}

// How dark it is there, as `Shade` in screen.rs writes it: sixteen steps of depth, the darkest nearest.
fn shaded(uv: vec2f) -> f32 {
    let size = vec2i(textureDimensions(shade));
    let p = uv * vec2f(size) - 1.5;
    let start = vec2i(floor(p));
    let part = p - floor(p);
    var sum = 0.0;
    for (var y = 0; y < 5; y++) {
        let down = select(select(1.0, 1.0 - part.y, y == 0), part.y, y == 4);
        for (var x = 0; x < 5; x++) {
            let across = select(select(1.0, 1.0 - part.x, x == 0), part.x, x == 4);
            let d = textureLoad(shade, clamp(start + vec2i(x, y) - 1, vec2i(0), size - 1), 0);
            sum += select(0.0, 1.0 - floor(d * 16.0) / 16.0, d < 1.0) * across * down;
        }
    }
    return sum / 16.0;
}

@fragment
fn shown(v: Seen) -> @location(0) vec4f {
    let c = textureSample(picture, smooth_clamp, v.uv).rgb;
    let light = select(pow(c * 0.9478672986 + 0.0521327014, vec3f(2.4)), c * 0.0773993808, c <= vec3f(0.04045));
    var s = 0.0;
    if film.plane.y > 0.0 {
        s = shaded(v.uv);
    }
    return vec4f(light * 1.1 * (1.0 - film.plane.y * s), 1.0);
}

struct Light {
    @builtin(position) at: vec4f,
    @location(0) color: vec3f,
}

// From the lens to the picture, seen from outside.
@vertex
fn beam(@location(0) pos: vec3f, @location(1) color: vec3f) -> Light {
    return Light(frame.view_proj * vec4f(pos, 1.0), color * film.beam.rgb * film.beam.w);
}

// What it throws on the ground before it: twelve pieces of the picture, each a lamp in its colour of
// just now, on a coarse net.
@vertex
fn thrown(@location(0) pos: vec3f, @location(1) normal: vec3f) -> Light {
    var sum = vec3f(0.0);
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 4; i++) {
            let s = vec2f((f32(i) + 0.5) / 4.0, (f32(j) + 0.5) / 3.0);
            let f = textureSampleLevel(picture, smooth_clamp, vec2f(s.x, 1.0 - s.y), 0.0).rgb;
            let d = vec3f(film.rect.xy + (s * 2.0 - 1.0) * film.rect.zw, film.plane.x) - pos;
            let q = dot(d, d);
            sum += f * f * max(0.0, -d.z) * max(0.0, dot(d, normal)) / (q * q);
        }
    }
    let far = smoothstep(16.0, 2.0, pos.z) * smoothstep(27.0, 19.0, abs(pos.x));
    return Light(frame.view_proj * vec4f(pos, 1.0), sum * (film.rect.z * film.rect.w / 3.0) * far);
}

@fragment
fn lights_up(v: Light) -> @location(0) vec4f {
    return vec4f(0.5 + 0.5 * v.color * 1.2, 1.0);
}

@fragment
fn adds(v: Light) -> @location(0) vec4f {
    return vec4f(v.color, 1.0);
}

// ── Marks ──

struct Mark {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) k: f32,
}

@vertex
fn mark(@location(0) pos: vec3f, @location(1) uv: vec2f, @location(2) k: f32) -> Mark {
    return Mark(frame.view_proj * vec4f(pos, 1.0), vec2f(uv.x, 1.0 - uv.y), k);
}

@fragment
fn worn(v: Mark) -> @location(0) vec4f {
    var m = textureSample(marks, fine, v.uv).rgb * 2.0 - 1.0;
    m = select(m, m * 2.6, m >= vec3f(0.0));
    return vec4f(0.5 * max(vec3f(0.0), 1.0 + m * v.k), 1.0);
}

// ── Puddles ──

struct Puddle {
    @builtin(position) at: vec4f,
    @location(0) spot: vec3f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) rows: u32,
}

// `spot`: where in it, -1 to 1, which one, and a bit for every row of lamps near enough to be seen in it.
@vertex
fn puddle(@location(0) pos: vec3f, @location(1) spot: vec4f) -> Puddle {
    return Puddle(frame.view_proj * vec4f(pos, 1.0), spot.xyz, pos, u32(spot.w));
}

// How near the ray passes a stretch between two points: squared, by the way it had to go. And where.
fn past(at: vec3f, r: vec3f, a: vec3f, b: vec3f) -> vec2f {
    let d = b - a;
    let w = at - a;
    let dd = dot(d, d);
    let rd = dot(r, d);
    let t = saturate((dot(d, w) - rd * dot(r, w)) / max(1e-4, dd - rd * rd));
    let p = a + d * t - at;
    let s = max(0.5, dot(p, r));
    let o = p - r * s;
    return vec2f(dot(o, o) / (s * s), t);
}

fn tube(at: vec3f, r: vec3f, a: vec3f, b: vec3f) -> vec3f {
    let q = past(at, r, a, b).x;
    return film.neon.rgb * (exp(-q * 9000.0) * 1.6 + exp(-q * 160.0) * 0.35);
}

@fragment
fn mirrors(v: Puddle) -> @location(0) vec4f {
    let a = atan2(v.spot.y, v.spot.x);
    let edge = 0.8 + 0.09 * sin(a * 3.0 + v.spot.z * 2.3) + 0.07 * sin(a * 5.0 - v.spot.z * 4.1) + 0.035 * sin(a * 11.0 + v.spot.z);
    let inside = edge - length(v.spot.xy);
    if inside < -0.14 {
        discard;
    }
    let water = smoothstep(0.0, 0.05, inside);
    let wet = smoothstep(-0.14, 0.0, inside);
    let way = normalize(v.world - frame.eye.xyz);
    var r = vec3f(way.x, abs(way.y), way.z);
    r += 0.008 * vec3f(sin(v.world.x * 9.0 + v.world.z * 5.0), 0.0, sin(v.world.z * 11.0 - v.world.x * 4.0));
    r = normalize(r);
    var c = mix(film.low.rgb, film.mid.rgb, smoothstep(0.02, 0.24, r.y));
    c = mix(c, film.top.rgb, smoothstep(0.2, 0.7, r.y));
    let t = (film.plane.x - v.world.z) / min(r.z, -1e-3);
    let p = (v.world.xy + r.xy * t - film.rect.xy) / film.rect.zw;
    if r.z < -1e-3 && abs(p.x) < 1.0 && abs(p.y) < 1.0 {
        let f = textureSampleLevel(picture, smooth_clamp, vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5), 0.0).rgb;
        c = f * f * 1.15;
    } else if r.z < -1e-3 && abs(p.x) < 1.05 && p.y > -1.6 && p.y < 1.0 {
        c *= 0.25;
    }
    var shine = tube(v.world, r, vec3f(-43.0, 4.27, -12.4), vec3f(-28.4, 4.27, -12.4))
        + tube(v.world, r, vec3f(-28.4, 4.27, -12.4), vec3f(-28.4, 4.27, -26.4));
    shine *= film.plane.z;
    for (var i = 0u; i < u32(film.plane.w); i++) {
        if ((v.rows >> i) & 1u) == 0u {
            continue;
        }
        let start = film.rows[i][0];
        let to = film.rows[i][1];
        let sag = vec3f(0.0, start.w, 0.0);
        let k = past(v.world, r, start.xyz - sag * 0.7, to.xyz - sag * 0.7).y;
        let n = to.w;
        let j = clamp(floor(k * n + 0.5), 1.0, n - 1.0) / n;
        let l = mix(start.xyz, to.xyz, j) - sag * 4.0 * j * (1.0 - j) - v.world;
        let s = max(0.5, dot(l, r));
        let o = (l - r * s) * vec3f(1.0, 0.45, 1.0);
        let q = dot(o, o) / (s * s);
        shine += vec3f(1.0, 0.55, 0.2) * (exp(-q * 12000.0) * 1.5 + exp(-q * 900.0) * 0.07);
    }
    let f = 0.1 + 0.9 * pow(1.0 - abs(way.y), 3.5);
    return vec4f((c * f + shine * (0.25 + 0.75 * f)) * water, 1.0 - (1.0 - 0.42 * wet) * (1.0 - 0.5 * water));
}
