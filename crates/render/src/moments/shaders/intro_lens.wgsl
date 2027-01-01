// The intros' lens (`game/intros/lens.ts`): what is far away goes soft in one step, and then the colours.

struct Look {
    // exposure, contrast, saturation, corners
    film: vec4f,
    // w: 1 as ever, 0 black
    shadows: vec4f,
    // w: the number of the picture, for the grain
    lights: vec4f,
    // Light over everything; w: 1 when it is drawn with ink
    flash: vec4f,
    // How much glow
    glow: vec4f,
}

struct Blur {
    // Of the disc, in shares of the picture; and how it is turned
    way: vec4f,
}

@group(0) @binding(0) var light: texture_2d<f32>;
@group(0) @binding(1) var soft: sampler;
@group(0) @binding(2) var<uniform> look: Look;
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(2) var<uniform> blur: Blur;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}

// Two turns of a disc: the second one, smaller, fills what the first left open.
@fragment
fn disc(v: Out) -> @location(0) vec4f {
    var c = vec3f(0.0);
    var n = 0.0;
    for (var i = 0; i < 24; i++) {
        let q = sqrt((f32(i) + 0.5) / 24.0);
        let a = f32(i) * 2.399963 + blur.way.z;
        let s = min(textureSampleLevel(light, soft, v.uv + blur.way.xy * q * vec2f(cos(a), -sin(a)), 0.0).rgb, vec3f(12.0));
        // Lights win over what is between them.
        let w = 1.0 + 0.6 * max(s.r, max(s.g, s.b));
        c += s * w;
        n += w;
    }
    return vec4f(c / n, 1.0);
}

// What is far away, behind the rest; and each smaller copy of what the floor mirrors.
@fragment
fn copy(v: Out) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(light, soft, v.uv, 0.0).rgb, 1.0);
}

fn aces(c: vec3f) -> vec3f {
    let to_curve = mat3x3f(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777);
    let to_screen = mat3x3f(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602);
    let v = to_curve * (c / 0.6);
    return saturate(to_screen * ((v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.4329510) + 0.238081)));
}

fn chance(p: vec2f) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn seen(uv: vec2f) -> vec3f {
    return textureSampleLevel(light, soft, uv, 0.0).rgb + textureSampleLevel(glow, soft, uv, 0.0).rgb * look.glow.x;
}

// How light it is so many points beside.
fn lum(uv: vec2f, off: vec2f) -> f32 {
    let c = seen(uv + off / vec2f(textureDimensions(light))) * look.film.x;
    return sqrt(saturate(dot(c, vec3f(0.3, 0.55, 0.15))));
}

// Ink lines, a few tones, dots in the shade.
fn drawn(c: vec3f, uv: vec2f, pixel: vec2f) -> vec3f {
    let w = max(1.0, f32(textureDimensions(light).y) / 760.0);
    let l = lum(uv, vec2f(0.0));
    let a = lum(uv, vec2f(w, 0.0)) - lum(uv, vec2f(-w, 0.0));
    let b = lum(uv, vec2f(0.0, w)) - lum(uv, vec2f(0.0, -w));
    let d = lum(uv, vec2f(w)) - lum(uv, vec2f(-w));
    let e = lum(uv, vec2f(w, -w)) - lum(uv, vec2f(-w, w));
    let line = smoothstep(0.16, 0.3, sqrt(a * a + b * b + 0.5 * (d * d + e * e)));
    let q = mat2x2f(0.7071, 0.7071, -0.7071, 0.7071) * pixel / (w * 6.4);
    let from_dot = length(fract(q) - 0.5) * 1.35;
    // The colour without its shade.
    let full = c / max(l, 0.02);
    let dots = mix(0.42, 0.8, step(from_dot, 0.95 - (0.62 - l) * 1.7));
    let shade = select(select(select(1.0, 0.86, l < 0.9), dots, l < 0.62), 0.0, l < 0.17);
    return mix(full * shade * shade * 0.95 * step(0.17, l), vec3f(0.0), line);
}

@fragment
fn finish(v: Out) -> @location(0) vec4f {
    // Rows are counted from below there.
    let size = vec2f(textureDimensions(light));
    let pixel = vec2f(v.uv.x, 1.0 - v.uv.y) * size;
    var c = seen(v.uv) + look.flash.rgb;
    if look.flash.w > 0.5 {
        c = drawn(c, v.uv, pixel);
    }
    c = aces(c * look.film.x);
    c = mix(c * 12.92, 1.055 * pow(max(c, vec3f(1e-5)), vec3f(1.0 / 2.4)) - 0.055, step(vec3f(0.0031308), c));
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(vec3f(l), c, look.film.z) * look.lights.rgb + look.shadows.rgb * (1.0 - l) * (1.0 - l);
    c = saturate(c);
    c = mix(c, c * c * (3.0 - 2.0 * c), look.film.y - 1.0);
    let aspect = size.x / size.y;
    let p = (v.uv - 0.5) * vec2f(min(1.0, aspect), min(1.0, 1.0 / aspect)) * 2.0;
    c *= 1.0 - look.film.w * smoothstep(0.35, 1.45, length(p));
    // Dark walls don't show steps.
    c += (chance(pixel + look.lights.w * 61.7) - 0.5) * 0.016;
    return vec4f(c * look.shadows.w, 1.0);
}
