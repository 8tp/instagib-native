// What the web game's own code answers, for the tests of `crates/sim` and `crates/net`.
import { writeFileSync, mkdirSync } from 'node:fs';
import { MAPS } from '@web/game/arena-map-data';
import { rayAabb } from '@web/game/collision';
import { PITCH_LIMIT, RAIL_RANGE, TICK_DT } from '@web/game/constants';
import { decodeState, encodePosTick, encodeState, encodeStateSeats, toView } from '@web/game/netcodec';
import { NATIVE_MAPS } from './names';
import { Player } from '@web/game/player';
import type { ArenaMap } from '@web/game/arena-map-data';
import type { InputState, Vec3 } from '@web/game/types';

const TICKS = 2000;

// mulberry32: the same numbers every time.
function dice(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function exportVectors(root: string): string {
  let stepped = 0;
  const maps = MAPS.filter(({ id }) => NATIVE_MAPS.includes(id));
  const box = (b: any) => [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
  // Somebody mashing keys, or, with a `goal`, running straight at it.
  const walk = (map: ArenaMap, spawn: Vec3, ticks: number, roll: () => number, seen: Record<string, number>, goal?: Vec3) => {
    const p = new Player(spawn);
    const input: number[][] = [];
    const states: number[][] = [];
    let [keys, yaw, pitch, turn, rise, held] = [1, 0, 0, 0, 0, 0];
    if (goal) yaw = Math.atan2(spawn.x - goal.x, spawn.z - goal.z);
    for (let t = 0; t < ticks; t++) {
      let edges = 0;
      if (goal) {
        if (roll() < 0.02) edges = 16;
      } else {
        if (roll() < 0.05) keys = Math.floor(roll() * 16);
        if (roll() < 0.06) [turn, rise] = [(roll() - 0.5) * 0.3, (roll() - 0.6) * 0.12];
        edges = (roll() < 0.09 ? 16 : 0) | (roll() < 0.15 ? 32 : 0) | (roll() < 0.05 ? 64 : 0);
        // Jump is held now and then, which hops.
        if (roll() < 0.04) held ^= 128;
      }
      yaw += turn;
      pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, pitch + rise));
      p.holdToHop = t % 1000 < 700;
      const bits = keys | edges | held | (p.holdToHop ? 256 : 0);
      [p.yaw, p.pitch] = [yaw, pitch];
      p.step(
        {
          forward: !!(bits & 1), back: !!(bits & 2), left: !!(bits & 4), right: !!(bits & 8),
          jumpPressed: !!(bits & 16), dashPressed: !!(bits & 32), boostPressed: !!(bits & 64), jump: !!(bits & 128),
        } as InputState,
        TICK_DT, map,
      );
      const e = p.events;
      for (const k of Object.keys(seen)) if (e[k as keyof typeof e]) seen[k]++;
      input.push([bits, yaw, pitch]);
      const flags = [p.onGround, e.jumped, e.airJumped, e.wallJumped, e.boosted, e.dashed, e.landed, p.boostInRange];
      states.push([p.pos.x, p.pos.y, p.pos.z, p.vel.x, p.vel.y, p.vel.z, flags.reduce((s, f, i) => s | (f ? 1 << i : 0), 0), e.stepped]);
    }
    return { spawn: [spawn.x, spawn.y, spawn.z], input, states };
  };
  const moves = maps.map(({ id, map }, m) => {
    const roll = dice(1000 + m);
    const seen: Record<string, number> = { jumped: 0, airJumped: 0, wallJumped: 0, boosted: 0, dashed: 0, landed: 0 };
    const walks = [walk(map, map.spawn, TICKS, roll, seen)];
    for (const [k, n] of Object.entries(seen)) if (!n) throw new Error(`${id}: the walk never ${k}`);
    // At every low ledge from all four sides.
    const ledges = { stepped: 0 };
    for (const b of map.boxes.filter((b) => b.max.y > 0.1 && b.max.y <= 0.5)) {
      const c = { x: (b.min.x + b.max.x) / 2, y: 0.01, z: (b.min.z + b.max.z) / 2 };
      const [x, z] = [(b.max.x - b.min.x) / 2 + 1.5, (b.max.z - b.min.z) / 2 + 1.5];
      for (const [dx, dz] of [[x, 0.3], [-x, 0.2], [0.1, z], [0.2, -z]])
        walks.push(walk(map, { x: c.x + dx, y: c.y, z: c.z + dz }, 70, roll, ledges, c));
    }
    stepped += ledges.stepped;
    const rays = Array.from({ length: 300 }, () => {
      const o = map.spawns[Math.floor(roll() * map.spawns.length)];
      const [a, b] = [roll() * Math.PI * 2, (roll() - 0.5) * 2];
      const from = { x: o.x, y: o.y + 1.6, z: o.z };
      const dir = { x: Math.cos(a) * Math.cos(b), y: Math.sin(b), z: Math.sin(a) * Math.cos(b) };
      let best = RAIL_RANGE;
      for (const box of map.boxes) {
        const t = rayAabb(from, dir, box);
        if (t !== null && t > 0 && t < best) best = t;
      }
      return [from.x, from.y, from.z, dir.x, dir.y, dir.z, best];
    });
    return { map: id, boxes: map.boxes.map(box), walks, rays };
  });

  if (stepped < 10) throw new Error(`only ${stepped} ledges walked onto`);

  const hex = (b: Uint8Array) => Buffer.from(b).toString('hex');
  const roll = dice(7);
  const wide = (k: number) => (roll() - 0.5) * k;
  const codec = {
    states: Array.from({ length: 80 }, (_, i) => {
      const players = Array.from({ length: i % 9 }, (_, k) => ({
        id: `p${k}${Math.floor(roll() * 1e9).toString(36)}`,
        x: wide(90), y: roll() * 20, z: wide(90), yaw: wide(20), pitch: wide(3),
        frags: Math.floor(roll() * 40), deaths: Math.floor(roll() * 40),
        invulnMs: Math.floor(roll() * 1500), ping: Math.floor(roll() * 200), seat: k * 31 + (i % 7),
      }));
      const long = i < 40;
      const bytes = (long ? encodeState : encodeStateSeats)(1.7e12 + i * 15.625, players, i % 3 ? 0 : 1.7e12);
      // One of them has no name yet.
      const seats = new Map(players.filter((_, k) => k !== 5).map((p) => [p.seat, p.id]));
      return { hex: hex(bytes), seats: long ? [] : [...seats], is: decodeState(toView(bytes), seats) };
    }),
    uploads: Array.from({ length: 40 }, (_, i) => {
      const v = [wide(90), roll() * 20, wide(90), wide(20), wide(3), Math.floor(roll() * 4e9), i % 2];
      return { is: v, hex: hex(encodePosTick(v[0], v[1], v[2], v[3], v[4], v[5], v[6])) };
    }),
  };
  mkdirSync(`${root}/crates/sim/tests`, { recursive: true });
  mkdirSync(`${root}/crates/net/tests`, { recursive: true });
  writeFileSync(`${root}/crates/sim/tests/moves.json`, JSON.stringify(moves));
  writeFileSync(`${root}/crates/net/tests/codec.json`, JSON.stringify(codec));
  return `${moves.length} walks of ${TICKS} ticks, ${stepped} ledges`;
}
