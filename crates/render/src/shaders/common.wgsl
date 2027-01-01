// What every shader of the scene knows. Light is linear and in the web game's units, so that its
// themes look the same here.

const PI = 3.14159265;

struct Frame {
    // Reversed depth: near is 1, infinity 0.
    view_proj: mat4x4f,
    shadow: mat4x4f,
    // w: seconds.
    eye: vec4f,
    // w: metres a pixel covers one metre away.
    right: vec4f,
    // w: rows of the picture.
    up: vec4f,
    // w: 1 for calm effects.
    forward: vec4f,
    sun_dir: vec4f,
    sun: vec4f,
    fill_dir: vec4f,
    fill: vec4f,
    hemi_sky: vec4f,
    hemi_ground: vec4f,
    fog: vec4f,
    // near, far, exposure, strength of the studio's light
    range: vec4f,
    // How much of sun, fill, hemisphere and studio the lit walls take.
    share: vec4f,
    // saturation, chroma cap, shadow lift, scale of the light map
    grade: vec4f,
    // A light for the players alone. w: the cosine of its edge, that of where the edge begins, and
    // 1 when there is one.
    lamp_at: vec4f,
    lamp_way: vec4f,
    lamp: vec4f,
    // The studio's diffuse light over pi, in spherical harmonics.
    studio: array<vec4f, 9>,
    // Two lights that are there for a moment: where and how far they reach, and their colour.
    pulse_at: array<vec4f, 2>,
    pulse: array<vec4f, 2>,
    // The two halves of `view_proj`.
    view: mat4x4f,
    proj: mat4x4f,
    // A third lamp, in the studio and for what is in our hands; w: 1 when there is one.
    rim_dir: vec4f,
    // w: the most that a surface mirrors.
    rim: vec4f,
    // The line around enemies; w: how many pixels wide.
    line: vec4f,
    // x: 1 in a match, where players are marked in the picture.
    marks: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var studio: texture_cube<f32>;
@group(0) @binding(2) var smooth_clamp: sampler;
@group(0) @binding(3) var shadow_map: texture_depth_2d;
@group(0) @binding(4) var shadow_edge: sampler_comparison;

const LUMA = vec3f(0.2126, 0.7152, 0.0722);

// The alpha of whoever lives, and of what they wear and hold. In a match it is 0, and whatever is dead or
// flies about leaves those pixels alone: `Blend::Under`.
fn solid() -> f32 {
    return 1.0 - frame.marks.x;
}

const STUDIO_LEVELS = 5.0;

struct Surface {
    diffuse: vec3f,
    f0: vec3f,
    rough: f32,
}

// Metals have no colour of their own beneath the reflection.
fn surface(albedo: vec3f, rough: f32, metal: f32, normal: vec3f) -> Surface {
    var s: Surface;
    s.diffuse = albedo * (1.0 - metal);
    s.f0 = mix(vec3f(0.04), albedo, metal);
    // A normal that changes within a pixel is a rough surface; else it sparkles.
    let d = max(abs(dpdx(normal)), abs(dpdy(normal)));
    s.rough = min(max(rough, 0.0525) + max(d.x, max(d.y, d.z)), 1.0);
    return s;
}

fn schlick(f0: vec3f, vh: f32) -> vec3f {
    return f0 + (1.0 - f0) * exp2((-5.55473 * vh - 6.98316) * vh);
}

fn ggx(f0: vec3f, rough: f32, n: vec3f, v: vec3f, l: vec3f) -> vec3f {
    let a = rough * rough;
    let a2 = a * a;
    let h = normalize(l + v);
    let nl = saturate(dot(n, l));
    let nv = saturate(dot(n, v));
    let nh = saturate(dot(n, h));
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
    let gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
    return schlick(f0, saturate(dot(v, h))) * (0.5 / max(gv + gl, 1e-6) * a2 / (PI * d * d));
}

struct Lit {
    diffuse: vec3f,
    gloss: vec3f,
}

// Light from one far lamp.
fn lamp(s: Surface, n: vec3f, v: vec3f, l: vec3f, color: vec3f) -> Lit {
    let light = saturate(dot(n, l)) * color;
    return Lit(light * s.diffuse / PI, light * ggx(s.f0, s.rough, n, v, l));
}

// The players' own light, which grows weaker with the way it goes, as three.js has it.
fn spot(s: Surface, n: vec3f, v: vec3f, world: vec3f) -> Lit {
    if frame.lamp.w == 0.0 {
        return Lit(vec3f(0.0), vec3f(0.0));
    }
    let way = frame.lamp_at.xyz - world;
    let far = length(way);
    let l = way / far;
    let cone = smoothstep(frame.lamp_at.w, frame.lamp_way.w, dot(l, frame.lamp_way.xyz));
    let window = saturate(1.0 - pow(far / 40.0, 4.0));
    return lamp(s, n, v, l, frame.lamp.rgb * cone * window * window / max(pow(far, 1.6), 0.01));
}

// The light of a shot and of what it hit.
fn pulses(s: Surface, n: vec3f, world: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = 0; i < 2; i++) {
        let reach = frame.pulse_at[i].w;
        let way = frame.pulse_at[i].xyz - world;
        let d2 = dot(way, way);
        if d2 < reach * reach {
            let q = d2 / (reach * reach);
            let window = 1.0 - q * q;
            let far = sqrt(d2);
            sum += frame.pulse[i].rgb * saturate(dot(n, way) / max(far, 1e-3)) * window * window / max(d2, 0.01);
        }
    }
    return sum * s.diffuse / PI;
}

fn hemisphere(n: vec3f) -> vec3f {
    return mix(frame.hemi_ground.rgb, frame.hemi_sky.rgb, 0.5 * n.y + 0.5);
}

// The studio's diffuse light over pi.
fn studio_diffuse(n: vec3f) -> f32 {
    let c = &frame.studio;
    return max((*c)[0].x + (*c)[1].x * n.y + (*c)[2].x * n.z + (*c)[3].x * n.x + (*c)[4].x * n.x * n.y
        + (*c)[5].x * n.y * n.z + (*c)[6].x * (3.0 * n.z * n.z - 1.0) + (*c)[7].x * n.x * n.z
        + (*c)[8].x * (n.x * n.x - n.y * n.y), 0.0);
}

fn studio_gloss(n: vec3f, v: vec3f, rough: f32) -> f32 {
    let r4 = rough * rough * rough * rough;
    let r = normalize(mix(reflect(-v, n), n, r4));
    return textureSampleLevel(studio, smooth_clamp, r, rough * STUDIO_LEVELS).r;
}

// How much a rough surface reflects of light from everywhere: a scale of f0 and a part added.
fn dfg(rough: f32, nv: f32) -> vec2f {
    let r = rough * vec4f(-1.0, -0.0275, -0.572, 0.022) + vec4f(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    return vec2f(-1.04, 1.04) * a + r.zw;
}

// The studio, with the light that bounces within a rough surface. `diffuse` is over pi.
fn ambient(s: Surface, n: vec3f, v: vec3f, diffuse: vec3f, gloss: vec3f) -> Lit {
    let ab = dfg(s.rough, saturate(dot(n, v)));
    let single = s.f0 * ab.x + ab.y;
    let lost = 1.0 - (ab.x + ab.y);
    let average = s.f0 + (1.0 - s.f0) * 0.047619;
    let multiple = single * average / (1.0 - lost * average) * lost;
    return Lit(s.diffuse * (1.0 - (single + multiple)) * diffuse, gloss * single + multiple * diffuse);
}

// Everything mirrored stays below a limit where a body fills the picture: a flat plate would
// mirror a lamp with its whole face.
fn kept(mirrored: vec3f) -> f32 {
    let most = frame.rim.w;
    let m = max(mirrored.r, max(mirrored.g, mirrored.b));
    let k = most * 0.55;
    return select(1.0, (k + (most - k) * (1.0 - exp((k - m) / (most - k)))) / max(m, 1e-6), m > k);
}

// The third lamp.
fn rim_light(s: Surface, n: vec3f, v: vec3f) -> Lit {
    if frame.rim_dir.w == 0.0 {
        return Lit(vec3f(0.0), vec3f(0.0));
    }
    return lamp(s, n, v, frame.rim_dir.xyz, frame.rim.rgb);
}

const DISC = array<vec2f, 12>(
    vec2f(-0.326, -0.406), vec2f(-0.840, -0.074), vec2f(-0.696, 0.457), vec2f(-0.203, 0.621),
    vec2f(0.962, -0.195), vec2f(0.473, -0.480), vec2f(0.519, 0.767), vec2f(0.185, -0.893),
    vec2f(0.507, 0.064), vec2f(0.896, 0.412), vec2f(-0.322, -0.933), vec2f(-0.792, -0.598),
);

fn grain(at: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(at, vec2f(0.06711056, 0.00583715))));
}

// How much of the sun gets here, and how surely this spot is inside the shadow map. For the map only:
// people, and what they hold and wear, throw shadows but never stand in one. Somebody in the shade is as
// easy to see here as in the web game (`receiveShadow` of `character.ts`).
fn sunlight(world: vec3f, n: vec3f, pixel: vec2f) -> vec2f {
    let at = frame.shadow * vec4f(world + n * 0.04, 1.0);
    let edge = min(at.xy, 1.0 - at.xy);
    let inside = smoothstep(0.0, 0.08, min(edge.x, edge.y)) * step(at.z, 1.0);
    if inside <= 0.0 {
        return vec2f(1.0, 0.0);
    }
    let turn = grain(pixel) * 2.0 * PI;
    let spin = mat2x2f(cos(turn), sin(turn), -sin(turn), cos(turn));
    let wide = 1.6 / vec2f(textureDimensions(shadow_map));
    var sum = 0.0;
    for (var i = 0; i < 12; i++) {
        sum += textureSampleCompareLevel(shadow_map, shadow_edge, at.xy + spin * DISC[i] * wide, at.z - 0.0003);
    }
    return vec2f(mix(1.0, sum / 12.0, inside), inside);
}

// A corner of an outline: as many pixels from where it is as the line is wide, `way` in the picture.
fn beside(at: vec4f, way: vec2f) -> vec4f {
    let size = vec2f(frame.up.w * frame.sun_dir.w, frame.up.w);
    let d = way * size;
    let l = length(d);
    // It goes straight at us or away: nowhere in the picture.
    if l <= 1e-6 {
        return at;
    }
    let k = 2.0 * frame.line.w * at.w / l;
    return vec4f(at.xy + d * k / size, at.zw);
}

fn fogged(color: vec3f, world: vec3f) -> vec3f {
    let depth = dot(world - frame.eye.xyz, frame.forward.xyz);
    return mix(color, frame.fog.rgb, smoothstep(frame.range.x, frame.range.y, depth));
}
