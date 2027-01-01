// The walls. Their light is baked (`light` holds the square root of it, and in alpha whether the
// sun gets there); the moving lights add what a normal map needs to show. After common.wgsl and
// matt.wgsl.

// For a computer whose processor draws: no relief and nothing mirrored, one light for the whole wall.
override CHEAP: bool = false;

struct Material {
    // w: repeats of its picture to the metre
    color: vec4f,
    // w: 1 where its own picture shines, and not all of it alike
    emissive: vec4f,
    // normal scale, occlusion, roughness, metalness
    numbers: vec4f,
    // Glazed tile up to a height, which is w. 0 for none.
    tiled: vec4f,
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

// What water near it does to a wall.
struct Touch {
    uv: vec2f,
    // Times these, the sun, the baked light and the wall's own colour.
    sun: vec3f,
    ambient: vec3f,
    color: vec3f,
    // Light from below.
    glow: vec3f,
    // How wet it is, which shines; and at least this rough.
    wet: f32,
    rough: f32,
}

fn dry(v: Out) -> Touch {
    return Touch(v.uv, vec3f(1.0), vec3f(1.0), vec3f(1.0), vec3f(0.0), 0.0, 0.0);
}

// What of it shines by itself.
fn shine(painted: vec3f) -> vec3f {
    return material.emissive.rgb * mix(vec3f(1.0), painted, material.emissive.w);
}

// The world is a little grey, so that players never are the greyest thing in it.
fn graded(light: vec3f, sat: f32, cap: f32) -> vec3f {
    var c = mix(vec3f(dot(light, LUMA)), light, sat);
    let high = max(c.r, max(c.g, c.b));
    let chroma = select(0.0, (high - min(c.r, min(c.g, c.b))) / high, high > 1e-5);
    if chroma > cap {
        c = vec3f(high) - (vec3f(high) - c) * (cap / chroma);
    }
    return c;
}

fn cheap_wall(v: Out, sat: f32, cap: f32, touch: Touch) -> vec3f {
    let painted = textureSample(albedo_map, repeat, touch.uv).rgb;
    let baked = textureSample(light_map, smooth_clamp, v.uv1);
    let bake = baked.rgb * baked.rgb * frame.grade.w * touch.ambient;
    let light = bake / PI + from_studio(dot(bake, LUMA)) + from_sun(v.normal) * touch.sun * baked.a + from_everywhere(v.normal);
    return graded(painted * material.color.rgb * v.color * touch.color * light + shine(painted), sat, cap);
}

// Its light, before the fog.
fn wall(v: Out, sat: f32, cap: f32, touch: Touch) -> vec3f {
    if CHEAP {
        return cheap_wall(v, sat, cap, touch);
    }
    let orm = textureSample(orm_map, repeat, touch.uv).rgb;
    var bump = textureSample(normal_map, repeat, touch.uv).xyz * 2.0 - 1.0;
    bump = vec3f(bump.xy * material.numbers.x, bump.z);
    let painted = textureSample(albedo_map, repeat, touch.uv).rgb;
    let albedo = painted * material.color.rgb * v.color * touch.color;
    let baked = textureSample(light_map, smooth_clamp, v.uv1);

    let flat_n = normalize(v.normal);
    let n = bumped(flat_n, v.world, touch.uv, bump);
    let eye = normalize(frame.eye.xyz - v.world);
    let rough = max(mix(orm.g * material.numbers.z, 0.12, touch.wet * 0.85), touch.rough);
    let s = surface(albedo, rough, material.numbers.w, flat_n);
    let ao = (orm.r - 1.0) * material.numbers.y + 1.0;

    // Near the camera the shadow map draws the sun's edge, elsewhere the bake does.
    let shade = sunlight(v.world, flat_n, v.at.xy);
    let sun_dir = frame.sun_dir.xyz;
    let sent = touch.sun * frame.sun.rgb * frame.share.x * mix(baked.a, 1.0, shade.y);
    let sun = lamp(s, n, eye, sun_dir, sent * shade.x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb * frame.share.y);

    // Somebody's shadow takes some of the baked light too, or they would seem to float: where the
    // sun would be.
    let facing = dot(n, sun_dir) > 0.05 && sent.r + sent.g + sent.b > 1e-5;
    let taken = mix(1.0, select(1.0, shade.x, facing), frame.grade.z);
    let light = baked.rgb * baked.rgb * frame.grade.w * taken * touch.ambient + touch.glow;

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

    let c = pulses(s, n, v.world) + sun.diffuse + sun.gloss + fill.diffuse + fill.gloss + around.diffuse * ao + around.gloss * gloss_ao;
    return graded(c + shine(painted), sat, cap);
}

@fragment
fn lit(v: Out) -> @location(0) vec4f {
    return vec4f(fogged(wall(v, frame.grade.x, frame.grade.y, dry(v)), v.world), 1.0);
}

@fragment
fn paint(v: Out) -> @location(0) vec4f {
    return vec4f(fogged(wall(v, 0.92, 1.0, dry(v)), v.world), 1.0);
}
