// What the web's own Drive-in answered to this and that, for the tests of crates/plaza: where the
// residents are, where the pictures are taken from, how the reels turn, where a battle has room.
import { writeFileSync } from 'node:fs';
import { beatAt, pushAt, spunAt } from '@web/game/hub/battle-beats';
import { deckOf, reelsOf } from '@web/game/hub/battle-reel';
import { BattleStands, groundFor } from '@web/game/hub/battle-stand';
import { carShot, spotBefore } from '@web/game/hub/car-view';
import { seatBefore } from '@web/game/hub/corner';
import { Crowd } from '@web/game/hub/crowd';
import { Facing } from '@web/game/hub/facing';
import { Day, lookRound } from '@web/game/hub/habits';
import { Pair } from '@web/game/hub/pair';
import type { HubBattleSeen } from '@web/game/hub/protocol';
import { seatShot } from '@web/game/hub/seating';
import { Shoulder } from '@web/game/hub/shoulder';
import type { Shot } from '@web/game/hub/trade-view';
import { PLAZA } from '@web/game/maps/plaza';
import type { Vec3 } from '@web/game/types';
import { exportSample } from './plaza-sample';
import { folk } from './plaza-words';

const at = (p: Vec3) => [p.x, p.y, p.z];
const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });
const shot = (s: Shot) => [...at(s.at), s.yaw, s.pitch, s.fov];
const dt = 1 / 60, WIDE = 16 / 9;

export async function exportPlazaVectors(root: string): Promise<string> {
  const hub = PLAZA.hub!, boxes = PLAZA.boxes;
  const { greeting: _, watching: __, ...rest } = folk();
  const days = hub.residents.map((r) => {
    const day = new Day(r), steps = (day as unknown as { steps: { motion: unknown }[] }).steps;
    const numbers = new Map(steps.map((s, i) => [s.motion, rest.days[hub.residents.indexOf(r)][i].motion]));
    return [0, 3.3, 17.9, 61.2, 1234.5, 99_999.25].map((sec) => {
      const n = day.at(sec);
      return { sec, at: at(n.pos), yaw: n.yaw, motion: numbers.get(n.motion), since: n.since };
    });
  });

  // Two who trade, shake hands or battle: on the open lot, before a wall, one on the other.
  const pairs = ([[v(0, 0, 18), v(2.4, 0, 18.6), 'shake'], [v(-30.9, 0, -9), v(-30.9, 0, -9.1), 'shake'], [v(4, 0, -16), v(5.5, 0, -17), 'fight'], [v(-36, 0, 20.5), v(-34.2, 0, 20.8), 'fight']] as const).map(([me, them, what], i) => {
    const pair = new Pair();
    pair.begin('them', 0.4, 2);
    const from: Shot = { at: v(me.x + 0.5, me.y + 1.9, me.z + 2.2), yaw: 0.2, pitch: -0.1, fov: 60 };
    const mid = v((me.x + them.x) / 2, 0, (me.z + them.z) / 2);
    const ground = groundFor({ at: mid, yaw: Math.atan2(me.x - them.x, me.z - them.z) }, boxes);
    const seen = [];
    for (let f = 0; f < 700; f++) {
      if (f === 90) { if (what === 'shake') pair.shake(boxes); else pair.fight(ground, i % 2 === 0); }
      if (f === 300 && what === 'fight') pair.call('won', 'lost', 'won');
      if (f === 420) pair.over();
      pair.step(me, f < 500 ? them : null, dt, boxes);
      const s = pair.place(from, boxes, WIDE, dt);
      if (f % 50 === 20) seen.push({ me: at(pair.me), them: at(pair.them), yaw: [pair.myYaw, pair.theirYaw], pose: [pair.pose, pair.theirPose], shot: shot(s) });
    }
    return { me: at(me), them: at(them), what, ground: ground && { a: at(ground.a), b: at(ground.b) }, seen };
  });

  const seats = hub.seats!.map((s) => shot(seatShot(s, boxes)));
  const cars = hub.stalls.map((s) => shot(carShot(s, boxes, WIDE).shot));
  const before = [[-1.6, 22, 0.2], [-15, 20, 3], [-15.7, 31, 3.1], [-12.4, 25.2, 0], [-9, 30.4, 2.9], [0, 0, 0]].map(([x, z, yaw]) => [x, z, yaw, spotBefore(v(x, 0, z), yaw, hub.stalls, null)]);
  const sit = [[-39.9, -24.4, 1.4], [-34.4, -23, -1.5], [-37.2, -17, 0], [-37.2, -22.2, 0.1], [-30, 0, 0]].map(([x, z, yaw]) => [x, z, yaw, seatBefore(v(x, 0, z), yaw, hub.seats!, new Map(), boxes, null)]);

  // Over the shoulder, along a wall and round a car.
  const shoulder = new Shoulder();
  shoulder.on = true;
  const path = [];
  for (let f = 0; f < 400; f++) {
    const eye = v(-20 + f * 0.05, 1.6, 17 + Math.sin(f / 40) * 2), yaw = 0.5 + f * 0.01, pitch = Math.sin(f / 50) * 0.5;
    shoulder.place(eye, v(3, 0, Math.cos(f / 40) * 3), yaw, pitch, dt, boxes, f > 200 && f < 300);
    if (f % 25 === 0) path.push({ f, at: at(shoulder.at), seen: shoulder.seen });
  }

  const facing = new Facing();
  const people = [v(0, 0, 16), v(0.9, 0, 15.6), v(-1.2, 0, 14)].map((pos, i) => ({ id: `p${i}`, name: `p${i}`, bot: i === 2, pos }));
  const faced = Array.from({ length: 240 }, (_, f) => facing.update(v(0, 0, 18.4), v(0.3, 1.9, 20), 0.5 - f * 0.005, -0.1, people, boxes, dt)?.id ?? null).filter((_, f) => f % 10 === 0);

  const battles = [1, 77, 4242, 90_001].map((id) => ({
    id,
    deck: deckOf(id, 'hat').map((c) => c.def.id),
    reels: [0, 1, 4].map((round) => {
      const r = reelsOf(id, round);
      return (['a', 'b'] as const).map((e) => ({ from: r[e].from, out: r[e].out, at: [0, 0.3, 0.9, 1.7, 2.6, 3.4, 4].map((t) => r[e].spin.at(t)) }));
    }),
  }));
  const beats = [0, 1200, 2600, 4400, 4600, 6100, 8999, 13_600, 15_100, 16_900, 17_900].map((t) => {
    const b = beatAt(1000, 3, 1000 + t);
    return { t, round: b.round, since: b.t, known: b.known, counted: b.counted, called: b.called, takes: b.takes, arrives: b.arrives, push: pushAt(b), spun: spunAt(1000, 3, 1000 + t) };
  });

  // Somebody else's battle, as we see the two; and who comes to watch it.
  const seen = { id: 9, a: { id: 'a', name: 'a' }, b: { id: 'b', name: 'b' }, at: v(0, 0, 18.5), yaw: 0.7, caseId: 'hat', rounds: 3, startAt: 5000, drops: [] } as unknown as HubBattleSeen;
  const stands = new BattleStands();
  const stood = Array.from({ length: 90 }, () => stands.place('a', v(0.3, 0, 18.9), 0.2, new Map([[9, seen]]), 7000, boxes, dt)).filter((_, f) => f % 15 === 14).map((s) => ({ at: at(s!.pos), yaw: s!.yaw, pose: s!.pose }));
  const crowd = new Crowd(hub.residents);
  const watched = [];
  for (let f = 0; f < 2100; f++) {
    const sec = 50 + f * dt, clock = 5000 + f * dt * 1000;
    const show = { id: 9, at: seen.at, startAt: 5000, rounds: 3, clock, tiers: (['common', 'legendary', 'epic'] as const).slice(0, spunAt(5000, 3, clock)) };
    crowd.step(dt, sec, clock < 24_000 ? [show] : [], v(4, 2.4, 24), [v(1.3, 0, 19.7), v(-1.3, 0, 17.4), v(3, 0, 24)], boxes);
    if (f % 60 === 30) watched.push(hub.residents.map((_, i) => { const n = crowd.at(i, sec); return [...at(n.pos), n.yaw].map((x) => Number(x.toFixed(5))); }));
  }
  const look = [0.1, 0.5, 1.4, 2.5, 3.3, 4.6, 5.2].map((t) => [t, ...lookRound(t)]);

  const all = { boxes: boxes.map((b) => [...at(b.min), ...at(b.max)]), hidden: boxes.map((b) => b.tag === 'hidden'), days, pairs, seats, cars, before, sit, path, faced, battles, beats, stood, watched, look };
  const text = JSON.stringify(all, (_, x) => (typeof x === 'number' ? Number(x.toFixed(7)) : x));
  writeFileSync(`${root}/crates/plaza/tests/moments.json`, text);
  return `${(text.length / 1e3).toFixed(0)} kB of moments, ${await exportSample(root)}`;
}
