// The top of the water: a moving sheet that mirrors the hall, carries foam and ripples, and seen from
// below shows only the foam. After `src/game/water/surface.ts`, and after water.wgsl.
//
// How much it can cover has a limit, the same on every graphics level: whoever is on the other side
// of it stays in plain view.

struct Sheet {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
}

// Corners of a grid over the whole pool, in rows.
override STEP: f32 = 0.5;

@vertex
fn sheet(@builtin(vertex_index) i: u32) -> Sheet {
    let size = water.area.zw - water.area.xy;
    let many = vec2u(round(size / STEP));
    let p = water.area.xy + vec2f(f32(i % (many.x + 1u)), f32(i / (many.x + 1u))) * size / vec2f(many);
    let s = surface_at(p, vec2f(0.4, 0.0), vec2f(0.0, 0.4));
    let world = vec3f(p.x, water.now.x + s.z, p.y);
    return Sheet(frame.view_proj * vec4f(world, 1.0), world);
}

@fragment
fn surface_light(v: Sheet) -> @location(0) vec4f {
    let p = v.world;
    let gx = dpdx(p.xz);
    let gy = dpdy(p.xz);
    let uv = in_area(p.xz);
    let made = textureSampleLevel(ripple_map, smooth_clamp, uv, 0.0).a;
    // The window overhead and the mirror around it belong to the room (`overhead`), so that this
    // sheet never comes between two players.
    let above = water.now.z < 0.5;
    if !above && made < 0.02 {
        discard;
    }
    var s = vec3f(0.0);
    if above {
        s = surface_at(p.xz, gx, gy);
    }
    let shore = textureSampleLevel(shore_map, smooth_clamp, uv, 0.0);
    let wall = shore.r * water.scale.y;
    let deep = water.now.x - shore.g * water.scale.z;
    let sun = roof_at(p);
    let rush = water.haze.w;

    // Lace: the net of light at a small scale, eaten away as the foam thins.
    var churn = 1.0 + s.x * 2.0;
    if RICH {
        churn = net(p.zx * 0.9 + 3.1, gy * 0.9, gx * 0.9);
    }
    let edge = (1.0 - smoothstep(0.0, 0.22 + 0.4 * rush + 0.14 * churn, wall)) * (0.4 + 0.5 * rush);
    let lap = (1.0 - smoothstep(0.02, 0.34, deep)) * 0.5;
    let amount = clamp(made * 1.15 + edge + lap, 0.0, 1.0);
    var foam = 0.0;
    if amount > 0.004 {
        let lace = net(p.xz * 2.6 + s.xy * 0.5, gx * 2.6, gy * 2.6);
        foam = smoothstep(1.0 - amount, 1.35 - amount * 0.75, lace * 0.42 + amount * 0.35) * smoothstep(0.0, 0.06, amount);
    }

    var c = vec3f(0.0);
    var a = 0.0;
    if above {
        let to_eye = normalize(frame.eye.xyz - p);
        let n = normalize(vec3f(-s.x, 1.0, -s.y));
        var f = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, to_eye), 0.0, 1.0), 5.0);
        f = min(f * smoothstep(0.0, 0.05, deep), 1.0);
        var r = reflect(-to_eye, n);
        r.y = abs(r.y) + 0.02;
        a = f * water.glass.y;
        // On a good card the rest of it is on the pool's bed already (pool.wgsl).
        c = hall_at(p, r) * f * select(water.glass.z, water.glass.y, RICH);
        if !ROOMS {
            let g = max(dot(normalize(r), frame.sun_dir.xyz), 0.0);
            c += vec3f(1.0, 0.93, 0.8) * (pow(g, 1400.0) * 10.0 + pow(g, 120.0) * 0.16) * sun;
        }
    }
    let covers = foam * select(water.foam.y, water.foam.x, above);
    c = mix(c, vec3f(0.86, 0.95, 0.97) * (0.42 + 0.55 * sun), covers);
    return vec4f(c, a * (1.0 - covers) + covers);
}

// Drops and spray: `Spray` in splash.rs.
struct Spray {
    at: vec4f,
    speed: vec4f,
}

@group(1) @binding(1) var<storage, read> sprays: array<Spray>;

struct Flying {
    @builtin(position) at: vec4f,
    @location(0) q: vec2f,
    @location(1) alpha: f32,
    @location(2) @interpolate(flat) mist: u32,
}

const QUAD = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
);

@vertex
fn spray(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Flying {
    let d = sprays[which];
    let q = QUAD[i];
    let mist = d.speed.w < 0.0;
    let life = abs(d.speed.w);
    var at = frame.view * vec4f(d.at.xyz, 1.0);
    let way = (frame.view * vec4f(d.speed.xyz, 0.0)).xy;
    let fast = length(way);
    let along = select(vec2f(0.0, 1.0), way / max(fast, 1e-3), fast > 1e-3);
    let side = vec2f(along.y, -along.x);
    let r = d.at.w * select(1.0, 2.2 - 1.2 * life, mist);
    let drawn = select(1.0 + min(fast * 0.22, 3.5), 1.0, mist);
    at = vec4f(at.xy + side * q.x * r + along * q.y * r * drawn, at.zw);
    let alpha = select(smoothstep(0.0, 0.25, life) * 0.92, life * life * 0.42, mist);
    return Flying(frame.proj * at, q, alpha, u32(mist));
}

@fragment
fn spray_light(v: Flying) -> @location(0) vec4f {
    let r = dot(v.q, v.q);
    if r > 1.0 {
        discard;
    }
    // A drop has a dark rim and a bright cap.
    var c = mix(vec3f(0.35, 0.62, 0.68), vec3f(1.25), 1.0 - smoothstep(0.0, 0.7, length(v.q - vec2f(-0.25, 0.3))));
    var a = 1.0 - r * r;
    if v.mist == 1u {
        c = vec3f(0.75, 0.88, 0.9);
        a = (1.0 - r) * (1.0 - r);
    }
    a *= v.alpha;
    return vec4f(c * a, a);
}

// What lies over the whole picture, after `src/game/water/lens.ts`: shafts of light while one is
// under water, and drops that run off the lens after coming up.
struct Lens {
    // how far the shafts are there, width of the picture to its height
    numbers: vec4f,
    // place, radius, alpha
    drops: array<vec4f, 26>,
}

@group(1) @binding(0) var<uniform> lens: Lens;

struct Whole {
    @builtin(position) at: vec4f,
    @location(0) screen: vec2f,
}

// As near as anything of the world may be, so that it lies over all of it but behind our own hands.
@vertex
fn whole(@builtin(vertex_index) i: u32) -> Whole {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return Whole(vec4f(p, 1.0, 1.0), p);
}

@fragment
fn shafts(v: Whole) -> @location(0) vec4f {
    let tall = frame.right.w * frame.up.w * 0.5;
    let wide = tall * frame.sun_dir.w;
    let d = normalize(frame.forward.xyz + frame.right.xyz * v.screen.x * wide + frame.up.xyz * v.screen.y * tall);
    // Even grain, no speckle.
    let j = grain(v.at.xy);
    var sum = 0.0;
    for (var i = 0; i < 12; i++) {
        let t = 0.8 + f32(i) + j;
        let p = frame.eye.xyz + d * t;
        if p.y > water.now.x {
            break;
        }
        let q = p.xz + water.lean.xy * 0.72 * (water.now.x - p.y);
        let open = step(0.02, textureSampleLevel(shore_map, smooth_clamp, in_area(p.xz), 0.0).r * water.scale.y);
        // Broad and soft: a sharp net would crawl with grain.
        let light = net(q * 0.55, vec2f(0.2, 0.0), vec2f(0.0, 0.2));
        sum += max(light - 0.72, 0.0) * open * roof_at(vec3f(q.x, water.now.x, q.y)) * exp(-0.12 * t);
    }
    return vec4f(vec3f(0.55, 1.0, 0.95) * min(sum * 0.02, 0.085) * lens.numbers.x, 0.0);
}

@fragment
fn drops(v: Whole) -> @location(0) vec4f {
    let s = vec2f(v.screen.x * lens.numbers.y, v.screen.y);
    var a = 0.0;
    var c = vec3f(0.0);
    for (var i = 0; i < 26; i++) {
        let k = lens.drops[i];
        if k.w <= 0.0 {
            continue;
        }
        var q = (s - k.xy) / k.z;
        // A tail above, and no two alike.
        q.y *= select(1.0, 0.7, q.y > 0.0);
        q += 0.13 * sin(q.yx * 2.7 + k.xy * 23.0) + 0.04 * sin(q.yx * 6.1 + k.yx * 41.0);
        let r = dot(q, q);
        if r >= 1.0 {
            continue;
        }
        // A drop shows the room upside down: bright below, dark above.
        let rim = smoothstep(0.3, 1.0, r);
        let top = smoothstep(-0.5, 0.7, q.y);
        let col = mix(vec3f(0.95, 1.0, 1.0), vec3f(0.1, 0.26, 0.3), top);
        let f = k.w * mix(0.08 + 0.62 * rim * (1.0 - top), 0.1 + 0.42 * rim, top) * (1.0 - smoothstep(0.78, 1.0, r));
        c = mix(c, col, f);
        a = a + (1.0 - a) * f;
    }
    if a < 0.004 {
        discard;
    }
    // Clear around the crosshair.
    let keep = smoothstep(0.24, 0.42, length(s));
    return vec4f(c * keep, a * keep);
}
