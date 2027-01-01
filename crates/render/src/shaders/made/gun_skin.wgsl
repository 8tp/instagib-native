// What the standard gun is made of: its parts, its patterns, its wear.
// Written by tools/export from gun-material.ts of the web game. Change it there.

struct GunSurf {
  albedo: vec3f,
  lit: vec3f,
  rough: f32,
  metal: f32,
  emit: vec3f,
  glow: f32,
  ao: f32,
}

var<private> gPx: f32 = 0.001;

fn ss1(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), f32(0.0), f32(1.0)); return t * t * (3.0 - 2.0 * t); }

fn md1(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }

fn md2(x: vec2f, y: vec2f) -> vec2f { return x - y * floor(x / y); }

fn gunSlot(part: i32) -> i32 {
  if (part <= 4) {
    return part;
  }
  if (part == 6) {
    return 6;
  }
  if (part == 7) {
    return 7;
  }
  if (part == 13) {
    return 8;
  }
  if (part == 14) {
    return 1;
  }
  return 5;
}

fn gunAO(p: vec3f, n: vec3f, part: i32) -> f32 {
  var ao: f32 = 0.8 + 0.2 * ss1(-0.9, 0.35, n.y);
  if (part >= 5 && part < 13) {
    return 1.0;
  }
  var r: f32 = length(p.xy - vec2f(0.0, 0.0300));
  if (p.z < -0.24 && p.z > -0.78 && r < 0.058) {
    {
      var d: f32 = max(abs(p.z - (-0.6550)) - 0.025, 0.0) / 0.014;
      ao *= 1.0 - 0.5 * exp((-d) * d);
    }
    {
      var d: f32 = max(abs(p.z - (-0.5600)) - 0.025, 0.0) / 0.014;
      ao *= 1.0 - 0.5 * exp((-d) * d);
    }
    {
      var d: f32 = max(abs(p.z - (-0.4650)) - 0.025, 0.0) / 0.014;
      ao *= 1.0 - 0.5 * exp((-d) * d);
    }
    {
      var d: f32 = max(abs(p.z - (-0.3700)) - 0.025, 0.0) / 0.014;
      ao *= 1.0 - 0.5 * exp((-d) * d);
    }
    {
      var d: f32 = max((-0.3) - p.z, 0.0) / 0.02;
      ao *= 1.0 - 0.45 * exp((-d) * d);
    }
    {
      var d: f32 = max(p.z + 0.766, 0.0) / 0.02;
      ao *= 1.0 - 0.45 * exp((-d) * d);
    }
  }
  if (part == 0) {
    if (abs(n.x) > 0.7) {
      ao *= 1.0 - 0.45 * ss1(0.05, 0.068, p.y);
    }
    ao *= 1.0 - 0.3 * ss1(0.112, 0.14, p.z);
    ao *= 1.0 - 0.35 * ss1(-0.212, -0.245, p.z);
  }
  if (part == 14 && p.y > 0.09) {
    ao *= mix(0.35, 1.0, ss1(0.097, 0.111, p.y));
  }
  if (part == 13 && p.z > -0.25 && p.z < 0.14) {
    ao *= mix(0.62, 1.0, ss1(0.062, 0.072, p.y)) * (1.0 - 0.3 * ss1(0.03, 0.026, abs(p.x)));
  }
  if (part == 3 && p.y < -0.03 && p.y > -0.12 && p.z > 0.0 && p.z < 0.2) {
    ao *= mix(0.55, 1.0, ss1(-0.04, -0.085, p.y));
  }
  return ao;
}

fn gunPatternWeight(part: i32) -> f32 {
  if (part == 13) {
    return select(0.0, 1.0, i32(finishes[wears].accent.w + 0.5) == 3 || i32(finishes[wears].accent.w + 0.5) == 5 || i32(finishes[wears].accent.w + 0.5) == 1);
  }
  if (i32(finishes[wears].accent.w + 0.5) == 1) {
    return select(select(0.0, 0.7, part == 1), 1.0, part == 0 || part == 4);
  } else if (i32(finishes[wears].accent.w + 0.5) == 3) {
    return select(0.0, 1.0, part == 0 || part == 1);
  } else if (i32(finishes[wears].accent.w + 0.5) == 5) {
    return select(select(select(0.0, 0.5, part == 2), 0.8, part == 1), 1.0, part == 0);
  } else if (i32(finishes[wears].accent.w + 0.5) == 6) {
    return select(select(0.0, 0.8, part == 1), 1.0, part == 0);
  } else if (i32(finishes[wears].accent.w + 0.5) == 8) {
    return select(0.0, 1.0, part == 0);
  } else if (i32(finishes[wears].accent.w + 0.5) == 9) {
    return select(select(0.0, 0.7, part == 1), 1.0, part == 0);
  } else {
    return select(select(0.0, 0.45, part == 1), 1.0, part == 0);
  }
}

fn gunUV(p: vec3f, n_in: vec3f, axisY_in: f32) -> vec2f {
  var n = n_in;
  var axisY = axisY_in;
  if (axisY > -9.0) {
    var d: vec2f = p.xy - vec2f(0.0, axisY);
    return vec2f(atan2(d.x, d.y) * max(length(d), 0.03), p.z);
  }
  var a: vec3f = abs(n);
  if (a.x >= a.y && a.x >= a.z) {
    return vec2f(p.z, p.y);
  }
  if (a.y >= a.z) {
    return vec2f(p.x, p.z);
  }
  return vec2f(p.x, p.y);
}

fn gunFade(cell: f32) -> f32 {
  return 1.0 - ss1(0.18, 0.45, gPx / cell);
}

fn gunTwill(uv: vec2f) -> vec2f {
  var q: vec2f = uv / 0.024;
  var c: vec2f = floor(q);
  var f: vec2f = fract(q);
  var weft: bool = md1(c.x + c.y, 4.0) < 2.0;
  return vec2f(select(f.x, f.y, weft), select(0.0, 1.0, weft));
}

fn gunCarbon(s: ptr<function, GunSurf>, uv_in: vec2f, base: vec3f, w_in: f32, vn_in: vec3f, vdir_in: vec3f) {
  var uv = uv_in;
  var w = w_in;
  var vn = vn_in;
  var vdir = vdir_in;
  var tw: vec2f = gunTwill(uv);
  var tow: f32 = sin(tw.x * 3.14159);
  var fade: f32 = gunFade(0.024 * 2.0);
  var sheen: f32 = mix(0.4, 1.0, tw.y) * (0.75 + 0.5 * pow(1.0 - abs(dot(vn, vdir)), 2.0));
  var k: f32 = mix(0.6, (0.12 + 1.6 * tow) * sheen, fade);
  (*s).albedo = mix((*s).albedo, base * k, w);
  (*s).rough = mix((*s).rough, mix(0.22, 0.12 + 0.22 * (1.0 - tow), fade), w);
  (*s).metal = mix((*s).metal, 0.3, w);
}

fn gHash2(p: vec2f) -> f32 {
  var p3: vec3f = fract(vec3f(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

fn gunHex(uv: vec2f) -> vec4f {
  var q: vec2f = uv / 0.085;
  var r: vec2f = vec2f(1.0, 1.7320508);
  var h: vec2f = r * 0.5;
  var a: vec2f = md2(q, r) - h;
  var b: vec2f = md2(q - h, r) - h;
  var gv: vec2f = select(b, a, dot(a, a) < dot(b, b));
  var id: vec2f = q - gv;
  var edge: f32 = 0.5 - max(abs(gv.x) * 0.5 + abs(gv.y) * 0.8660254, abs(gv.x));
  return vec4f(gv, edge * 0.085, gHash2(floor(id * 2.0 + 0.5)));
}

fn gunLine(d: f32, hw: f32) -> f32 {
  var aa: f32 = gPx * 0.75;
  return 1.0 - ss1(hw - aa, hw + aa, d);
}

fn gHash3(p_in: vec3f) -> f32 {
  var p = p_in;
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn gNoise(x_in: vec3f) -> f32 {
  var x = x_in;
  var i: vec3f = floor(x);
  var f: vec3f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(gHash3(i), gHash3(i + vec3f(1, 0, 0)), f.x), mix(gHash3(i + vec3f(0, 1, 0)), gHash3(i + vec3f(1, 1, 0)), f.x), f.y), mix(mix(gHash3(i + vec3f(0, 0, 1)), gHash3(i + vec3f(1, 0, 1)), f.x), mix(gHash3(i + vec3f(0, 1, 1)), gHash3(i + vec3f(1, 1, 1)), f.x), f.y), f.z);
}

fn gunVein(p: vec3f) -> f32 {
  var q: vec3f = p * 13.0 + vec3f(0.0, 0.0, guns[which].info.x * 0.5);
  return abs(gNoise(q) + 0.5 * gNoise(q * 2.1 + 3.7) - 0.75);
}

fn gunSeam(p: vec3f, n: vec3f, part: i32) -> f32 {
  if (part != 0 || p.z < -0.25 || p.z > 0.15) {
    return 0.0;
  }
  var m: f32 = max(gunLine(abs(p.z - 0.048), 0.0009), gunLine(abs(p.z + 0.155), 0.0009));
  if (abs(n.x) > 0.7) {
    m = max(m, gunLine(abs(p.y - 0.004), 0.0008));
  }
  return m * gunFade(0.004);
}

fn gunGripZone(p: vec3f, part: i32) -> bool {
  return part == 3 && ((p.y < -0.075 && p.z > 0.02 && p.z < 0.2) || p.z > 0.425);
}

fn gunStipple(uv: vec2f) -> f32 {
  var q: vec2f = uv / 0.0036;
  var f: vec2f = fract(q + vec2f(0.5 * md1(floor(q.y), 2.0), 0.0)) - 0.5;
  return (1.0 - ss1(0.22, 0.34, length(f))) * gunFade(0.0036);
}

fn gunSurface(p_in: vec3f, n_in: vec3f, g: vec3f, vn_in: vec3f, vdir_in: vec3f) -> GunSurf {
  var p = p_in;
  var n = n_in;
  var vn = vn_in;
  var vdir = vdir_in;
  var s: GunSurf;
  var part: i32 = i32(g.x + 0.5);
  var slot: i32 = gunSlot(part);
  s.albedo = finishes[wears].colors[slot].rgb;
  s.rough = finishes[wears].surfaces[slot].xy.x;
  s.metal = finishes[wears].surfaces[slot].xy.y;
  s.emit = vec3f(0.0);
  s.glow = select(0.0, 1.0, part == 5);
  s.ao = gunAO(p, n, part);
  var w: f32 = gunPatternWeight(part);
  var uv: vec2f = gunUV(p, n, g.z);
  if (part >= 13) {
    if (part == 14) {
      var deep: f32 = select(1.0, ss1(0.114, 0.096, p.y), p.y > 0.09);
      s.emit = guns[which].heat.rgb * mix(0.35, 1.0, deep);
    }
  } else if (part >= 9) {
    var ci: i32 = part - 9;
    var crown: f32 = ss1(0.0600, 0.0660, length(p.xy - vec2f(0.0, 0.0300)));
    var cz: f32 = select(select(select(-0.3700, -0.4650, ci == 2), -0.5600, ci == 1), -0.6550, ci == 0);
    var dz: f32 = (p.z - cz) / 0.0045;
    var wind: f32 = mix(0.86, 0.72 + 0.28 * abs(cos(p.z * 785.4)), gunFade(0.004));
    var core: f32 = exp((-dz) * dz) * crown;
    var c: vec3f = guns[which].coils[ci].rgb;
    s.emit = c * (0.5 + 0.38 * crown) * wind + vec3f(dot(c, vec3f(0.3333))) * 0.28 * core;
    s.rough = 0.22;
    s.metal = 0.85;
  } else if (part == 8) {
    s.emit = guns[which].cap.rgb * (0.8 + 0.2 * sin(p.z * 90.0 - guns[which].info.x * 6.0));
  } else if (part == 6) {
    var flow: f32 = 0.72 + 0.28 * sin(p.z * 70.0 + guns[which].info.x * 16.0) * sin(p.z * 23.0 + guns[which].info.x * 5.0 + 1.3);
    var tip: f32 = ss1(-0.270, -0.320, p.z);
    s.emit = guns[which].core.rgb * flow * mix(0.4, 1.0, tip);
  } else if (part == 7) {
    var u_: f32 = clamp((0.006 - p.z) / 0.142, 0.0, 1.0);
    var cell: f32 = fract(u_ * 6.0);
    var gap: f32 = ss1(0.0, 0.1, cell) * ss1(1.0, 0.9, cell);
    var vy: f32 = abs(p.y - 0.036) / 0.015;
    var lit: f32 = ss1(guns[which].window.w + 0.02, guns[which].window.w - 0.02, u_);
    s.emit = guns[which].window.rgb * (0.08 + 0.92 * lit) * gap * (1.0 - 0.45 * vy * vy);
  }
  if (i32(finishes[wears].accent.w + 0.5) == 1) {
    if (w > 0.0) {
      gunCarbon(&s, uv, finishes[wears].pattern_a.rgb, w, vn, vdir);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 2) {
    if (w > 0.0) {
      var hx: vec4f = gunHex(uv);
      var fade: f32 = gunFade(0.085 * 0.3);
      var seam: f32 = gunLine(hx.z, max(0.0045, gPx * 1.4)) * fade;
      var neon: f32 = gunLine(hx.z, max(0.0022, gPx * 0.8)) * fade;
      var alt: f32 = step(0.5, hx.w);
      s.albedo *= mix(1.0, 0.6 + 0.9 * hx.w, w * fade);
      s.albedo = mix(s.albedo, vec3f(0.0), seam * w);
      s.rough = mix(s.rough, mix(0.1, 0.34, alt), w * fade);
      s.emit += finishes[wears].accent.rgb * neon * w * 1.6 + finishes[wears].accent.rgb * 0.18 * seam * w;
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 3) {
    if (w > 0.0) {
      var a: vec3f = abs(n);
      var v: f32 = select((uv.x + uv.y) / 0.075, (uv.x - abs(uv.y - 0.024)) / 0.075, a.x > a.y && a.x > a.z && g.z < -9.0);
      var d: f32 = abs(fract(v) - 0.5) * 2.0;
      var aa: f32 = max(gPx * 30.0, 1e-4);
      var stripe: f32 = mix(0.5, ss1(0.5 - aa, 0.5 + aa, d), gunFade(0.03));
      var wear: f32 = step(0.74, gNoise(p * 180.0)) * 0.6 * gunFade(0.008);
      var paint: vec3f = mix(finishes[wears].pattern_b.rgb, finishes[wears].pattern_a.rgb, stripe);
      s.albedo = mix(s.albedo, mix(paint, finishes[wears].colors[2].rgb * 0.5, wear * 0.4), w);
      s.rough = mix(s.rough, mix(0.5, 0.32, wear), w);
      s.metal = mix(s.metal, mix(0.08, 0.8, wear), w);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 4) {
    if (w > 0.0) {
      var v: f32 = gunVein(p);
      var aa: f32 = max(gPx * 16.0, 1e-4);
      var vein: f32 = 1.0 - ss1(0.0, 0.05 + aa, v);
      var pulse: f32 = 0.75 + 0.25 * sin(guns[which].info.x * 3.1 + p.z * 26.0);
      s.albedo = mix(s.albedo, finishes[wears].accent.rgb * 0.15, vein * w);
      s.emit += mix(finishes[wears].accent.rgb, finishes[wears].accent_hot.rgb, vein * vein * 0.6) * vein * pulse * 1.15 * w;
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 5) {
    if (w > 0.0) {
      var fres: f32 = 1.0 - abs(dot(vn, vdir));
      var hue: f32 = fres * 1.3 + p.z * 1.7 + (p.x + p.y) * 2.4 + guns[which].info.x * 0.04;
      var film: vec3f = 0.55 + 0.45 * cos(6.2831853 * (hue + vec3f(0.0, 0.33, 0.67)));
      s.albedo = mix(s.albedo, film * mix(0.55, 0.95, fres), w);
      s.metal = mix(s.metal, 1.0, w);
      s.rough = mix(s.rough, 0.17, w);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 6) {
    if (w > 0.0) {
      var cellM: f32 = 0.034;
      var fade: f32 = gunFade(cellM);
      var tq: f32 = floor(guns[which].info.x * 7.0);
      var q: vec2f = floor(uv / cellM);
      var band: f32 = floor(q.y / 2.0);
      var glitch: f32 = step(0.8, gHash2(vec2f(band, tq))) * (1.0 - frame.forward.w);
      q.x += glitch * floor(gHash2(vec2f(band, tq + 7.0)) * 5.0 - 2.0);
      var tone: f32 = gNoise(vec3f(q * 0.3, 0.0)) + (gHash2(q) - 0.5) * 0.25;
      var c: vec3f = select(select(finishes[wears].pattern_b.rgb, finishes[wears].pattern_a.rgb, tone < 0.63), vec3f(0.004, 0.006, 0.005), tone < 0.45);
      var mean: vec3f = (finishes[wears].pattern_a.rgb + finishes[wears].pattern_b.rgb) * 0.33;
      s.albedo = mix(s.albedo, mix(mean, c, fade), w);
      s.rough = mix(s.rough, 0.45, w);
      var fx: f32 = fract(uv.x / cellM);
      var split: vec3f = mix(vec3f(1.0, 0.0, 0.8), vec3f(0.0, 0.9, 1.0), step(0.5, fx));
      s.emit += split * glitch * 0.8 * fade * w;
      var lit: f32 = step(0.985, gHash2(q + tq * 0.37)) * fade * (1.0 - frame.forward.w);
      s.emit += finishes[wears].accent.rgb * lit * 1.1 * w;
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 7) {
    if (part == 0) {
      s.albedo *= 0.94 + 0.08 * gNoise(p * 40.0);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 8) {
    if (w > 0.0) {
      var pin: f32 = max(gunLine(abs(p.z - 0.048), 0.0016), gunLine(abs(p.z + 0.155), 0.0016));
      var a: vec3f = abs(n);
      if (a.x > a.y && a.x > a.z) {
        pin = max(pin, gunLine(abs(p.y - 0.004), 0.0018));
      }
      s.albedo = mix(s.albedo, finishes[wears].pattern_a.rgb, pin * w);
      s.metal = mix(s.metal, 1.0, pin * w);
      s.rough = mix(s.rough, 0.2, pin * w);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 9) {
    if (w > 0.0) {
      var neb: f32 = gNoise(p * 9.0 + vec3f(0.0, 0.0, guns[which].info.x * 0.05));
      neb = ss1(0.45, 0.95, neb + 0.35 * gNoise(p * 23.0));
      s.albedo = mix(s.albedo, s.albedo + finishes[wears].accent.rgb * 0.05 * neb, w);
      s.emit += finishes[wears].accent.rgb * neb * 0.16 * w;
      var sq: vec2f = floor(uv / 0.006);
      var star: f32 = step(0.93, gHash2(sq));
      var sf: vec2f = fract(uv / 0.006) - 0.5;
      var spot_: f32 = exp((-dot(sf, sf)) * 60.0) * star;
      var tw: f32 = 0.55 + 0.45 * sin(guns[which].info.x * (2.0 + 4.0 * gHash2(sq + 3.1)) + gHash2(sq) * 40.0);
      s.emit += mix(finishes[wears].accent_hot.rgb, vec3f(1.0), 0.5) * spot_ * tw * 1.3 * gunFade(0.006) * w;
      s.rough = mix(s.rough, 0.18, w);
    }
  }
  if (i32(finishes[wears].accent.w + 0.5) == 0) {
    if (part == 0 || part == 1) {
      var grain_: f32 = gNoise(vec3f(uv.x * 900.0, uv.y * 8.0, 0.0));
      s.rough += (grain_ - 0.5) * 0.1 * gunFade(0.004);
      s.albedo *= 0.93 + 0.14 * gNoise(p * 16.0);
    }
  }
  if (i32(finishes[wears].accent.w + 0.5) != 1) {
    if (part == 4) {
      gunCarbon(&s, uv, s.albedo * 1.4, 1.0, vn, vdir);
    }
  }
  if (part <= 4) {
    s.rough *= 0.9 + 0.28 * gNoise(p * 21.0 + 3.1);
    if (part == 0 && (i32(finishes[wears].accent.w + 0.5) == 0 || i32(finishes[wears].accent.w + 0.5) == 7 || i32(finishes[wears].accent.w + 0.5) == 9)) {
      var zone: f32 = select(select(0.0, 1.0, p.z > -0.155), 2.0, p.z > 0.048) + select(0.0, 3.0, abs(n.x) > 0.7 && p.y < 0.004);
      var ph: f32 = gHash2(vec2f(zone, 7.0));
      s.albedo *= (0.88 + 0.26 * ph) * (0.86 + 0.28 * ss1(-0.035, 0.085, p.y));
      s.rough += (gHash2(vec2f(zone, 13.0)) - 0.5) * 0.14;
    }
    var seam: f32 = select(gunSeam(p, n, part), 0.0, i32(finishes[wears].accent.w + 0.5) == 8);
    s.albedo *= 1.0 - 0.6 * seam;
    s.rough = mix(s.rough, 0.8, seam);
  }
  if (gunGripZone(p, part)) {
    var st: f32 = gunStipple(uv);
    s.albedo *= 1.0 + 0.5 * st;
    s.rough = mix(0.92, 0.62, st);
  }
  if (part == 13) {
    s.albedo *= 0.9 + 0.16 * gNoise(p * 19.0 + 5.0);
    s.rough *= 0.85 + 0.35 * gNoise(p * 31.0);
    var chips: f32 = ss1(0.70, 0.76, gNoise(p * 115.0 + 2.1) * (0.8 + 0.35 * gNoise(p * 27.0))) * gunFade(0.006);
    var worn: f32 = max(chips * 0.8, g.y * ss1(0.25, 0.6, mix(0.5, gNoise(p * 95.0 + 7.3), gunFade(0.006))));
    s.albedo = mix(s.albedo, finishes[wears].edge.rgb, 0.85 * worn);
    s.metal = mix(s.metal, 0.95, worn);
    s.rough = mix(s.rough, 0.36, worn);
  }
  if ((part <= 4 && part != 3) || part == 14) {
    var e: f32 = g.y;
    var chip: f32 = mix(0.55, gNoise(p * 260.0 + 7.3), gunFade(0.004));
    e *= 0.78 + 0.22 * chip;
    s.albedo = mix(s.albedo, finishes[wears].edge.rgb, 0.46 * e);
    s.metal = mix(s.metal, 1.0, 0.7 * e);
    s.rough = mix(s.rough, 0.34, 0.6 * e);
  }
  s.lit = s.albedo;
  if (guns[which].info.y > 0.5 && (part == 1 || part == 2) && length(p.xy - vec2f(0.0, 0.0300)) > 0.0515) {
    var at: f32 = (p.z - (-0.6550)) / 0.0950;
    var ci: f32 = floor(at + 0.5);
    var dz: f32 = abs(at - ci) * 0.0950;
    if (ci > 4.0 - 0.5 - guns[which].info.y && ci < 4.0 - 0.5 && dz < 0.0285) {
      var ran: f32 = ss1(0.012, 0.027, dz + 0.007 * (gNoise(p * 130.0) - 0.5));
      var stain: vec3f = mix(finishes[wears].stains[0].rgb, finishes[wears].stains[1].rgb, ran);
      var W: vec3f = vec3f(0.26, 0.53, 0.21);
      s.albedo = mix(s.albedo, min(stain * finishes[wears].edge.w * dot(s.albedo, W) / dot(stain, W), vec3f(1.0)), 0.85);
    }
  }
  s.rough = clamp(s.rough, 0.06, 1.0);
  return s;
}

fn gunHeight(p_in: vec3f, n_in: vec3f, g: vec3f) -> f32 {
  var p = p_in;
  var n = n_in;
  var part: i32 = i32(g.x + 0.5);
  var w: f32 = gunPatternWeight(part);
  var uv: vec2f = gunUV(p, n, g.z);
  var h: f32 = 0.0;
  if (gunGripZone(p, part)) {
    h -= 0.00035 * gunStipple(uv);
  }
  if (i32(finishes[wears].accent.w + 0.5) == 0 || i32(finishes[wears].accent.w + 0.5) == 7 || i32(finishes[wears].accent.w + 0.5) == 8) {
    if (part == 0) {
      h -= 0.0007 * gunSeam(p, n, part);
      if (i32(finishes[wears].accent.w + 0.5) == 7) {
        var pz: f32 = abs(fract(uv.x / 0.09) - 0.5) * 0.09;
        h -= 0.0008 * (1.0 - ss1(0.0008, 0.002, 0.045 - pz));
      }
    }
  }
  if (i32(finishes[wears].accent.w + 0.5) == 1) {
    if (w > 0.0) {
      h += w * 0.0008 * sin(gunTwill(uv).x * 3.14159) * gunFade(0.024 * 2.0);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 2) {
    if (w > 0.0) {
      h -= w * 0.0012 * (1.0 - ss1(0.003, 0.006, gunHex(uv).z)) * gunFade(0.085 * 0.12);
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 4) {
    if (w > 0.0) {
      h -= w * 0.0005 * (1.0 - ss1(0.0, 0.07, gunVein(p)));
    }
  } else if (i32(finishes[wears].accent.w + 0.5) == 6) {
    if (w > 0.0) {
      var cell: vec2f = floor(uv / 0.034);
      h -= w * 0.0005 * step(0.55, gNoise(vec3f(cell * 0.3, 0.0))) * gunFade(0.034);
    }
  }
  if (part == 4) {
    if (i32(finishes[wears].accent.w + 0.5) != 1) {
      h += 0.0005 * sin(gunTwill(uv).x * 3.14159) * gunFade(0.024 * 2.0);
    }
  }
  return h;
}

fn gunBounce(p: vec3f, n_in: vec3f) -> vec3f {
  var n = n_in;
  var d: vec2f = p.xy - vec2f(0.0, 0.0300);
  var r: f32 = length(d);
  var e: vec3f = vec3f(0.0);
  var nearBarrel: f32 = 1.0 - ss1(0.08, 0.12, r);
  if (nearBarrel > 0.0) {
    {
      var dz: f32 = (p.z - (-0.6550)) / 0.045;
      e += guns[which].coils[0].rgb * exp((-dz) * dz);
    }
    {
      var dz: f32 = (p.z - (-0.5600)) / 0.045;
      e += guns[which].coils[1].rgb * exp((-dz) * dz);
    }
    {
      var dz: f32 = (p.z - (-0.4650)) / 0.045;
      e += guns[which].coils[2].rgb * exp((-dz) * dz);
    }
    {
      var dz: f32 = (p.z - (-0.3700)) / 0.045;
      e += guns[which].coils[3].rgb * exp((-dz) * dz);
    }
    e *= 0.07 * nearBarrel;
    var inCore: f32 = step(-0.862, p.z) * step(p.z, -0.270);
    var rc: f32 = max(length(p.xy - vec2f(0.0, 0.0420)) - 0.016, 0.0) / 0.022;
    e += guns[which].core.rgb * 0.3 * exp((-rc) * rc) * inCore;
  }
  var dm: vec3f = p - vec3f(0.0, 0.0300, -0.9000);
  var fm: f32 = dot(dm, dm) / (0.38 * 0.38);
  var L: vec3f = normalize((-dm) + vec3f(0.0, 0.0, -0.05));
  e += guns[which].flash.rgb * exp(-fm) * (0.35 + 0.65 * max(dot(n, L), 0.0));
  return e;
}

fn gunPerturb(surfPos_in: vec3f, surfNorm_in: vec3f, dHdxy: vec2f, faceDir: f32) -> vec3f {
  var surfPos = surfPos_in;
  var surfNorm = surfNorm_in;
  var sx: vec3f = normalize(dpdx(surfPos));
  var sy: vec3f = normalize(dpdy(surfPos));
  var r1: vec3f = cross(sy, surfNorm);
  var r2: vec3f = cross(surfNorm, sx);
  var det: f32 = dot(sx, r1) * faceDir;
  var grad: vec3f = sign(det) * (dHdxy.x * r1 + dHdxy.y * r2);
  return normalize(abs(det) * surfNorm - grad);
}
