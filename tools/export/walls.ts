// What each face of a map is to somebody who plays there, for maps in flat colours
// (src/game/world/flat.ts), and how its painted wall looks from far away, for whoever asks how light
// it is behind a robot (wall-tone.ts). `crates/pack/src/kinds.rs`, Faces, reads it.
import * as THREE from 'three';
import type { ArenaMap } from '@web/game/arena-map-data';
import { buildMapMesh, toneOf } from '@web/game/map';
import { flatSkin } from '@web/game/world/flat';
import { colorsOf } from '@web/game/world/flat-sets';
import type { LmFace } from '@web/game/world/lightmap';
import type { WorldTheme } from '@web/game/world/themes';
import type { Pack } from './pack';

// Over the role, 0 to 4: walls, floor, ceiling, details, sides.
const CASTS = 8;
const WET = 16;
const DRY = 32;
const DRAWN = 64;
const TILED = 128;

const linear = (hex: number): number[] => new THREE.Color(hex).toArray();
type Written = (mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>) => object;

export function facesOf(map: ArenaMap, theme: WorldTheme, painted: THREE.Group, pack: Pack, written: Written): object {
  const group = buildMapMesh(map, flatSkin({ ...colorsOf({}), light: 1 }));
  const { buckets, role, lip, gain } = (globalThis as any).__flat as {
    buckets: Map<string, LmFace[]>; role: (f: LmFace) => number; lip: (f: LmFace) => number; gain: number;
  };
  const tone = toneOf(painted) as any;
  const faces: LmFace[] = tone.lm.faces;
  const kinds = Uint8Array.from(faces, role);
  const at = new Map(faces.map((f, i) => [f, i]));
  for (const [key, list] of buckets) {
    const [surface, water] = key.split('|');
    const bits = DRAWN | (surface === 'cover' ? CASTS : 0) | (water === 'wet' ? WET : water === 'dry' ? DRY : 0);
    for (const f of list) kinds[at.get(f)!] |= bits;
  }
  // Far up no paint lies on it and no tiles reach; far down the tiles do.
  const colors = new Float32Array(faces.length * 3);
  faces.forEach((f, i) => {
    const bare = tone.albedo(f, [0, 1e9, 0]).toArray();
    colors.set(bare, i * 3);
    if (!tone.albedo(f, [0, -1e9, 0]).equals(tone.albedo(f, [0, 1e9, 0]))) kinds[i] |= TILED;
  });
  const marks = group.children.find((o) => o.name === 'map:marks') as THREE.Mesh | undefined;
  const fixtures = group.children.find((o) => o.name === 'map:fixtures') as Parameters<Written>[0] | undefined;
  const plain = (mesh: THREE.Mesh) => {
    const g = mesh.geometry;
    const [p, n, uv] = ['position', 'normal', 'uv1'].map((name) => g.getAttribute(name));
    const v = new Float32Array(p.count * 8);
    for (let i = 0; i < p.count; i++) v.set([p.getX(i), p.getY(i), p.getZ(i), n.getX(i), n.getY(i), n.getZ(i), uv.getX(i), uv.getY(i)], i * 8);
    return { vertices: pack.add(v), indices: pack.add(new Uint32Array(g.index!.array)) };
  };
  return {
    kinds: pack.add(kinds),
    lips: pack.add(Float32Array.from(faces, lip)),
    colors: pack.add(colors),
    // Of a map in flat colours: one over its average light, its marks on the ground, its signs.
    gain,
    marks: marks ? plain(marks) : null,
    fixtures: fixtures ? written(fixtures) : null,
    // What the painted floor has on it, the topmost first: x and z from and to, how high, its colour.
    paint: (theme.inlays ?? []).filter((q) => !q.glow && !q.hazard).reverse().map((q) => ({
      area: [q.min[0], q.min[2], q.max[0], q.max[2]], y: q.min[1] > 0.01 ? q.min[1] : tone.boxes[0].max.y, color: linear(q.color),
    })),
    // Where no wall is, painted: lightness, green to red, blue to yellow.
    sky: tone.sky,
  };
}
