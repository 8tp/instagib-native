// What stands in the lot. The walls' own shader draws whatever is in the light of the map.

struct Numbers {
    // The wires' colour; w: what glows, times this
    wire: vec4f,
    // x: how bright the words are
    words: vec4f,
}

@group(1) @binding(0) var<uniform> numbers: Numbers;
@group(1) @binding(1) var sheet: texture_2d<f32>;
@group(1) @binding(2) var smooth_repeat: sampler;

struct Glow {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) color: vec3f,
}

@vertex
fn tinted(@location(0) pos: vec3f, @location(1) color: vec3f) -> Glow {
    return Glow(frame.view_proj * vec4f(pos, 1.0), pos, color * numbers.wire.w);
}

@vertex
fn wire(@location(0) pos: vec3f) -> Glow {
    return Glow(frame.view_proj * vec4f(pos, 1.0), pos, numbers.wire.rgb);
}

@fragment
fn glowing(v: Glow) -> @location(0) vec4f {
    return vec4f(fogged(v.color, v.world), 1.0);
}

// The slide and the slopes: no light is baked for them, so they stand in the scene's as a player does.
struct Slope {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
}

@vertex
fn slope(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f) -> Slope {
    return Slope(frame.view_proj * vec4f(pos, 1.0), pos, normal, color);
}

@vertex
fn slope_shadow(@location(0) pos: vec3f) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(pos, 1.0);
}

@fragment
fn painted(v: Slope, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let n = normalize(v.normal) * select(-1.0, 1.0, front);
    let eye = normalize(frame.eye.xyz - v.world);
    let s = surface(v.color, 0.6, 0.02, n);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(v.world, n, v.at.xy).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let strength = frame.range.w;
    var around = ambient(s, n, eye, vec3f(studio_diffuse(n) * strength), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    let c = sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + around.diffuse + around.gloss + pulses(s, n, v.world);
    return vec4f(fogged(c, v.world), 1.0);
}

struct Word {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) uv: vec2f,
}

// The sheet counts from its top, the web's corners from its foot.
@vertex
fn word(@location(0) pos: vec3f, @location(1) uv: vec2f) -> Word {
    return Word(frame.view_proj * vec4f(pos, 1.0), pos, vec2f(uv.x, 1.0 - uv.y));
}

@fragment
fn written(v: Word) -> @location(0) vec4f {
    let c = textureSample(sheet, smooth_repeat, v.uv);
    return vec4f(fogged(c.rgb * numbers.words.x, v.world), c.a);
}
