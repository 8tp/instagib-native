// A noclip door. Of world/doors.rs.

struct Door {
    // w: how much it stirs.
    at: vec4f,
    // x, z
    right: vec4f,
    glow: vec4f,
}

struct Doors {
    // Seconds, how many, half the width, the height.
    now: vec4f,
    // Across, up, seconds since, and which door.
    hits: array<vec4f, 8>,
    sheets: array<Door, 16>,
}

@group(1) @binding(0) var<uniform> doors: Doors;

struct Out {
    @builtin(position) at: vec4f,
    // Metres from the middle and metres up.
    @location(0) on: vec2f,
    @location(1) @interpolate(flat) door: u32,
}

@vertex
fn sheet(@builtin(vertex_index) i: u32, @builtin(instance_index) door: u32) -> Out {
    let corner = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u));
    let on = vec2f((corner.x * 2.0 - 1.0) * doors.now.z, corner.y * doors.now.w);
    let d = doors.sheets[door];
    let world = d.at.xyz + vec3f(d.right.x * on.x, on.y, d.right.y * on.x);
    return Out(frame.view_proj * vec4f(world, 1.0), on, door);
}

@fragment
fn ripples(v: Out) -> @location(0) vec4f {
    let t = doors.now.x;
    var k = 0.0;
    for (var i = 0; i < 8; i++) {
        let h = doors.hits[i];
        if abs(h.w - f32(v.door)) > 0.5 {
            continue;
        }
        let q = v.on - h.xy;
        let turn = atan2(q.y, q.x);
        // Not a perfect circle: the sheet is loose, and hangs from the top.
        let r = length(q) * (1.0 + 0.1 * sin(turn * 3.0 + h.x * 9.0 + h.z * 5.0) + 0.05 * sin(turn * 7.0 - h.z * 8.0));
        let age = h.z / 1.1;
        let front = h.z * 4.6;
        let back = front - r;
        let wave = 0.5 + 0.5 * cos(back * (7.0 + 3.0 * back / (0.4 + front)));
        k += pow(wave, 4.0) * smoothstep(-0.1, 0.15, back) * exp(-back * 0.55) * (1.0 - age) * (1.0 - age) * 1.15;
    }
    let d = doors.sheets[v.door];
    let edge = min(doors.now.z - abs(v.on.x), min(v.on.y, doors.now.w - v.on.y));
    let w = v.on + 0.16 * vec2f(sin(v.on.y * 3.1 + t * 7.0), sin(v.on.x * 4.3 - t * 6.0));
    let lace = abs(sin(w.x * 3.6 + sin(w.y * 2.3 + t * 4.0) * 1.3) * sin(w.y * 2.9 - t * 5.0 + sin(w.x * 3.0)));
    k += d.at.w * (0.1 + 0.5 * pow(1.0 - lace, 6.0)) * (0.25 + 0.75 * (1.0 - smoothstep(0.0, 1.2, edge)));
    return vec4f(vec3f(0.0022, 0.002, 0.0016) + d.glow.rgb * min(k, 1.0), 1.0);
}
