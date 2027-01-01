// King of the Hill in the world. Of world/hill.rs. Its colours stay what they are near and far: no fog.

struct Hill {
    place: vec4f,
    a: vec4f,
    b: vec4f,
    seconds: vec4f,
    // y: how light it is behind it
    more: vec4f,
}

// The one in play and the next one.
@group(1) @binding(0) var<uniform> hills: array<Hill, 2>;
@group(1) @binding(1) var digits_map: texture_2d<f32>;
@group(1) @binding(2) var digits_smooth: sampler;

struct Out {
    @builtin(position) at: vec4f,
    // From the middle of the hill, x and z.
    @location(0) on: vec2f,
    @location(1) up: vec2f,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) which: u32,
}

// Metres of the line, of its dark rim, and the room it has to grow into.
const WIDE = 0.16;
const RIM = 0.05;
const BAND = 0.7;
const DARK = vec3f(0.008);

@vertex
fn standing(@location(0) at: vec3f, @location(1) more: vec3f, @builtin(instance_index) which: u32) -> Out {
    let h = hills[which];
    let kind = u32(more.z + 0.5);
    var p = at;
    var up = more.xy;
    if kind == 0u {
        // What stands up along the edge; from far away a little more.
        p.y += more.y * clamp(distance(frame.eye.xyz, p) * 0.012, 0.3, 0.5);
    } else {
        // It looks equally thick from everywhere.
        let way = h.place.xy - frame.eye.xz;
        let look = normalize(way + vec2f(1e-4));
        up = vec2f(dot(more.xy, vec2f(-look.y, look.x)), 0.0);
        let far = length(way);
        let thick = select(clamp(far * 0.0042, 0.035, 0.3), clamp(far * 0.0075, 0.06, 0.5), kind == 2u);
        p += vec3f(more.x, 0.0, more.y) * thick * (1.0 + h.more.y);
    }
    return Out(frame.view_proj * vec4f(p, 1.0), p.xz - h.place.xy, up, kind, which);
}

@fragment
fn paint(v: Out) -> @location(0) vec4f {
    let h = hills[v.which];
    var color = select(h.b.rgb, h.a.rgb, v.on.x < 0.0);
    var alpha = select(h.b.w, h.a.w, v.kind == 0u);
    // How far inside the edge. Far off the line grows inwards to a point and a half and its rim fades,
    // instead of both breaking up into dots.
    let d = min(h.place.z - abs(v.on.x), h.place.w - abs(v.on.y));
    let px = max(fwidth(d), 1e-4);
    if v.kind == 0u {
        if v.up.x > 0.5 {
            // A boot behind it is still a boot.
            alpha *= 0.5 * (1.0 - v.up.y);
        } else {
            let wide = clamp(px * 1.5, WIDE, BAND);
            let line = saturate(d / px + 0.5) * saturate((wide - d) / px + 0.5);
            let rim = saturate((wide + RIM - d) / px + 0.5) * saturate(RIM / px);
            let most = max(line, rim);
            alpha *= most;
            color = mix(DARK, color, line / max(most, 1e-4));
        }
    } else if v.kind == 2u {
        // A dark rim, so that gold reads on gold.
        color = mix(color, DARK, step(0.6, abs(v.up.x)));
    } else {
        // And white on a map in light colours.
        color = mix(color, DARK, h.more.y * step(0.5, abs(v.up.x)));
    }
    return vec4f(color * alpha, alpha);
}

struct Panel {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

// Always about as large on the screen as the seconds beside the clock.
@vertex
fn panel(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Panel {
    let h = hills[which];
    let hangs = h.more.x;
    let corner = vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i == 4u || i == 5u));
    var p = vec3f(h.place.x, h.seconds.x, h.place.y);
    // So high in the picture it may be; over that is the clock. From close by it slides down.
    let top = mix(0.72, 0.84, hangs);
    let a = frame.view_proj * vec4f(p, 1.0);
    let b = frame.view_proj * vec4f(0.0, 1.0, 0.0, 0.0);
    let over = a.y - top * a.w;
    let each = b.y - top * b.w;
    if a.w > 0.0 && over > 0.0 && each > 0.0 {
        p.y = max(p.y - over / each, h.seconds.y);
    }
    let tall = min(dot(p - frame.eye.xyz, frame.forward.xyz) * 0.1, h.seconds.z);
    p += frame.right.xyz * (corner.x - 0.5) * 1.3 * tall + frame.up.xyz * (corner.y - hangs) * tall;
    return Panel(frame.view_proj * vec4f(p, 1.0), vec2f((corner.x + h.seconds.w) / 10.0, 1.0 - corner.y));
}

@fragment
fn digits(v: Panel) -> @location(0) vec4f {
    return textureSample(digits_map, digits_smooth, v.uv);
}
