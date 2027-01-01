// What a shot, a hit and a kill are made of: paper and paint, cut out with hard edges, and for a
// blink a star of light. The original is `src/game/fx-pool.ts` and `src/game/decals.ts`.

struct Bit {
    // Three rows, from the shape to the world.
    place: mat3x4f,
    // w: how much it glows by itself; below 0 no light falls on it at all
    color: vec4f,
}

// A flat thing that faces us.
struct Facing {
    // w: metres across
    at: vec4f,
    // w: how much is there
    color: vec4f,
    // cosine and sine of its turn, which kind, how hard its edge is
    how: vec4f,
}

struct Mark {
    // w: seconds since it landed
    at: vec4f,
    // Half its width along the wall; w: which kind
    right: vec4f,
    // And the other way; w: a number of its own
    up: vec4f,
    color: vec4f,
    // The box it is on.
    low: vec4f,
    high: vec4f,
}

@group(1) @binding(0) var<storage, read> bits: array<Bit>;
@group(1) @binding(1) var<storage, read> facing: array<Facing>;
@group(1) @binding(2) var<storage, read> marks: array<Mark>;
// Two blots as distances to their edge: r thin spatter, g a thick splat.
@group(1) @binding(3) var blots: texture_2d<f32>;

const TAU = 6.2831853;

fn depth_of(p: vec3f) -> f32 {
    return dot(p - frame.eye.xyz, frame.forward.xyz);
}

// --- solid pieces

struct BitOut {
    @builtin(position) at: vec4f,
    @location(0) normal: vec3f,
    @location(1) color: vec4f,
}

@vertex
fn bit_vertex(@location(0) pos: vec3f, @location(1) normal: vec3f, @builtin(instance_index) i: u32) -> BitOut {
    let b = &bits[i];
    let middle = vec3f((*b).place[0].w, (*b).place[1].w, (*b).place[2].w);
    // They can't fade: right before the eye they shrink instead.
    let near = smoothstep(0.3, 1.2, depth_of(middle));
    let world = vec4f(pos * near, 1.0) * (*b).place;
    return BitOut(frame.view_proj * vec4f(world, 1.0), vec4f(normal, 0.0) * (*b).place, (*b).color);
}

@fragment
fn bit_fragment(v: BitOut) -> @location(0) vec4f {
    if v.color.w < 0.0 {
        return vec4f(v.color.rgb, 1.0);
    }
    let n = normalize(v.normal);
    let sun = max(dot(n, normalize(vec3f(0.35, 0.85, 0.4))), 0.0);
    let sky = 0.5 + 0.5 * n.y;
    let c = min(v.color.rgb, vec3f(1.0)) * (0.22 + 0.4 * sky + 0.55 * sun);
    return vec4f(c + v.color.rgb * v.color.w, 1.0);
}

// Streaks of light, of the same shapes.
@vertex
fn streak_vertex(@location(0) pos: vec3f, @builtin(instance_index) i: u32) -> BitOut {
    let b = &bits[i];
    let world = vec4f(pos, 1.0) * (*b).place;
    let near = smoothstep(0.15, 0.6, depth_of(world));
    return BitOut(frame.view_proj * vec4f(world, 1.0), vec3f(0.0), vec4f((*b).color.rgb * near, 0.0));
}

@fragment
fn streak_fragment(v: BitOut) -> @location(0) vec4f {
    return vec4f(v.color.rgb, 0.0);
}

// --- clouds and flashes

struct FacingOut {
    @builtin(position) at: vec4f,
    // -1 to 1 within it, and the same without its turn
    @location(0) q: vec2f,
    @location(1) up: vec2f,
    @location(2) color: vec4f,
    @location(3) @interpolate(flat) how: vec2f,
}

fn corner(i: u32) -> vec2f {
    return array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0))[i % 6u];
}

fn placed(f: Facing, size: f32, i: u32, color: vec4f) -> FacingOut {
    let q = corner(i);
    let turned = vec2f(f.how.x * q.x - f.how.y * q.y, f.how.y * q.x + f.how.x * q.y);
    let p = f.at.xyz + (frame.right.xyz * turned.x + frame.up.xyz * turned.y) * size * 0.5;
    return FacingOut(frame.view_proj * vec4f(p, 1.0), q, turned, color, f.how.zw);
}

@vertex
fn cloud_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> FacingOut {
    let f = facing[which];
    // Never a cloud round the eye.
    let there = f.color.w * smoothstep(0.4, 1.6, depth_of(f.at.xyz));
    return placed(f, f.at.w, i, vec4f(f.color.rgb, there));
}

@fragment
fn cloud_fragment(v: FacingOut) -> @location(0) vec4f {
    let an = atan2(v.q.y, v.q.x);
    let far = length(v.q);
    let r = far * (1.0 + 0.09 * sin(an * 3.0 + 0.7) + 0.06 * sin(an * 5.0 + 2.1));
    let soft = exp(-r * r * 3.2) * smoothstep(1.0, 0.7, r);
    let w = max(fwidth(r), 0.01);
    let bumps = 0.74 + 0.2 * abs(sin(an * 3.0 + 0.4)) + 0.05 * sin(an * 2.0);
    let hard = 1.0 - smoothstep(bumps - w, bumps + w, far);
    let a = v.color.w * mix(soft, hard, v.how.y);
    // Lit from above; the cut-out kind in two tones.
    let two = select(0.72, 1.0, length(v.up - vec2f(-0.16, 0.24)) < 0.74);
    let shade = mix(0.82 + 0.26 * v.up.y, two, v.how.y);
    return vec4f(v.color.rgb * shade * a, a);
}

@vertex
fn flash_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> FacingOut {
    let f = facing[which];
    // Close to the eye it is smaller and darker: it must never fill the picture.
    let k = clamp((length(f.at.xyz - frame.eye.xyz) - 0.5) / 3.5, 0.3, 1.0);
    return placed(f, f.at.w * k, i, vec4f(f.color.rgb * sqrt(k), f.color.w));
}

const LONG = array(1.0, 0.72, 0.9, 0.66, 0.96, 0.78, 0.68, 0.92, 0.74);

// How far inside an uneven star of nine points, in its own units.
fn star(q: vec2f, scale: f32, turn: f32) -> f32 {
    let half = TAU / 18.0;
    let a = fract((atan2(q.y, q.x) - turn) / TAU) * 18.0;
    let i = u32(a) % 18u;
    let j = (i + 1u) % 18u;
    let r0 = select(LONG[i / 2u], 0.4, i % 2u == 1u) * 0.98 * scale;
    let r1 = select(LONG[j / 2u], 0.4, j % 2u == 1u) * 0.98 * scale;
    let t0 = f32(i) * half + turn;
    let p0 = vec2f(cos(t0), sin(t0)) * r0;
    let p1 = vec2f(cos(t0 + half), sin(t0 + half)) * r1;
    let e = p1 - p0;
    let d = q - p0;
    return (e.x * d.y - e.y * d.x) / length(e);
}

fn steps(x: f32, at: vec4f, value: vec4f) -> f32 {
    var v = mix(1.0, value.x, saturate(x / at.x));
    v = mix(v, value.y, saturate((x - at.x) / (at.y - at.x)));
    v = mix(v, value.z, saturate((x - at.y) / (at.z - at.y)));
    return mix(v, value.w, saturate((x - at.z) / (at.w - at.z)));
}

@fragment
fn flash_fragment(v: FacingOut) -> @location(0) vec4f {
    let r = length(v.q);
    if v.how.x < 0.5 {
        // A star cut out of paper: a white heart in tinted points.
        let w = max(fwidth(v.q.x) + fwidth(v.q.y), 1e-4) * 0.7;
        let whole = smoothstep(-w, w, star(v.q, 1.0, 0.0));
        let heart = smoothstep(-w, w, star(v.q, 0.62, 0.12));
        return vec4f(v.color.rgb * mix(0.305, 1.0, heart) * whole, whole);
    }
    var light = 0.0;
    if v.how.x < 1.5 {
        light = steps(r, vec4f(0.15, 0.4, 0.7, 1.0), vec4f(0.75, 0.22, 0.05, 0.0));
    } else {
        // Six tapered streaks, a faint ring and a hard core.
        light = steps(r / 0.56, vec4f(0.3, 0.6, 1.0, 2.0), vec4f(0.9, 0.3, 0.0, 0.0));
        light += 0.35 * max(0.0, 1.0 - abs(r - 0.7) / 0.1);
        for (var i = 0u; i < 6u; i++) {
            let a = f32(i) / 6.0 * TAU + 0.35;
            let long = select(0.96, 0.6, i % 2u == 1u);
            let along = dot(v.q, vec2f(cos(a), sin(a))) / long;
            let off = abs(v.q.y * cos(a) - v.q.x * sin(a)) / select(0.1, 0.07, i % 2u == 1u);
            let there = select(0.0, 1.0, along > 0.0 && along < 1.0 && off < 1.0 - along);
            light += there * mix(mix(0.95, 0.45, saturate(along / 0.35)), 0.0, saturate((along - 0.35) / 0.65));
        }
        light = min(light, 1.0);
    }
    return vec4f(v.color.rgb * light, 0.0);
}

// --- what stays on the walls

struct MarkOut {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) which: u32,
}

@vertex
fn mark_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> MarkOut {
    let m = &marks[which];
    let q = corner(i);
    let p = (*m).at.xyz + (*m).right.xyz * q.x + (*m).up.xyz * q.y;
    return MarkOut(frame.view_proj * vec4f(p, 1.0), q * 0.5 + 0.5, p, which);
}

// How far out a tear goes that way, 0.6 to 1.4.
fn torn(q: vec2f, s: f32) -> f32 {
    let a = atan2(q.y, q.x);
    return 1.0 + 0.2 * sin(a * 2.0 + s) + 0.13 * sin(a * 3.0 + s * 2.3) + 0.09 * sin(a * 7.0 + s * 3.1) + 0.05 * sin(a * 12.0 + s);
}

@fragment
fn mark_fragment(v: MarkOut) -> @location(0) vec4f {
    let m = &marks[v.which];
    let age = (*m).at.w;
    let seed = (*m).up.w;
    let hole = (*m).right.w < 0.5;
    var at = v.uv;
    // No two alike.
    if hole {
        at += 0.07 * vec2f(sin(v.uv.y * 9.0 + seed), sin(v.uv.x * 8.0 + seed * 2.0));
    }
    let here = textureSample(blots, smooth_clamp, at).rg;
    let wide = textureSample(blots, smooth_clamp, 0.5 + (at - 0.5) * 1.7).g;
    let above = textureSample(blots, smooth_clamp, v.uv + vec2f(0.012, 0.02)).g;
    let d = select(here.g, max(here.r, wide), hole);
    // It lands from the middle out, and dries up the other way.
    let dry = saturate((age - 4.5) / 1.5);
    let edge = 0.5 + 0.34 * exp(-age * 32.0) + 0.3 * dry * dry;
    let soft = max(fwidth(d), 0.004) * 1.2;
    var a = smoothstep(edge - soft, edge + soft, d);
    let q = (v.uv - 0.5) * 2.0;
    let r = length(q);
    let w = fwidth(r) + 0.004;
    if age < 0.0 || any(v.world < (*m).low.xyz) || any(v.world > (*m).high.xyz) {
        discard;
    }
    let tint = (*m).color.rgb;
    if !hole {
        var c = tint * (0.62 + 0.38 * saturate((d - edge) * 3.2));
        c += vec3f(0.32) * smoothstep(0.012, 0.03, d - above) * (1.0 - dry);
        a *= 0.97;
        return vec4f(c * a, a);
    }
    // A torn hole in a splash of the rail's color: black, then the pale edge of the tear, then the
    // paint, dark where it is thin.
    let there = 1.0 - saturate((age - 6.0) / 3.0);
    let lip = length(q + vec2f(0.035, -0.05)) / torn(q, seed + 0.4);
    let bare = smoothstep(0.262 + w, 0.262 - w, lip);
    let black = smoothstep(0.24 + w, 0.24 - w, r / torn(q, seed));
    var c = mix(tint, vec3f(1.0), 0.6 * exp(-age * 9.0)) * mix(0.4, 1.0, exp(-age * 0.9)) * (0.6 + 0.4 * saturate((d - edge) * 4.0));
    c = mix(mix(c, vec3f(0.78, 0.76, 0.71), bare), vec3f(0.008), black);
    a = max(a, max(bare, black)) * there;
    return vec4f(c * a, a);
}
