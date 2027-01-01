// A mesh in several shapes: a hat for each robot's head, a mask for each hat above it. They have
// the same triangles, so each but the first is kept as how far its corners are from the first's.
// On a grid of an eighth of a millimetre and as differences, that is a few bytes a corner.
import * as THREE from 'three';
import type { Pack, Part } from './pack';
import { unfolded } from './squeeze';

// Steps of a metre, and of half a side of the square a normal is unfolded onto.
export const GRID = 8192;
export const FOLDS = 511;

// Pieces with what is the same in all of a piece. The last ones, from `solid` on, can be left out.
export type Pieces = { geometry: THREE.BufferGeometry; part: number }[];
export type Variants = { grid: number; folds: number; corners: number; indices: number; solid: number; members: number; numbers: Part; table: Part };

// Low bytes, then high ones: those are nearly all the same.
function split(lists: number[][]): Uint8Array {
  const n = lists.reduce((a, l) => a + l.length, 0);
  const out = new Uint8Array(n * 2);
  let at = 0;
  for (const list of lists) {
    for (let i = 0; i < list.length; i++) {
      if (Math.abs(list[i]) > 32767) throw new Error('a step too wide');
      out[at + i] = list[i] & 255;
      out[at + list.length + i] = (list[i] >> 8) & 255;
    }
    at += list.length * 2;
  }
  return out;
}

const steps = (list: number[]) => list.map((v, i) => v - (i ? list[i - 1] : 0));

type Corner = { at: number[]; row: string };
function corners(pieces: Pieces, row: (g: THREE.BufferGeometry, i: number) => number[], grid: number): Corner[] {
  return pieces.flatMap(({ geometry: g, part }) => {
    const p = g.attributes.position;
    const n = g.attributes.normal;
    const count = g.index ? g.index.count : p.count;
    return Array.from({ length: count }, (_, k) => {
      const i = g.index ? g.index.getX(k) : k;
      const [u, v] = unfolded(n.getX(i), n.getY(i), n.getZ(i));
      const at = [p.getX(i) * grid, p.getY(i) * grid, p.getZ(i) * grid, u * FOLDS, v * FOLDS].map(Math.round);
      return { at, row: [...row(g, i), part].map(Math.fround).join() };
    });
  });
}

// Every shape's own place: which of the meshes, and which member of it.
export function variants(pack: Pack, shapes: { all: Pieces; loose?: Pieces }[], row: (g: THREE.BufferGeometry, i: number) => number[], grid = GRID): { meshes: Variants[]; which: [number, number][] } {
  const groups: { rows: string; solid: number; members: Corner[][]; keys: string[] }[] = [];
  const which: [number, number][] = shapes.map(({ all, loose }) => {
    const solid = corners(all, row, grid);
    const list = [...solid, ...corners(loose ?? [], row, grid)];
    const rows = list.map((c) => c.row).join('|');
    const key = list.map((c) => c.at.join()).join('|');
    let g = groups.findIndex((o) => o.rows === rows && o.solid === solid.length);
    if (g < 0) g = groups.push({ rows, solid: solid.length, members: [], keys: [] }) - 1;
    let m = groups[g].keys.indexOf(key);
    if (m < 0) { m = groups[g].keys.push(key) - 1; groups[g].members.push(list); }
    return [g, m];
  });
  const meshes = groups.map(({ members, solid }) => {
    const seen = new Map<string, number>();
    const rows = new Map<string, number>();
    const first: number[] = [];
    const back: number[] = [];
    for (let i = 0; i < members[0].length; i++) {
      const key = members.map((m) => m[i].at.join()).join('|') + members[0][i].row;
      const have = seen.get(key);
      // 0: one that was not there yet. Else how many have come since.
      back.push(have === undefined ? 0 : seen.size - have);
      if (have === undefined) { seen.set(key, seen.size); first.push(i); }
    }
    const kinds = first.map((i) => {
      const r = members[0][i].row;
      if (!rows.has(r)) rows.set(r, rows.size);
      return rows.get(r)!;
    });
    const planes = members.flatMap((m, k) => [0, 1, 2, 3, 4].map((c) => steps(first.map((i) => m[i].at[c] - (k ? members[0][i].at[c] : 0)))));
    return {
      grid,
      folds: FOLDS,
      corners: first.length,
      indices: back.length,
      solid,
      members: members.length,
      numbers: pack.add(split([back, steps(kinds), ...planes])),
      table: pack.add(new Float32Array([...rows.keys()].flatMap((r) => r.split(',').map(Number)))),
    };
  });
  return { meshes, which };
}
