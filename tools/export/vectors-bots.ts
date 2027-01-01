// Whole matches of the web game's own bots, for `crates/bots/tests/parity.rs`. The brains are the web's;
// what `bots.ts` and `game.ts` do around them is here line by line, for those want a canvas.
//
// With `game` in the game's own order: the bots, the hill, and then the player's shot, which counts for
// nothing on the hill; and whoever is shot has their next spot at once. Without it the player shoots
// first and comes back later somewhere else. A brain cannot tell, and the `RARE` ones were found so.
import { MAPS, type ArenaMap } from '@web/game/arena-map-data';
import { BotBrain, type BotObjective, type BotShot, type BotTarget } from '@web/game/bot-brain';
import { nextBot } from '@web/game/bot-looks';
import { navFor, pickSpawnPoint } from '@web/game/bot-nav';
import { random, withChance } from '@web/game/chance';
import { rayAabb } from '@web/game/collision';
import { BOT_RESPAWN_DELAY, EYE_HEIGHT, HIT_HEIGHT, HIT_RADIUS, KILLCAM_DURATION_SEC, RAIL_RANGE, TICK_DT } from '@web/game/constants';
import { hillGoal } from '@web/game/hill/bots';
import { hillsOf } from '@web/game/hill/hills';
import { HillRules } from '@web/game/hill/rules';
import { hillSpawns } from '@web/game/hill/spawning';
import { Player } from '@web/game/player';
import { mayGloat, tauntSec } from '@web/game/replay-clock';
import * as Sim from '@web/game/sim-math';
import { noteSoloDeath, setSoloPlace, soloSpawn } from '@web/game/spawns';
import type { InputState, Vec3 } from '@web/game/types';
import { swimIn } from '@web/game/water/medium';
import { SWIM } from '@web/game/water/physics';
import { depthAt, mediumAt } from '@web/game/water/pool';
import { Vector3 } from 'three';
import { atTime, dice, Tape } from './vectors-kit';

const MS = TICK_DT * 1000;
const DEAD_SEC = 2;
const SAFE_SEC = 1.5;
const v3 = (p: Vec3) => [p.x, p.y, p.z];

// `ms`: how long the match has been going on when it begins, for the tide.
export type Match = { map: string; seed: number; levels: number[]; ticks: number; teams?: boolean; hill?: boolean; ms?: number; game?: boolean };

type Bot = { id: string; brain: BotBrain; name: string; alive: boolean; timer: number; objective: BotObjective | null; tauntLeft: number; standing: boolean; taunts: number; frags: number; deaths: number };

// `bots.ts`, `Bot.step` and `updateHat`.
function stepBot(b: Bot, map: ArenaMap, enemies: BotTarget[], frozen: boolean, ms: number): BotShot | null {
  const think = (): BotShot | null => {
    if (frozen) {
      b.brain.freeze();
      return null;
    }
    if (!b.alive) {
      b.timer -= TICK_DT;
      if (b.timer <= 0) {
        const others = enemies.filter((e) => e.id !== b.id);
        const foes = others.filter((e) => b.brain.team == null || e.team !== b.brain.team);
        b.brain.respawn(soloSpawn(map, foes.map((e) => ({ pos: e.pos, yaw: null })), others.map((e) => e.pos)), map);
        b.alive = true;
      }
      return null;
    }
    b.brain.medium = mediumAt(map, ms);
    b.brain.objective = b.objective;
    const shot = b.brain.step(TICK_DT, map, enemies);
    if (b.brain.takeTaunt()) b.standing = taunt(b);
    return shot;
  };
  const shot = think();
  if (b.tauntLeft > 0) {
    b.tauntLeft -= TICK_DT;
    if (b.standing && !b.brain.resting) b.tauntLeft = 0;
    if (b.tauntLeft <= 0 || !b.alive) b.standing = false;
  }
  return shot;
}

function taunt(b: Bot): boolean {
  if (!b.alive || !b.brain.onGround || b.tauntLeft > 0) return false;
  b.tauntLeft = Math.min(tauntSec(undefined), 2.6);
  b.taunts++;
  return true;
}

const box = (p: Vec3) => ({ min: { x: p.x - HIT_RADIUS, y: p.y, z: p.z - HIT_RADIUS }, max: { x: p.x + HIT_RADIUS, y: p.y + HIT_HEIGHT, z: p.z + HIT_RADIUS } });

function play(m: Match, clock: { ms: number }) {
  const map = MAPS.find((e) => e.id === m.map)!.map;
  const roll = dice(m.seed + 1); // the player's own, so that the bots' stay theirs
  let me = new Player(map.spawn);
  const nav = navFor(map);
  const bots: Bot[] = [];
  const names = new Set<string>();
  m.levels.forEach((level, i) => {
    const spawn = pickSpawnPoint(map, [me.pos, ...bots.map((b) => b.brain.pos)]);
    const name = nextBot(names) ?? `Bot${i}`;
    names.add(name);
    const brain = new BotBrain(`bot-${i}`, spawn, level);
    brain.respawn(brain.pos, map);
    bots.push({ id: `bot-${i}`, brain, name, alive: true, timer: 0, objective: null, tauntLeft: 0, standing: false, taunts: 0, frags: 0, deaths: 0 });
  });
  const team = m.teams ? 0 : null;
  const first = Math.max(0, Math.ceil((bots.length + 1) / 2) - 1);
  bots.forEach((b, i) => { b.brain.team = m.teams ? (i < first ? 0 : 1) : null; });
  const rules = m.hill ? new HillRules(hillsOf(m.map), 0) : null;
  setSoloPlace(rules && ((on) => hillSpawns(on, rules.hill, rules.showsNext ? rules.hills[rules.next] : null)));
  const side = (id: string, t: number | null) => (m.teams && t !== null ? String(t) : id);

  const tape = new Tape(64, 1600);
  const seen = { shots: 0, kills: 0, mine: 0, deaths: 0, swam: 0, doors: 0, engaged: 0, gloats: 0, points: 0, moves: 0, traded: 0 };
  let [keys, turn, dead, safe, wait, now, score] = [1, 0, 0, SAFE_SEC, 2, 0, 0];

  const fell = (b: Bot) => {
    b.alive = false;
    b.timer = BOT_RESPAWN_DELAY;
    b.deaths++;
    noteSoloDeath(map, b.brain.pos);
  };
  const wall = (o: Vec3, d: Vec3) => {
    let t = RAIL_RANGE;
    for (const b of map.boxes) {
      const at = rayAabb(o, d, b);
      if (at !== null && at > 0 && at < t) t = at;
    }
    return t;
  };
  const along = (o: Vec3, d: Vec3, t: number) => ({ x: o.x + d.x * t, y: o.y + d.y * t, z: o.z + d.z * t });
  const hear = (from: Vec3, to: Vec3, id: string, t: number | null) => {
    for (const b of bots) if (b.alive) b.brain.hearShot(from, to, id, t);
  };

  const shoot = (shots: Bot[]) => {
    wait = 1.2 + roll();
    const foes = bots.filter((b) => b.alive && (team === null || b.brain.team !== team));
    const far = (b: Bot) => Sim.hypot(b.brain.pos.x - me.pos.x, b.brain.pos.y - me.pos.y, b.brain.pos.z - me.pos.z);
    let near: Bot | null = null;
    for (const b of foes) if (!near || far(b) < far(near)) near = b;
    if (near) {
      const from = { x: me.pos.x, y: me.pos.y + EYE_HEIGHT, z: me.pos.z };
      const at = near.brain.pos;
      const wild = roll() < 0.5 ? 0 : 3;
      const d = { x: at.x - from.x + (roll() - 0.5) * wild, y: at.y + 1 - from.y + (roll() - 0.5) * wild, z: at.z - from.z + (roll() - 0.5) * wild };
      const len = Sim.hypot(d.x, d.y, d.z);
      const dir = { x: d.x / len, y: d.y / len, z: d.z / len };
      const reach = wall(from, dir);
      const hit = rayAabb(from, dir, box(at));
      hear(from, along(from, dir, reach), 'player', team);
      if (hit !== null && hit > 0 && hit < reach) {
        fell(near);
        if (!m.game || !rules) score++;
        if (shots.includes(near)) seen.traded++;
        seen.mine++;
      }
    }
  };

  for (let t = 0; t < m.ticks; t++) {
    clock.ms += MS;
    const ms = (m.ms ?? 0) + t * MS;
    const frozen = t < 64;
    const says: number[] = [];
    // The player: runs about, and now and then at somebody, and shoots at the nearest.
    safe = Math.max(0, safe - TICK_DT);
    wait -= TICK_DT;
    const late = dead > 0;
    if (dead > 0) {
      dead -= TICK_DT;
      if (dead <= 0 && !m.game) {
        const foes = bots.filter((b) => b.alive && (team === null || b.brain.team !== team));
        const to = soloSpawn(map, foes.map((b) => ({ pos: b.brain.pos, yaw: b.brain.yaw + Math.PI })), bots.filter((b) => b.alive).map((b) => b.brain.pos));
        me = new Player(to);
        me.yaw = to.yaw;
        safe = SAFE_SEC;
      }
    }
    if (dead <= 0 && (m.game || !late)) {
      if (roll() < 0.03) keys = roll() < 0.7 ? 1 : Math.floor(roll() * 16);
      if (roll() < 0.04) turn = (roll() - 0.5) * 0.12;
      const edges = (roll() < 0.02 ? 16 : 0) | (roll() < 0.01 ? 32 : 0) | (roll() < 0.006 ? 64 : 0);
      me.yaw += turn;
      me.pitch = -0.4;
      me.medium = swimIn(mediumAt(map, ms));
      me.step({
        forward: !!(keys & 1), back: !!(keys & 2), left: !!(keys & 4), right: !!(keys & 8),
        jumpPressed: !!(edges & 16), dashPressed: !!(edges & 32), boostPressed: !!(edges & 64), jump: t % 200 < 60,
      } as InputState, TICK_DT, map, frozen);
      if (!m.game && !frozen && wait <= 0) shoot([]);
    }
    // `game.ts`, the bots' part of a step.
    const enemies: BotTarget[] = [];
    if (dead <= 0) enemies.push({ id: 'player', pos: { ...me.pos }, team, invuln: safe > 0 });
    for (const b of bots) if (b.alive) enemies.push({ id: b.id, pos: b.brain.pos, team: b.brain.team });
    const intents = bots.map((b) => ({ b, shot: stepBot(b, map, enemies, frozen, ms) }));
    for (const { b: by, shot } of intents) {
      if (!shot) continue;
      seen.shots++;
      const n = new Vector3(shot.dir.x, shot.dir.y, shot.dir.z).normalize();
      const [o, d] = [shot.origin, { x: n.x, y: n.y, z: n.z }];
      let reach = wall(o, d);
      let victim: Bot | 'player' | null = null;
      const t0 = by.brain.team;
      if (dead <= 0 && safe <= 0 && !(t0 != null && team === t0)) {
        const at = rayAabb(o, d, box(me.pos));
        if (at !== null && at > 0 && at < reach) [reach, victim] = [at, 'player'];
      }
      for (const b of bots) {
        if (!b.alive || b === by || (t0 != null && b.brain.team === t0)) continue;
        const at = rayAabb(o, d, box(b.brain.pos));
        if (at !== null && at > 0 && at < reach) [reach, victim] = [at, b];
      }
      const end = along(o, d, reach);
      hear(o, end, by.id, t0);
      says.push(bots.indexOf(by), ...v3(o), ...v3(shot.dir), ...v3(end), victim === null ? -1 : victim === 'player' ? 99 : bots.indexOf(victim));
      if (!victim) continue;
      seen.kills++;
      if (victim === 'player') {
        seen.deaths++;
        noteSoloDeath(map, me.pos);
        dead = m.game ? KILLCAM_DURATION_SEC : DEAD_SEC;
      } else fell(victim);
      if (!rules) by.frags++;
      const r = random();
      if (victim === 'player') {
        if (mayGloat(map.boxes, by.brain.pos, bots.filter((b) => b !== by && b.alive).map((b) => b.brain.pos), r)) {
          by.brain.gloat();
          seen.gloats++;
        }
        // (The game asks chance for this one first and then for that: to chance it is the same.)
        if (m.game) {
          const up = bots.filter((b) => b.alive);
          const foes = up.filter((b) => team === null || b.brain.team !== team);
          const to = soloSpawn(map, foes.map((b) => ({ pos: b.brain.pos, yaw: null })), up.map((b) => b.brain.pos));
          me.pos = { x: to.x, y: to.y, z: to.z };
          me.yaw = to.yaw;
          me.vel = { x: 0, y: 0, z: 0 };
          me.onGround = false;
          safe = KILLCAM_DURATION_SEC + SAFE_SEC;
        }
      } else if (r < 0.07) taunt(by);
    }
    if (rules && !frozen) {
      now += MS;
      const up = bots.filter((b) => b.alive).map((b) => ({ id: b.id, side: side(b.id, b.brain.team), pos: b.brain.pos }));
      if (dead <= 0) up.push({ id: 'you', side: side('you', team), pos: me.pos });
      for (const e of rules.step(now, MS, up)) {
        if (e.kind === 'moved') seen.moves++;
        if (e.kind !== 'point') continue;
        seen.points++;
        if (e.id === 'you') score++;
        else bots.find((b) => b.id === e.id)!.frags++;
      }
      for (const b of bots) b.objective = hillGoal(rules, now, { id: b.id, side: side(b.id, b.brain.team), pos: b.brain.pos });
    }
    if (m.game && dead <= 0 && !frozen && wait <= 0) shoot(intents.filter((i) => i.shot).map((i) => i.b));
    for (const b of bots) {
      const s = b.brain;
      const who = s.engagedId === null ? -1 : s.engagedId === 'player' ? 99 : Number(s.engagedId.slice(4));
      if (who >= 0) seen.engaged++;
      if (b.alive && depthAt(s.medium, s.pos) > SWIM.float) seen.swam++;
      says.push((b.alive ? 1 : 0) | (s.onGround ? 2 : 0) | (b.tauntLeft > 0 && b.alive ? 4 : 0), ...v3(s.pos), ...v3(s.vel), s.yaw, s.pitch, who);
    }
    tape.step([...says, ...v3(me.pos), dead > 0 ? 1 : 0]);
  }
  setSoloPlace(null);
  const ends = bots.map(({ brain: { stats: s }, ...b }) => ({
    name: b.name, score: [b.frags, b.deaths, b.taunts],
    stats: [s.shots, s.travOk, s.travFail, s.repaths, s.stuckSec, ...s.travOkKind, ...s.travFailKind],
  }));
  seen.doors = bots.reduce((n, b) => n + b.brain.stats.travOkKind[5], 0);
  const made = bots.reduce((n, b) => n + b.brain.stats.travOk, 0);
  if (process.env.LOUD) console.error(`${m.map.padEnd(14)} ${nav.nodes.length} nodes, ${bots.length} bots, made ${made}, ${Object.entries(seen).map(([k, n]) => `${k} ${n}`).join(', ')}`);
  return { ...m, score, bots: ends, ...tape.end };
}

const SKILLS = [-1, 0, 0.5, 1];
const MIXED = [1, 0.5, 0, -1, 1, 0.23, -0.65, 0.84];
const MINUTE = 60 * 64;

/**
 * Matches out of two million ticks of such that get to something rare, found by breaking the port there
 * on purpose: round, map, kind (0 each for himself, 1 teams, 2 the hill), ticks.
 */
const RARE: [number, string, number, number][] = [
  [5, 'nuketown', 0, 4480], // A third way to the same goal refused.
  [1, 'deepend', 0, 6912], // Swimming, and no closer for three seconds.
  [2, 'backrooms', 1, 4416], // Thrown far off its way.
  [4, 'backrooms', 0, 4096], // A way through a door that only the estimate through doors finds first.
  [2, 'library', 2, 8576], // Leaves the hill it fights for, for the next one.
  [4, 'lounge', 2, 8512], // Back over a link it has shunned for long enough.
  [3, 'derrick', 0, 2688], // A shot fired out of impatience.
];

function rare([round, map, kind, ticks]: (typeof RARE)[number]): Match {
  const i = MAPS.findIndex((m) => m.id === map);
  const wet = map === 'deepend' || map === 'backrooms';
  return {
    map, ticks, seed: 100_000 + round * 10_000 + i * 100 + kind * 10,
    levels: Array.from({ length: 3 + ((round * 3 + i) % 8) }, (_, k) => [1, 0.5, 0, -1, 0.66, -0.25][(k + round) % 6]),
    teams: kind === 1 || (kind === 2 && round % 2 === 1), hill: kind === 2,
    ms: wet ? round * [17_000, 23_000, 31_000][kind] : 0,
  };
}

export function matchesOf() {
  const all: Match[] = [];
  MAPS.forEach(({ id }, i) => {
    const seed = 9000 + i * 100;
    const tide = id === 'deepend' || id === 'backrooms' ? 20_000 : 0;
    all.push({ map: id, seed, levels: MIXED, ticks: MINUTE + 64, ms: tide });
    all.push({ map: id, seed: seed + 10, levels: Array(7).fill(SKILLS[i % 4]), ticks: MINUTE + 64, teams: true, ms: tide * 4 });
    if (hillsOf(id).length) {
      all.push({ map: id, seed: seed + 20, levels: MIXED.slice(0, 4), ticks: MINUTE * 2, hill: true, ms: tide * 2 });
      all.push({ map: id, seed: seed + 30, levels: MIXED, ticks: MINUTE + 64, hill: true, teams: true, ms: tide * 6 });
    }
  });
  // The pool once through its whole tide, and a full house on the largest map.
  all.push({ map: 'deepend', seed: 9990, levels: MIXED, ticks: MINUTE * 3 });
  all.push({ map: 'plaza', seed: 9991, levels: [...MIXED, ...MIXED.slice(0, 7)], ticks: MINUTE + 64 });
  return played([...all.map((m) => ({ ...m, game: true })), ...RARE.map(rare)]);
}

export function played(all: Match[]) {
  const clock = { ms: 0 };
  return all.map((m) => {
    clock.ms += 1e6; // Nobody remembers the spawns of the match before.
    return atTime(() => clock.ms, () => withChance(dice(m.seed), () => play(m, clock)));
  });
}
