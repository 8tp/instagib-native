// What stands, flies and glows around the robot in an intro: the materials of `game/intros/set.ts`, and
// those that `defs/statue.ts` has to itself.

struct Piece {
    // Three rows, from its own space to the world.
    place: mat3x4f,
    // w: how solid
    color: vec4f,
    // Roughness, metal, 1 when lamps light it, 1 when the air hides it
    made: vec4f,
    // Its own light; w: 1 when shadows fall on it
    glow: vec4f,
    // How much it mirrors, how much of that only in puddles, how soft, and whether it has a picture
    wet: vec4f,
    // What its kind has besides, as `set.rs` fills it in.
    more: array<vec4f, 6>,
}

struct Bit {
    place: mat3x4f,
    // w: which piece it is one of
    color: vec4f,
}

// Something that always faces us.
struct Quad {
    // w: how far it is turned
    at: vec4f,
    // Half as wide and as high as it is, its shape, and which piece it is one of
    size: vec4f,
    color: vec4f,
}

@group(1) @binding(0) var<storage, read> pieces: array<Piece>;
@group(1) @binding(1) var<storage, read> bits: array<Bit>;
@group(1) @binding(2) var<storage, read> quads: array<Quad>;
// Soft hills without a seam: how high, and how they slope.
@group(1) @binding(3) var hills: texture_2d<f32>;
@group(1) @binding(4) var around_it: sampler;
// The same view from below the floor.
@group(2) @binding(0) var mirrored: texture_2d<f32>;
@group(3) @binding(0) var picture: texture_2d<f32>;
@group(3) @binding(1) var painted: sampler;

struct Corner {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec3f,
    // As it was made, before it was put anywhere
    @location(4) rest: vec3f,
    @location(5) rest_normal: vec3f,
    @location(6) @interpolate(flat) which: u32,
}

// A normal through a matrix that may stretch.
fn leaning(n: vec3f, m: mat3x4f) -> vec3f {
    let x = vec3f(m[0].x, m[1].x, m[2].x);
    let y = vec3f(m[0].y, m[1].y, m[2].y);
    let z = vec3f(m[0].z, m[1].z, m[2].z);
    return x * n.x / max(dot(x, x), 1e-12) + y * n.y / max(dot(y, y), 1e-12) + z * n.z / max(dot(z, z), 1e-12);
}

fn stood(v: Corner, m: mat3x4f, color: vec3f, which: u32) -> Out {
    let world = vec4f(v.pos, 1.0) * m;
    return Out(frame.view_proj * vec4f(world, 1.0), world, leaning(v.normal, m), v.uv, color, v.pos, v.normal, which);
}

@vertex
fn piece_vertex(v: Corner, @builtin(instance_index) i: u32) -> Out {
    return stood(v, pieces[i].place, pieces[i].color.rgb, i);
}

@vertex
fn bit_vertex(v: Corner, @builtin(instance_index) i: u32) -> Out {
    let which = u32(bits[i].color.w);
    return stood(v, bits[i].place, bits[i].color.rgb * pieces[which].color.rgb, which);
}

@vertex
fn piece_shadow(v: Corner, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(vec4f(v.pos, 1.0) * pieces[i].place, 1.0);
}

@vertex
fn bit_shadow(v: Corner, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(vec4f(v.pos, 1.0) * bits[i].place, 1.0);
}

// Light from every side, and how solid it is.
fn shown(v: Out, front: bool) -> vec4f {
    let it = &pieces[v.which];
    var color = vec4f(v.color, (*it).color.w);
    if (*it).wet.w > 0.0 {
        color *= textureSample(picture, painted, vec2f(v.uv.x, 1.0 - v.uv.y));
    }
    if (*it).made.z == 0.0 {
        return color;
    }
    let n = normalize(v.normal) * select(-1.0, 1.0, front);
    let s = surface(color.rgb, (*it).made.x, (*it).made.y, n);
    let eye = normalize(frame.eye.xyz - v.world);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * mix(1.0, sunlight(v.world, n, v.at.xy).x, (*it).glow.w));
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let strength = frame.range.w;
    let around = ambient(s, n, eye, studio_diffuse(n) * strength, studio_gloss(n, eye, s.rough) * strength);
    let diffuse = sun.diffuse + fill.diffuse + around.diffuse + hemisphere(n) * s.diffuse / PI;
    let gloss = sun.gloss + fill.gloss;
    let wet = (*it).wet;
    if wet.x == 0.0 {
        return vec4f(diffuse + gloss + around.gloss + (*it).glow.rgb, color.a);
    }
    // It mirrors what is there, not the room.
    let h = textureSample(hills, around_it, v.world.xz * 0.11).r;
    let h2 = textureSample(hills, around_it, v.world.xz * 0.9).rgb;
    let pool = mix(1.0, smoothstep(0.44, 0.56, h * 0.85 + h2.r * 0.15), wet.y);
    let look = pow(1.0 - saturate(dot(eye, n)), 2.0);
    let on = frame.view_proj * vec4f(v.world.x, 0.0, v.world.z, 1.0);
    let off = (h2.gb - 0.5) * 0.035 * (1.2 - pool);
    let at = 0.5 + 0.5 * on.xy / on.w + off * vec2f(1.0, -1.0);
    let c = min(textureSampleLevel(mirrored, smooth_clamp, at, wet.z * (1.6 - pool)).rgb, vec3f(8.0));
    let dry = diffuse + gloss * 0.15 + (*it).glow.rgb;
    let ends = 1.0 - smoothstep((*it).more[0].x, (*it).more[0].y, length(frame.eye.xyz - v.world));
    return vec4f(mix(dry, dry * 0.55, pool * wet.y) + c * wet.x * (0.25 + 0.75 * look) * mix(0.16, 1.0, pool), color.a * ends);
}

@fragment
fn piece_fragment(v: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = shown(v, front);
    return vec4f(mix(c.rgb, fogged(c.rgb, v.world), pieces[v.which].made.w), c.a);
}

// ---- The sky: three colours, one over the other, and a sun.

struct Sky {
    @builtin(position) at: vec4f,
    @location(0) way: vec3f,
    @location(1) @interpolate(flat) which: u32,
}

@vertex
fn sky_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Sky {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    let half = frame.right.w * frame.up.w * 0.5;
    let way = frame.forward.xyz + frame.right.xyz * p.x * half * frame.sun_dir.w + frame.up.xyz * p.y * half;
    return Sky(vec4f(p, 0.0, 1.0), way, one);
}

@fragment
fn sky_fragment(v: Sky) -> @location(0) vec4f {
    let m = pieces[v.which].more;
    let way = normalize(v.way);
    let y = max(0.0, way.y);
    let bend = m[0].w;
    var c = mix(m[2].rgb, m[1].rgb, smoothstep(0.0, bend, y));
    c = mix(c, m[0].rgb, smoothstep(bend, 1.0, y));
    let a = dot(way, m[3].xyz);
    let size = m[1].w;
    c += m[5].rgb * pow(max(0.0, a), 14.0);
    return vec4f(mix(c, m[4].rgb, smoothstep(size - 0.0012, size + 0.0012, a)), 1.0);
}

// ---- Light one can see, a ring of it on the floor, and the columns of the hall.

@fragment
fn shaft_fragment(v: Out) -> @location(0) vec4f {
    let it = &pieces[v.which];
    let h = v.rest.y / (*it).more[0].x;
    let f = abs(dot(normalize(v.normal), normalize(frame.eye.xyz - v.world)));
    return vec4f(v.color * (*it).more[0].y * pow(f, 2.2) * pow(max(0.0, 1.0 - h), 1.3) * smoothstep(0.0, 0.03, h), 1.0);
}

@fragment
fn ring_fragment(v: Out) -> @location(0) vec4f {
    let t = pieces[v.which].more[0].x;
    let r = length(v.uv * 2.0 - 1.0);
    let e = 1.0 - pow(1.0 - t, 3.0);
    let w = mix(0.3, 0.05, t);
    let f = smoothstep(e - w, e, r) * (1.0 - smoothstep(e, e + 0.015, r)) + 0.3 * (1.0 - smoothstep(0.0, e, r)) * (1.0 - t);
    return vec4f(v.color * max(0.0, f) * pow(max(0.0, 1.0 - t), 1.5), 1.0);
}

@fragment
fn column_fragment(v: Out) -> @location(0) vec4f {
    let l = smoothstep(-0.1, 0.9, dot(normalize(v.rest_normal), normalize(vec3f(0.8, 0.0, 0.35))));
    return vec4f(mix(v.color, pieces[v.which].more[0].rgb, l * (0.55 + 0.05 * v.rest.y)), 1.0);
}

// ---- What always faces us: lights that are only light, and smoke.

struct Facing {
    @builtin(position) at: vec4f,
    @location(0) q: vec2f,
    @location(1) color: vec4f,
    @location(2) high: f32,
    @location(3) @interpolate(flat) which: u32,
    @location(4) @interpolate(flat) shape: u32,
}

@vertex
fn quad_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> Facing {
    let q = array(vec2f(-1.0), vec2f(1.0, -1.0), vec2f(1.0), vec2f(-1.0), vec2f(1.0), vec2f(-1.0, 1.0))[i];
    let it = quads[one];
    let c = cos(it.at.w);
    let s = sin(it.at.w);
    let p = q * it.size.xy;
    let world = it.at.xyz + frame.right.xyz * (c * p.x - s * p.y) + frame.up.xyz * (s * p.x + c * p.y);
    return Facing(frame.view_proj * vec4f(world, 1.0), q, it.color, it.at.y + p.y, u32(it.size.w), u32(it.size.z));
}

@fragment
fn dot_fragment(v: Facing) -> @location(0) vec4f {
    let r = length(v.q);
    let e = fwidth(r) * 1.5 + 0.02;
    var f = max(0.0, 1.0 - r);
    if v.shape == 0u {
        f = f * f * (0.35 + 0.65 * f);
    } else if v.shape == 1u {
        f = (1.0 - smoothstep(1.0 - e, 1.0, r)) * (0.72 + 0.28 * smoothstep(0.55, 0.97, r));
    } else {
        let a = abs(v.q);
        let b = max(vec2f(0.0), 1.0 - a);
        f = pow(f, 6.0) + b.x * exp(-a.y * 90.0) * b.x * b.x + 0.5 * exp(-a.x * 90.0) * pow(b.y, 4.0);
    }
    return vec4f(v.color.rgb * v.color.a * f, 1.0);
}

@fragment
fn smoke_fragment(v: Facing) -> @location(0) vec4f {
    let r = length(v.q);
    let it = &pieces[v.which];
    let m = (*it).more;
    let at = v.q * 0.13 + v.color.rg + vec2f(0.012, -0.02) * m[4].x;
    let n = textureSampleBias(hills, around_it, at, 1.5);
    let k = textureSampleBias(hills, around_it, at * 2.1 + 0.4, 1.0);
    if r > 1.0 {
        discard;
    }
    let e = smoothstep(vec2f(-0.02), vec2f(0.02), vec2f(n.r, k.r) - 0.5) * 2.0 - 1.0;
    // Round on top, creased between.
    let lumps = abs(n.r - 0.5) * 2.4 + abs(k.r - 0.5) * 1.1;
    let body = 1.0 - r * r;
    let solid = smoothstep(0.0, m[1].w, body - 0.5 + lumps * 1.1) * smoothstep(0.0, 0.12, body);
    let up = -(n.gb - 0.5) * e.x * 3.4 - (k.gb - 0.5) * e.y * 1.7;
    let way = normalize(vec3f(v.q * 0.95 + up, 0.25 + body * 0.7));
    var a = max(0.0, dot(way, m[2].xyz) * 0.62 + 0.38);
    var b = max(0.0, dot(way, m[3].xyz) * 0.62 + 0.38);
    let tones = m[2].w;
    a = mix(a * a, smoothstep(0.30, 0.36, a) * 0.22 + smoothstep(0.52, 0.58, a) * 0.33 + smoothstep(0.74, 0.8, a) * 0.45, tones);
    b = mix(b * b, smoothstep(0.34, 0.4, b) * 0.3 + smoothstep(0.62, 0.68, b) * 0.7, tones);
    let low = m[3].w;
    let there = solid * v.color.a * m[0].w * smoothstep(low, low + 0.34, v.high);
    return vec4f((*it).color.rgb + m[0].rgb * a + m[1].rgb * b, there);
}
