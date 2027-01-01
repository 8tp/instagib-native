// A mesh in few bytes: 16 a corner, and a table of what its parts are made of.
import * as THREE from 'three';
import type { Pack, Part } from './pack';

export type Squeezed = { vertices: Part; indices: Part | null; count: number; table: Part };

// Two directions' worth of a normal: the sphere unfolded onto a square.
export function unfolded(x: number, y: number, z: number): [number, number] {
  const l = Math.abs(x) + Math.abs(y) + Math.abs(z) || 1;
  const [u, v] = [x / l, y / l];
  const sign = (k: number) => (k < 0 ? -1 : 1);
  return z >= 0 ? [u, v] : [(1 - Math.abs(v)) * sign(u), (1 - Math.abs(u)) * sign(v)];
}

const short = (v: number) => Math.max(-32767, Math.min(32767, Math.round(v * 32767)));

// `what` says what corner i is: eight numbers for the table, and up to 16 bits of its own. The
// table begins with how large the largest coordinate is. `loose`: every triangle its own corners.
export function squeeze(pack: Pack, geometry: THREE.BufferGeometry, what: (g: THREE.BufferGeometry, i: number) => { row: number[]; bits: number }, loose = false): Squeezed {
  const g = geometry;
  const at = g.attributes.position;
  const no = g.attributes.normal;
  let span = 0;
  for (let i = 0; i < at.count; i++) for (let k = 0; k < 3; k++) span = Math.max(span, Math.abs(at.getComponent(i, k)));
  const rows = new Map<string, number>();
  const table: number[] = [span, 0, 0, 0, 0, 0, 0, 0];
  const seen = new Map<string, number>();
  const corners: number[][] = [];
  const indices: number[] = [];
  const n = g.index ? g.index.count : at.count;
  for (let k = 0; k < n; k++) {
    const i = g.index ? g.index.getX(k) : k;
    const { row, bits } = what(g, i);
    const key = row.map((v) => Math.fround(v)).join();
    let r = rows.get(key);
    if (r === undefined) { r = rows.size + 1; rows.set(key, r); table.push(...row); }
    const [u, v] = unfolded(no.getX(i), no.getY(i), no.getZ(i));
    const c = [short(at.getX(i) / span), short(at.getY(i) / span), short(at.getZ(i) / span), 0, short(u), short(v), r, bits];
    if (loose) { corners.push(c); continue; }
    const id = c.join();
    let j = seen.get(id);
    if (j === undefined) { j = corners.push(c) - 1; seen.set(id, j); }
    indices.push(j);
  }
  if (rows.size > 65000) throw new Error('too many kinds of corner');
  // One list after the other packs better than corner by corner; the reader puts them together.
  const out = new Int16Array(corners.length * 8);
  for (let k = 0; k < 8; k++) for (let i = 0; i < corners.length; i++) out[k * corners.length + i] = corners[i][k];
  return {
    vertices: pack.add(new Uint8Array(out.buffer)),
    indices: loose ? null : pack.add(new Uint32Array(indices)),
    count: loose ? corners.length : indices.length,
    table: pack.add(new Float32Array(table)),
  };
}

// An effect's mesh: the lists its shader asks for, corner by corner.
export type Plain = { vertices: Part; indices: Part | null; count: number };
export function plain(pack: Pack, g: THREE.BufferGeometry, wants: { name: string; type: string }[]): Plain {
  const size = (t: string) => (t === 'float' ? 1 : Number(t.at(-1)));
  const stride = wants.reduce((n, w) => n + size(w.type), 0);
  const n = g.attributes.position.count;
  const v = new Float32Array(n * stride);
  let at = 0;
  for (const w of wants) {
    const a = g.attributes[w.name];
    if (!a) throw new Error(`no ${w.name}`);
    for (let i = 0; i < n; i++) for (let k = 0; k < size(w.type); k++) v[i * stride + at + k] = a.getComponent(i, k);
    at += size(w.type);
  }
  const index = g.index ? new Uint32Array(g.index.array) : null;
  return { vertices: pack.add(v), indices: index && pack.add(index), count: index ? index.length : n };
}
