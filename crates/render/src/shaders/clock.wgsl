// A clock that runs backwards. Of world/clock.rs. Lengths are in points of the web's picture of it,
// which is 128 wide.

struct Clock {
    at: vec4f,
    out: vec4f,
    hands: vec4f,
}

@group(1) @binding(0) var<uniform> clock: Clock;

struct Out {
    @builtin(position) at: vec4f,
    // From the middle, right and up.
    @location(0) on: vec2f,
    @location(1) world: vec3f,
}

@vertex
fn plate(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u)) * 2.0 - 1.0;
    let right = vec3f(clock.out.z, 0.0, -clock.out.x);
    let world = clock.at.xyz + (right * corner.x + vec3f(0.0, corner.y, 0.0)) * clock.at.w;
    return Out(frame.view_proj * vec4f(world, 1.0), corner * 64.0, world);
}

// How much of a point a round line covers that goes from one length to another, so far turned.
fn hand(p: vec2f, turned: f32, a: f32, b: f32, wide: f32, soft: f32) -> f32 {
    let turn = -turned * 2.0 * PI;
    let way = vec2f(sin(turn), cos(turn));
    let along = clamp(dot(p, way), a, b);
    return saturate((wide / 2.0 - distance(p, way * along)) / soft + 0.5);
}

@fragment
fn face(v: Out) -> @location(0) vec4f {
    let p = v.on;
    let r = length(p);
    let soft = max(length(fwidth(p)) * 0.7071, 0.05);
    if r > 64.0 {
        discard;
    }
    let dark = vec3f(0.0252, 0.0203, 0.0123);
    // #5b5342, #ddd6bd, #3a3428, #2c271d, #a3301c
    var c = mix(vec3f(0.1046, 0.0865, 0.0545), vec3f(0.7230, 0.6724, 0.5089), saturate((58.0 - r) / soft + 0.5));
    for (var i = 0; i < 12; i++) {
        let long = i % 3 == 0;
        let mark = hand(p, f32(i) / 12.0, select(47.0, 42.0, long), 52.0, select(2.5, 4.5, long), soft);
        c = mix(c, vec3f(0.0423, 0.0343, 0.0212), mark);
    }
    c = mix(c, dark, hand(p, clock.hands.x, -7.0, 28.0, 6.0, soft));
    c = mix(c, dark, hand(p, clock.hands.y, -8.0, 42.0, 4.5, soft));
    c = mix(c, vec3f(0.3663, 0.0296, 0.0116), hand(p, clock.hands.z, -11.0, 47.0, 1.8, soft));
    c = mix(c, dark, saturate((4.0 - r) / soft + 0.5));
    // #d8cfae
    return vec4f(fogged(c * vec3f(0.6867, 0.6240, 0.4233), v.world), 1.0);
}
