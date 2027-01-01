// A gun of its own shape. Its file says how its parts move (`cgMoves`) and glow (`cgLooks`); this
// is what those two find around them, by the names the web game gave it.

struct Drive {
    uTime: f32,
    uCharge: f32,
    uFire: f32,
    uShot: f32,
    uStreak: f32,
    uPhase: f32,
    uCalm: f32,
    uDensity: f32,
    uPx: f32,
    uA: vec3f,
    uB: vec3f,
    uC: vec3f,
    uM: vec3f,
    uL: vec3f,
}

var<private> drive: Drive;
var<private> position: vec3f;
var<private> normal: vec3f;
var<private> surf: vec4f;
var<private> vZone: i32;
var<private> cgR: mat3x3f;
var<private> cgPivot: vec3f;
var<private> cgOff: vec3f;
var<private> vOP: vec3f;
var<private> vON: vec3f;
var<private> vSurf: vec4f;
var<private> vColor: vec3f;
var<private> zone: i32;
var<private> gmask: f32;
var<private> fres: f32;
var<private> seenNormal: vec3f;
var<private> vViewPosition: vec3f;
var<private> diffuseColor: vec4f;
var<private> roughnessFactor: f32;
var<private> metalnessFactor: f32;
var<private> glow: vec3f;
var<private> gl_FragCoord: vec4f;

fn drive_of(gun: u32) {
    take(gun);
    let g = &guns[gun];
    let f = &finishes[wears];
    let s = (*g).state;
    let p = (*g).pace;
    drive = Drive(p.x, s.x, s.y, s.z, s.w, p.y, frame.forward.w, p.z, 1.0 / frame.right.w, (*f).accent.rgb,
        (*f).accent_hot.rgb, (*f).paints[0].rgb, (*f).paints[1].rgb, (*f).paints[2].rgb);
}

struct Body {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // roughness, metal, glow, and its zone with its paint
    @location(3) surf: vec4f,
}

struct Out {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) gun: vec3f,
    @location(3) gun_normal: vec3f,
    @location(4) color: vec3f,
    @location(5) surf: vec4f,
    @location(6) @interpolate(flat) gun_of: u32,
}

@vertex
fn vertex(v: Body, @builtin(instance_index) gun: u32) -> Out {
    drive_of(gun);
    position = v.pos;
    normal = v.normal;
    surf = v.surf;
    vZone = i32(v.surf.w % 16.0 + 0.5);
    cgR = mat3x3f(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
    cgMoves();
    let m = guns[gun].place;
    let world = (m * vec4f(cgR * (v.pos - cgPivot) + cgPivot + cgOff, 1.0)).xyz;
    let n = (m * vec4f(cgR * v.normal, 0.0)).xyz;
    return Out(frame.view_proj * vec4f(world, 1.0), world, n, v.pos, v.normal, v.color, v.surf, gun);
}

@vertex
fn shadow(v: Body, @builtin(instance_index) gun: u32) -> @builtin(position) vec4f {
    return frame.view_proj * guns[gun].place * vec4f(v.pos, 1.0);
}

@fragment
fn fragment(v: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    drive_of(v.gun_of);
    let n = normalize(v.normal) * select(-1.0, 1.0, front);
    gl_FragCoord = v.at;
    vOP = v.gun;
    vON = v.gun_normal;
    vSurf = v.surf;
    vColor = v.color;
    vViewPosition = -(frame.view * vec4f(v.world, 1.0)).xyz;
    seenNormal = (frame.view * vec4f(n, 0.0)).xyz;
    zone = i32(v.surf.w % 16.0 + 0.5);
    gmask = v.surf.z;
    roughnessFactor = v.surf.x;
    metalnessFactor = v.surf.y;
    let paint = i32(floor(v.surf.w / 16.0 + 0.01));
    var chip = vec3f(1.0);
    if paint == 1 {
        chip = drive.uC;
    } else if paint == 2 {
        chip = drive.uM;
    } else if paint == 3 {
        chip = drive.uL;
    } else if paint == 4 {
        chip = drive.uA;
    } else if paint == 5 {
        chip = drive.uB;
    }
    diffuseColor = vec4f(chip * v.color, 1.0);
    fres = pow(1.0 - clamp(abs(dot(n, normalize(frame.eye.xyz - v.world))), 0.0, 1.0), 2.0);
    if zone == 15 {
        // Stippled panels where the hand is.
        let st = cgNoise(vOP * 620.0);
        diffuseColor = vec4f(diffuseColor.rgb * (0.78 + 0.34 * st), 1.0);
        roughnessFactor = clamp(roughnessFactor + 0.12 - 0.2 * st, 0.3, 1.0);
    } else if zone == 14 {
        // Screws and bolts.
        roughnessFactor = min(roughnessFactor, 0.3);
        metalnessFactor = 1.0;
    }
    cgLooks();
    let k = Stuff(diffuseColor.rgb, roughnessFactor, metalnessFactor, 1.0, cgCap(glow, vOP));
    let c = lit_gun(k, n, n, v.world, v.at.xy);
    return vec4f(fogged(sheened(c, n, v.world), v.world), solid());
}
