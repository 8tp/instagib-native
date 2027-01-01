// What the water does to the building: tiles sway under the ripples, sunlight dances on floor and
// walls, depth turns turquoise, walls stay wet where the water has just been. Comes after map.wgsl and
// water.wgsl.
//
// Players are not touched by any of it. They are drawn where they are and in their own colours, so
// that a shot goes where one sees it go.

fn hashed(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn blotches(p: vec2f) -> f32 {
    let i = floor(p);
    var u = fract(p);
    u = u * u * (3.0 - 2.0 * u);
    let low = mix(hashed(i), hashed(i + vec2f(1.0, 0.0)), u.x);
    return mix(low, mix(hashed(i + vec2f(0.0, 1.0)), hashed(i + vec2f(1.0, 1.0)), u.x), u.y);
}

// How the water stands to this spot of the building.
struct Wet {
    touch: Touch,
    // How far under the surface, below 0 above it.
    deep: f32,
    // The bright line where the two meet.
    rim: f32,
    px: vec2f,
    py: vec2f,
}

fn wetted(v: Out) -> Wet {
    let p = v.world;
    let n = v.normal;
    let level = water.now.x;
    var t = dry(v);
    var w: Wet;
    w.deep = -1.0;
    t.sun = vec3f(roof_at(p));
    t.ambient = mix(vec3f(1.0), vec3f(1.16, 0.66, 0.3), water.now.w);
    if ROOMS {
        t.ambient = vec3f(lamps_at(p));
    }
    var within = all(p.xz > water.area.xy - 0.03) && all(p.xz < water.area.zw + 0.03);
    // The floor above is dry.
    within = within && (!ROOMS || p.y < water.room.x + 0.02);
    let q = p.xz + water.lean.xy * select(1.0, 0.72, level > p.y) * abs(level - p.y);
    let qx = dpdx(q);
    let qy = dpdy(q);
    w.px = dpdx(p.xz);
    w.py = dpdy(p.xz);
    let pixel = fwidth(p.y);
    let wide = max(fwidth(p.z), 0.004);
    var shift = vec2f(0.0);
    if within {
        // Ripples only count near the line of the water.
        let s = select(vec3f(0.0), surface_at(p.xz, w.px, w.py), RICH || abs(level - p.y) < 0.29);
        w.deep = level + s.z - p.y;
        if w.deep > 0.0 {
            // The sun through the surface, dimmed by the water it crossed.
            let light = net(q, qx, qy);
            let focus = smoothstep(0.0, 0.9, w.deep) * (1.0 - 0.45 * smoothstep(3.0, 6.5, w.deep));
            t.sun *= max(0.0, 1.0 + (light - 1.0) * focus * 1.25) * exp(-vec3f(0.26, 0.035, 0.03) * w.deep);
            t.ambient *= (1.0 + (light - 1.0) * focus * select(0.22, 0.42, ROOMS)) * exp(-vec3f(0.26, 0.085, 0.05) * w.deep);
            if water.now.z < 0.5 {
                // From above the floor sways with the slope of the surface where the view crosses it.
                let eye = frame.eye.xyz;
                let x = p.xz + (eye.xz - p.xz) * clamp(w.deep / max(eye.y - p.y, 0.05), 0.0, 1.0);
                shift = surface_at(x, w.px, w.py).xy * min(w.deep, 3.2) * 0.42;
            }
        } else if p.y < water.lean.z + 1.0 / water.lean.w + 0.3 {
            // Wet where the water has been: a band just over the surface, and whatever the falling
            // tide has uncovered, drying from the top.
            let since = textureSampleLevel(wet_map, smooth_clamp, vec2f((p.y - water.lean.z) * water.lean.w, 0.5), 0.0).r * 60.0;
            let level_ground = n.y > 0.5;
            let d = select(vec2f((p.x + p.z) * 3.1, p.y * 0.35), p.xz * 0.9, level_ground);
            var spots = 0.0;
            if RICH {
                spots = blotches(d) * 0.6 + blotches(d * 2.7) * 0.4;
            } else {
                spots = textureSampleLevel(wave_loop, looped, d * 0.14, 0, 0.0).b;
            }
            let drying = since / select(13.0, 26.0, level_ground);
            t.wet = smoothstep(0.0, 0.35, (1.0 - drying) * 1.25 - spots * 0.75);
            t.wet = max(t.wet, 1.0 - smoothstep(0.04, 0.16 + spots * 0.12, -w.deep));
        }
        w.rim = 1.0 - smoothstep(0.0, 0.03 + pixel, abs(w.deep - 0.004));
    }
    if ROOMS && p.y > water.room.x + 0.05 {
        // The wet corner: carpet that squelches, darker and shining.
        let d = distance(p.xz, water.damp.xy) / water.damp.z;
        if n.y > 0.5 && d < 1.0 && p.y < water.room.y + 0.1 {
            var spots = 0.0;
            if RICH {
                spots = blotches(p.xz * 0.55) * 0.65 + blotches(p.xz * 1.9) * 0.35;
            } else {
                spots = textureSampleLevel(wave_loop, looped, p.xz * 0.05, 0, 0.0).b;
            }
            t.wet = smoothstep(0.0, 0.3, 1.0 - d * d - spots * 0.85);
        }
        // The pool's light on the ceiling over the pit, faint and slow.
        if RICH && n.y < -0.5 && p.y > water.room.z - 0.1 {
            let k = 1.0 - smoothstep(-3.5, 3.0, beside_pit(p.xz));
            if k > 0.0 {
                t.glow = vec3f(0.7, 0.95, 0.75) * k * 0.17 * pow(net(p.xz * 0.6, w.px * 0.6, w.py * 0.6), 1.15);
            }
        }
    }
    if RICH && p.y > level && n.y < 0.5 && (!ROOMS || p.y < water.room.x + 0.02) {
        // Light thrown back up off the surface, on the walls and the undersides of the decks.
        let up = p.y - level;
        let uv = in_area(q);
        if up < 14.0 && all(uv > vec2f(0.0)) && all(uv < vec2f(1.0)) {
            let open = smoothstep(0.0, 0.2, textureSampleLevel(shore_map, smooth_clamp, uv, 0.0).r);
            let lit = roof_at(vec3f(q.x, level, q.y));
            let fades = select(0.55 * exp(-up * 0.42), 0.95 * exp(-up * 0.16), n.y < -0.5);
            t.glow = vec3f(0.75, 1.0, 1.0) * pow(net(q * 0.8, qx, qy), 1.3) * open * (0.25 + 0.75 * lit) * fades;
        }
    }
    if w.deep > 0.0 {
        t.rough = 1.0;
        // Along the surface this is: how its picture lies there.
        let lies = select(select(shift * vec2f(1.0, 0.5), shift.yx * vec2f(1.0, 0.5), abs(n.x) > 0.5), shift, abs(n.y) > 0.5);
        t.uv += lies * material.color.w;
    }
    if material.tiled.w > 0.0 {
        // Glazed tile to shoulder height, plaster above.
        let below = p.y - material.tiled.w;
        let tile = 1.0 - smoothstep(0.0, 0.012 + pixel, below);
        let cap = 1.0 - smoothstep(0.0, 0.012 + pixel, abs(below + 0.11) - 0.11);
        t.color = mix(mix(vec3f(1.0), material.tiled.rgb, tile), material.tiled.rgb * 0.45, cap);
    }
    if !ROOMS && within && n.y > 0.5 && p.y < 5.0 {
        // Lane lines, painted here rather than on top, so that they bend with the tiles.
        let at = p.xz + shift;
        if abs(at.y) < 7.9 && abs(at.x) <= 13.6 {
            let l = abs(abs(abs(at.y) - 3.2) - 1.6);
            t.color *= mix(vec3f(1.0), vec3f(0.03, 0.16, 0.26), 1.0 - smoothstep(0.13 - wide, 0.13 + wide, l));
        }
    }
    t.color *= 1.0 - 0.38 * t.wet;
    w.touch = t;
    return w;
}

// The water between the eye and this spot, and the fog where there is none.
fn veiled(lit_wall: vec3f, v: Out, w: Wet) -> vec3f {
    let p = v.world;
    let way = p - frame.eye.xyz;
    let far = length(way);
    let haze = water.haze.rgb;
    var c = lit_wall;
    if water.now.z >= 0.5 {
        if w.deep <= 0.0 && p.y > water.now.x {
            return overhead(p, c);
        }
        return c * exp(-vec3f(0.2, 0.055, 0.045) * far) + haze * (1.0 - exp(-0.07 * far));
    }
    if w.deep > 0.0 {
        let down = -way.y / far;
        let path = w.deep / sqrt(1.0 - (1.0 - down * down) / 1.77);
        let deep = mix(haze, haze * vec3f(0.35, 0.62, 0.95), 1.0 - exp(-0.16 * path));
        c = c * exp(-vec3f(0.36, 0.062, 0.04) * path) + deep * (1.0 - exp(-0.24 * path));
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
    c += vec3f(0.55, 0.62, 0.6) * w.rim * 0.55 * (0.35 + 0.65 * w.touch.sun.g);
    return fogged(c, p);
}

@fragment
fn lit_wet(v: Out) -> @location(0) vec4f {
    let w = wetted(v);
    return vec4f(veiled(wall(v, frame.grade.x, frame.grade.y, w.touch), v, w), 1.0);
}

@fragment
fn paint_wet(v: Out) -> @location(0) vec4f {
    let w = wetted(v);
    return vec4f(veiled(wall(v, 0.92, 1.0, w.touch), v, w), 1.0);
}

// Lamps and windows look the same from below.
@fragment
fn unlit_wet(v: Out) -> @location(0) vec4f {
    let k = pow(lamps_at(v.world), 8.0);
    let c = textureSample(albedo_map, repeat, v.uv).rgb * material.color.rgb * v.color * k;
    if water.now.z > 0.5 && v.world.y > water.now.x {
        return vec4f(overhead(v.world, min(c, vec3f(1.1))), 1.0);
    }
    return vec4f(fogged(c, v.world), 1.0);
}
