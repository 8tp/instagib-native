// What a robot is made of while it burns, freezes, dissolves or is cut into slices.
// Written by tools/export from character/body.ts of the web game. Change it there.

fn ss1(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), f32(0.0), f32(1.0)); return t * t * (3.0 - 2.0 * t); }

fn md1(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }

fn md3(x: vec3f, y: vec3f) -> vec3f { return x - y * floor(x / y); }

fn igHash(p_in: vec3f) -> f32 {
  var p = p_in;
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn igNoise(x_in: vec3f) -> f32 {
  var x = x_in;
  var i: vec3f = floor(x);
  var f: vec3f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(igHash(i), igHash(i + vec3f(1, 0, 0)), f.x), mix(igHash(i + vec3f(0, 1, 0)), igHash(i + vec3f(1, 1, 0)), f.x), f.y), mix(mix(igHash(i + vec3f(0, 0, 1)), igHash(i + vec3f(1, 0, 1)), f.x), mix(igHash(i + vec3f(0, 1, 1)), igHash(i + vec3f(1, 1, 1)), f.x), f.y), f.z);
}

fn igHue3(h: f32) -> vec3f {
  return clamp(abs(md3(h * 6.0 + vec3f(0.0, 4.0, 2.0), vec3f(6.0)) - 3.0) - 1.0, vec3f(0.0), vec3f(1.0));
}

fn bodyLooks() {
  var igCut: f32 = 0.0;
  if (dying[who].cut.x > 0.0) {
    var igN: f32 = igNoise(rest * 9.0) * 0.65 + igNoise(rest * 23.0) * 0.35;
    var igH: f32 = clamp(rest.y / 1.85, 0.0, 1.0);
    var igHb: f32 = select(igH, 1.0 - igH, 0.0 >= 0.0);
    var igKey: f32 = mix(igN, igHb * 0.8 + igN * 0.2, abs(0.0));
    if (dying[who].way.w > 0.0) {
      igKey = mix(igKey, clamp(0.5 + dot(rest - vec3f(0.0, 1.0, 0.0), dying[who].way.xyz) / 0.7, 0.0, 1.0) * 0.85 + igN * 0.15, dying[who].way.w);
    }
    if (igKey < dying[who].cut.x) {
      discard;
    }
    igCut = 1.0 - ss1(0.0, 0.07, igKey - dying[who].cut.x);
  }
  var igBandGlow: f32 = 0.0;
  if (dying[who].cut.zw.x > 0.0) {
    var igB: i32 = clamp(i32(floor(rest.y / dying[who].cut.zw.x)), 0, 7);
    var igTt: f32 = dying[who].since.x - dying[who].bands[igB].x;
    if (igTt > 0.1) {
      discard;
    }
    if (igTt > 0.0 && dying[who].since.y < 0.5 && fract(igTt * 30.0) < 0.5) {
      discard;
    }
    var igBy: f32 = fract(rest.y / dying[who].cut.zw.x);
    igBandGlow = 1.0 - ss1(0.0, 0.035, min(igBy, 1.0 - igBy));
    if (igTt > 0.0) {
      igBandGlow += 0.4;
    }
  }
  var igAsh: f32 = dying[who].edge.w;
  var igFront: f32 = 0.0;
  if (dying[who].cut.y > -1.0) {
    var igL: f32 = rest.y + (igNoise(rest * 11.0) - 0.5) * 0.14;
    igAsh = max(igAsh, 1.0 - ss1(dying[who].cut.y - 0.05, dying[who].cut.y + 0.02, igL));
    igFront = 1.0 - ss1(0.0, 0.07, abs(igL - dying[who].cut.y));
  }
  var igD: vec3f = mix(vec3f(1.0), corner, creases);
  var igM: f32 = min(min(igD.x, igD.y), igD.z);
  var igW: f32 = max(fwidth(igM), 1e-4);
  var igEdgeRaw: f32 = 1.0 - ss1(igW * 0.6, igW * 1.8, igM);
  var igGlows: bool = people[who].dye.x > 5.5 && !(people[who].dye.x > 7.5 && people[who].dye.x < 8.5);
  var igFar: f32 = 0.0;
  if (vec3f(0.0).x > 0.0 && dying[who].since.x <= 0.0) {
    igFar = vec3f(0.0).x * ss1(6.0, 10.0, length(to_eye));
    igEdgeRaw *= 1.0 - igFar;
  }
  var igEdge: f32 = igEdgeRaw * (1.0 - ss1(6.0, 14.0, length(to_eye)));
  var igTint: vec3f = people[who].color.rgb * 1.12;
  var igDM: f32 = people[who].dye.x;
  var igDT: f32 = frame.eye.w * people[who].dye.y * (1.0 - 0.85 * frame.forward.w);
  var igDY: f32 = clamp(rest.y / 1.85, 0.0, 1.0);
  var igDyeRough: f32 = people[who].finish.xy.x;
  var igDyeMetal: f32 = people[who].finish.xy.y;
  var igDyeBody: f32 = 0.0;
  var igDN: f32 = 0.0;
  if (igDM > 0.5) {
    if (igDM < 1.5) {
      igTint = mix(people[who].dye_a.rgb, people[who].dye_b.rgb, ss1(0.12, 0.92, igDY)) * 1.08;
    } else if (igDM < 2.5) {
      igTint = mix(people[who].dye_a.rgb, people[who].dye_b.rgb, step(0.5, fract((rest.y + rest.x * 0.8 + rest.z * 0.3) * people[who].dye.z))) * 1.08;
    } else if (igDM < 3.5) {
      igTint = people[who].dye_a.rgb;
      igDyeRough = 0.07;
      igDyeMetal = 1.0;
    } else if (igDM < 4.5) {
      igTint = people[who].dye_a.rgb;
      igDyeRough = 0.2;
      igDyeMetal = 0.3;
    } else if (igDM < 5.5) {
      igTint = igHue3(fract(igDY * 0.9 - igDT * 0.3 + rest.x * 0.25)) * 1.05 + 0.05;
    } else if (igDM < 6.5) {
      var igMn: f32 = igNoise(rest * 7.0 + vec3f(0.0, (-igDT) * 0.35, igDT * 0.1)) * 0.7 + igNoise(rest * 15.0 - vec3f(igDT * 0.2, 0.0, 0.0)) * 0.3;
      igDN = 1.0 - ss1(0.0, 0.08, abs(igMn - 0.5));
      igTint = mix(vec3f(0.075, 0.05, 0.04), people[who].dye_a.rgb * 0.7, igDN);
      igDyeRough = 0.8;
      igDyeMetal = 0.0;
      igDyeBody = 0.7;
    } else if (igDM < 7.5) {
      igTint = people[who].dye_a.rgb * 0.14;
      igDyeRough = 0.18;
      igDyeMetal = 0.0;
    } else if (igDM < 8.5) {
      var igAn: f32 = igNoise(rest * 2.2 + vec3f(igDT * 0.15, 0.0, igDT * 0.1));
      igDN = 0.5 + 0.5 * sin(rest.y * 5.0 + igAn * 5.0 - igDT * 0.9 + rest.x * 2.0);
      igTint = mix(mix(people[who].dye_b.rgb, people[who].dye_a.rgb, igDN), people[who].dye_c.rgb, ss1(0.58, 0.95, igAn));
    } else if (igDM < 9.5) {
      var igG: vec3f = abs(fract(rest * 13.0) - 0.5);
      var igLine: f32 = 1.0 - ss1(0.035, 0.07, min(min(igG.x, igG.y), igG.z));
      var igPulse: f32 = fract(rest.y * 1.3 - igDT * 0.55 + igHash(floor(rest * 13.0)));
      igDN = igLine * (0.3 + 0.7 * ss1(0.8, 1.0, igPulse));
      igTint = mix(people[who].dye_a.rgb, people[who].dye_b.rgb * 0.8, igLine * 0.5);
      igDyeRough = 0.3;
      igDyeMetal = 0.5;
    } else if (igDM < 10.5) {
      igTint = people[who].dye_a.rgb * 0.1;
      igDyeBody = 1.0 - igFar;
      igDyeRough = 0.5;
      igDyeMetal = 0.0;
    } else if (igDM < 11.5) {
      igTint = vec3f(0.012);
      igDyeBody = 1.0;
      igDyeRough = 0.95;
      igDyeMetal = 0.0;
    } else if (igDM < 12.5) {
      var igN1: f32 = igNoise(rest * 3.0 + vec3f(igDT * 0.05, igDT * 0.03, 0.0));
      var igN2: f32 = igNoise(rest * 5.0 - vec3f(0.0, igDT * 0.04, igDT * 0.05));
      igTint = people[who].dye_a.rgb + people[who].dye_b.rgb * ss1(0.45, 0.85, igN1) * 0.8 + people[who].dye_c.rgb * ss1(0.5, 0.9, igN2) * 0.7;
      igDyeBody = 0.6;
      igDyeRough = 0.45;
      igDyeMetal = 0.1;
    } else if (igDM > 14.5) {
      var igP: vec3f = rest * people[who].dye.z + vec3f(people[who].dye.w * 13.0, people[who].dye.w * 7.0, people[who].dye.w * 29.0);
      var igK: f32 = igNoise(igP) * 0.72 + igNoise(igP * 2.3 + 4.0) * 0.28;
      igK += 0.5 * (1.0 - ss1(0.02, 0.13, length(rest - vec3f(0.05 * (people[who].dye.w - 0.5), 1.8, 0.02))));
      var igKw: f32 = max(0.004, fwidth(igK) * 0.8);
      igDN = ss1(0.545 - igKw, 0.545 + igKw, igK);
      var igSc: vec2f = vec2f(atan2(rest.x, rest.z) * 7.0, rest.y * 44.0);
      igSc.x += 0.5 * md1(floor(igSc.y), 2.0);
      var igSd: f32 = length(vec2f(fract(igSc.x) - 0.5, (1.0 - fract(igSc.y)) * 0.8));
      var igScale: f32 = ss1(0.4, 0.5, igSd) * (1.0 - ss1(0.03, 0.09, fwidth(igSc.y)));
      var igRed: vec3f = people[who].dye_b.rgb * (1.0 - 0.2 * igScale) * (0.92 + 0.16 * igNoise(rest * 6.0));
      igTint = mix(people[who].dye_a.rgb, mix(people[who].dye_c.rgb, igRed, ss1(0.545, 0.565, igK)), igDN) * 1.05;
      igDyeRough = 0.14;
      igDyeMetal = 0.0;
    } else if (igDM > 13.5) {
      var igP: vec3f = rest * people[who].dye.z + (igNoise(rest * 9.0) - 0.5) * 0.45;
      var igC: vec3f = floor(igP - 0.5);
      var igF: vec2f = vec2f(9.0);
      for (var i: i32 = 0; i < 8; i++) {
        var igO: vec3f = igC + vec3f(f32(i & 1), f32((i >> u32(1)) & 1), f32((i >> u32(2)) & 1));
        var igJ: vec3f = igO + 0.5 + 0.34 * (2.0 * vec3f(igHash(igO), igHash(igO + 17.0), igHash(igO + 31.0)) - 1.0) - igP;
        var igQ: f32 = dot(igJ, igJ);
        if (igQ < igF.x) {
          igF = vec2f(igQ, igF.x);
        } else if (igQ < igF.y) {
          igF.y = igQ;
        }
      }
      var igLn: f32 = sqrt(igF.y) - sqrt(igF.x);
      var igLw: f32 = 0.013 + 0.03 * igNoise(rest * 13.0);
      igDN = 1.0 - ss1(igLw, igLw + max(0.012, fwidth(igLn) * 1.2), igLn);
      var igWash: f32 = ss1(0.52, 0.8, igNoise(rest * 4.3 + 5.0)) * 0.4;
      igTint = mix(mix(people[who].dye_a.rgb, people[who].dye_c.rgb, igWash), people[who].dye_b.rgb, igDN) * 1.06;
      igDyeRough = mix(0.16, 0.3, igDN);
      igDyeMetal = igDN * 0.75;
    } else {
      igTint = vec3f(0.015);
      igDyeBody = 1.0;
      igDyeRough = 0.9;
      igDyeMetal = 0.0;
    }
  }
  let swap0 = diffuseColor.rgb * mix(vec3f(1.0), igTint, made.x);
  diffuseColor.r = swap0.x;
  diffuseColor.g = swap0.y;
  diffuseColor.b = swap0.z;
  if (igDyeBody > 0.0) {
    let swap1 = mix(diffuseColor.rgb, igTint, igDyeBody * (1.0 - made.x) * (1.0 - step(0.01, made.w)));
    diffuseColor.r = swap1.x;
    diffuseColor.g = swap1.y;
    diffuseColor.b = swap1.z;
  }
  var igDyeW: f32 = max(made.x, igDyeBody * (1.0 - step(0.01, made.w)));
  var igRough0: f32 = select(made.y, mix(made.y, igDyeRough, igDyeW), igDyeRough >= 0.0);
  var igMetal0: f32 = select(made.z, mix(made.z, igDyeMetal, igDyeW), igDyeMetal >= 0.0);
  let swap2 = mix(diffuseColor.rgb, min(diffuseColor.rgb * 1.7 + 0.1, vec3f(1.0)), igEdge * 0.65);
  diffuseColor.r = swap2.x;
  diffuseColor.g = swap2.y;
  diffuseColor.b = swap2.z;
  let swap3 = diffuseColor.rgb * (1.0 - 0.72 * people[who].fate.w);
  diffuseColor.r = swap3.x;
  diffuseColor.g = swap3.y;
  diffuseColor.b = swap3.z;
  let swap4 = mix(diffuseColor.rgb, vec3f(0.035, 0.032, 0.03), igAsh);
  diffuseColor.r = swap4.x;
  diffuseColor.g = swap4.y;
  diffuseColor.b = swap4.z;
  let swap5 = mix(diffuseColor.rgb, dying[who].crystal.rgb * 0.18, dying[who].crystal.w);
  diffuseColor.r = swap5.x;
  diffuseColor.g = swap5.y;
  diffuseColor.b = swap5.z;
  if (dying[who].cut.zw.x > 0.0) {
    let swap6 = diffuseColor.rgb * 0.12;
    diffuseColor.r = swap6.x;
    diffuseColor.g = swap6.y;
    diffuseColor.b = swap6.z;
  }
  var roughnessFactor: f32 = clamp(mix(igRough0 - igEdge * 0.15 + people[who].fate.w * 0.3 + igAsh * 0.6, 0.06, dying[who].crystal.w), 0.05, 1.0);
  var metalnessFactor: f32 = igMetal0 * (1.0 - 0.5 * people[who].fate.w) * (1.0 - igAsh) * (1.0 - dying[who].crystal.w);
  var igVy: f32 = clamp(abs(rest.y - 1.656) / 0.023, 0.0, 1.0);
  if (made.w > 1.5) {
    igVy = clamp(made.w - 2.0, 0.0, 1.0);
  }
  var igCore: f32 = 1.0 - ss1(0.08, 0.6, igVy);
  var igVisor: vec3f = mix(people[who].slits.rgb * (1.0 - 0.45 * igVy * igVy), people[who].core.rgb, igCore);
  var igIsVisor: f32 = step(0.95, made.w);
  var igAlive: f32 = (1.0 - igAsh) * (1.0 - 0.7 * dying[who].crystal.w) * (1.0 - 0.85 * people[who].fate.w);
  glow += (igIsVisor * igVisor + (1.0 - igIsVisor) * people[who].slits.rgb * made.w * 0.8) * igAlive;
  glow += min(igTint * 0.893, vec3f(1.0)) * (made.x * people[who].core.w) * igAlive;
  var igFres: f32 = 1.0 - clamp(dot(seen_normal, normalize(to_eye)), 0.0, 1.0);
  var igRim: f32 = igFres * igFres * (0.4 + 0.6 * igFres);
  glow += people[who].rim.rgb * (igRim * people[who].rim.w * (0.55 + 0.45 * igDyeW) * (1.0 - people[who].fate.w) * igAlive);
  if (igDM > 2.5) {
    var igDE: vec3f = vec3f(0.0);
    var igFr2: f32 = igFres * igFres;
    if (igDM < 3.5) {
      igDE = people[who].dye_a.rgb * (ss1(0.05, 0.55, seen_normal.y) * 0.32 + ss1(-0.2, -0.7, seen_normal.y) * 0.05 + pow(igFres, 3.0) * 0.5) * made.x;
    } else if (igDM < 4.5) {
      igDE = igHue3(fract(igFres * 1.6 + rest.y * 0.35 + seen_normal.y * 0.3)) * (0.12 + igFres * 0.9) * made.x;
    } else if (igDM < 5.5) {
      igDE = igTint * 0.3 * made.x;
    } else if (igDM < 6.5) {
      igDE = (mix(people[who].dye_a.rgb, people[who].dye_b.rgb, igDN * (0.6 + 0.4 * sin(igDT * 2.6 + rest.y * 4.0))) * igDN * 2.0 + people[who].dye_a.rgb * (0.05 + igFr2 * 0.9)) * igDyeW;
    } else if (igDM < 7.5) {
      var igScan: f32 = pow(0.5 + 0.5 * sin(rest.y * 150.0 - igDT * 7.0), 6.0);
      var igFlick: f32 = select(0.9 + 0.1 * step(0.35, fract(sin(floor(igDT * 11.0)) * 43758.5453)), 1.0, frame.forward.w > 0.5);
      igDE = people[who].dye_a.rgb * (igFres * 1.5 + igScan * 0.55 + 0.2) * igFlick * made.x;
    } else if (igDM < 8.5) {
      igDE = igTint * (0.16 + 0.22 * igDN) * made.x;
    } else if (igDM < 9.5) {
      igDE = people[who].dye_b.rgb * (igDN * 1.7 + 0.06 + igFr2 * 0.6) * made.x;
    } else if (igDM < 10.5) {
      var igWisp: f32 = igNoise(rest * vec3f(6.0, 3.0, 6.0) - vec3f(0.0, igDT * 0.9, 0.0));
      igDE = people[who].dye_a.rgb * (pow(igFres, 3.0) * 2.4 + ss1(0.5, 0.85, igWisp) * 0.6 + 0.07) * igDyeW;
    } else if (igDM < 11.5) {
      igDE = people[who].dye_b.rgb * (igFr2 * igFr2 * 1.8 + igEdgeRaw * 0.3) * igDyeW;
    } else if (igDM < 12.5) {
      var igSc: vec3f = floor(rest * 55.0);
      var igStar: f32 = step(0.972, igHash(igSc)) * (0.5 + 0.5 * sin(igDT * 3.0 + igHash(igSc + 7.0) * 40.0));
      igDE = (vec3f(1.4) * igStar + igTint * 0.24 + (people[who].dye_b.rgb + people[who].dye_c.rgb) * 0.5 * igFr2 * 1.2) * igDyeW;
    } else if (igDM > 14.5) {} else if (igDM > 13.5) {
      igDE = people[who].dye_b.rgb * igDN * (0.22 + 0.5 * igFr2) * made.x;
    } else {
      var igAng: f32 = atan2(rest.x, rest.z);
      var igRing: f32 = ss1(0.55, 1.0, sin(igAng * 2.0 + rest.y * 7.0 - igDT * 2.2));
      var igPr: vec3f = igHue3(fract(igAng * 0.159 + rest.y * 0.4 - igDT * 0.25));
      igDE = (igPr * igRing * 1.2 + igPr * igFr2 * igFr2 * 1.8 + people[who].dye_a.rgb * igEdgeRaw * 0.15) * igDyeW;
    }
    glow += igDE * igAlive;
  }
  var igGlowCol: vec3f = people[who].fate.rgb;
  if (dying[who].since.w > 0.0) {
    var igHue: vec3f = 0.5 + 0.5 * cos(6.2831853 * (bone_of * 0.137 + dying[who].since.x * 0.9 + vec3f(0.0, 0.33, 0.67)));
    igGlowCol = mix(people[who].fate.rgb, igHue * 1.8, dying[who].since.w);
  }
  var igKneeCut: f32 = select(1.0, 1.0 - ss1(0.34, 0.5, dying[who].since.x) * ss1(dying[who].since.z - 0.05, dying[who].since.z + 0.12, height), dying[who].since.x > 0.0);
  glow += igGlowCol * select(1.0, dying[who].aside.w, dying[who].since.w > 0.0) * igKneeCut * (igEdgeRaw * 1.1 + igFres * igFres * 1.6 + 0.22 * (1.0 - made.x));
  var igFinEm: vec3f = vec3f(0.0);
  if (igCut > 0.0) {
    igFinEm += dying[who].edge.rgb * igCut * 2.2;
  }
  if (igAsh > 0.0) {
    var igCr: f32 = 1.0 - ss1(0.0, 0.035, abs(igNoise(rest * 17.0) - 0.5));
    igFinEm += dying[who].edge.rgb * igAsh * (igCr * 1.1 + igEdgeRaw * 0.2);
  }
  igFinEm += dying[who].edge.rgb * igFront * 2.6;
  if (dying[who].crystal.w > 0.0) {
    igFinEm += dying[who].crystal.rgb * dying[who].crystal.w * (igFres * igFres * 1.9 + igEdgeRaw * 1.7 + 0.05);
  }
  if (dying[who].cut.zw.x > 0.0) {
    var igScan: f32 = pow(0.5 + 0.5 * sin(rest.y * 190.0), 14.0);
    igFinEm += dying[who].edge.rgb * (igEdgeRaw * 0.6 + igBandGlow * 1.6 + igScan * 0.15 + igFres * 0.3 + 0.06);
  }
  if (dying[who].since.x > 0.0) {
    glow *= 0.3 + 0.7 * ss1(0.5, 2.2, length(to_eye));
  }
  if (dying[who].arc.w > 0.0) {
    var igA: f32 = igNoise(rest * 7.0 + vec3f(0.0, dying[who].since.x * 6.0, dying[who].since.x * 2.0));
    var igA2: f32 = igNoise(rest * 13.0 - vec3f(dying[who].since.x * 5.0, 0.0, 0.0));
    var igVw: f32 = max(1.0, dying[who].arc.w);
    var igVein: f32 = 1.0 - ss1(0.0, 0.045 * igVw, abs(igA - 0.5)) + 0.6 * (1.0 - ss1(0.0, 0.03 * igVw, abs(igA2 - 0.5)));
    igFinEm += dying[who].arc.rgb * igVein * min(dying[who].arc.w, 1.0);
  }
  if (dying[who].since.x > 0.0) {
    var igLate: f32 = ss1(0.34, 0.5, dying[who].since.x);
    var igHigh: f32 = ss1(dying[who].since.z - 0.05, dying[who].since.z + 0.12, height);
    igFinEm *= 1.0 - igLate * igHigh;
  }
  glow += igFinEm;
  rough = roughnessFactor;
  metal = metalnessFactor;
  coat = max(made.x * (1.0 - people[who].fate.w) * (1.0 - igAsh) * (1.0 - step(0.7, igRough0) * igDyeW), dying[who].crystal.w);
  cloth = (1.0 - made.x) * (1.0 - step(0.5, made.z)) * (1.0 - step(0.01, made.w)) * (1.0 - igDyeBody) * (1.0 - igAsh);
}
