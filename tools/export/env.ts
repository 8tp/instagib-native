// The studio everything reflects: three's RoomEnvironment, traced here instead of drawn, because
// drawing it needs a browser. A cube of 256 texels, blurred by GGX into five rougher levels, and
// the diffuse light as nine spherical harmonics.
import * as THREE from 'three';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { Pack } from './pack';

const SIZE = 256;
const LEVELS = 6; // roughness 0, 0.2 … 1
const SAMPLES = 512;

type Thing = { inverse: THREE.Matrix4; normal: THREE.Matrix3; glow: number; inside: boolean };

export function exportEnv(root: string): string {
  const scene = new RoomEnvironment();
  scene.updateMatrixWorld(true);
  const things: Thing[] = [];
  const lamp = { at: new THREE.Vector3(), power: 0, reach: 0 };
  const add = (m: THREE.Matrix4, mat: any) =>
    things.push({
      inverse: m.clone().invert(),
      normal: new THREE.Matrix3().getNormalMatrix(m),
      glow: mat.isMeshLambertMaterial ? mat.emissiveIntensity : 0,
      inside: mat.side === THREE.BackSide,
    });
  scene.traverse((o: any) => {
    if (o.isInstancedMesh) {
      for (let i = 0; i < o.count; i++) {
        const m = new THREE.Matrix4();
        o.getMatrixAt(i, m);
        add(m.premultiply(o.matrixWorld), o.material);
      }
    } else if (o.isMesh) add(o.matrixWorld, o.material);
    else if (o.isPointLight) {
      o.getWorldPosition(lamp.at);
      [lamp.power, lamp.reach] = [o.intensity, o.distance];
    }
  });

  const [o, d, n, hitN] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  // Everything is a unit cube somewhere.
  const radiance = (dir: THREE.Vector3): number => {
    let best = Infinity;
    let glow = 0;
    for (const t of things) {
      o.set(0, 0, 0).applyMatrix4(t.inverse);
      d.copy(dir).transformDirection(t.inverse);
      const k = d.copy(dir).applyMatrix3(new THREE.Matrix3().setFromMatrix4(t.inverse)).length();
      d.divideScalar(k);
      let [near, far, nearAxis, farAxis] = [-Infinity, Infinity, 0, 0];
      for (let a = 0; a < 3; a++) {
        const inv = 1 / (d.getComponent(a) || 1e-12);
        let [t0, t1] = [(-0.5 - o.getComponent(a)) * inv, (0.5 - o.getComponent(a)) * inv];
        if (t0 > t1) [t0, t1] = [t1, t0];
        if (t0 > near) [near, nearAxis] = [t0, a];
        if (t1 < far) [far, farAxis] = [t1, a];
      }
      if (near > far) continue;
      const at = (t.inside ? far : near) / k;
      if (at <= 0 || at >= best) continue;
      best = at;
      glow = t.glow;
      const axis = t.inside ? farAxis : nearAxis;
      n.set(0, 0, 0).setComponent(axis, -Math.sign(d.getComponent(axis)));
      hitN.copy(n).applyMatrix3(t.normal).normalize();
    }
    if (best === Infinity) return 0;
    if (glow) return glow;
    const p = dir.clone().multiplyScalar(best);
    const l = lamp.at.clone().sub(p);
    const far = l.length();
    const cut = Math.max(0, 1 - (far / lamp.reach) ** 4) ** 2;
    return (Math.max(0, l.divideScalar(far).dot(hitN)) * lamp.power * cut) / (far * far) / Math.PI;
  };

  // The usual order and handedness of cube faces: +x -x +y -y +z -z.
  const dirOf = (face: number, u: number, v: number, out: THREE.Vector3) => {
    const [x, y] = [2 * u - 1, 2 * v - 1];
    if (face === 0) out.set(1, -y, -x);
    else if (face === 1) out.set(-1, -y, x);
    else if (face === 2) out.set(x, 1, y);
    else if (face === 3) out.set(x, -1, -y);
    else if (face === 4) out.set(x, -y, 1);
    else out.set(-x, -y, -1);
    return out.normalize();
  };
  const cube = (size: number) => Array.from({ length: 6 }, () => new Float32Array(size * size));
  const dir = new THREE.Vector3();

  // Plain averages of the sharp picture, to sample the rough levels from without noise.
  const base = cube(SIZE);
  base.forEach((f, i) => {
    for (let y = 0; y < SIZE; y++)
      for (let x = 0; x < SIZE; x++) {
        let sum = 0;
        for (const [a, b] of [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]])
          sum += radiance(dirOf(i, (x + a) / SIZE, (y + b) / SIZE, dir));
        f[y * SIZE + x] = sum / 4;
      }
  });
  const halves = [base];
  for (let size = SIZE / 2; size >= 4; size /= 2) {
    const from = halves[halves.length - 1];
    halves.push(from.map((f) => Float32Array.from({ length: size * size }, (_, i) => {
      const [x, y] = [(i % size) * 2, Math.floor(i / size) * 2];
      const w = size * 2;
      return (f[y * w + x] + f[y * w + x + 1] + f[(y + 1) * w + x] + f[(y + 1) * w + x + 1]) / 4;
    })));
  }
  const lookup = (v: THREE.Vector3, level: number): number => {
    const l = Math.min(halves.length - 1, Math.max(0, Math.round(level)));
    const size = SIZE >> l;
    const [ax, ay, az] = [Math.abs(v.x), Math.abs(v.y), Math.abs(v.z)];
    let [face, s, t, m] = [0, 0, 0, 1];
    if (ax >= ay && ax >= az) [face, s, t, m] = v.x > 0 ? [0, -v.z, -v.y, ax] : [1, v.z, -v.y, ax];
    else if (ay >= az) [face, s, t, m] = v.y > 0 ? [2, v.x, v.z, ay] : [3, v.x, -v.z, ay];
    else [face, s, t, m] = v.z > 0 ? [4, v.x, -v.y, az] : [5, -v.x, -v.y, az];
    const fx = Math.min(size - 1, Math.max(0, ((s / m + 1) / 2) * size - 0.5));
    const fy = Math.min(size - 1, Math.max(0, ((t / m + 1) / 2) * size - 0.5));
    const [x0, y0] = [Math.floor(fx), Math.floor(fy)];
    const [x1, y1] = [Math.min(size - 1, x0 + 1), Math.min(size - 1, y0 + 1)];
    const f = halves[l][face];
    const row = (y: number) => f[y * size + x0] * (1 - fx + x0) + f[y * size + x1] * (fx - x0);
    return row(y0) * (1 - fy + y0) + row(y1) * (fy - y0);
  };

  const radical = (i: number) => {
    let [r, f] = [0, 0.5];
    for (let k = i; k; k >>= 1, f /= 2) if (k & 1) r += f;
    return r;
  };
  const levels: Float32Array[][] = [base];
  const [tx, ty, h] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  for (let l = 1; l < LEVELS; l++) {
    const size = SIZE >> l;
    const alpha = (l / (LEVELS - 1)) ** 2;
    const level = cube(size);
    level.forEach((f, face) => {
      for (let i = 0; i < size * size; i++) {
        dirOf(face, ((i % size) + 0.5) / size, (Math.floor(i / size) + 0.5) / size, dir);
        tx.set(Math.abs(dir.y) < 0.9 ? 0 : 1, Math.abs(dir.y) < 0.9 ? 1 : 0, 0).cross(dir).normalize();
        ty.crossVectors(dir, tx);
        let [sum, weight] = [0, 0];
        for (let s = 0; s < SAMPLES; s++) {
          const u = (s + 0.5) / SAMPLES;
          const phi = 2 * Math.PI * radical(s);
          const cos = Math.sqrt((1 - u) / (1 + (alpha * alpha - 1) * u));
          const sin = Math.sqrt(1 - cos * cos);
          h.copy(dir).multiplyScalar(cos).addScaledVector(tx, sin * Math.cos(phi)).addScaledVector(ty, sin * Math.sin(phi));
          h.multiplyScalar(2 * cos).sub(dir);
          const nl = h.dot(dir);
          if (nl <= 0) continue;
          const q = cos * cos * (alpha * alpha - 1) + 1;
          const pdf = (alpha * alpha) / (Math.PI * q * q) / 4;
          const lod = 0.5 * Math.log2(1 / (SAMPLES * pdf) / ((4 * Math.PI) / (6 * SIZE * SIZE))) + 1;
          sum += lookup(h, lod) * nl;
          weight += nl;
        }
        f[i] = sum / weight;
      }
    });
    levels.push(level);
  }

  // Irradiance over pi, as the factors of 1, y, z, x, xy, yz, 3zz-1, xz and xx-yy. The room is grey.
  const Y = [0.282095, 0.488603, 0.488603, 0.488603, 1.092548, 1.092548, 0.315392, 1.092548, 0.546274];
  const sh = new Array(9).fill(0);
  let whole = 0;
  const S = SIZE / 4;
  halves[2].forEach((f, face) => {
    for (let i = 0; i < S * S; i++) {
      const [u, v] = [((i % S) + 0.5) / S, (Math.floor(i / S) + 0.5) / S];
      const solid = 4 / (S * S) / (1 + (2 * u - 1) ** 2 + (2 * v - 1) ** 2) ** 1.5;
      const { x, y, z } = dirOf(face, u, v, dir);
      const basis = [1, y, z, x, x * y, y * z, 3 * z * z - 1, x * z, x * x - y * y];
      basis.forEach((b, k) => (sh[k] += f[i] * solid * b * Y[k] * Y[k]));
      whole += solid;
    }
  });
  const cosine = [1, 2 / 3, 2 / 3, 2 / 3, 1 / 4, 1 / 4, 1 / 4, 1 / 4, 1 / 4];
  const pack = new Pack();
  const parts = levels.map((faces, l) => ({
    size: SIZE >> l,
    data: pack.add(Uint16Array.from(faces.flatMap((f) => Array.from(f, (v) => THREE.DataUtils.toHalfFloat(Math.min(v, 60000)))))),
  }));
  const size = pack.write(`${root}/assets/env.pack`, {
    levels: parts,
    sh: sh.map((v, k) => ((v * 4 * Math.PI) / whole) * cosine[k]),
  });
  return `${LEVELS} levels, ${(size / 1e6).toFixed(1)} MB`;
}
