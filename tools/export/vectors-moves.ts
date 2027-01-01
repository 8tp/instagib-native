// How the web game moves somebody on every map, and what it says of water, doors, belts, spawns and
// the hill, for `crates/sim/tests/parity.rs`.
import { MAPS, type ArenaMap } from '@web/game/arena-map-data';
import { carriedAt } from '@web/game/carry';
import { withChance } from '@web/game/chance';
import { rayAabb } from '@web/game/collision';
import { PITCH_LIMIT, RAIL_RANGE, TICK_DT } from '@web/game/constants';
import { between, doorWays, outward, transit } from '@web/game/doors/doors';
import { stepReach, tagUnder } from '@web/game/floors';
import { hillsOf } from '@web/game/hill/hills';
import { HillRules } from '@web/game/hill/rules';
import { Player } from '@web/game/player';
import * as Sim from '@web/game/sim-math';
import { noteSoloDeath, setSoloPlace, soloSpawn, spawnYaw } from '@web/game/spawns';
import type { InputState, Vec3 } from '@web/game/types';
import { swimIn } from '@web/game/water/medium';
import { mediumAt } from '@web/game/water/pool';
import { secondsSinceWet, tideAt } from '@web/game/water/tide';
import { atTime, dice, Hash, Tape } from './vectors-kit';

const MS = TICK_DT * 1000;
const v3 = (p: Vec3) => [p.x, p.y, p.z];
type Walk = { seed: number; at: Vec3; ticks: number; ms?: number; goal?: Vec3; yaw?: number; idle?: boolean };
type Seen = Record<string, number>;

// Somebody mashing keys; with a `goal`, running at it; `idle`, standing there.
function walk(map: ArenaMap, w: Walk, seen: Seen) {
  const roll = dice(w.seed);
  const p = new Player(w.at);
  const tape = new Tape(16, 250);
  let [keys, pitch, turn, rise, held] = [1, 0, 0, 0, 0];
  if (w.yaw !== undefined) p.yaw = w.yaw;
  if (w.goal) p.yaw = Sim.atan2(w.at.x - w.goal.x, w.at.z - w.goal.z);
  for (let t = 0; t < w.ticks; t++) {
    let edges = 0;
    if (w.idle) keys = 0;
    else if (w.goal) edges = (roll() < 0.02 ? 16 : 0) | (roll() < 0.01 ? 32 : 0);
    else {
      if (roll() < 0.05) keys = Math.floor(roll() * 16);
      if (roll() < 0.06) {
        turn = (roll() - 0.5) * 0.3;
        rise = (roll() - 0.6) * 0.12;
      }
      edges = (roll() < 0.09 ? 16 : 0) | (roll() < 0.15 ? 32 : 0) | (roll() < 0.05 ? 64 : 0);
      // Jump is held now and then, which hops, and swims up.
      if (roll() < 0.04) held ^= 128;
    }
    p.yaw += turn;
    pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, pitch + rise));
    p.pitch = pitch;
    p.holdToHop = t % 1000 < 700;
    const bits = keys | edges | held;
    p.medium = swimIn(mediumAt(map, (w.ms ?? 0) + t * MS));
    p.step(
      {
        forward: !!(bits & 1), back: !!(bits & 2), left: !!(bits & 4), right: !!(bits & 8),
        jumpPressed: !!(bits & 16), dashPressed: !!(bits & 32), boostPressed: !!(bits & 64), jump: !!(bits & 128),
      } as InputState,
      TICK_DT, map, t % 900 > 889,
    );
    const e = p.events;
    const says = { ...e, belt: p.floor !== null, slid: e.stepped < 0, door: e.door !== null };
    for (const k of Object.keys(seen)) if (says[k as keyof typeof says]) seen[k]++;
    const flags = [p.onGround, e.jumped, e.airJumped, e.wallJumped, e.boosted, e.dashed, e.landed, p.boostInRange, e.leapt, e.door !== null];
    tape.step([...v3(p.pos), ...v3(p.vel), p.yaw, flags.reduce((s, on, i) => s | (on ? 1 << i : 0), 0), e.stepped, e.landed ? e.impactSpeed : 0, p.floor?.x ?? 0, p.floor?.z ?? 0]);
  }
  const { at, goal, ...rest } = w;
  return { ...rest, at: v3(at), goal: goal ? v3(goal) : undefined, ...tape.end };
}

function walksOf(id: string, map: ArenaMap, m: number) {
  let seed = 1000 + m * 1000;
  const seen: Seen = { jumped: 0, airJumped: 0, wallJumped: 0, boosted: 0, dashed: 0, landed: 0 };
  const walks = [walk(map, { seed: seed++, at: map.spawn, ticks: 2000 }, seen)];
  for (const s of map.spawns.slice(0, 4)) walks.push(walk(map, { seed: seed++, at: s, ticks: 1000 }, seen));
  // At every low ledge from all four sides.
  const ledges: Seen = { stepped: 0 };
  for (const b of map.boxes.filter((b) => b.max.y > 0.1 && b.max.y <= 0.5)) {
    const c = { x: (b.min.x + b.max.x) / 2, y: 0.01, z: (b.min.z + b.max.z) / 2 };
    const [x, z] = [(b.max.x - b.min.x) / 2 + 1.5, (b.max.z - b.min.z) / 2 + 1.5];
    for (const [dx, dz] of [[x, 0.3], [-x, 0.2], [0.1, z], [0.2, -z]])
      walks.push(walk(map, { seed: seed++, at: { x: c.x + dx, y: c.y, z: c.z + dz }, ticks: 70, goal: c }, ledges));
  }
  const w = map.water;
  if (w) {
    // A whole tide for somebody who does not get out, and short ones from everywhere at any time.
    Object.assign(seen, { leapt: 0 });
    const roll = dice(seed);
    for (let i = 0; i < 24; i++) {
      const at = { x: w.x0 + roll() * (w.x1 - w.x0), y: 1.5 + roll() * 7, z: w.z0 + roll() * (w.z1 - w.z0) };
      walks.push(walk(map, { seed: seed++, at, ticks: 600, ms: Math.floor(roll() * 90_000), idle: i % 8 === 7 }, seen));
    }
    walks.push(walk(map, { seed: seed++, at: { x: w.well.x, y: 3, z: w.well.z }, ticks: 5000 }, seen));
  }
  if (map.doors) {
    Object.assign(seen, { door: 0 });
    for (const { from } of doorWays(map)) {
      const o = outward(from);
      for (const aside of [-0.9, 0, 0.7]) {
        const at = { x: from.x + o.x * 4 + o.z * aside, y: from.y + 0.01, z: from.z + o.z * 4 + o.x * aside };
        walks.push(walk(map, { seed: seed++, at, ticks: 150, goal: { x: from.x + o.z * aside * 0.5, y: from.y, z: from.z + o.x * aside * 0.5 } }, seen));
      }
    }
  }
  const belts = map.boxes.filter((b) => b.carry);
  if (belts.length) {
    Object.assign(seen, { belt: 0, slid: 0 });
    for (const [i, b] of belts.entries()) {
      if (i % 9 > 2) continue;
      const at = { x: (b.min.x + b.max.x) / 2, y: b.max.y + 0.05, z: (b.min.z + b.max.z) / 2 };
      walks.push(walk(map, { seed: seed++, at, ticks: 300, idle: i % 3 < 2 }, seen));
    }
  }
  for (const [k, n] of Object.entries(seen)) if (!n) throw new Error(`${id}: the walks never ${k}`);
  return { walks, stepped: ledges.stepped };
}

// Questions with one answer each, asked at random. Only the answers' hash is kept.
function answersOf(map: ArenaMap, seed: number) {
  const roll = dice(seed);
  const b = map.bounds;
  const within = (slack = 0): Vec3 => ({
    x: b.min.x - slack + roll() * (b.max.x - b.min.x + 2 * slack), y: roll() * 16, z: b.min.z - slack + roll() * (b.max.z - b.min.z + 2 * slack),
  });
  const rays = new Hash();
  for (let i = 0; i < 400; i++) {
    const o = map.spawns[Math.floor(roll() * map.spawns.length)];
    const [a, up] = [roll() * 6.25, (roll() - 0.5) * 2];
    const from = { x: o.x, y: o.y + 1.6, z: o.z };
    const dir = { x: Sim.cos(a) * Sim.cos(up), y: Sim.sin(up), z: Sim.sin(a) * Sim.cos(up) };
    let best = RAIL_RANGE;
    for (const box of map.boxes) {
      const t = rayAabb(from, dir, box);
      if (t !== null && t > 0 && t < best) best = t;
    }
    rays.add(best);
  }
  const floors = new Hash();
  for (let i = 0; i < 2000; i++) {
    const box = map.boxes[Math.floor(roll() * map.boxes.length)];
    const at = { x: box.min.x + roll() * (box.max.x - box.min.x), y: box.max.y + (roll() - 0.3) * 0.4, z: box.min.z + roll() * (box.max.z - box.min.z) };
    const c = carriedAt(map.boxes, at);
    floors.add(c?.x ?? 0, c?.z ?? 0, tagUnder(map, at).length, stepReach(map, at, 20, roll() * 30));
  }
  const tide = new Hash();
  const w = map.water;
  for (let i = 0; w && i < 1000; i++) {
    const t = tideAt(w.tide, roll() * 400_000);
    tide.add(t.level, t.rate, t.t, ['high', 'drain', 'low', 'warn', 'rise'].indexOf(t.phase), secondsSinceWet(w.tide, roll() * 200_000, roll() * 7));
  }
  const doors = new Hash();
  let through = 0;
  const ways = doorWays(map);
  for (let i = 0; ways.length && i < 2000; i++) {
    const near = (w: (typeof ways)[number]['from']): Vec3 => ({ x: w.x + (roll() - 0.5) * 5, y: w.y + (roll() - 0.3) * 3, z: w.z + (roll() - 0.5) * 5 });
    const way = ways[Math.floor(roll() * ways.length)];
    const [from, to, slack, f] = [near(way.from), near(way.to), roll() * 0.5, roll()];
    const t = transit(map, from, to, slack);
    if (t) through++;
    doors.add(t ? ways.indexOf(t.way) : -1, ...(t ? [t.t, ...v3(t.moved), ...v3(t.at), ...v3(t.out)] : []));
    const p = between(map, { ...from, yaw: roll() * 9 - 4 }, { ...to, yaw: roll() * 9 - 4 }, f);
    doors.add(...(p ? [p.x, p.y, p.z, p.yaw] : [0]));
  }
  if (ways.length && through < 200) throw new Error(`only ${through} went through a door`);
  // Comings back, one a second, with a mode that has something against some of the places.
  const spawns = new Hash();
  const yaws = new Hash().add(...map.spawns.map((s) => spawnYaw(map, s)), ...map.spawns.slice(0, 3).map((s) => spawnYaw(map, { x: s.x + 1, y: s.y, z: s.z - 0.5 })));
  let ms = 1000;
  withChance(roll, () => atTime(() => ms, () => {
    for (let i = 0; i < 120; i++, ms += MS * 40) {
      const people = Array.from({ length: 1 + Math.floor(roll() * 9) }, () => ({ pos: map.spawns[Math.floor(roll() * map.spawns.length)], yaw: roll() < 0.5 ? null : roll() * 7 - 3.5 }))
        .map(({ pos, yaw }) => ({ pos: { x: pos.x + (roll() - 0.5) * 16, y: pos.y, z: pos.z + (roll() - 0.5) * 16 }, yaw }));
      const foes = people.filter(() => roll() < 0.7);
      const places = map.spawns.map(() => ({ shut: roll() < 0.5, cost: roll() * 30 }));
      setSoloPlace(i % 3 ? null : () => (k: number) => places[k]);
      if (roll() < 0.5) noteSoloDeath(map, within());
      spawns.add(...v3(soloSpawn(map, foes, people.map((p) => p.pos))));
    }
    setSoloPlace(null);
  }));
  return { seed, rays: rays.hex, floors: floors.hex, tide: tide.hex, doors: doors.hex, spawns: spawns.hex, yaws: yaws.hex };
}

// Five minutes on and about the hills, in teams and without.
function hillOf(id: string, seed: number, teams: boolean) {
  const hills = hillsOf(id);
  if (!hills.length) return undefined;
  const roll = dice(seed);
  const tape = new Tape(64, 1e9);
  const kinds = ['taken', 'lost', 'contested', 'point', 'next', 'moved'];
  let points = 0;
  withChance(roll, () => {
    const rules = new HillRules(hills, 0);
    const people = Array.from({ length: 6 }, (_, i) => ({ id: i, hill: 0, off: 1, up: true }));
    for (let t = 1; t <= 64 * 300; t++) {
      for (const p of people) {
        if (roll() < 0.004) p.hill = Math.floor(roll() * hills.length);
        if (roll() < 0.006) p.off = roll() * 1.7;
        if (roll() < 0.002) p.up = !p.up;
      }
      const up = people.filter((p) => p.up).map((p) => {
        const h = hills[p.hill];
        return { id: `${p.id}`, side: `${teams ? p.id % 2 : p.id}`, pos: { x: h.x + (h.w / 2) * p.off, y: h.y + p.off, z: h.z } };
      });
      const events = rules.step(t * MS, MS, up);
      const n = (s: string | null) => (s === null ? -1 : Number(s));
      tape.step([
        rules.at, rules.next, rules.movesAt, n(rules.holder), n(rules.side), n(rules.rival), Number(rules.contested), Number(rules.showsNext), rules.held,
        ...rules.on.map(Number), ...events.map((e) => kinds.indexOf(e.kind)),
      ]);
      points += events.filter((e) => e.kind === 'point').length;
    }
  });
  if (points < 20) throw new Error(`${id}: ${points} points on the hill`);
  return { seed, teams, points, ...tape.end };
}

export function movesOf() {
  let stepped = 0;
  const maps = MAPS.map(({ id, map }, m) => {
    const moved = walksOf(id, map, m);
    stepped += moved.stepped;
    return { map: id, walks: moved.walks, answers: answersOf(map, 77 + m), hills: [hillOf(id, 500 + m, false), hillOf(id, 600 + m, true)].filter(Boolean) };
  });
  if (stepped < 10) throw new Error(`only ${stepped} ledges walked onto`);
  const ticks = maps.reduce((n, m) => n + m.walks.reduce((n, w) => n + w.steps, 0), 0);
  return { maps, ticks, stepped };
}
