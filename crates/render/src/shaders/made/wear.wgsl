// What hats, masks and capes are made of.
// Written by tools/export from wearables/material.ts of the web game. Change it there.

fn wearLooks() {
  var wFx: f32 = floor(made.x * 0.25 + 0.01);
  var wT: f32 = made.x - wFx * 4.0;
  var wAcc: f32 = 1.0 - step(0.5, abs(wT - 1.0));
  var wEye: f32 = step(2.5, wT);
  var wForce: f32 = step(1.5, wT) * (1.0 - wEye) * worn[which].eye.w;
  var wPaint: f32 = step(1.5, wT) * (1.0 - wEye) * worn[which].tint.w;
  var wL: f32 = dot(diffuseColor.rgb, vec3f(0.2126, 0.7152, 0.0722));
  let swap0 = mix(diffuseColor.rgb, worn[which].tint.rgb * clamp(0.3 + 1.7 * wL, 0.3, 1.25), wPaint);
  diffuseColor.r = swap0.x;
  diffuseColor.g = swap0.y;
  diffuseColor.b = swap0.z;
  let swap1 = diffuseColor.rgb * mix(vec3f(1.0), worn[which].accent.rgb * 1.12, wAcc);
  diffuseColor.r = swap1.x;
  diffuseColor.g = swap1.y;
  diffuseColor.b = swap1.z;
  let swap2 = mix(diffuseColor.rgb, worn[which].accent.rgb, wForce);
  diffuseColor.r = swap2.x;
  diffuseColor.g = swap2.y;
  diffuseColor.b = swap2.z;
  var roughnessFactor: f32 = made.y;
  var metalnessFactor: f32 = made.z;
  var wEm: f32 = made.w;
  if (wFx > 0.5 && wFx < 1.5) {
    var wSt: f32 = floor(wEm);
    var wTw: f32 = 0.5 + 0.5 * sin(frame.eye.w * mix(2.6, 0.7, frame.forward.w) + fract(wEm) * 6.2831853);
    wEm = wSt * (0.3 + 0.7 * wTw * wTw);
  } else if (wFx > 1.5) {
    var wSc: f32 = 0.5 + 0.5 * sin(rest.y * 38.0 - frame.eye.w * 3.2);
    wEm *= 0.8 + (0.16 * sin(frame.eye.w * 2.1) + 0.3 * wSc * wSc * wSc) * (1.0 - frame.forward.w);
  }
  glow += diffuseColor.rgb * wEm * mix(vec3f(1.0), worn[which].eye.rgb, wEye);
  glow += worn[which].accent.rgb * (worn[which].accent.w * max(wAcc, wForce));
  rough = roughnessFactor;
  metal = metalnessFactor;
}
