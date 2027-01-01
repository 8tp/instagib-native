// What the web game's own code answers about the walls one sees: how light it is behind somebody, how
// much of a rim a robot far away gets, and the colours of flat maps in light. For the tests of
// `crates/render`.
import * as THREE from 'three';
import { writeFileSync } from 'node:fs';
import { FarEdge, rimFor, setFarEdge, setFarWalls, type Rim, type Worn } from '@web/game/character/far-edge';
import { buildMapMesh, toneOf } from '@web/game/map';
import type { Vec3 } from '@web/game/types';
import { flatSkin } from '@web/game/world/flat';
import { sidesOf } from '@web/game/world/flat-mix';
import { behindBeams, FLAT_READY, noteBehindBeams, type FlatLook } from '@web/game/world/flat-sets';
import { displayToScene } from '@web/game/world/sky';
import type { Lab, WallTone } from '@web/game/world/wall-tone';
import { finely } from './maps';
import { dice } from './vectors-kit';

const roll = dice(11);
const between = (a: number, b: number) => a + (b - a) * roll();
const pick = <T>(list: readonly T[]): T => list[Math.floor(roll() * list.length)];
const fixed = (v: number, n = 5) => Number(v.toFixed(n));
const hex = (n: number) => `#${n.toString(16).padStart(6, '0')}`;
const colors = (l: FlatLook) => [l.walls, l.floor, l.ceiling, l.details, hex(sidesOf(l))];

// Somebody on the floor of a map, seen by somebody else there.
function behindOf(id: string) {
  const { map } = finely(id);
  const painted = toneOf(buildMapMesh(map))!;
  const at = (): Vec3 => {
    const s = pick(map.spawns);
    return { x: s.x + between(-3, 3), y: s.y + between(0, 2), z: s.z + between(-3, 3) };
  };
  const ask = (tone: WallTone, n: number) => {
    const shade = (tone as any).water;
    return Array.from({ length: n }, () => {
      const level = shade ? fixed(between(map.water!.tide.low, map.water!.tide.high), 3) : null;
      if (shade) shade.uPoolLevel.value = level;
      const [eye, feet] = [at(), at()].map((p) => [p.x, p.y, p.z].map((v) => fixed(v, 3)));
      eye[1] = fixed(eye[1] + 1.6, 3);
      const v = (p: number[]) => ({ x: p[0], y: p[1], z: p[2] });
      // Into a door now and then.
      const door = map.doors?.length && roll() < 0.15 ? pick(map.doors.flatMap((d) => [d.a, d.b])) : null;
      const to = door ? [door.x, door.y, door.z] : feet;
      const from = door ? [door.x + between(-1, 1) + 9 * Number(door.face === '+x') - 9 * Number(door.face === '-x'), door.y + 1.6, door.z + between(-1, 1) + 9 * Number(door.face === '+z') - 9 * Number(door.face === '-z')].map((k) => fixed(k, 3)) : eye;
      if (door) to.splice(0, 3, ...to.map((k, i) => fixed(i === 1 ? k : k + (from[i] - k) * 0.1, 3)));
      return [level, ...from, ...to, ...tone.behind(v(from), v(to)).map((k) => fixed(k, 4))];
    });
  };
  const looks = [0, 1, 4].map((i) => ({ ...FLAT_READY[i], light: pick([0, 0.4, 0.7, 1]) }) as FlatLook);
  return {
    map: id,
    painted: ask(painted, 50),
    flat: looks.map((look) => ({ colors: colors(look), light: look.light, cases: ask(toneOf(buildMapMesh(map, flatSkin(look)))!, 20) })),
  };
}

const color = () => new THREE.Color(pick([0x2f62d9, 0xe8e8e8, 0x99df2c, 0xff3b3b, 0x3a3a3a, 0xffc71f, 0x8a5cff, 0x101014, Math.floor(roll() * 0xffffff)]));
// Dyes from 0, a plain colour, to 15.
const worn = (dye: number): Worn => ({
  uPlayer: { value: color() }, uDyeA: { value: color() }, uDyeB: { value: color() }, uDyeC: { value: color() },
  uRim: { value: color().multiplyScalar(between(0.8, 1.6)) }, uDyeP: { value: new THREE.Vector4(dye, 1, 1, 0) },
});
const told = (w: Worn) => ({ dye: w.uDyeP.value.x, colors: [w.uPlayer, w.uDyeA, w.uDyeB, w.uDyeC, w.uRim].map((c) => c.value.toArray().map((v) => fixed(v, 7))) });
// The same numbers as were told, so that nothing hangs on the last digit.
const again = ({ dye, colors: c }: ReturnType<typeof told>): Worn => {
  const [uPlayer, uDyeA, uDyeB, uDyeC, uRim] = c.map((v) => ({ value: new THREE.Color().setRGB(v[0], v[1], v[2], THREE.LinearSRGBColorSpace) }));
  return { uPlayer, uDyeA, uDyeB, uDyeC, uRim, uDyeP: { value: new THREE.Vector4(dye, 1, 1, 0) } };
};
const wall = (): Lab => {
  const [turn, much] = [between(0, 2 * Math.PI), pick([0, 14, 30])];
  return [fixed(between(4, 92), 3), fixed(Math.cos(turn) * much, 3), fixed(Math.sin(turn) * much, 3)];
};

const rims = () => Array.from({ length: 480 }, (_, i) => {
  const w = told(worn(i % 16));
  const [lab, team, away, fine] = [wall(), roll() < 0.25, fixed(between(4, 60), 2), roll() < 0.4];
  const was: Rim | null = roll() < 0.5 ? { much: pick([0, 0.5, 1.25]), dark: roll() < 0.5, on: 20 } : null;
  const rim = rimFor(again(w), lab, team, away, was, fine);
  return { ...w, wall: lab, team, away, fine, was: was && [was.much, Number(was.dark), was.on], rim: [rim.much, Number(rim.dark), fixed(rim.on)] };
});

// Somebody who runs past a row of pillars, at pictures of uneven length, with a jump back in between.
function runs() {
  return Array.from({ length: 24 }, (_, i) => {
    const w = told(worn([0, 0, 3, 7, 10, 12, 13, 9][i % 8]));
    const [team, fine] = [i % 5 === 0, i % 3 === 2];
    const walls = Array.from({ length: 6 }, wall);
    const far = Object.assign(new FarEdge(), { worn: again(w), team });
    setFarEdge(!fine, false);
    let now = 5000;
    const frames = Array.from({ length: 90 }, (_, k) => {
      now += k === 60 ? -3000 : between(4, 45);
      const x = fixed(between(0, 1) < 0.1 ? 3 : 8 + k * 0.3, 2);
      const which = Math.floor(k / 7) % walls.length;
      setFarWalls({ behind: () => walls[which] } as unknown as WallTone);
      now = fixed(now, 2);
      far.frame({ x: 0, y: 1.6, z: 0 }, { x, y: 0, z: 0 }, now);
      const u = far.uniform.value;
      return [now, x, which, fixed(u.x), fixed(u.y), fixed(u.z)];
    });
    return { ...w, team, fine, walls, frames };
  });
}

export function exportWalls(root: string): string {
  const behind = ['causeway', 'containeryard', 'deepend', 'backrooms'].map(behindOf);
  const light = [...FLAT_READY.flatMap((s) => [s.walls, s.floor, s.ceiling, s.details]), '#ffffff', '#000000', '#ff2bd6'].flatMap((c) =>
    [1, 0.6].map((exposure) => ({ color: c, exposure, light: displayToScene(parseInt(c.slice(1), 16), exposure, new THREE.Color()).toArray() })));
  const beams = FLAT_READY.map((s) => {
    const look = { ...s, light: 0.7 };
    noteBehindBeams(look);
    return { colors: colors(look), light: behindBeams.light };
  });
  const all = { behind, light, beams, rims: rims(), runs: runs() };
  const text = JSON.stringify(all);
  writeFileSync(`${root}/crates/render/tests/walls.json`, text);
  const cases = behind.reduce((n, b) => n + b.painted.length + b.flat.reduce((m, f) => m + f.cases.length, 0), 0);
  return `${cases} walls behind somebody, ${all.rims.length} rims, ${all.runs.length} runs, ${(text.length / 1e3).toFixed(0)} kB`;
}
