// Whole runs in the training range, for `crates/training/tests/parity.rs`: every drill, the other ends
// the weekly challenge gives them, free practice, the course and the first minute, tick by tick, with the
// tape the browser would have sent. The hands are those of the web's own test.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { BOTS } from '@web/game/bot-looks';
import { TICK_DT } from '@web/game/constants';
import { TRAINING } from '@web/game/maps/training';
import { Player } from '@web/game/player';
import { FirstMinute, type FirstEvent } from '@web/game/training/first';
import type { DrillId, Rule, ShotMark } from '@web/game/training/hud';
import { FIRST } from '@web/game/training/layout';
import { DRILLS } from '@web/game/training/drills';
import { medalFor } from '@web/game/training/medals';
import { pattern } from '@web/game/training/pattern';
import { Dice } from '@web/game/training/seed';
import { sensitivityTip } from '@web/game/training/sens';
import type { Actor, Event, Free, Session } from '@web/game/training/session';
import { aimAt, between, wrap, type Flick } from '@web/game/training/shots';
import { playTape } from '@web/game/training/tape';
import { TURN, medalOf, pointsFor, weekOf, weeklyOf } from '@web/game/training/weekly';
import type { Vec3 } from '@web/game/types';
import { restless, still, taped, type Hands } from '@web/../tests/helpers/taped-player';
import { dice, Tape } from './vectors-kit';

const v3 = (p: Vec3) => [p.x, p.y, p.z];
const on = (b: unknown) => (b ? 1 : 0);
const KINDS: Event['kind'][] = ['fire', 'spawn', 'gone', 'go', 'gate', 'back', 'done'];
const WHAT = ['warmup', 'flick', 'strafe', 'air', 'doors', 'behind', 'heads', 'duel', 'course', 'free', 'roam'];
const PHASES = ['ready', 'live', 'done'];
const who = (id: string) => (id === 'duel' ? -1 : Number(id.slice(1)));

function told(e: Event): number[] {
  const kind = KINDS.indexOf(e.kind);
  if (e.kind === 'fire') return [kind, who(e.id), ...v3(e.from), ...v3(e.to), on(e.hit)];
  if (e.kind === 'spawn' || e.kind === 'gone') return [kind, who(e.id)];
  if (e.kind === 'back') return [kind, ...v3(e.pos), e.yaw ?? 9];
  return e.kind === 'gate' ? [kind, e.index] : [kind];
}
const stood = (a: Actor) => [who(a.id), BOTS.findIndex((b) => b.name === a.name), ...v3(a.pos), a.yaw, a.pitch, on(a.headsOnly), on(a.ready)];
const marked = (m: ShotMark) => [m.x, m.y, on(m.hit), on(m.head), on(m.wall)];
const flown = (f: Flick) => [f.size, f.got, on(f.hit)];

type Made = { id: DrillId | 'free'; seed: number; level: number; hands: number; about: number; rule?: Rule; keys?: number[] }; // about -1: snappy
const FREE: Free[] = (['strafe', 'air', 'mix', 'still'] as const).flatMap((moves) => [{ robots: 3, moves, shoot: true, fast: false }, { robots: 8, moves, shoot: false, fast: true }, { robots: 1, moves, shoot: true, fast: false }]);
const FREE_TICKS = 700;

// What the hands did on the course, from the web's tests.
function played(keys: number[]): Hands {
  let [i, yaw, pitch] = [0, 0, 0];
  return (_run, p, input) => {
    p.yaw = (yaw += keys[i++]) / 262144;
    p.pitch = (pitch += keys[i++]) / 262144;
    const k = keys[i++];
    input.forward = true;
    input.jumpPressed = !!(k & 1);
    input.dashPressed = !!(k & 2);
    if (k & 4) {
      input.boostPressed = true;
      input.boostAim = { yaw: keys[i++] / 262144, pitch: keys[i++] / 262144 };
    }
    return false;
  };
}

// Waits until somebody stands there, turns to them at once and shoots off the turn, often before it
// gets there.
function snappy(seed: number): Hands {
  const d = new Dice(seed);
  return (run, p) => {
    const near = run.now() === 'duel' ? run.actors()[0] : run.robots.find((r) => r.inView && Math.abs(r.body.vel.x) + Math.abs(r.body.vel.z) < 1);
    if (!near) return false;
    const goal = aimAt(p.pos, near.pos);
    p.yaw += wrap(goal.yaw - p.yaw) * 0.45 + (d.next() - 0.5) * 0.01;
    p.pitch += (goal.pitch - p.pitch) * 0.45 + (d.next() - 0.5) * 0.01;
    return between(p, goal) < 1 + d.next() * 6;
  };
}

function run(m: Made) {
  const tape = new Tape(64, 1280);
  const hands = m.keys ? played(m.keys) : m.about < 0 ? snappy(m.hands) : restless(m.hands, m.about);
  let seen: Event[] = [];
  const state = (s: Session, p: Player) => {
    const actors = s.actors();
    tape.step([
      ...v3(p.pos), ...v3(p.vel), p.yaw, p.pitch, s.t, s.score, s.shots, s.landed, s.lost, s.pace, PHASES.indexOf(s.phase), s.lives ?? -1, on(s.frozen), on(s.canFire), s.falls, s.gate, ...s.duel,
      WHAT.indexOf(s.now()), s.lastMiss?.n ?? 0, s.lastMiss?.side ?? 0, s.lastMiss?.up ?? 0,
      actors.length, ...actors.flatMap(stood), seen.length, ...seen.flatMap(told),
    ]);
    seen = [];
  };
  let you: Player | null = null;
  const { run: s, tape: bytes } = taped(m.id as DrillId, m.seed, m.level, (r, p, input, tick) => {
    if (!tick) {
      const real = r.events;
      real.splice = ((...a: [number]) => {
        const out = Array.prototype.splice.apply(real, a) as Event[];
        seen.push(...out);
        return out;
      }) as never;
    }
    you = p;
    if (m.id === 'free' && tick % FREE_TICKS === 0) r.free = FREE[(tick / FREE_TICKS) % FREE.length];
    state(r, p);
    return hands(r, p, input, tick);
  }, m.rule ?? null);
  state(s, you!);
  if (m.id !== 'free' && s.phase === 'done') {
    const again = playTape(bytes, m.id, m.seed, m.level, m.rule ?? null);
    if (again.parted !== null || again.run.t !== s.t || again.run.score !== s.score) throw new Error(`${m.id}: the tape plays another run`);
  }
  const written = new Tape(1, 1e9);
  for (let i = 0; i < bytes.length; i += 64) written.step([...bytes.subarray(i, i + 64)]);
  const g = s.ghost();
  const ghost = new Tape(64, 1e9);
  for (let i = 0; i < g.xyz.length; i += 3) ghost.step(g.xyz.slice(i, i + 3));
  const said = m.id === 'free' ? null : pattern(m.id, s.marks);
  if (process.env.LOUD) console.error(`${m.id} ${m.rule ?? ''} ${m.seed}/${m.level}: ${s.phase} ${s.t.toFixed(2)}, ${s.score} of ${s.shots}, lost ${s.lost}, falls ${s.falls}, pace ${s.pace.toFixed(2)}, ${s.flicks.length} flicks, ${bytes.length} bytes`);
  return {
    ...m, rule: m.rule ?? null, keys: m.keys ?? null,
    end: { per_hit: s.perHit, marks: s.marks.map(marked), flicks: s.flicks.map(flown), splits: s.splits, says: said && { word: said.word, x: said.x, y: said.y, r: said.r }, bytes: bytes.length },
    ghost: ghost.end, tape: written.end, ...tape.end,
  };
}

// The first minute, by somebody who is carried along the lane: to each place, and once off it.
function firstMinute() {
  const f = new FirstMinute();
  const tape = new Tape(32, 320);
  const d = dice(77);
  const p = new Player(FIRST.start.pos);
  p.yaw = FIRST.start.yaw;
  const steps = ['look', 'shoot', 'jump', 'boost', 'dash', 'go'];
  const told = (e: FirstEvent) => (e.kind === 'step' ? [1, steps.indexOf(e.step)] : e.kind === 'back' ? [2, ...v3(e.pos)] : [3]);
  const puts: Record<number, number[]> = { 500: [11, 6.45, 32.5], 620: [16, 12, 32.5], 700: [25, 2, 32.5], 800: [42, 5.05, 32.5], 900: [42, 5.05, 24] };
  const turns: number[][] = [];
  for (let tick = 0; tick < 1000; tick++) {
    const input = still();
    const robot = f.robots[0];
    const shoot = tick % 100 === 99;
    if (tick >= 60 && robot) ({ yaw: p.yaw, pitch: p.pitch } = aimAt(p.pos, robot.pos));
    else p.yaw += (d() - 0.5) * 0.1;
    if (puts[tick]) [p.pos.x, p.pos.y, p.pos.z] = puts[tick];
    input.forward = tick > 300 && tick < 320;
    p.step(input, TICK_DT, TRAINING);
    f.update(TICK_DT, { pos: p.pos, yaw: p.yaw, pitch: p.pitch, onGround: p.onGround, gun: 0 });
    const hit = shoot && robot ? on(f.hit(robot.id)) : 0;
    const events = f.events.splice(0);
    tape.step([...v3(p.pos), p.yaw, p.pitch, steps.indexOf(f.step), f.up, ...v3(f.goal), hit, f.robots.length, ...f.robots.flatMap((r) => [...v3(r.pos), r.yaw, r.pitch]), ...events.flatMap(told)]);
    for (const e of events) if (e.kind === 'back') p.pos = { ...e.pos };
  }
  return { turns, puts, ...tape.end };
}

// Made-up shots and flicks of people who err one way more or less, and what is said of them.
function words() {
  const d = dice(4242);
  const around = (mid: number, wide: number) => mid + (d() + d() + d() - 1.5) * wide;
  const patterns = Array.from({ length: 160 }, (_, i) => {
    const id = DRILLS[1 + (i % 6)];
    const [x, y, n] = [around(0, 1.2), around(1, 1.6), 3 + Math.floor(d() * 20)];
    const marks: ShotMark[] = Array.from({ length: n }, () => ({ x: around(x, 1.2), y: around(y, 1.2), hit: d() < 0.3, head: false, wall: d() < 0.1 }));
    const p = pattern(id, marks);
    return { drill: id, marks: marks.map(marked), says: p && { word: p.word, x: p.x, y: p.y, r: p.r } };
  });
  const tips = Array.from({ length: 120 }, (_, i) => {
    const [mid, wide, n] = [1 + (i % 8 === 0 ? 0 : (d() - 0.5) * 0.4), 0.04 + d() * 0.2, 26 + Math.floor(d() * 36)];
    const flicks: Flick[] = Array.from({ length: n }, () => {
      const got = around(mid, wide);
      return { size: 10 + d() * 90, got, hit: Math.abs(got - 1) < 0.06 + d() * 0.05 };
    });
    return { flicks: flicks.map(flown), tip: sensitivityTip(flicks) };
  });
  return { patterns: patterns.sort((a, b) => on(b.says) - on(a.says)).slice(0, 90), tips: tips.sort((a, b) => on(b.tip) - on(a.tip)).slice(0, 60) };
}

function weeks() {
  const all = Array.from({ length: 130 }, (_, i) => weeklyOf(2965 + i)).map((w) => [w.week, TURN.indexOf(w.id), w.seed]);
  const d = dice(9);
  const runs = Array.from({ length: 70 }, (_, i) => {
    const id = TURN[i % TURN.length];
    const r = { score: id === 'course' ? 15 + d() * 40 : Math.floor(d() * 45), t: 15 + d() * 100, perHit: i % 9 ? 0.2 + d() * 3 : null };
    return { id, ...r, points: pointsFor(id, r), medal: medalOf(id, r.score) };
  });
  const medals = DRILLS.flatMap((id) => [0, 5, 12, 21, 26, 30, 34, 48].map((n) => [DRILLS.indexOf(id), n, medalFor(id, n)]));
  const times = Array.from({ length: 20 }, () => Math.floor(1_790_000_000_000 + d() * 3e10));
  return { all, runs, medals, times: times.map((t) => [t, weekOf(t)]) };
}

export function exportTraining(root: string, web: string): string {
  const keys = (file: string): number[] => JSON.parse(readFileSync(join(web, `tests/fixtures/${file}.json`), 'utf8'));
  const made: Made[] = [];
  for (const id of ['flick', 'strafe', 'air', 'doors', 'behind', 'heads', 'duel', 'warmup'] as DrillId[]) {
    made.push({ id, seed: 11, level: 3, hands: 4, about: 1 });
    made.push({ id, seed: 4_000_000_007, level: 8, hands: 21, about: id === 'duel' || id === 'warmup' ? 0.6 : 0 });
  }
  for (const [id, rule] of [['flick', 'nomiss'], ['duel', 'climb'], ['strafe', 'strikes']] as [DrillId, Rule][]) {
    made.push({ id, rule, seed: 123_456_789, level: 1, hands: 6, about: 0.5 });
    made.push({ id, rule, seed: 3_987_654_321, level: 1, hands: 7, about: 0 });
  }
  for (const id of ['flick', 'doors', 'behind'] as DrillId[]) made.push({ id, seed: 77, level: 5, hands: 12, about: -1 });
  made.push({ id: 'flick', rule: 'nomiss', seed: 78, level: 1, hands: 13, about: -1 }, { id: 'duel', rule: 'climb', seed: 79, level: 1, hands: 14, about: -1 });
  made.push({ id: 'free', seed: 31, level: 1, hands: 9, about: 1 }, { id: 'free', seed: 32, level: 1, hands: 10, about: 0.1 });
  made.push({ id: 'course', seed: 1, level: 1, hands: 0, about: 0, keys: keys('course-clean') }, { id: 'course', seed: 1, level: 1, hands: 0, about: 0, keys: keys('course-run') });
  const all = { free: FREE, free_ticks: FREE_TICKS, runs: made.map(run), first: firstMinute(), ...words(), weeks: weeks() };
  const text = JSON.stringify(all);
  writeFileSync(join(root, 'crates/training/tests/runs.json'), text);
  return `${made.length} runs, ${all.runs.reduce((n, r) => n + r.steps, 0)} ticks, ${(text.length / 1e3).toFixed(0)} kB`;
}
