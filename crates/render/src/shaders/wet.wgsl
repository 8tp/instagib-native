// What the water does to light and to what one sees through it, for every spot of the building: sunlight
// dances on floor and walls, depth turns turquoise. Comes after water.wgsl. What it does to painted walls
// is in pool.wgsl, to flat ones in flat_wet.wgsl.
//
// Players are not touched by any of it. They are drawn where they are and in their own colours, so
// that a shot goes where one sees it go.

// How the water stands to this spot.
struct Wet {
    // Times these, the sun and the baked light.
    sun: vec3f,
    ambient: vec3f,
    // Over the pool, and not on the dry floor above it.
    within: bool,
    // How far under the surface, below 0 above it.
    deep: f32,
    // The bright line where the two meet.
    rim: f32,
    px: vec2f,
    py: vec2f,
    // Where the sun that gets here came through the surface.
    q: vec2f,
    qx: vec2f,
    qy: vec2f,
}

fn wetted(p: vec3f) -> Wet {
    let level = water.now.x;
    var w: Wet;
    w.deep = -1.0;
    w.sun = vec3f(roof_at(p));
    w.ambient = mix(vec3f(1.0), vec3f(1.16, 0.66, 0.3), water.now.w);
    if ROOMS {
        w.ambient = vec3f(lamps_at(p));
    }
    w.within = all(p.xz > water.area.xy - 0.03) && all(p.xz < water.area.zw + 0.03);
    // The floor above is dry.
    w.within = w.within && (!ROOMS || p.y < water.room.x + 0.02);
    w.q = p.xz + water.lean.xy * select(1.0, 0.72, level > p.y) * abs(level - p.y);
    w.qx = dpdx(w.q);
    w.qy = dpdy(w.q);
    w.px = dpdx(p.xz);
    w.py = dpdy(p.xz);
    let pixel = fwidth(p.y);
    if w.within {
        // Ripples only count near the line of the water.
        var s = vec3f(0.0);
        if RICH || abs(level - p.y) < 0.29 {
            s = surface_at(p.xz, w.px, w.py);
        }
        w.deep = level + s.z - p.y;
        if w.deep > 0.0 {
            // The sun through the surface, dimmed by the water it crossed.
            let light = net(w.q, w.qx, w.qy);
            let focus = smoothstep(0.0, 0.9, w.deep) * (1.0 - 0.45 * smoothstep(3.0, 6.5, w.deep));
            w.sun *= max(0.0, 1.0 + (light - 1.0) * focus * 1.25) * fade(vec3f(0.26, 0.035, 0.03) * w.deep);
            w.ambient *= (1.0 + (light - 1.0) * focus * select(0.22, 0.42, ROOMS)) * fade(vec3f(0.26, 0.085, 0.05) * w.deep);
        }
        w.rim = 1.0 - smoothstep(0.0, 0.03 + pixel, abs(w.deep - 0.004));
    }
    return w;
}

// The water between the eye and this spot, and the fog where there is none.
fn veiled(lit_wall: vec3f, p: vec3f, w: Wet) -> vec3f {
    let way = p - frame.eye.xyz;
    let far = length(way);
    let haze = water.haze.rgb;
    var c = lit_wall;
    if water.now.z >= 0.5 {
        if w.deep <= 0.0 && p.y > water.now.x {
            return overhead(p, c);
        }
        return c * fade(vec3f(0.2, 0.055, 0.045) * far) + haze * (1.0 - fade1(0.07 * far));
    }
    if w.deep > 0.0 {
        let down = -way.y / far;
        let path = w.deep / sqrt(1.0 - (1.0 - down * down) / 1.77);
        let deep = mix(haze, haze * vec3f(0.35, 0.62, 0.95), 1.0 - fade1(0.16 * path));
        c = c * fade(vec3f(0.36, 0.062, 0.04) * path) + deep * (1.0 - fade1(0.24 * path));
        if RICH {
            // What the surface mirrors beyond the little it may cover (surface.wgsl).
            let dir = way / far;
            let x = p.xz - dir.xz * (w.deep / max(down, 0.02));
            let s = surface_at(x, w.px, w.py);
            let n = normalize(vec3f(-s.x, 1.0, -s.y));
            let f = min(0.02 + 0.98 * pow(1.0 - clamp(dot(n, -dir), 0.0, 1.0), 5.0), 1.0);
            var r = reflect(dir, n);
            r.y = abs(r.y) + 0.02;
            let cover = water.glass.y;
            let mirrored = hall_at(vec3f(x.x, water.now.x, x.y), r) * f * (water.glass.z - cover);
            c = (c * (1.0 - f * 0.42) + mirrored) / (1.0 - f * cover);
        }
    }
    c += vec3f(0.55, 0.62, 0.6) * w.rim * 0.55 * (0.35 + 0.65 * w.sun.g);
    return fogged(c, p);
}
