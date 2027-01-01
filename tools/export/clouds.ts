// What hangs in the air around somebody: unusual effects over a hat, the same around a whole robot
// that taunts, and the light in the eyes of somebody on a streak. Their numbers, their sheet of
// sprites, and a recording of each of them for the renderer's test.
import { KillstreakEyes } from '@web/game/fx/killstreak-eyes';
import { STYLES, TauntAura } from '@web/game/fx/taunt-aura';
import { FAR_FADE, FIRE_EMBERS, HEART_COLS, KIND_GAIN, KIND_LIFT, LAYOUTS, OCCLUDE, ORBIT_R, ORBIT_W, UnusualEffect, type EffectKind } from '@web/game/fx/unusuals';
import { fxFlags } from '@web/game/fx/fx-settings';
import { KS_EFFECTS, UNUSUAL_EFFECTS } from '@web/game/items/types';
import { writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { Pack } from './pack';
import { onWebsite } from './website';

const SHEET = 256;
// What `onRender` and the constructor of UnusualEffect have for all the others.
const USUAL_FAR = [20, 32];
const ABOVE = 0.04;
// A picture of the recording, in seconds: no whole part of any time in the effects, or rounding would
// decide which picture something begins in.
const PICTURE = 0.0163;

export async function exportClouds(root: string, web: string): Promise<string> {
  const pack = new Pack();
  const crowns = UNUSUAL_EFFECTS.map(({ id, kind: name }) => {
    const kind = name as EffectKind;
    const { roles, cloud, ribbons } = LAYOUTS[kind];
    const [gain, far, lift] = [KIND_GAIN[kind] ?? 1, FAR_FADE[kind] ?? USUAL_FAR, ABOVE + (KIND_LIFT[kind] ?? 0)];
    return { id, kind, roles, dark: cloud ?? 0, strips: ribbons ?? [0, 0], gain, far, lift, covers: OCCLUDE[kind], aura: STYLES[kind] };
  });
  let sheet = '';
  await onWebsite(web, async (page, base) => {
    await page.open(`${base}/?uilab=kit`);
    sheet = await page.evaluate(`import('/src/game/fx/unusual-atlas.ts').then((m) => {
      const c = m.unusualAtlas().image;
      const { data } = c.getContext('2d').getImageData(0, 0, c.width, c.height);
      // White or a grey, and how much of it: one in the first three, one in the last.
      for (let i = 0; i < data.length; i += 4) if (data[i] !== data[i + 1]) throw new Error('a colour');
      let s = '';
      for (const v of data) s += String.fromCharCode(v);
      return btoa(s);
    })`);
  });
  const pixels = new Uint8Array(Buffer.from(sheet, 'base64'));
  if (pixels.length !== SHEET * SHEET * 4) throw new Error('the sheet of sprites has another size');
  const grey = (k: number) => pixels.filter((_, i) => i % 4 === k);
  const size = pack.write(`${root}/assets/looks/clouds.pack`, {
    crowns,
    eyes: KS_EFFECTS.map((e) => e.id),
    fire: FIRE_EMBERS,
    hearts: HEART_COLS,
    orbits: { speed: ORBIT_W, radius: ORBIT_R },
    sheet: { size: SHEET, white: pack.add(grey(0)), there: pack.add(grey(3)) },
  });
  const told = JSON.stringify(record(process.env.CLOUDS_IN_FULL));
  writeFileSync(`${root}/crates/render/tests/clouds.json`, `${told}\n`);
  return `${(size / 1e3).toFixed(0)} kB, recording ${(told.length / 1e3).toFixed(0)} kB`;
}

// Everybody rolls the same dice: `Dice` in crates/render/src/cloud/mod.rs.
function dice(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Points = { n: number; pos: Float32Array; col: Float32Array; siz: Float32Array; spr: Float32Array };
type Strips = { strips: number; points: number; len: Int32Array; px: Float32Array; col: Float32Array; wid: Float32Array };

const points = (f: Points | null) =>
  Array.from({ length: f?.n ?? 0 }, (_, i) => i)
    .filter((i) => f!.col[i * 4 + 3] > 0)
    .map((i) => [...f!.pos.subarray(i * 3, i * 3 + 3), ...f!.col.subarray(i * 4, i * 4 + 4), f!.siz[i], ...f!.spr.subarray(i * 2, i * 2 + 2)]);
const knots = (r: Strips | null) =>
  Array.from({ length: r?.strips ?? 0 }, (_, s) =>
    Array.from({ length: r!.len[s] }, (_, j) => s * r!.points + j).map((i) => [...r!.px.subarray(i * 3, i * 3 + 3), ...r!.col.subarray(i * 3, i * 3 + 3), r!.wid[i]]),
  ).flat();
// How many there are, and the sum of each of their numbers, each row a little heavier than the last.
const sums = (rows: number[][]) => [rows.length, ...(rows[0] ?? []).map((_, c) => +rows.reduce((sum, r, i) => sum + r[c] * (1 + (i % 7)), 0).toFixed(4))];

function record(inFull?: string) {
  const full: Record<string, unknown> = {};
  const anchor = new THREE.Group();
  const scene = new THREE.Group();
  scene.add(anchor);
  const SHOTS = [1, 45, 110];
  const run = (name: string, make: () => any, ready: (e: any) => void, at: readonly number[], ppm: number, calm: boolean) => {
    // three.js rolls dice of its own for the names of its objects.
    (globalThis as unknown as { __roll: () => number }).__roll = dice(9);
    fxFlags.reduced = calm;
    const e = make();
    anchor.add(e.group);
    ready(e);
    const shots: number[][] = [];
    for (let i = 1; i <= SHOTS[2]; i++) {
      // It walks a circle and turns.
      const t = i * PICTURE;
      anchor.position.set(Math.sin(t) * 2 + at[0], 1.9 + at[1] + 0.1 * Math.sin(t * 5), Math.cos(t) * 2);
      anchor.rotation.y = t * 1.5;
      Object.assign(e, { ppm, lastSeen: Infinity, camX: 0, camY: 1.7, camZ: 5 });
      e.update(PICTURE);
      if (!SHOTS.includes(i)) continue;
      const all = [points(e.cloud), points(e.f), knots(e.rib)];
      shots.push(all.flatMap(sums));
      full[`${name} ${i}`] = all;
    }
    e.group.removeFromParent();
    return [name, ppm, calm, shots];
  };
  const both = <T>(f: (ppm: number, calm: boolean) => T) => [f(300, false), f(40, true)];
  const told = {
    shots: SHOTS,
    crowns: UNUSUAL_EFFECTS.flatMap(({ id, kind }) => both((ppm, calm) => run(id, () => new UnusualEffect(kind as EffectKind), () => {}, [0, 0], ppm, calm))),
    auras: UNUSUAL_EFFECTS.flatMap(({ id, kind }) => both((ppm, calm) => run(`aura ${id}`, () => new TauntAura(kind as EffectKind), (e) => e.start(3), [0, -1.9], ppm, calm))),
    eyes: KS_EFFECTS.flatMap(({ id }) =>
      both((ppm, calm) =>
        run(id, () => new KillstreakEyes(), (e) => { e.setEffect(id); e.setStreak(9); }, [0, 0], ppm, calm),
      ),
    ),
  };
  fxFlags.reduced = false;
  if (inFull) writeFileSync(inFull, JSON.stringify(full));
  return told;
}
