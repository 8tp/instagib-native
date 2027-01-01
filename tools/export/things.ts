// What a page shows that nobody wears: the cars of the Drive-in, and a case, which opens.
import { CRATE, CRATE_COLOR } from '@web/screens/case/crate';
import { crateShape, PAINTS } from '@web/screens/case/crate-shape';
import { carShape } from '@web/game/hub/car-paint';
import { ITEM_DEFS } from '@web/game/items/catalog';
import * as THREE from 'three';
import { Pack } from './pack';
import { variants, type Pieces } from './variants';

// Of wearables/material.ts: 1 takes its owner's colour and 2 the one it was painted in, where a grey
// of this lightness is exactly that colour.
const OWN = 1, PAINTED = 2, GREY = (1 - 0.3) / 1.7;
const linear = (hex: string) => new THREE.Color(hex).toArray();
// case/crate.ts.
const FRONT: Record<string, [string, number, number]> = { ink: ['#241630', 0.5, 0.1], metal: ['#ffbf1f', 0.3, 0.55], deep: ['#d98c00', 0.42, 0.45], bolt: ['#fbf0dc', 0.45, 0] };
const GLOW = '#fff3d6';

type Kind = { color: number[]; mat: [number, number, number, number] };
function painted(g: THREE.BufferGeometry, of: (i: number) => Kind): THREE.BufferGeometry {
  const n = g.attributes.position.count;
  const kinds = Array.from({ length: n }, (_, i) => of(i));
  g.setAttribute('color', new THREE.Float32BufferAttribute(kinds.flatMap((k) => k.color), 3));
  g.setAttribute('aMat', new THREE.Float32BufferAttribute(kinds.flatMap((k) => k.mat), 4));
  return g;
}

// The box stands, the lid turns about its hinge, and the tongue of the latch turns on the lid.
function crate(): { all: Pieces; hinge: number[]; latch: number[] } {
  const { geometry, pieces } = crateShape();
  const bone = geometry.attributes.skinIndex;
  const paints = new Array<number>(geometry.attributes.position.count);
  for (const g of geometry.groups) for (let i = g.start; i < g.start + g.count; i++) paints[geometry.index!.getX(i)] = g.materialIndex!;
  const kind = (i: number): Kind => {
    const p = PAINTS[paints[i] ?? 0]; // (a few corners belong to no triangle)
    if (p === 'body') return { color: [1 / 1.12, 1 / 1.12, 1 / 1.12], mat: [OWN, 0.62, 0, 0] };
    if (p === 'trim') return { color: [GREY, GREY, GREY], mat: [PAINTED, 0.62, 0, 0] };
    const [hex, rough, metal] = FRONT[p];
    return { color: linear(hex), mat: [0, rough, metal, 0] };
  };
  painted(geometry, kind);
  const tongue = pieces.findIndex((p) => p.name === 'tongue');
  const part = (b: number) => (b === tongue ? 2 : pieces[b].lid ? 1 : 0);
  const at = geometry.attributes.position as THREE.BufferAttribute;
  for (let i = 0; i < at.count; i++) {
    const b = bone.getX(i);
    if (b !== tongue) at.setXYZ(i, at.getX(i) + pieces[b].at[0], at.getY(i) + pieces[b].at[1], at.getZ(i) + pieces[b].at[2]);
  }
  const index = [...geometry.index!.array];
  const of = (p: number) => {
    const g = geometry.clone();
    g.setIndex(index.filter((_, k) => part(bone.getX(index[k - (k % 3)])) === p));
    return { geometry: g, part: p };
  };
  // The light inside, seen once the lid is up.
  const light = new THREE.PlaneGeometry(CRATE.w - 0.14, CRATE.d - 0.14).rotateX(-Math.PI / 2).translate(0, CRATE.h * 0.55, 0);
  painted(light, () => ({ color: linear(GLOW), mat: [0, 1, 0, 1] }));
  return { all: [of(0), of(1), of(2), { geometry: light, part: 3 }], hinge: [0, CRATE.h, -CRATE.d / 2], latch: [...pieces[tongue].at] };
}

// As the shop's pictures paint them: one polish for all of it.
function car(id: string): Pieces {
  const g = carShape(id, true, false).shape;
  const c = g.attributes.color;
  const own = g.attributes.aMat.clone();
  painted(g, (i) => ({ color: [c.getX(i), c.getY(i), c.getZ(i)].map((v) => (own.getX(i) ? v / 1.12 : v)), mat: [own.getX(i) ? OWN : 0, 0.42, 0.12, 0] }));
  return [{ geometry: g, part: 0 }];
}

const row = (g: THREE.BufferGeometry, i: number) => {
  const [c, m] = [g.attributes.color, g.attributes.aMat];
  return [c.getX(i), c.getY(i), c.getZ(i), m.getX(i), m.getY(i), m.getZ(i), m.getW(i)];
};

export function exportThings(root: string): string {
  const pack = new Pack();
  const cars = ITEM_DEFS.filter((d) => d.slot === 'car').map((d) => d.id);
  const box = crate();
  const { meshes, which } = variants(pack, [...cars.map((id) => ({ all: car(id) })), { all: box.all }], row, 4096);
  if (which.some(([, member]) => member)) throw new Error('two cars of one shape');
  const cases = Object.entries(CRATE_COLOR).map(([id, c]) => ({ id, body: linear(c.body), trim: linear(c.trim) }));
  const bytes = pack.write(`${root}/assets/looks/things.pack`, { cars, meshes: which.map(([m]) => meshes[m]), cases, hinge: box.hinge, latch: box.latch });
  return `${cars.length} cars and a case of ${meshes.at(-1)!.indices / 3} triangles, ${(bytes / 1e3).toFixed(0)} kB`;
}
