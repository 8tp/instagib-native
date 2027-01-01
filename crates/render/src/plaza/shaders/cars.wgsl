// A parked car: the players' shader and paints, but for what car-paint.ts of the web changes in them.

// What a lamp of it gives, where nothing lets it shine.
override DIM: f32 = 1.0;

struct CarOut {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) made: vec4f,
    @location(4) creases: vec3f,
    @location(5) corner: vec3f,
    @location(6) rest: vec3f,
    @location(7) @interpolate(flat) who: u32,
}

// Here a place is one matrix: three rows.
fn parked(v: Body, one: u32) -> array<vec3f, 2> {
    let m = bones[one];
    return array(vec4f(v.pos, 1.0) * m, vec4f(v.normal, 0.0) * m);
}

@vertex
fn car_vertex(v: Body, @builtin(vertex_index) i: u32, @builtin(instance_index) one: u32) -> CarOut {
    let p = parked(v, one);
    let k = i % 3u;
    let at = vec3f(f32(k == 0u), f32(k == 1u), f32(k == 2u));
    let edge = vec3f(f32((v.bits >> 5u) & 1u), f32((v.bits >> 6u) & 1u), f32((v.bits >> 7u) & 1u));
    // A pattern that climbs a robot from its boots to its helmet runs along a car from its tail to its nose.
    let long = vec3f(v.pos.x * 0.8, clamp((2.4 - v.pos.z) * 0.385, 0.0, 1.85), v.pos.y * 0.8);
    return CarOut(frame.view_proj * vec4f(p[0], 1.0), p[0], p[1], v.color, v.made, edge, at, long, one);
}

@fragment
fn car_fragment(v: CarOut) -> @location(0) vec4f {
    let way = frame.eye.xyz - v.world;
    let eye = normalize(way);
    let n = normalize(v.normal);
    who = v.who;
    // Its lamps shine in their own colour, not as a visor does.
    made = vec4f(v.made.xyz, 0.0);
    creases = v.creases;
    corner = v.corner;
    rest = v.rest;
    to_eye = (frame.view * vec4f(way, 0.0)).xyz;
    seen_normal = (frame.view * vec4f(n, 0.0)).xyz;
    diffuseColor = vec4f(v.color, 1.0);
    bodyLooks();
    let s = surface(diffuseColor.rgb, rough, metal, n);

    let sun_dir = frame.sun_dir.xyz;
    let sun_color = frame.sun.rgb * sunlight(v.world, n, v.at.xy).x;
    let sun = lamp(s, n, eye, sun_dir, sun_color);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let strength = frame.range.w;
    let soft = studio_diffuse(n) * strength;
    var around = ambient(s, n, eye, vec3f(soft), vec3f(studio_gloss(n, eye, s.rough) * strength));
    around.diffuse += hemisphere(n) * s.diffuse / PI;
    // As large as these faces are, a low sun or a bright horizon in one of them would burn it out.
    let gloss = min(sun.gloss + fill.gloss, vec3f(0.2)) + min(around.gloss, vec3f(0.3));

    let nv = saturate(dot(n, eye));
    let over = 0.55 * coat;
    var lacquer: Surface;
    lacquer.f0 = vec3f(0.04);
    lacquer.rough = 0.38;
    let shine = lamp(lacquer, n, eye, sun_dir, sun_color).gloss + lamp(lacquer, n, eye, frame.fill_dir.xyz, frame.fill.rgb).gloss;
    let ab = dfg(0.38, nv);
    let room = studio_gloss(n, eye, 0.38) * strength * (0.04 * ab.x + ab.y);
    let lacquered = (min(shine, vec3f(0.12)) + min(room, 0.16)) * over;

    var c = sun.diffuse + fill.diffuse + around.diffuse + pulses(s, n, v.world) + gloss + glow;
    c += v.color * v.made.w * DIM;
    c = c * (1.0 - over * schlick(vec3f(0.04), nv).x) + lacquered;
    return vec4f(fogged(c, v.world), 1.0);
}
