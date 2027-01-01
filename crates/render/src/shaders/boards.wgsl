// Signs, pointers and the like: flat colour that no lamp reaches, and nothing but the air changes.

@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(1) @binding(1) var sheet_sampler: sampler;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) color: vec4f,
    @location(1) uv: vec2f,
    @location(2) world: vec3f,
}

@vertex
fn corner(@location(0) at: vec3f, @location(1) color: vec4f, @location(2) uv: vec2f) -> Corner {
    return Corner(frame.view_proj * vec4f(at, 1.0), color, uv, at);
}

@fragment
fn flat_light(c: Corner) -> @location(0) vec4f {
    let painted = textureSample(sheet, sheet_sampler, c.uv).rgb;
    // Left of the sheet there is no picture.
    let base = select(vec3f(1.0), painted, c.uv.x >= 0.0);
    return vec4f(fogged(base * c.color.rgb, c.world), c.color.a);
}
