// Flat pictures in the world.

@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(1) @binding(1) var smooth_edge: sampler;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) color: vec4f,
    @location(2) uv: vec2f,
}

@vertex
fn corner(@location(0) pos: vec3f, @location(1) color: vec4f, @location(2) uv: vec2f) -> Out {
    return Out(frame.view_proj * vec4f(pos, 1.0), pos, color, uv);
}

// (The colours of a sheet carry their alpha, or its edges would be dark.)
fn there(v: Out) -> vec4f {
    let c = textureSample(sheet, smooth_edge, v.uv);
    return v.color * select(vec4f(c.rgb / max(c.a, 1e-4), c.a), vec4f(1.0), v.uv.x < 0.0);
}

@fragment
fn cut(v: Out) -> @location(0) vec4f {
    let c = there(v);
    if c.a < 0.4 {
        discard;
    }
    return vec4f(fogged(c.rgb, v.world), c.a);
}

@fragment
fn veil(v: Out) -> @location(0) vec4f {
    let c = there(v);
    return vec4f(fogged(c.rgb, v.world), c.a);
}

// As `glowTexture` of the web's fx-pool paints it.
@fragment
fn glow(v: Out) -> @location(0) vec4f {
    let far = saturate(length(v.uv - 0.5) * 2.0);
    let stops = array(vec2f(0.0, 1.0), vec2f(0.15, 0.75), vec2f(0.4, 0.22), vec2f(0.7, 0.05), vec2f(1.0, 0.0));
    var k = 0.0;
    for (var i = 0; i < 4; i++) {
        let start = stops[i];
        let to = stops[i + 1];
        if far >= start.x && far <= to.x {
            k = mix(start.y, to.y, (far - start.x) / (to.x - start.x));
        }
    }
    return vec4f(v.color.rgb * v.color.a * k, 1.0);
}

@fragment
fn light(v: Out) -> @location(0) vec4f {
    return vec4f(v.color.rgb * v.color.a, 1.0);
}
