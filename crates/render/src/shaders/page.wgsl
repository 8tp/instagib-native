// What was drawn for a page, laid over it.

@group(0) @binding(0) var source: texture_2d<f32>;

const EXPOSURE = 0.95;
// Of a portrait: the same on every map.
const SITS = 0.72;

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

// The curve three.js calls neutral.
fn neutral(light: vec3f) -> vec3f {
    let s = 0.8 - 0.04;
    let low = min(light.r, min(light.g, light.b));
    let c = light - select(0.04, low - 6.25 * low * low, low < 0.08);
    let p = max(c.r, max(c.g, c.b));
    if p < s {
        return c;
    }
    let d = 1.0 - s;
    let n = 1.0 - d * d / (p + d - s);
    return mix(c * n / p, vec3f(n), 1.0 - 1.0 / (0.15 * (p - n) + 1.0));
}

// The curve and the alpha of the web game's studio.
@fragment
fn studio(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let t = textureLoad(source, vec2i(at.xy), 0);
    let c = neutral(t.rgb * EXPOSURE);
    let shown = encoded(c);
    // Light keeps its strength and its colour where nothing solid is behind it.
    let a = saturate(max(t.a, max(shown.r, max(shown.g, shown.b))));
    if a <= 0.0 {
        discard;
    }
    return vec4f(min(shown, vec3f(1.0)), a);
}

// The same for a picture of its own, which nothing is behind: its colours are not multiplied with its alpha.
@fragment
fn still(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let t = textureLoad(source, vec2i(at.xy), 0);
    let shown = encoded(neutral(t.rgb * EXPOSURE));
    if t.a >= 0.99 {
        return vec4f(shown, 1.0);
    }
    // Light keeps its strength where nothing solid is behind it.
    let a = saturate(select(t.a, max(shown.r, max(shown.g, shown.b)), t.a <= 0.01));
    return vec4f(shown / max(a, 0.001), a);
}

// The curve of the match, for somebody who stands alone (`replay-solo.ts`).
@fragment
fn portrait(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let t = textureLoad(source, vec2i(at.xy), 0);
    let a = saturate(t.a);
    // Light over nothing keeps its strength.
    let k = max(a, 0.2);
    return vec4f(encoded(film_curve(t.rgb / k * SITS)) * k, a);
}
