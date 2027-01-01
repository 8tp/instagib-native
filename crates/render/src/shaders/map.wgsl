// The walls. Their light is baked (`light` holds the square root of it, and in alpha whether the
// sun gets there); the moving lights add what a normal map needs to show.

struct Material {
    color: vec4f,
    emissive: vec4f,
    // normal scale, occlusion, roughness, metalness
    numbers: vec4f,
}

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var albedo_map: texture_2d<f32>;
@group(1) @binding(2) var normal_map: texture_2d<f32>;
@group(1) @binding(3) var orm_map: texture_2d<f32>;
@group(1) @binding(4) var light_map: texture_2d<f32>;
@group(1) @binding(5) var repeat: sampler;

struct In {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) uv1: vec2f,
    @location(4) color: vec3f,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) uv1: vec2f,
    @location(4) color: vec3f,
}

@vertex
fn vertex(v: In) -> Out {
    return Out(frame.view_proj * vec4f(v.pos, 1.0), v.pos, v.normal, v.uv, v.uv1, v.color);
}

@vertex
fn shadow(v: In) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(v.pos, 1.0);
}

@fragment
fn unlit(v: Out) -> @location(0) vec4f {
    let c = textureSample(albedo_map, repeat, v.uv).rgb * material.color.rgb * v.color;
    return vec4f(fogged(c, v.world), 1.0);
}

// Tangents from how the picture lies on the surface.
fn bumped(n: vec3f, world: vec3f, uv: vec2f, map: vec3f) -> vec3f {
    let q0 = dpdx(world);
    let q1 = dpdy(world);
    let st0 = dpdx(uv);
    let st1 = dpdy(uv);
    let q1p = cross(q1, n);
    let q0p = cross(n, q0);
    let t = q1p * st0.x + q0p * st1.x;
    let b = q1p * st0.y + q0p * st1.y;
    let size = max(dot(t, t), dot(b, b));
    let k = select(0.0, inverseSqrt(size), size > 0.0);
    // Rows count down in a picture and up in three's, which made these: hence the sign.
    return normalize(t * map.x * k + b * map.y * k + n * map.z);
}

fn wall(v: Out, sat: f32, cap: f32) -> vec3f {
    let orm = textureSample(orm_map, repeat, v.uv).rgb;
    var bump = textureSample(normal_map, repeat, v.uv).xyz * 2.0 - 1.0;
    bump = vec3f(bump.xy * material.numbers.x, bump.z);
    let albedo = textureSample(albedo_map, repeat, v.uv).rgb * material.color.rgb * v.color;
    let baked = textureSample(light_map, smooth_clamp, v.uv1);

    let flat_n = normalize(v.normal);
    let n = bumped(flat_n, v.world, v.uv, bump);
    let eye = normalize(frame.eye.xyz - v.world);
    let s = surface(albedo, orm.g * material.numbers.z, material.numbers.w, flat_n);
    let ao = (orm.r - 1.0) * material.numbers.y + 1.0;

    // Near the camera the shadow map draws the sun's edge, elsewhere the bake does.
    let shade = sunlight(v.world, flat_n, v.at.xy);
    let sun_dir = frame.sun_dir.xyz;
    let sun = lamp(s, n, eye, sun_dir, frame.sun.rgb * frame.share.x * mix(baked.a, 1.0, shade.y) * shade.x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb * frame.share.y);

    // Somebody's shadow takes some of the baked light too, or they would seem to float.
    let facing = dot(n, sun_dir) > 0.05;
    let light = baked.rgb * baked.rgb * frame.grade.w * mix(1.0, select(1.0, shade.x, facing), frame.grade.z);

    // The studio is neutral and bright: here only as bright and as coloured as the spot is lit.
    let bright = dot(light, LUMA);
    let tint = min(light / max(bright, 1e-3), vec3f(3.0));
    let studio_here = frame.share.w * mix(0.05, 1.0, saturate(bright / 1.2)) * mix(vec3f(1.0), tint, 0.8);
    let gloss = min(vec3f(studio_gloss(n, eye, s.rough) * frame.range.w), vec3f(1.5)) * studio_here;
    let soft = studio_diffuse(n) * frame.range.w * studio_here;
    var around = ambient(s, n, eye, soft, gloss);
    around.diffuse += (light + hemisphere(n) * frame.share.z) * s.diffuse / PI;
    let nv = saturate(dot(n, eye));
    let gloss_ao = saturate(pow(nv + ao, exp2(-16.0 * s.rough - 1.0)) - 1.0 + ao);

    var c = pulses(s, n, v.world) + sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + around.diffuse * ao + around.gloss * gloss_ao;
    c += material.emissive.rgb;

    // The world is a little grey, so that players never are the greyest thing in it.
    c = mix(vec3f(dot(c, LUMA)), c, sat);
    let high = max(c.r, max(c.g, c.b));
    let chroma = select(0.0, (high - min(c.r, min(c.g, c.b))) / high, high > 1e-5);
    if chroma > cap {
        c = vec3f(high) - (vec3f(high) - c) * (cap / chroma);
    }
    return fogged(c, v.world);
}

@fragment
fn lit(v: Out) -> @location(0) vec4f {
    return vec4f(wall(v, frame.grade.x, frame.grade.y), 1.0);
}

@fragment
fn paint(v: Out) -> @location(0) vec4f {
    return vec4f(wall(v, 0.92, 1.0), 1.0);
}
