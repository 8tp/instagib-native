// From light to a picture: average the samples, glow, the film curve, darker corners.

struct Post {
    // exposure, glow, vignette, frame number
    numbers: vec4f,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smooth_clamp: sampler;
@group(0) @binding(2) var<uniform> post: Post;
@group(0) @binding(3) var glow: texture_2d<f32>;

@group(0) @binding(0) var samples: texture_multisampled_2d<f32>;

override SAMPLES: i32 = 4;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}

fn peak(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b));
}

// Bright samples count for less: an edge before a lamp is then as smooth as any other.
@fragment
fn resolve(v: Out) -> @location(0) vec4f {
    var sum = vec4f(0.0);
    for (var i = 0; i < SAMPLES; i++) {
        let c = textureLoad(samples, vec2i(v.at.xy), i).rgb;
        sum += vec4f(c, 1.0) / (1.0 + peak(c));
    }
    return vec4f(sum.rgb / sum.w, 1.0);
}

fn tap(uv: vec2f, x: f32, y: f32) -> vec3f {
    return textureSampleLevel(source, smooth_clamp, uv + vec2f(x, y) / vec2f(textureDimensions(source)), 0.0).rgb;
}

fn smaller(uv: vec2f) -> vec3f {
    var c = tap(uv, 0.0, 0.0) * 0.125;
    c += (tap(uv, -1.0, -1.0) + tap(uv, 1.0, -1.0) + tap(uv, -1.0, 1.0) + tap(uv, 1.0, 1.0)) * 0.125;
    c += (tap(uv, 0.0, -2.0) + tap(uv, -2.0, 0.0) + tap(uv, 2.0, 0.0) + tap(uv, 0.0, 2.0)) * 0.0625;
    c += (tap(uv, -2.0, -2.0) + tap(uv, 2.0, -2.0) + tap(uv, -2.0, 2.0) + tap(uv, 2.0, 2.0)) * 0.03125;
    return c;
}

// Only what is brighter than any lit wall glows.
@fragment
fn bright(v: Out) -> @location(0) vec4f {
    let c = smaller(v.uv);
    return vec4f(c * smoothstep(1.5, 2.5, peak(c)), 1.0);
}

@fragment
fn down(v: Out) -> @location(0) vec4f {
    return vec4f(smaller(v.uv), 1.0);
}

@fragment
fn up(v: Out) -> @location(0) vec4f {
    var c = tap(v.uv, 0.0, 0.0) * 0.25;
    c += (tap(v.uv, -1.0, 0.0) + tap(v.uv, 1.0, 0.0) + tap(v.uv, 0.0, -1.0) + tap(v.uv, 0.0, 1.0)) * 0.125;
    c += (tap(v.uv, -1.0, -1.0) + tap(v.uv, 1.0, -1.0) + tap(v.uv, -1.0, 1.0) + tap(v.uv, 1.0, 1.0)) * 0.0625;
    return vec4f(c, 1.0);
}

// The film curve three.js calls ACES.
fn film(scene: vec3f) -> vec3f {
    let to_curve = mat3x3f(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777);
    let to_screen = mat3x3f(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602);
    let v = to_curve * (scene * post.numbers.x / 0.6);
    let c = (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.4329510) + 0.238081);
    return saturate(to_screen * c);
}

@fragment
fn finish(v: Out) -> @location(0) vec4f {
    let scene = textureLoad(source, vec2i(v.at.xy), 0).rgb;
    let around = textureSampleLevel(glow, smooth_clamp, v.uv, 0.0).rgb;
    let c = film(scene + around * post.numbers.y);
    var shown = select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
    let corner = (v.uv - 0.5) * 0.65;
    shown = mix(shown, vec3f(0.4), dot(corner, corner) * post.numbers.z);
    // A dark sky has fewer steps than it needs; noise smaller than one hides them.
    let g = fract(52.9829189 * fract(dot(v.at.xy + 5.588238 * post.numbers.w, vec2f(0.06711056, 0.00583715))));
    return vec4f(shown + (g - 0.5) / 255.0, 1.0);
}
