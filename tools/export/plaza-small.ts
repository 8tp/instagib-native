// Small things that come and go by the dozen, each painted once in greys and tinted where it is used.
import * as THREE from 'three';
import { mergeGeometries, mergeVertices } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { shaded } from '@web/game/hub/corner-fx';
import { AttachedRailgun } from '@web/game/character/gun';
import { RAILGUN_FINISHES } from '@web/game/cosmetics';
import { Crate, CrateShapes, CRATE_COLOR } from '@web/screens/case/crate';
import { CRATE, PAINTS } from '@web/screens/case/crate-shape';
import { Reel, type Sheet } from '@web/screens/case/reel';
import { Pack } from './pack';

const SLAT = 0.25; // a slat of the shutters (corner-fx.ts)

// Of booth-things.ts: painted as if light fell on it from above.
function steel(g: THREE.BufferGeometry): THREE.BufferGeometry {
  const up = g.getAttribute('normal'), tint = new Float32Array(up.count * 3);
  for (let i = 0; i < up.count; i++) tint.set([0.09, 0.1, 0.13].map((c) => c * (1.15 + 0.9 * up.getY(i))), i * 3);
  return g.setAttribute('color', new THREE.BufferAttribute(tint, 3));
}
class Coil extends THREE.Curve<THREE.Vector3> {
  override getPoint(t: number, out = new THREE.Vector3()): THREE.Vector3 {
    const a = t * Math.PI * 2, b = a * 17, r = 0.25 + Math.cos(b) * 0.045;
    return out.set(Math.cos(a) * r, Math.sin(a) * r, Math.sin(b) * 0.045);
  }
}
// A beam that runs in a loop: bright at its head, gone where it began.
function runs(made: THREE.BufferGeometry, level: number): THREE.BufferGeometry {
  const g = made.toNonIndexed(), uv = g.getAttribute('uv'), tint = new Float32Array(uv.count * 3);
  for (let i = 0; i < uv.count; i++) tint.fill(Math.pow(uv.getX(i) % 1.0001, 1.4) * level, i * 3, i * 3 + 3);
  return g.setAttribute('color', new THREE.BufferAttribute(tint, 3));
}

// Of booths.ts: light on the ground under a car, brightest under the sills.
function underglow(): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(), at: number[] = [], tint: number[] = [], n = 20;
  const rings = ([[0.5, 1.7, 0.4, 0.25], [1, 2.25, 0.4, 0.9], [1.3, 2.6, 0.55, 0.28], [1.85, 3.2, 0.8, 0]] as const).map(([w, l, soft, k]) => ({
    k, p: Array.from({ length: n }, (_, i) => { const a = (i / n) * Math.PI * 2, [c, s] = [Math.cos(a), Math.sin(a)]; return [Math.sign(c) * Math.abs(c) ** soft * w, Math.sign(s) * Math.abs(s) ** soft * l]; }),
  }));
  for (let r = 0; r + 1 < rings.length; r++) for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    for (const [q, m] of [[r, i], [r + 1, j], [r, j], [r, i], [r + 1, i], [r + 1, j]]) {
      at.push(rings[q].p[m][0], 0, rings[q].p[m][1]);
      tint.push(rings[q].k, rings[q].k, rings[q].k);
    }
  }
  g.setAttribute('position', new THREE.Float32BufferAttribute(at, 3));
  return g.setAttribute('color', new THREE.Float32BufferAttribute(tint, 3));
}
// Dust of the street's own material, which every light falls on: here about as the lot's does.
const dust = (g: THREE.BufferGeometry) => shaded(g, 0.5);

const SHAPES: Record<string, () => THREE.BufferGeometry> = {
  lamp: () => shaded(new THREE.CylinderGeometry(0.07, 0.1, 0.18, 10).translate(0, 0.09, 0), 0.8),
  coin: () => shaded(new THREE.CylinderGeometry(0.075, 0.075, 0.024, 10), 0.6),
  peg: () => shaded(new THREE.IcosahedronGeometry(0.045, 1)),
  ball: () => shaded(new THREE.IcosahedronGeometry(0.1, 2)),
  slat: () => shaded(new THREE.BoxGeometry(1, SLAT, 1), 0.72),
  post: () => steel(new THREE.CylinderGeometry(0.018, 0.018, 0.62, 8).translate(0, 0.31, 0)),
  track: () => steel(mergeGeometries([new THREE.TorusGeometry(0.33, 0.012, 6, 40), new THREE.CylinderGeometry(0.019, 0.019, 0.072, 8).translate(0, -0.345, 0)])),
  core: () => runs(new THREE.TorusGeometry(0.25, 0.02, 6, 56), 3),
  coil: () => runs(new THREE.TubeGeometry(new Coil(), 260, 0.01, 4, true), 2.4),
  underglow,
  puff: () => dust(new THREE.IcosahedronGeometry(1, 0)),
  dart: () => shaded(new THREE.OctahedronGeometry(0.5, 0), 0.8),
};

// The case of a battle: every piece on a bone of its own. And a card of its reel.
function crate(pack: Pack): object {
  const shapes = new CrateShapes(), { geometry, pieces } = shapes.whole();
  const made = new Crate(new THREE.Group(), 'hat', new THREE.Vector3(), shapes);
  const skin = (made as unknown as { mesh: THREE.SkinnedMesh<THREE.BufferGeometry, THREE.MeshStandardMaterial[]> }).mesh;
  const paints = PAINTS.map((_, i) => { const { color: c, roughness, metalness } = skin.material[i]; return { color: [c.r, c.g, c.b], rough: roughness, metal: metalness }; });
  const paint = new Float32Array(geometry.attributes.position.count);
  for (const g of geometry.groups) for (let i = g.start; i < g.start + g.count; i++) paint[geometry.index!.getX(i)] = g.materialIndex!;
  const flat = new THREE.BufferGeometry(), bone = Float32Array.from({ length: paint.length }, (_, i) => geometry.attributes.skinIndex.getX(i));
  flat.setAttribute('position', geometry.attributes.position).setAttribute('normal', geometry.attributes.normal);
  flat.setAttribute('bone', new THREE.BufferAttribute(bone, 1)).setAttribute('paint', new THREE.BufferAttribute(paint, 1)).setIndex(geometry.index);
  const g = mergeVertices(flat, 1e-4);
  const color = (hex: string) => { const c = new THREE.Color(hex); return [c.r, c.g, c.b]; };
  return {
    ...listed(pack, g, ['position', 'normal', 'bone', 'paint']), pieces, paints, size: [CRATE.w, CRATE.h, CRATE.d],
    kinds: Object.entries(CRATE_COLOR).map(([id, c]) => ({ id, body: color(c.body), trim: color(c.trim), ...reelOf(c.body) })),
  };
}
// Lists of numbers, one corner after the other.
function listed(pack: Pack, g: THREE.BufferGeometry, names: string[]): { vertices: unknown; indices: unknown } {
  const lists = names.map((n) => g.attributes[n]);
  const all = Array.from({ length: lists[0].count }, (_, i) => lists.flatMap((a) => Array.from({ length: a.itemSize }, (_, k) => a.getComponent(i, k))));
  const index = g.index ? Uint16Array.from(g.index.array) : Uint16Array.from(all, (_, i) => i);
  return { vertices: pack.add(Float32Array.from(all.flat())), indices: pack.add(index) };
}
const reel = () => new Reel(new THREE.Group(), { at: new THREE.Vector3(), sheet: {} as Sheet });
function reelOf(body: string): { board: number[]; frame: number[] } {
  const r = reel();
  r.paint(body);
  const { board, frame } = r as unknown as { board: THREE.Color; frame: { value: THREE.Color } };
  return { board: [board.r, board.g, board.b], frame: [frame.value.r, frame.value.g, frame.value.b] };
}

// The middle of each gun, which lies in an open trunk.
const middles = () => Object.fromEntries(RAILGUN_FINISHES.map((f) => {
  const gun = new AttachedRailgun(f.data, 'low');
  return [f.id, new THREE.Box3().setFromObject(gun).getCenter(new THREE.Vector3()).toArray()];
}));

export function exportSmall(root: string): string {
  const pack = new Pack();
  const shapes = Object.entries(SHAPES).map(([name, make]) => {
    const g = make();
    const [p, c] = [g.attributes.position, g.attributes.color];
    const v = new Float32Array(p.count * 6);
    for (let i = 0; i < p.count; i++) for (let k = 0; k < 3; k++) [v[i * 6 + k], v[i * 6 + 3 + k]] = [p.getComponent(i, k), c.getComponent(i, k)];
    const index = g.index ? Uint16Array.from(g.index.array) : Uint16Array.from({ length: p.count }, (_, i) => i);
    return { name, vertices: pack.add(v), indices: pack.add(index) };
  });
  const size = pack.write(`${root}/assets/plaza/small.pack`, { shapes, guns: middles() });
  const battle = new Pack();
  const head = { crate: crate(battle), card: listed(battle, reel().mesh.geometry, ['position', 'normal', 'part']) };
  const more = battle.write(`${root}/assets/plaza/battle.pack`, head);
  return `${shapes.length} small shapes, ${(size / 1e3).toFixed(0)} kB, a case and a card, ${(more / 1e3).toFixed(0)} kB`;
}
