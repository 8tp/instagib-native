// What a gun can have on it besides its finish: the glass of its counter, gold studs, a string of
// lights. Each is told as a gun of its own in its own place (`extras.rs`).

struct Seen {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // Where on the glass, in pixels of `SIZE`. For the lights: how much light falls on it.
    @location(3) on: vec2f,
    @location(4) @interpolate(flat) gun_of: u32,
}

// ---- The glass: drawn as the web game's canvas is, a figure at a time (`gun/tracker.ts`).

const SIZE = vec2f(1024.0, 302.0);
const LABEL = 262.0;
const DIGITS = 6;
const FIRST = LABEL + 26.0;
const CELL = (SIZE.x - FIRST - 18.0) / 6.0;
const DIGIT = vec2f(CELL * 0.74, SIZE.y * 0.78);
const THICK = DIGIT.x * 0.22;
const SLANT = 0.09;
// Which of the seven bars are lit: top, the two on the right, bottom, the two on the left, middle.
const BARS = array(0x3fu, 0x06u, 0x5bu, 0x4fu, 0x66u, 0x6du, 0x7du, 0x07u, 0x7fu, 0x6fu);
// TRACKED, each letter two wide and four high.
const STROKES = array(
    vec4f(0.0, 0.0, 2.0, 0.0), vec4f(1.0, 0.0, 1.0, 4.0),
    vec4f(0.0, 0.0, 0.0, 4.0), vec4f(0.0, 0.0, 1.5, 0.0), vec4f(1.5, 0.0, 2.0, 0.5), vec4f(2.0, 0.5, 2.0, 1.6),
    vec4f(2.0, 1.6, 1.5, 2.1), vec4f(1.5, 2.1, 0.0, 2.1), vec4f(1.1, 2.1, 2.0, 4.0),
    vec4f(0.0, 4.0, 1.0, 0.0), vec4f(1.0, 0.0, 2.0, 4.0), vec4f(0.4, 2.8, 1.6, 2.8),
    vec4f(2.0, 0.7, 1.4, 0.0), vec4f(1.4, 0.0, 0.5, 0.0), vec4f(0.5, 0.0, 0.0, 0.7), vec4f(0.0, 0.7, 0.0, 3.3),
    vec4f(0.0, 3.3, 0.5, 4.0), vec4f(0.5, 4.0, 1.4, 4.0), vec4f(1.4, 4.0, 2.0, 3.3),
    vec4f(0.0, 0.0, 0.0, 4.0), vec4f(2.0, 0.0, 0.1, 2.4), vec4f(0.7, 1.7, 2.0, 4.0),
    vec4f(0.0, 0.0, 0.0, 4.0), vec4f(0.0, 0.0, 1.9, 0.0), vec4f(0.0, 2.0, 1.7, 2.0), vec4f(0.0, 4.0, 1.9, 4.0),
    vec4f(0.0, 0.0, 0.0, 4.0), vec4f(0.0, 0.0, 1.3, 0.0), vec4f(1.3, 0.0, 2.0, 0.8), vec4f(2.0, 0.8, 2.0, 3.2),
    vec4f(2.0, 3.2, 1.3, 4.0), vec4f(1.3, 4.0, 0.0, 4.0),
);
const LETTERS = array(0, 2, 9, 12, 19, 22, 26, 32);

@vertex
fn glass_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) gun: u32) -> Seen {
    let q = array(vec2f(0.0), vec2f(1.0), vec2f(1.0, 0.0), vec2f(0.0), vec2f(0.0, 1.0), vec2f(1.0))[i];
    let m = guns[gun].place;
    // x: how far out, y: high, z: long
    let box = guns[gun].moves;
    let p = vec3f(box.x, (0.5 - q.y) * box.y, (q.x - 0.5) * box.z);
    let world = (m * vec4f(p, 1.0)).xyz;
    return Seen(frame.view_proj * vec4f(world, 1.0), world, -normalize(m[0].xyz), vec3f(0.0), q * SIZE, gun);
}

// How far from a bar between two points, its ends cut to a point.
fn from_bar(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let middle = abs(p - (a + b) / 2.0);
    let half = length(b - a) / 2.0;
    let q = select(middle.yx, middle, a.y == b.y);
    return max(q.y - THICK / 2.0, (q.x + q.y - half) * 0.7071);
}

// How far from the nearest lit bar of a digit whose corner is at 0.
fn from_digit(p_in: vec2f, lit: u32) -> f32 {
    let p = vec2f(p_in.x + (p_in.y - DIGIT.y / 2.0) * SLANT, p_in.y);
    let gap = THICK * 0.12;
    let l = THICK / 2.0;
    let r = DIGIT.x - THICK / 2.0;
    let mid = DIGIT.y / 2.0;
    let low = DIGIT.y - THICK / 2.0;
    let ends = array(
        vec4f(l + gap, l, r - gap, l), vec4f(r, l + gap, r, mid - gap), vec4f(r, mid + gap, r, low - gap),
        vec4f(l + gap, low, r - gap, low), vec4f(l, mid + gap, l, low - gap), vec4f(l, l + gap, l, mid - gap),
        vec4f(l + gap, mid, r - gap, mid),
    );
    var far = 1e3;
    for (var i = 0u; i < 7u; i++) {
        if (lit & (1u << i)) != 0u {
            far = min(far, from_bar(p, ends[i].xy, ends[i].zw));
        }
    }
    return far;
}

fn from_line(p: vec2f, ends: vec4f) -> f32 {
    let along = ends.zw - ends.xy;
    let to = p - ends.xy;
    return length(to - along * clamp(dot(to, along) / dot(along, along), 0.0, 1.0));
}

// Which bars show a number's digit, the first one on the left. None before the number begins.
fn bars_of(number: f32, place: i32) -> u32 {
    let ten = array(100000u, 10000u, 1000u, 100u, 10u, 1u)[place];
    let left = u32(max(number, 0.0)) / ten;
    return select(BARS[left % 10u], 0u, number < 0.0 || (left == 0u && place < DIGITS - 1));
}

fn covers(far: f32, px: f32) -> f32 {
    return clamp(0.5 - far / px, 0.0, 1.0);
}

fn label(p: vec2f, px: f32) -> f32 {
    let middle = vec2f(LABEL / 2.0, SIZE.y * 0.29);
    let r = SIZE.y * 0.11;
    let d = p - middle;
    let q = abs(d);
    let hair = min(from_line(q, vec4f(r * 0.45, 0.0, r * 1.45, 0.0)), from_line(q, vec4f(0.0, r * 0.45, 0.0, r * 1.45)));
    let sight = min(min(abs(length(d) - r), hair) - 3.5, length(d) - 6.0);
    let wide = (LABEL - 22.0) / 7.0;
    let at = (p - vec2f(11.0, SIZE.y * 0.8 - 53.0)) / vec2f(wide, 53.0);
    var far = 1e3;
    if at.x > 0.0 && at.x < 7.0 && at.y > -0.3 && at.y < 1.3 {
        let letter = i32(at.x);
        let to = vec2f((at.x - f32(letter)) * wide - 4.5, at.y * 53.0);
        for (var i = LETTERS[letter]; i < LETTERS[letter + 1]; i++) {
            far = min(far, from_line(to, STROKES[i] * vec4f(12.5, 11.0, 12.5, 11.0) + vec4f(0.0, 4.5, 0.0, 4.5)));
        }
    }
    return max(covers(sight, px) * 0.9, covers(far - 4.6, px));
}

fn decoded(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

// In bytes as the web game's canvas mixes them: how bright a bar is depends on it.
fn glass_shows(p: vec2f, px: f32) -> vec3f {
    let hot = clamp(finishes[wears].accent_hot.rgb, vec3f(0.0), vec3f(1.0));
    let lit = mix(hot, vec3f(1.0), 0.22);
    // number, the one before it, seconds since it changed, 1 when nothing turns
    let count = guns[which].state;
    let down = p.y / SIZE.y;
    let top = vec3f(11.0, 17.0, 22.0) / 255.0;
    let middle = vec3f(5.0, 8.0, 11.0) / 255.0;
    var c = mix(mix(top, middle, min(down / 0.55, 1.0)), vec3f(3.0, 5.0, 7.0) / 255.0, max(down - 0.55, 0.0) / 0.45);
    c = mix(c, lit, label(p, px));
    c = mix(c, hot, 0.35 * covers(max(abs(p.x - LABEL - 1.5) - 1.5, abs(p.y - SIZE.y / 2.0) - SIZE.y * 0.38), px));
    let place = i32(floor((p.x - FIRST) / CELL));
    if place >= 0 && place < DIGITS {
        let corner = vec2f(FIRST + CELL * f32(place) + (CELL - DIGIT.x) / 2.0 + DIGIT.x * 0.04, (SIZE.y - DIGIT.y) / 2.0);
        var q = p - corner;
        c = mix(c, hot, 0.085 * covers(from_digit(q, 0x7fu), px));
        let now = bars_of(count.x, place);
        let was = bars_of(count.y, place);
        let changed = count.y >= 0.0 && now != was;
        // The old one folds shut, then the new one opens.
        let turned = select(1.0, clamp(count.z / 0.32, 0.0, 1.0), changed && count.w < 0.5);
        let open = abs(cos(turned * PI));
        if open > 0.02 {
            q.y = (q.y - DIGIT.y / 2.0) / open + DIGIT.y / 2.0;
            let far = from_digit(q, select(now, was, turned < 0.5));
            let fresh = select(0.0, 0.5 * exp(-count.z * 4.0), changed && count.z < 0.9);
            c = mix(c, hot, 0.485 * exp(-pow(max(far, 0.0) / 8.29, 1.445)));
            c = mix(c, mix(lit, vec3f(1.0), fresh), covers(far, px));
        }
    }
    let across = vec2f(SIZE.x * 0.25, SIZE.y);
    let shine = 0.045 * max(1.0 - dot(p, across) / dot(across, across) / 0.4, 0.0);
    return mix(c, vec3f(1.0), select(0.0, shine, p.y < SIZE.y / 2.0));
}

@fragment
fn glass_fragment(v: Seen) -> @location(0) vec4f {
    take(v.gun_of);
    let px = clamp(length(fwidth(v.on)) * 0.7, 0.7, 60.0);
    let calm = frame.forward.w;
    let since = guns[which].state.z;
    let swell = select(0.0, mix(0.16, 0.08, calm) * exp(-since * mix(5.0, 3.0, calm)), since < 0.9);
    let light = decoded(glass_shows(v.on, px)) * 1.2 * (1.0 + swell);
    let n = normalize(v.normal);
    let c = lit_gun(Stuff(decoded(vec3f(2.0, 3.0, 4.0) / 255.0), 0.2, 0.0, 1.0, light), n, n, v.world, v.at.xy);
    return vec4f(fogged(c, v.world), 1.0);
}

// ---- Studs, one for each mark.

@vertex
fn stud_vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @builtin(instance_index) gun: u32) -> Seen {
    let m = guns[gun].place;
    let world = (m * vec4f(pos, 1.0)).xyz;
    let n = (m * vec4f(normal, 0.0)).xyz;
    return Seen(frame.view_proj * vec4f(world, 1.0), world, n, guns[gun].core.rgb, guns[gun].moves.xy, gun);
}

@fragment
fn stud_fragment(v: Seen) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let c = lit_gun(Stuff(v.color, v.on.x, v.on.y, 1.0, vec3f(0.0)), n, n, v.world, v.at.xy);
    return vec4f(fogged(c, v.world), 1.0);
}

// ---- The string of lights, with its bow.

struct Bulb {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // When it swells; below 0 the wire, and below -1 the bow
    @location(3) phase: f32,
}

@vertex
fn bulb_vertex(v: Bulb, @builtin(instance_index) gun: u32) -> Seen {
    let m = guns[gun].place;
    let world = (m * vec4f(v.pos, 1.0)).xyz;
    let n = normalize((frame.view * m * vec4f(v.normal, 0.0)).xyz);
    var light = 1.0;
    if v.phase >= 0.0 {
        let swell = 0.5 + 0.5 * sin(guns[gun].info.x * 2.6 + v.phase * 6.2831);
        light = 0.35 + mix(swell * swell, 0.7, frame.forward.w);
    } else if v.phase < -1.5 {
        light = 0.45 + 0.55 * max(dot(n, normalize(vec3f(-0.4, 0.8, 0.5))), 0.0);
    }
    return Seen(frame.view_proj * vec4f(world, 1.0), world, n, v.color * light, vec2f(0.0), gun);
}

@fragment
fn bulb_fragment(v: Seen) -> @location(0) vec4f {
    let deep = dot(v.world - frame.eye.xyz, frame.forward.xyz);
    return vec4f(v.color * (1.0 - smoothstep(frame.range.x, frame.range.y, deep)), 1.0);
}
