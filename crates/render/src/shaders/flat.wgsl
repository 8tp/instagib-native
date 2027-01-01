// A map in flat colours: of each quad one colour, and of the light on it how bright it is. After
// `src/game/world/flat.ts`. Comes after common.wgsl and matt.wgsl.

struct Flat {
    // Of walls, floors, ceilings, edges and the sides of what can be climbed, in light.
    colors: array<vec4f, 5>,
    // One over the map's average light; how much of the light is left.
    light: vec4f,
}

@group(1) @binding(0) var<uniform> look: Flat;
@group(1) @binding(4) var light_map: texture_2d<f32>;

// Whether the shadow map draws the edge of the sun near the camera, and with it the shadows of players.
override SHADOWS: bool = true;

// Walls that face along x against those along z: a corner is one without any light too.
const TURN = 0.88;
// The light left in the darkest corner, against the average, and the most of all: no lamps are drawn, so
// neither may be the cones of their light.
const DARK = 0.42;
const BRIGHT = 1.05;

struct In {
    @location(0) pos: vec3f,
    @location(1) uv: vec2f,
    // w: which colour
    @location(2) normal: vec4f,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) normal: vec3f,
    @location(3) @interpolate(flat) color: vec3f,
    // Of the light from everywhere, and the sun's.
    @location(4) @interpolate(flat) sky: f32,
    @location(5) @interpolate(flat) sun: vec3f,
}

@vertex
fn vertex(v: In) -> Out {
    let n = v.normal.xyz;
    let color = look.colors[u32(v.normal.w * 127.0 + 0.5)].rgb * select(1.0, TURN, abs(n.x) > 0.5);
    return Out(frame.view_proj * vec4f(v.pos, 1.0), v.pos, v.uv, n, color, dot(from_everywhere(n), LUMA), from_sun(n));
}

@vertex
fn shadow(v: In) -> @builtin(position) vec4f {
    return frame.view_proj * vec4f(v.pos, 1.0);
}

// `sun` and `ambient`: times these, the sun and the baked light.
fn shaded(v: Out, sun: vec3f, ambient: vec3f) -> vec3f {
    let baked = textureSample(light_map, smooth_clamp, v.uv);
    var bake = dot(baked.rgb * baked.rgb * ambient, LUMA) * frame.grade.w;
    var open = baked.a;
    let falls = dot(v.sun * sun, LUMA);
    if SHADOWS && dot(v.normal, frame.sun_dir.xyz) > 0.05 {
        let shade = sunlight(v.world, v.normal, v.at.xy);
        open = mix(open, 1.0, shade.y) * shade.x;
        bake *= mix(1.0, shade.x, frame.grade.z);
    }
    let grey = bake / PI + from_studio(bake) + falls * open + v.sky;
    return v.color * mix(1.0, clamp(sqrt(grey * look.light.x), DARK, BRIGHT), look.light.y);
}
