// The railgun: near for your own hands, far for everybody else's.
import { BARREL_Y, COIL_COUNT, COIL_Z, MUZZLE_Z, PART, railgunGeometry } from '@web/game/gun/gun-geometry';
import { GunMaterial, STOCK_FINISH } from '@web/game/gun/gun-material';
import { Pack } from './pack';
import * as THREE from 'three';

export function exportGun(root: string): string {
  const pack = new Pack();
  const mesh = (lod: 'high' | 'low') => {
    const g = railgunGeometry(lod);
    const flat = g.index ? g.toNonIndexed() : g;
    const n = flat.attributes.position.count;
    // Position, normal, (part, edge, axis), and which of its parts moves it along.
    const v = new Float32Array(n * 10);
    ['position', 'normal', 'gun', 'move'].forEach((name, at) => {
      const a = flat.attributes[name];
      for (let i = 0; i < n; i++) for (let k = 0; k < a.itemSize; k++) v[i * 10 + at * 3 + k] = a.getComponent(i, k);
    });
    return { vertices: pack.add(v), count: n };
  };
  const u = new GunMaterial(STOCK_FINISH, { lod: 'high' }).gun;
  const head = {
    high: mesh('high'),
    low: mesh('low'),
    parts: PART,
    coils: COIL_COUNT,
    coil_z: COIL_Z,
    muzzle: [0, BARREL_Y, MUZZLE_Z],
    colors: u.uPartCol.value.map((c) => c.toArray()),
    // Roughness and metalness, in the order of the colours.
    surfaces: u.uPartRM.value.map((r) => r.toArray()),
    edge: u.uEdgeCol.value.toArray(),
    accent: new THREE.Color(STOCK_FINISH.accent).toArray(),
    accent_hot: new THREE.Color(STOCK_FINISH.accentHot).toArray(),
  };
  const size = pack.write(`${root}/assets/railgun.pack`, head);
  return `${head.high.count / 3} and ${head.low.count / 3} triangles, ${(size / 1e6).toFixed(2)} MB`;
}
