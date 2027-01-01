// How every custom gun glows in the hands of others.
// Written by tools/export from gun/custom/kit.ts of the web game. Change it there.

fn cgMoves() {
}
fn ss1(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), f32(0.0), f32(1.0)); return t * t * (3.0 - 2.0 * t); }
fn cgFill(z: f32, z0: f32, z1: f32) -> f32 {
  var f: f32 = clamp((drive.uCharge - 0.1) / 0.88, 0.0, 1.0);
  var p: f32 = clamp((z - z0) / (z1 - z0), 0.0, 1.0);
  return ss1(p - 0.02, p + 0.06, f * 1.06);
}
fn cgLooks() {
  if (gmask > 0.0) {
    var m: f32 = min(gmask, 1.0);
    let swap0 = diffuseColor.rgb * (1.0 - 0.7 * m);
    diffuseColor.r = swap0.x;
    diffuseColor.g = swap0.y;
    diffuseColor.b = swap0.z;
    var k: f32 = mix(0.12, 0.8, cgFill(vOP.z, 0.05, -0.86)) + 0.25 * fres + 0.4 * drive.uStreak + 2.2 * drive.uFire;
    glow = mix(drive.uA, drive.uB, 0.15 + 0.6 * drive.uFire) * k * m;
  }
}
fn cgCapK(c: vec3f, p_in: vec3f, rest: f32) -> vec3f {
  var p = p_in;
  var near: f32 = 1.0 - ss1(0.05, 0.14, distance(p, vec3f(0.0, 0.030, -0.900)));
  var shot: f32 = clamp(drive.uFire * 4.0, 0.0, 1.0);
  return min(max(c, vec3f(0.0)), vec3f(mix(rest, mix(1.3, 6.0, near), shot)));
}
fn cgCap(c: vec3f, p: vec3f) -> vec3f {
  return cgCapK(c, p, 1.2);
}
fn cgH3(p: vec3f) -> f32 {
  return fract(sin(dot(p, vec3f(127.1, 311.7, 74.7))) * 43758.5453123);
}
fn cgNoise(p_in: vec3f) -> f32 {
  var p = p_in;
  var i: vec3f = floor(p);
  var f: vec3f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(cgH3(i), cgH3(i + vec3f(1, 0, 0)), f.x), mix(cgH3(i + vec3f(0, 1, 0)), cgH3(i + vec3f(1, 1, 0)), f.x), f.y), mix(mix(cgH3(i + vec3f(0, 0, 1)), cgH3(i + vec3f(1, 0, 1)), f.x), mix(cgH3(i + vec3f(0, 1, 1)), cgH3(i + vec3f(1, 1, 1)), f.x), f.y), f.z);
}
