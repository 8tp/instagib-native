// The intros: what stands, flies and shines around somebody before the Play of the Match, recorded
// from the web game's own code (`intros.page.ts`) a sixtieth of a second at a time, and the room that
// is mirrored in their armour. Where a color is the wearer's own, or that of their beam, it is
// recorded twice, which says how much of it is theirs.
import { readFileSync, writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { compileClip } from '@web/game/character/clip';
import { INTROS } from '@web/game/intros/index';
import * as parts from '@web/game/intros/set';
import { inChrome } from './chrome';
import type { Take, Thing } from './intros.page';
import { Pack } from './pack';

// The two colors of the recording: each part of a color differs between them, and neither is darker
// than the other, for an intro may even that out.
const TWO = [[0.25, 1, 1], [1, 0.25, 0.25]] as const;
const THROWN = 23; // numbers for each piece, as the page tells them
const SIZE = 128; // of the room
const LEVELS = 6; // roughness 0, 0.2 … 1, as in env.ts
const SAMPLES = 256;

const floats = (text: string) => {
  const b = Buffer.from(text, 'base64');
  return new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length));
};
const five = (v: number) => Number(v.toFixed(5));
// Fewer digits than the eye needs, for the sake of the file.
const plain = (a: Float32Array) => {
  const words = new Uint32Array(a.buffer, a.byteOffset, a.length);
  for (let i = 0; i < words.length; i++) words[i] = (words[i] + 0x40) & 0xffffff80;
  return a;
};
// Two bytes a number, each channel over its own range; its frames next to each other.
function short(a: Float32Array, channels: number, frames: number) {
  const ranges = new Float32Array(channels * 2);
  const data = new Uint16Array(a.length);
  for (let c = 0; c < channels; c++) {
    const own = a.subarray(c * frames, (c + 1) * frames);
    const [low, high] = [Math.min(...own), Math.max(...own)];
    ranges.set([low, high - low], c * 2);
    for (let f = 0; f < frames; f++) data[c * frames + f] = high > low ? Math.round(((own[f] - low) / (high - low)) * 65535) : 0;
  }
  return { ranges, data };
}

// ── The room ────────────────────────────────────────────────────────────────
type Room = { dark: string; panels: [string, number, [number, number, number], number][]; power?: number };
// The usual order and handedness of cube faces: +x -x +y -y +z -z.
function dirOf(face: number, u: number, v: number, out: THREE.Vector3): THREE.Vector3 {
  const [x, y] = [2 * u - 1, 2 * v - 1];
  if (face === 0) out.set(1, -y, -x);
  else if (face === 1) out.set(-1, -y, x);
  else if (face === 2) out.set(x, 1, y);
  else if (face === 3) out.set(x, -1, -y);
  else if (face === 4) out.set(x, -y, 1);
  else out.set(-x, -y, -1);
  return out.normalize();
}
function mirrored(room: Room) {
  const dark = new THREE.Color(room.dark);
  const panels = room.panels.map(([c, k, at, size]) => {
    const o = new THREE.Object3D();
    o.position.set(...at);
    o.scale.setScalar(size);
    o.lookAt(0, 0, 0);
    o.updateMatrixWorld(true);
    return { inverse: o.matrixWorld.clone().invert(), color: new THREE.Color(c).multiplyScalar(k).toArray() };
  });
  const [o, d] = [new THREE.Vector3(), new THREE.Vector3()];
  const seen = (way: THREE.Vector3): number[] => {
    let [best, color] = [Infinity, dark.toArray() as number[]];
    for (const p of panels) {
      o.set(0, 0, 0).applyMatrix4(p.inverse);
      d.copy(way).applyMatrix4(p.inverse).sub(o);
      const t = -o.z / d.z;
      if (t > 0.1 && t < best && Math.abs(o.x + d.x * t) < 0.5 && Math.abs(o.y + d.y * t) < 0.5) [best, color] = [t, p.color];
    }
    return color;
  };
  const cube = (size: number) => Array.from({ length: 6 }, () => new Float32Array(size * size * 3));
  const dir = new THREE.Vector3();
  const base = cube(SIZE);
  const FINE = 3; // squared: rays a texel
  base.forEach((f, face) => {
    for (let i = 0; i < SIZE * SIZE; i++)
      for (let k = 0; k < FINE * FINE; k++) {
        const c = seen(dirOf(face, ((i % SIZE) + ((k % FINE) + 0.5) / FINE) / SIZE, (Math.floor(i / SIZE) + (Math.floor(k / FINE) + 0.5) / FINE) / SIZE, dir));
        for (let j = 0; j < 3; j++) f[i * 3 + j] += c[j] / (FINE * FINE);
      }
  });
  const halves = [base];
  for (let size = SIZE / 2; size >= 4; size /= 2) {
    const from = halves[halves.length - 1];
    const w = size * 2;
    halves.push(from.map((f) => Float32Array.from({ length: size * size * 3 }, (_, n) => {
      const [i, j] = [Math.floor(n / 3), n % 3];
      const at = (x: number, y: number) => f[(((Math.floor(i / size) * 2 + y) * w + (i % size) * 2 + x) * 3) + j];
      return (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4;
    })));
  }
  const lookup = (v: THREE.Vector3, level: number, weight: number, sum: number[]) => {
    const l = Math.min(halves.length - 1, Math.max(0, Math.round(level)));
    const size = SIZE >> l;
    const [ax, ay, az] = [Math.abs(v.x), Math.abs(v.y), Math.abs(v.z)];
    let [face, s, t, m] = [0, 0, 0, 1];
    if (ax >= ay && ax >= az) [face, s, t, m] = v.x > 0 ? [0, -v.z, -v.y, ax] : [1, v.z, -v.y, ax];
    else if (ay >= az) [face, s, t, m] = v.y > 0 ? [2, v.x, v.z, ay] : [3, v.x, -v.z, ay];
    else [face, s, t, m] = v.z > 0 ? [4, v.x, -v.y, az] : [5, -v.x, -v.y, az];
    const x = Math.min(size - 1, Math.floor(((s / m + 1) / 2) * size));
    const y = Math.min(size - 1, Math.floor(((t / m + 1) / 2) * size));
    for (let j = 0; j < 3; j++) sum[j] += halves[l][face][(y * size + x) * 3 + j] * weight;
  };
  const radical = (i: number) => {
    let [r, f] = [0, 0.5];
    for (let k = i; k; k >>= 1, f /= 2) if (k & 1) r += f;
    return r;
  };
  const levels = [base];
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
        const sum = [0, 0, 0];
        let weight = 0;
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
          lookup(h, 0.5 * Math.log2(1 / (SAMPLES * pdf) / ((4 * Math.PI) / (6 * SIZE * SIZE))) + 1, nl, sum);
          weight += nl;
        }
        for (let j = 0; j < 3; j++) f[i * 3 + j] = sum[j] / weight;
      }
    });
    levels.push(level);
  }
  // Irradiance over pi, as in env.ts, for each color.
  const Y = [0.282095, 0.488603, 0.488603, 0.488603, 1.092548, 1.092548, 0.315392, 1.092548, 0.546274];
  const cosine = [1, 2 / 3, 2 / 3, 2 / 3, 1 / 4, 1 / 4, 1 / 4, 1 / 4, 1 / 4];
  const sh = Array.from({ length: 9 }, () => [0, 0, 0]);
  let whole = 0;
  const S = SIZE / 2;
  halves[1].forEach((f, face) => {
    for (let i = 0; i < S * S; i++) {
      const [u, v] = [((i % S) + 0.5) / S, (Math.floor(i / S) + 0.5) / S];
      const solid = 4 / (S * S) / (1 + (2 * u - 1) ** 2 + (2 * v - 1) ** 2) ** 1.5;
      const { x, y, z } = dirOf(face, u, v, dir);
      [1, y, z, x, x * y, y * z, 3 * z * z - 1, x * z, x * x - y * y].forEach((b, k) => { for (let j = 0; j < 3; j++) sh[k][j] += f[i * 3 + j] * solid * b * Y[k] * Y[k]; });
      whole += solid;
    }
  });
  return { levels, sh: sh.map((c, k) => c.map((v) => five(((v * 4 * Math.PI) / whole) * cosine[k]))) };
}

// ── One of them ─────────────────────────────────────────────────────────────
type Ask = (id: string, own: readonly number[], beam: readonly number[], masked?: number[], only?: boolean) => Promise<any>;
const differ = (a: Float32Array, b: Float32Array, i: number) => Math.abs(a[i] - b[i]) > 1e-4;

async function written(id: string, ask: Ask, root: string): Promise<string> {
  const [a, b] = [(await ask(id, TWO[0], TWO[0])) as Take, (await ask(id, TWO[1], TWO[1])) as Take];
  const other = (await ask(id, TWO[0], TWO[1])) as Take; // whose color it is
  const pack = new Pack();
  const { frames, channels } = a;

  // What moves. Where a color is somebody's, a channel more says how much.
  const [ra, rb, ro] = [a, b, other].map((t) => floats(t.reel));
  const tinted: [number, number, number][] = []; // the channel, the one with their share, and which part of their color
  const more: Float32Array[] = [];
  let whose: 'own' | 'beam' | null = null;
  const told = (from: 'own' | 'beam') => {
    if (whose && whose !== from) throw new Error(`${id} has two colors in it`);
    whose = from;
  };
  for (let c = 0; c < channels; c++) {
    const at = (r: Float32Array) => r.subarray(c * frames, (c + 1) * frames);
    const [x, y, z] = [at(ra), at(rb), at(ro)];
    if (!x.some((_, f) => differ(x, y, f))) continue;
    const part = a.comps[c];
    if (part < 0) throw new Error(`${id}: channel ${c} is no color, and somebody's`);
    told(x.some((_, f) => differ(x, z, f)) ? 'beam' : 'own');
    const share = Float32Array.from(x, (v, f) => (v - y[f]) / (TWO[0][part] - TWO[1][part]));
    x.forEach((v, f) => (x[f] = v - share[f] * TWO[0][part]));
    tinted.push([c, channels + more.length, part]);
    more.push(share);
  }
  const all = [...Array.from({ length: channels }, (_, c) => ra.subarray(c * frames, (c + 1) * frames)), ...more];
  const base = new Float32Array(all.length);
  const moving: number[] = [];
  all.forEach((one, c) => {
    base[c] = one[0];
    if (one.some((v) => Math.abs(v - one[0]) > 1e-5)) moving.push(c);
  });
  const reel = new Float32Array(moving.length * frames);
  moving.forEach((c, i) => reel.set(all[c], i * frames));

  // What is thrown about, with whose color it is.
  const [ta, tb, to] = [a, b, other].map((t) => floats(t.thrown));
  const pieces = ta.length / THROWN;
  const thrown = new Float32Array(pieces * (THROWN + 3));
  for (let i = 0; i < pieces; i++) {
    thrown.set(ta.subarray(i * THROWN, (i + 1) * THROWN), i * (THROWN + 3));
    for (let j = 0; j < 3; j++) {
      const at = i * THROWN + THROWN - 3 + j;
      if (!differ(ta, tb, at)) continue;
      told(differ(ta, to, at) ? 'beam' : 'own');
      const share = (ta[at] - tb[at]) / (TWO[0][j] - TWO[1][j]);
      thrown[i * (THROWN + 3) + THROWN - 3 + j] = ta[at] - share * TWO[0][j];
      thrown[i * (THROWN + 3) + THROWN + j] = share;
    }
  }

  // A picture that is painted in a color of theirs: where each of its two colors is, and what they
  // are for somebody of every sixth of the wheel, and for somebody grey.
  const masked = a.pictures.flatMap((p, i) => (p.styles.join() === b.pictures[i].styles.join() ? [] : [i]));
  const masks = masked.length ? ((await ask(id, TWO[0], TWO[0], masked)) as Take) : null;
  const linear = (c: string) => new THREE.Color(c).toArray().map(five);
  const hues: number[][][][] = []; // one for each such picture
  if (masked.length) {
    const wheel = [...Array.from({ length: 6 }, (_, i) => new THREE.Color().setHSL(i / 6, 1, 0.5).toArray()), [0.4, 0.4, 0.4]];
    const styles = await wheel.reduce(async (got, c) => [...(await got), await ask(id, c, c, [], true)], Promise.resolve([] as string[][][]));
    for (const i of masked) hues.push(styles.map((s) => s[i].slice(0, 2).map(linear)));
  }

  const { levels, sh } = mirrored(a.light.room);
  const head = {
    id, sec: a.sec, name: a.name, words: a.words, gun: a.gun, whose, frames, channels: all.length,
    light: { key: a.light.keyAt, rim: a.light.rimAt, blur: a.light.blur ?? 0.012, mirror: !!a.light.mirror, ink: !!a.light.ink, fog: a.fog, back: a.backdrop.map(five), shadow: a.shadow },
    grade: { ...a.grade, shadows: srgb(a.grade.shadows), lights: srgb(a.grade.lights) },
    room: { levels: levels.map((faces, l) => ({ size: SIZE >> l, data: pack.add(Uint16Array.from(faces.flatMap((f) => Array.from({ length: (f.length / 3) * 4 }, (_, i) => THREE.DataUtils.toHalfFloat(i % 4 === 3 ? 1 : f[Math.floor(i / 4) * 3 + (i % 4)]))))) })), sh },
    base: pack.add(plain(base)), moving: pack.add(Uint32Array.from(moving)), reel: pack.add(plain(reel)), holds: a.holds, tinted,
    where: a.where, coat: a.coat, photos: a.photos,
    things: a.things.map(({ slabs, tints, ...t }: Thing) => {
      if (!slabs) return t;
      // Every second frame is enough: they are never fast.
      const f = floats(slabs);
      const [half, across] = [Math.ceil(frames / 2), t.n * 6];
      const turned = new Float32Array(half * across);
      for (let i = 0; i < half; i++) for (let c = 0; c < across; c++) turned[c * half + i] = f[i * 2 * across + c];
      const s = short(turned, across, half);
      return { ...t, slabs: { frames: half, ranges: pack.add(s.ranges), data: pack.add(s.data) }, tints: pack.add(floats(tints!)) };
    }),
    shapes: a.shapes.map((s) => ({ corners: pack.add(floats(s.corners)), indices: pack.add(new Uint8Array(Buffer.from(s.indices, 'base64'))) })),
    pictures: a.pictures.map((p, i) => {
      const hue = masked.indexOf(i);
      return { w: p.w, h: p.h, hues: hue < 0 ? null : hues[hue], pixels: pack.add(new Uint8Array(Buffer.from((hue < 0 ? a : masks!).pictures[i].pixels, 'base64'))) };
    }),
    thrown: pack.add(plain(thrown)), puffs: pack.add(plain(floats(a.puffs))),
  };
  const size = pack.write(`${root}/assets/moments/intro.${id}.pack`, head);
  return `${id} ${(size / 1e3).toFixed(0)} kB (${moving.length} of ${all.length} channels, ${pieces} pieces${whose ? `, ${whose}` : ''})`;
}
// As the lens takes them: the numbers of the picture, not of the light.
const srgb = (c: string) => new THREE.Color(c).convertLinearToSRGB().toArray().map(five);

// What is known before one is fetched: how the body moves, and when the name comes. And the hills that
// smoke, puddles and marble are made of.
async function listed(root: string): Promise<void> {
  const all = await Promise.all(Object.values(INTROS).map(async (get) => {
    const { id, sec, name, words, body, gun } = await get();
    return { id, sec, name, right: words === 'right', clip: compileClip({ duration: sec + 4, loop: false, gun: gun !== false, ...body }) };
  }));
  writeFileSync(`${root}/assets/moments/intros.json`, `${JSON.stringify(all, (_, v) => (typeof v === 'number' ? five(v) : v))}\n`);
  const { image } = (parts as unknown as { noise(): THREE.DataTexture }).noise();
  const pack = new Pack();
  pack.write(`${root}/assets/moments/hills.pack`, { size: image.width, pixels: pack.add(new Uint8Array(image.data as Uint8Array)) });
}

export async function exportIntros(only: string, root: string): Promise<string> {
  await listed(root);
  const code = readFileSync(`${root}/tools/export/out/intros.js`, 'utf8');
  return inChrome(async (page) => {
    await page.evaluate(`${code}; 0`);
    const ask: Ask = (id, own, beam, masked = [], alone = false) => page.evaluate(`playIntro(${JSON.stringify(id)}, ${JSON.stringify(own)}, ${JSON.stringify(beam)}, ${JSON.stringify(masked)}, ${alone})`);
    const said: string[] = [];
    for (const id of only ? [only] : ((await page.evaluate('introIds')) as string[])) said.push(await written(id, ask, root));
    return said.join(', ');
  });
}
