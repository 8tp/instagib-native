// What the web game's replays answer, for `crates/replay/tests/parity.rs`: which play is chosen, which
// moment is on screen when, where every camera stands, and a whole film of a made-up match.
import { writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { MAPS, type ArenaMap } from '@web/game/arena-map-data';
import { boardSpot, clearLine, leadIn, portraitSpot, room, shoulderView, victimView, type OutsideView } from '@web/game/replay-camera';
import { KillerCam } from '@web/game/replay-chase';
import { allPlays, pickPlay, shotFacts, type PlayKill, type TrackPoint } from '@web/game/replay-pick';
import { finalProgram, playProgram, type Program } from '@web/game/replay-program';
import { MatchRecorder, ReplayPlayer } from '@web/game/replay';
import type { RemotePlayer } from '@web/game/remote-player';
import type { ReplayPose } from '@web/game/replay-codec';
import type { Vec3 } from '@web/game/types';
import { dice } from './vectors-kit';

const v3 = (p: Vec3) => [p.x, p.y, p.z];
const view = (v: OutsideView | null) => v && [...v3(v.from), ...v3(v.to), ...v3(v.look), v.fov, v.rides ? 1 : 0];
const up = (p: Vec3, y: number): Vec3 => ({ x: p.x, y: p.y + y, z: p.z });

function somewhere(map: ArenaMap, roll: () => number): Vec3 {
  const s = map.spawns[Math.floor(roll() * map.spawns.length)];
  return { x: s.x + (roll() - 0.5) * 5, y: s.y + (roll() < 0.3 ? roll() * 3 : 0), z: s.z + (roll() - 0.5) * 5 };
}

// A walk in a circle round `c`, looking somewhere.
const path = (c: Vec3, t: number, k: number) => ({
  x: c.x + 2.5 * Math.sin(0.9 * t + k), y: c.y + Math.max(0, Math.sin(2.3 * t + k)) * 1.2, z: c.z + 2.5 * Math.cos(1.1 * t + k),
  yaw: 2 * Math.sin(0.7 * t + k) + k, pitch: 0.4 * Math.sin(1.3 * t + k),
});
const track = (c: Vec3, k: number): (TrackPoint & { yaw: number })[] => Array.from({ length: 50 }, (_, i) => ({ t: i / 30, ...path(c, i / 30, k) }));

function views(map: ArenaMap, roll: () => number) {
  const boxes = map.boxes;
  return Array.from({ length: 24 }, (_, i) => {
    const [a, b] = [somewhere(map, roll), somewhere(map, roll)];
    const wanted = roll() * 7 - 3.5;
    const spot = boardSpot(boxes, a, wanted);
    const portrait = portraitSpot(boxes, [a, b], i % 3 ? wanted : null, 3.4);
    const d = { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z };
    return {
      a: v3(a), b: v3(b), wanted,
      room: room(boxes, up(a, 1.1), d, 30), clear: clearLine(boxes, up(a, 1.6), up(b, 1.1)),
      board: spot && [...v3(spot.feet), spot.yaw, spot.dist],
      portrait: [...v3(portrait.feet), portrait.yaw],
      victim: view(victimView(boxes, a, b)), shoulder: view(shoulderView(boxes, a, b)),
      lead: leadIn(boxes, track(a, i), track(b, i + 1), 1.5, 0.55, 1.15),
      facts: Object.values(shotFacts({ boxes, t: 1.5, from: a, at: b, shooter: track(a, i), victim: track(b, i + 1) })),
    };
  });
}

// The killcam after one of them: they run on, some taunt, some die or leave.
function chase(map: ArenaMap, roll: () => number, calm: boolean) {
  const [me, them] = [somewhere(map, roll), somewhere(map, roll)];
  const [yaw, pitch, end, k] = [roll() * 6 - 3, roll() - 0.5, roll() < 0.3 ? 1 + roll() : 9, roll() * 6];
  const taunt = roll() < 0.4;
  const from = roll() < 0.9 ? up(them, 1.6) : null;
  const cam = new KillerCam(map.boxes, { eye: up(me, 1.6), yaw, pitch, fov: 75, from, hit: up(me, 1.5) }, calm);
  const lens: number[][] = [];
  const dt = 1 / 90;
  for (let i = 0; i < 90 * 2.6; i++) {
    const t = i * dt;
    const p = path(them, t, k);
    cam.update(dt, t > end + 0.5 ? null : { feet: p, yaw: p.yaw, alive: t < end, taunting: taunt && t > 1 });
    if (i % 6 === 0) lens.push([...v3(cam.at), cam.yaw, cam.pitch, cam.roll, cam.fov]);
  }
  return { me: v3(me), them: v3(them), yaw, pitch, end, k, taunt, calm, from: from !== null, lens };
}

function plays(roll: () => number) {
  const ids = ['a', 'b', 'c', 'd'];
  const kills: PlayKill[] = [];
  const hill = roll() < 0.3;
  for (let t = 0; t < 90; t += 0.4 + roll() ** 2 * 6) {
    const k = Math.floor(roll() * 4);
    kills.push({
      t, killerId: ids[k], victimId: ids[(k + 1 + Math.floor(roll() * 3)) % 4], headshot: roll() < 0.25, streakEnded: Math.floor(roll() * 12),
      shot: roll() < 0.9 ? { dist: roll() * 60, speed: roll() * 20, air: roll() * 3, victimSpeed: roll() * 18, victimAir: roll() * 3, flick: roll() * 150 } : undefined,
      hill: hill ? (['clear', 'hold', undefined] as const)[Math.floor(roll() * 3)] : undefined,
    });
  }
  kills[kills.length - 1].final = true;
  const best = pickPlay(kills)!;
  return {
    kills: kills.map((k) => [k.t, ids.indexOf(k.killerId), ids.indexOf(k.victimId), +k.headshot, k.streakEnded, k.shot ? Object.values(k.shot) : null, k.hill ?? null]),
    all: allPlays(kills).length, star: ids.indexOf(best.starId), times: best.kills.map((k) => k.t), score: best.score, good: best.good,
  };
}

function programs(roll: () => number) {
  const said = (p: Program) => ({ total: p.total, moving: p.moving, from: p.startT, to: p.endT, cut: p.cut, at: Array.from({ length: 40 }, (_, i) => p.at((p.total * i) / 39)) });
  return Array.from({ length: 30 }, (_, i) => {
    const kills = [20 + roll()];
    while (kills.length < 1 + (i % 6)) kills.push(kills[kills.length - 1] + 0.3 + roll() * 3.2);
    const [earliest, good, outside, most] = [roll() < 0.3 ? kills[0] - 0.6 : -Infinity, kills.length > 1 || roll() < 0.5, roll() < 0.6, roll() < 0.3 ? 3 : 5.8];
    return { kills, earliest: Number.isFinite(earliest) ? earliest : -1e9, good, outside, most, final: said(finalProgram(kills[0], earliest, outside)), play: said(playProgram(kills, earliest, good, outside, most)) };
  });
}

// Five people who walk in circles, shoot and fall, written down by the web's recorder and shown by its
// player, once as the final kill and once as the play.
function film(id: string, map: ArenaMap, seed: number) {
  const roll = dice(seed);
  const ids = ['bot-0', 'bot-1', 'bot-2', 'bot-3', 'you'];
  const homes = ids.map(() => somewhere(map, roll));
  const back = ids.map(() => -1); // when they are there again
  const dt = 1 / 64;
  const r = new MatchRecorder();
  for (const id of ids) r.ensureProfile({ id, name: id, kind: 'bot', hat: '', unusual: '', nameColor: '', team: null });
  const pose = (i: number, t: number): ReplayPose => ({ ...path(homes[i], t, i), visible: t >= back[i] });
  const events: unknown[] = [];
  let next = 1;
  const end = 44;
  r.localLag = 0.08;
  for (let n = 1; n <= end * 64; n++) {
    const t = n * dt;
    r.tick(dt, () => Object.fromEntries(ids.map((id, i) => [id, pose(i, t)])));
    if (t < next) continue;
    next = t + 0.5 + roll() * 2.2;
    const k = Math.floor(roll() * 5);
    const v = (k + 1 + Math.floor(roll() * 4)) % 5;
    if (t < back[k] || t < back[v]) continue;
    const delay = k === 4 ? 0 : roll() * 0.1;
    const hit = roll() < 0.7;
    const [from, at] = [up(pose(k, t), 1.6), pose(v, t)];
    r.logShot({ origin: from, end: hit ? up(at, 1) : up(at, 4), killerId: ids[k] }, delay);
    events.push([n, k, v, +hit, delay]);
    if (!hit) continue;
    r.logKill({ killerId: ids[k], victimId: ids[v], headshot: roll() < 0.3, killerName: '', victimName: '', st: Math.round(t * 1000), hit: { x: at.x + 0.2, y: at.y, z: at.z } }, delay);
    back[v] = t + 2.4;
  }
  const clips = { final: r.selectFinale()!, play: r.selectPlay(undefined, true)!, named: null as unknown };
  const some = r.kills.filter((k) => k.killerId === clips.play.starId).slice(-2);
  const named = { starId: some[0].killerId, times: some.map((k) => k.st! + 1) };
  clips.named = r.selectPlay(named, true) && named.times;
  const shown = (['final', 'play'] as const).map((what) => {
    const clip = clips[what];
    const said: unknown[] = [];
    const bodies = new Map<string, number[]>();
    const actor = (id: string) =>
      new Proxy({}, {
        get: (_, name) => (name === 'group' ? { visible: false, position: new THREE.Vector3() } : name === 'gunMuzzle' ? () => null
          : name === 'snap' ? (p: ReplayPose) => bodies.set(id, [p.x, p.y, p.z, p.yaw, p.pitch, +p.visible]) : () => {}),
        set: () => true,
      }) as unknown as RemotePlayer;
    const camera = new THREE.PerspectiveCamera();
    let now = 0;
    const player = new ReplayPlayer({
      scene: new THREE.Scene(), camera, botModel: null, map,
      spawnBeam: (_o, _e, id) => said.push([now, 'shot', ids.indexOf(id)]),
      spawnMuzzleFlash: () => {}, acquireActor: (id) => actor(id), releaseActor: () => {},
      spawnKillEffect: (at, _h, id) => said.push([now, 'kill', ids.indexOf(id), at.x, at.y - 0.9, at.z]),
      reducedEffects: () => false, onStarKill: (_h, chain) => said.push([now, 'chain', chain]), boxes: () => map.boxes,
    });
    const times = clip.kills.map((k) => k.t);
    const from = r.recordedFrom(times[0], clip.starId);
    player.start(clip, r, { outside: what === 'final' ? 'victim' : 'shoulder', program: (outside) => (what === 'final' ? finalProgram(times[0], from, outside) : playProgram(times, from, true, outside)) });
    const frames: unknown[] = [];
    for (let i = 0; i < 900 && !player.done; i++) {
      now = i;
      player.update(1 / 75);
      if (player.done) break;
      if (i % 9 !== 0) continue;
      const d = camera.getWorldDirection(new THREE.Vector3());
      frames.push({ n: i, t: player.at, outside: player.isOutside, frozen: player.isFrozen, slow: player.isSlow, fx: player.fxRate, left: player.wallRemaining,
        lens: [camera.position.x, camera.position.y, camera.position.z, d.x, d.y, d.z], fov: player.fov, bodies: [...bodies].map(([id, p]) => [ids.indexOf(id), ...p]) });
    }
    return { star: ids.indexOf(clip.starId), times, from, frames, said };
  });
  return { map: id, homes: homes.map(v3), ticks: end * 64, events, frames: r.frames.length, kills: r.kills.length, named: [ids.indexOf(named.starId), clips.named], final: shown[0], play: shown[1] };
}

const round = (_: string, v: unknown) => (typeof v === 'number' && !Number.isInteger(v) ? +v.toPrecision(12) : v);

export function exportFilms(root: string): string {
  const roll = dice(11);
  const some = ['causeway', 'nuketown', 'backrooms'].map((id) => MAPS.find((m) => m.id === id)!);
  const films = {
    maps: some.map((m) => ({ map: m.id, views: views(m.map, roll), chases: Array.from({ length: 8 }, (_, i) => chase(m.map, roll, i % 4 === 3)) })),
    plays: Array.from({ length: 12 }, () => plays(roll)),
    programs: programs(roll),
    films: some.flatMap((m, i) => [film(m.id, m.map, 20 + i), film(m.id, m.map, 40 + i)]),
  };
  const text = JSON.stringify(films, round);
  writeFileSync(`${root}/crates/replay/tests/films.json`, text);
  return `${some.length} maps, ${films.films.length} films, ${Math.round(text.length / 1000)} kB`;
}
