// A card of a battle's reel: the material of `src/screens/case/reel.ts`.

struct Card {
    at: mat3x4f,
    // Where its picture is on the sheet: from the top left, and how much of it
    picture: vec4f,
    // w: how lit it is
    board: vec4f,
    strip: vec4f,
    // w: 1 with a picture
    edge: vec4f,
    // Metres: how wide, how far smeared; and 1 over the radius
    ring: vec4f,
}

@group(1) @binding(0) var<storage, read> cards: array<Card>;
@group(1) @binding(1) var sheet: texture_2d<f32>;
@group(1) @binding(2) var smooth_edge: sampler;

const ROUND = 0.12;
const THICK = 0.06;
// The picture, of the card, and so far over its middle.
const FACE = 0.86;
const RISE = 0.045;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    // On the card, from its middle
    @location(2) on: vec2f,
    // 0 front, 1 edge, 2 back
    @location(3) part: f32,
    @location(4) @interpolate(flat) one: u32,
}

@vertex
fn card(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) part: f32,
    @builtin(instance_index) one: u32,
) -> Out {
    let c = cards[one];
    let wide = c.ring.x;
    let along = pos.x * (wide + c.ring.y);
    let turned = along * c.ring.z;
    let s = sin(turned);
    let k = cos(turned);
    // It follows the ring.
    let bent = vec3f(normal.x * k + normal.z * s, normal.y, normal.z * k - normal.x * s);
    let round = 1.0 / c.ring.z + pos.z * THICK * wide;
    let at = vec3f(s * round, pos.y * wide, k * round - 1.0 / c.ring.z);
    let world = vec4f(at, 1.0) * c.at;
    let on = vec2f(along / wide, pos.y);
    return Out(frame.view_proj * vec4f(world, 1.0), world, vec4f(bent, 0.0) * c.at, on, part, one);
}

struct Seen {
    picture: vec4f,
    cover: f32,
    rim: f32,
    line: f32,
}

struct At {
    on: vec2f,
    smear: f32,
    still: bool,
    when: f32,
    front: bool,
    one: u32,
    // How the place on the picture changes from one pixel to the next
    across: vec2f,
    down: vec2f,
}

fn look(part: f32, taps: f32, c: At, seen: ptr<function, Seen>) {
    let x = select(c.on.x + (part + c.when / taps - 0.5) * c.smear, c.on.x, c.still);
    let q = abs(vec2f(x, c.on.y)) - 0.5 + ROUND;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - ROUND;
    let inside = select(1.0 - smoothstep(-0.004, 0.004, d), 1.0, c.still);
    (*seen).cover += inside;
    (*seen).rim += inside * smoothstep(-0.034, -0.026, d);
    (*seen).line += inside * (1.0 - smoothstep(0.0, 0.012, abs(abs(c.on.y) - 0.165)));
    let at = vec2f(x, c.on.y - RISE) / FACE + 0.5;
    if c.front && at.x > 0.0 && at.x < 1.0 && at.y > 0.0 && at.y < 1.0 {
        let place = cards[c.one].picture;
        let uv = place.xy + vec2f(at.x, 1.0 - at.y) * place.zw;
        (*seen).picture += inside * textureSampleGrad(sheet, smooth_edge, uv, c.across, c.down);
    }
}

@fragment
fn board(v: Out) -> @location(0) vec4f {
    let own = cards[v.one];
    let edge = own.edge.rgb;
    let light = own.board.w;
    let smear = own.ring.y / own.ring.x;
    let still = smear < 0.01;
    let cell = own.picture.zw * vec2f(1.0, -1.0) / FACE;
    let c = At(v.on, smear, still, grain(v.pos.xy), v.part < 0.5, v.one, dpdx(v.on) * cell, dpdy(v.on) * cell);
    var seen = Seen(vec4f(0.0), 0.0, 0.0, 0.0);
    // LOOKS
    if seen.cover < 0.01 {
        discard;
    }
    var picture = seen.picture * own.edge.w / seen.cover;
    let rim = seen.rim / seen.cover;
    let line = seen.line / seen.cover;
    // At full speed the ring is one band: the gaps between the cards would flicker past.
    var share = select(min(1.0, seen.cover / TAPS * (1.0 + 3.0 * smoothstep(0.08, 0.4, smear))), 1.0, still);
    var wood = own.board.rgb;
    var foot = 0.0;
    if v.part > 0.5 && v.part < 1.5 {
        wood = edge;
        share = 1.0 - smoothstep(0.02, 0.2, smear);
        picture = vec4f(0.0);
    } else if v.part > 1.5 {
        wood = mix(edge * (0.8 - 0.3 * line), edge, rim);
    } else {
        let off = vec2f(v.on.x * (1.0 - smoothstep(0.05, 0.4, smear)), v.on.y - RISE);
        wood *= mix(1.07, 0.86, smoothstep(0.1, 0.62, length(off)));
        wood = mix(wood, edge, rim);
        foot = (1.0 - rim) * (1.0 - smoothstep(-0.392, -0.384, v.on.y));
    }
    let bare = (1.0 - picture.a) * (1.0 - foot) * light;
    let n = normalize(v.normal);
    let s = surface(wood * bare * 0.55, 0.8, 0.0, n);
    let eye = normalize(frame.eye.xyz - v.world);
    let sun = lamp(s, n, eye, frame.sun_dir.xyz, frame.sun.rgb * sunlight(v.world, n, v.pos.xy).x);
    let fill = lamp(s, n, eye, frame.fill_dir.xyz, frame.fill.rgb);
    let around = studio_diffuse(n) * frame.range.w * s.diffuse + hemisphere(n) * s.diffuse / PI;
    // The pictures and the strips have their own light, and so has some of the board: on a dark lot, too,
    // one sees what is on them.
    let own_light = picture.rgb * light + own.strip.rgb * foot * light + wood * bare * 0.5;
    return vec4f((sun.diffuse + fill.diffuse + around + own_light) * share, share);
}
