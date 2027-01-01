// The sky of each theme. Its colours are what the screen should show, so the tone curve is undone
// at the end.

struct Sky {
    top: vec4f,
    mid: vec4f,
    // w: height of the band above the horizon
    horizon: vec4f,
    ground: vec4f,
    // w: the sun's size
    sun: vec4f,
    // w: how far it glows
    glow: vec4f,
    // w: stars
    nebula_a: vec4f,
    // w: whether there are clouds in a clear sky, in the colour of the glow
    nebula_b: vec4f,
    nebula_c: vec4f,
}

@group(1) @binding(0) var<uniform> sky: Sky;

override MODE: u32 = 0u;
// Off: no clouds and no nebula, which cost the most by far.
override RICH: bool = true;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) screen: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return Out(vec4f(p, 0.0, 1.0), p);
}

fn hash(q: vec3f) -> f32 {
    var p = fract(q * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

fn noise(p: vec3f) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    let o = vec2f(0.0, 1.0);
    let low = mix(mix(hash(i), hash(i + o.yxx), f.x), mix(hash(i + o.xyx), hash(i + o.yyx), f.x), f.y);
    let high = mix(mix(hash(i + o.xxy), hash(i + o.yxy), f.x), mix(hash(i + o.xyy), hash(i + o.yyy), f.x), f.y);
    return mix(low, high, f.z);
}

fn fbm(q: vec3f) -> f32 {
    var p = q;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < 5; i++) {
        s += a * noise(p);
        p = p * 2.03 + vec3f(1.7, 9.2, 3.1);
        a *= 0.5;
    }
    return s;
}

fn star_layer(d: vec3f, scale: f32, density: f32, size: f32) -> vec3f {
    let p = d * scale;
    let c = floor(p);
    if hash(c) < 1.0 - density {
        return vec3f(0.0);
    }
    let j = vec3f(hash(c + 1.7), hash(c + 4.3), hash(c + 7.1)) - 0.5;
    let far = length(p - (c + 0.5 + j * 0.5));
    let b = hash(c + 9.1);
    let s = (1.0 - smoothstep(0.0, size, far)) * (0.25 + 0.75 * b * b * b);
    return mix(vec3f(0.72, 0.8, 1.0), vec3f(1.0, 0.88, 0.72), hash(c + 3.3)) * s;
}

// The inverse of the curve in post.wgsl.
fn unmapped(display: vec3f) -> vec3f {
    let c = clamp(display, vec3f(0.0), vec3f(0.9));
    let lin = select(pow(c * 0.9478672986 + 0.0521327014, vec3f(2.4)), c * 0.0773993808, c <= vec3f(0.04045));
    let from_screen = mat3x3f(0.643038, 0.059269, 0.005962, 0.311187, 0.931436, 0.063929, 0.045775, 0.009295, 0.930118);
    let y = clamp(from_screen * lin, vec3f(0.0), vec3f(0.999));
    let a = 1.0 - 0.983729 * y;
    let b = 0.0245786 - 0.4329510 * y;
    let k = -(0.000090537 + 0.238081 * y);
    let x = (-b + sqrt(max(b * b - 4.0 * a * k, vec3f(0.0)))) / (2.0 * a);
    let to_scene = mat3x3f(1.764741, -0.147028, -0.036337, -0.675778, 1.160252, -0.162436, -0.088963, -0.013224, 1.198773);
    return max(to_scene * x, vec3f(0.0)) * (0.6 / frame.range.z);
}

@fragment
fn fragment(v: Out) -> @location(0) vec4f {
    let tall = frame.right.w * frame.up.w * 0.5;
    let wide = tall * frame.sun_dir.w;
    let d = normalize(frame.forward.xyz + frame.right.xyz * v.screen.x * wide + frame.up.xyz * v.screen.y * tall);
    let h = d.y;
    var c = sky.top.rgb;
    if MODE == 0u {
        c = mix(sky.horizon.rgb, sky.top.rgb, pow(max(h + 0.06, 0.0) / 1.06, 0.7));
        if RICH && sky.nebula_b.w > 0.5 && h > 0.05 {
            // A thin layer far up: long from the side, with a lighter upper half.
            let q = mat2x2f(0.8, 0.6, -0.6, 0.8) * (d.xz / (h + 0.16)) * vec2f(0.95, 1.7);
            let cloud = fbm(vec3f(q + 5.0, 4.0));
            let far = smoothstep(0.05, 0.16, h) * (1.0 - smoothstep(0.42, 0.75, h));
            c = mix(c, sky.glow.rgb, smoothstep(0.6, 0.63, cloud) * far * 0.55);
            c = mix(c, sky.glow.rgb, smoothstep(0.665, 0.695, cloud) * far * 0.6);
        }
    } else if MODE == 1u {
        let band = sky.horizon.w;
        if h < 0.0 {
            c = mix(sky.horizon.rgb, sky.ground.rgb, smoothstep(0.0, 0.18, -h));
        } else {
            c = mix(sky.horizon.rgb, sky.mid.rgb, smoothstep(0.0, band, h));
            c = mix(c, sky.top.rgb, smoothstep(band * 0.55, band * 3.4, h));
        }
        let sd = max(dot(d, frame.sun_dir.xyz), 0.0);
        c += sky.sun.rgb * (pow(sd, 6.0) * 0.22 + pow(sd, 48.0) * 0.35) * sky.glow.w;
        c = mix(c, sky.sun.rgb, smoothstep(cos(sky.sun.w), cos(sky.sun.w * 0.7), sd));
        if RICH && h > 0.0 {
            let q = d.xz / (h + 0.12);
            let cloud = fbm(vec3f(q.x * 0.35, q.y * 1.4, 0.0));
            let where_ = smoothstep(0.52, 0.78, cloud) * smoothstep(0.02, 0.16, h) * (1.0 - smoothstep(0.35, 0.7, h));
            c = mix(c, mix(sky.mid.rgb * 0.55, sky.sun.rgb * 0.9, pow(sd, 3.0)), where_ * 0.6);
        }
    } else if MODE == 2u {
        c = mix(sky.horizon.rgb, sky.top.rgb, smoothstep(-0.3, 0.9, h));
        if RICH {
            let n1 = fbm(d * 1.6 + vec3f(3.1, 0.0, 1.7));
            let n2 = fbm(d * 3.4 + vec3f(n1 * 1.8, 2.0, 5.0));
            let nebula = smoothstep(0.42, 0.8, n1);
            c += mix(sky.nebula_a.rgb, sky.nebula_b.rgb, smoothstep(0.3, 0.7, n2)) * nebula * 0.9;
            c += sky.nebula_c.rgb * pow(smoothstep(0.5, 0.85, n2), 2.0) * nebula * 0.7;
            c *= 1.0 - 0.6 * smoothstep(0.5, 0.75, fbm(d * 7.0 + 11.0)) * nebula;
        } else {
            c += sky.nebula_a.rgb * 0.12 * smoothstep(0.2, 0.9, 1.0 - abs(h));
        }
        c += star_layer(d, 260.0, 0.06 * sky.nebula_a.w, 0.45) * 0.85;
        c += star_layer(d, 90.0, 0.03 * sky.nebula_a.w, 0.32) * 0.9;
    } else if MODE == 3u {
        c = mix(sky.horizon.rgb, sky.top.rgb, smoothstep(-0.05, 0.6, h));
        c += sky.glow.rgb * exp(-max(h, 0.0) * 9.0) * 0.9;
        c = mix(c, sky.horizon.rgb * 0.6, smoothstep(0.0, 0.2, -h));
        c += star_layer(d, 240.0, 0.035 * sky.nebula_a.w, 0.4) * 0.7 * smoothstep(0.05, 0.4, h);
    }
    return vec4f(unmapped(c), 1.0);
}
