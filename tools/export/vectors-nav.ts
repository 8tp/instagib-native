// The bots' map of the ground on every map, and answers to questions asked of it at random, for
// `crates/bots/tests/parity.rs`; and the bots' tables, as a file of Rust.
import { MAPS, type ArenaMap } from '@web/game/arena-map-data';
import { BotBrain } from '@web/game/bot-brain';
import { BOTS } from '@web/game/bot-looks';
import { buildNav, findPath, navFor, nearestNode, nodesNear, pickFreeSpot, rankSpawns, walkable, type NavGraph } from '@web/game/bot-nav';
import { withChance } from '@web/game/chance';
import { BOT_DIFFICULTY, BOT_LEVEL, type BotDifficulty } from '@web/game/constants';
import { hillSpawns } from '@web/game/hill/spawning';
import { hillsOf } from '@web/game/hill/hills';
import { tauntSec } from '@web/game/replay-clock';
import type { Vec3 } from '@web/game/types';
import { dice, Hash } from './vectors-kit';

const v3 = (p: Vec3) => [p.x, p.y, p.z];

function graphOf(g: NavGraph) {
  const [nodes, links, lists] = [new Hash(), new Hash(), new Hash()];
  const kinds = [0, 0, 0, 0, 0, 0];
  for (const n of g.nodes) {
    nodes.add(...v3(n), n.core ? 1 : 0, n.vis);
    links.add(n.links.length);
    for (const l of n.links) {
      links.add(l.to, l.kind, l.cost);
      kinds[l.kind]++;
    }
  }
  lists.add(...g.core).add(...g.power).add(...g.spawnNodes);
  for (const d of g.doors) lists.add(d.from, d.to, ...v3(d.aim));
  return { nodes: g.nodes.length, kinds, core: g.core.length, hashes: [nodes.hex, links.hex, lists.hex] };
}

// A hundred answers to one hash, so a difference is found within a hundred.
function asked(n: number, ask: (h: Hash) => void): string[] {
  const out: string[] = [];
  for (let i = 0; i < n; i += 100) {
    const h = new Hash();
    for (let k = 0; k < 100; k++) ask(h);
    out.push(h.hex);
  }
  return out;
}

function answersOf(id: string, map: ArenaMap, g: NavGraph, seed: number) {
  const roll = dice(seed);
  const { min, max } = map.bounds;
  const spot = (): Vec3 => ({ x: min.x + roll() * (max.x - min.x), y: min.y + roll() * Math.min(14, max.y - min.y), z: min.z + roll() * (max.z - min.z) });
  const node = () => Math.floor(roll() * g.nodes.length);
  const tastes = (['rookie', 'medium', 'hard'] as BotDifficulty[]).map((d) => kindCostOf(d));
  let found = 0;
  const paths = asked(600, (h) => {
    const [a, b, taste] = [node(), node(), Math.floor(roll() * 4)];
    let path = findPath(g, a, b, { kindCost: tastes[taste], maxExpand: roll() < 0.2 ? 600 : undefined });
    if (path && path.length > 2 && roll() < 0.5) {
      // The same again without one of its links.
      const i = Math.floor(roll() * (path.length - 1));
      path = findPath(g, a, b, { kindCost: tastes[taste], banned: new Set([path[i] * 65536 + path[i + 1]]) });
    }
    if (path) found++;
    h.add(path ? path.length : -1, ...(path ?? []));
  });
  const spots = asked(1000, (h) => {
    const [p, q] = [spot(), spot()];
    const r = 1 + roll() * 20;
    h.add(nearestNode(g, p, r, roll() < 0.5), ...nodesNear(g, p.x, p.z, r));
    h.add(g.index.segmentClear(p, q, roll() < 0.5 ? 0.3 : 0) ? 1 : 0, g.index.groundBelow(p.x, p.z, p.y, roll()));
    h.add(g.index.capsuleFree(p.x, p.y, p.z, 0.2 + roll(), 1 + roll()) ? 1 : 0);
    const n = g.nodes[node()];
    const near = g.nodes[n.links.length ? n.links[Math.floor(roll() * n.links.length)].to : n.id];
    h.add(walkable(g, n, near) ? 1 : 0);
  });
  const spawns = asked(100, (h) => {
    const avoid = Array.from({ length: Math.floor(roll() * 6) }, spot);
    h.add(...withChance(roll, () => rankSpawns(map, avoid)).flatMap(v3), ...v3(withChance(roll, () => pickFreeSpot(map, avoid))));
  });
  const hills = hillsOf(id);
  const places = hills.flatMap((a) => hills.map((b) => {
    const place = hillSpawns(map, a, a === b ? null : b);
    return new Hash().add(...map.spawns.flatMap((_, i) => [place(i).shut ? 1 : 0, place(i).cost])).hex;
  }));
  return { seed, found, paths, spots, spawns, places };
}

export function navOf() {
  return MAPS.map(({ id, map }, i) => {
    const t = performance.now();
    const graph = graphOf(buildNav(map));
    const ms = Math.round(performance.now() - t);
    if (process.env.LOUD) console.error(`${id.padEnd(14)} ${graph.nodes} nodes, ${graph.kinds.join(' ')} links, ${ms} ms here`);
    return { map: id, ...graph, ...answersOf(id, map, navFor(map), 500 + i) };
  });
}

// ── the tables ──────────────────────────────────────────────────────────────
// Two of them are the brain's own secret, so a brain of each kind is asked.
type Inside = { mv: Record<string, number>; kindCost: readonly number[] };
const inside = (d: BotDifficulty) => new BotBrain('x', { x: 0, y: 0, z: 0 }, d) as unknown as Inside;
const kindCostOf = (d: BotDifficulty) => inside(d).kindCost;

const snake = (s: string) => s.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);
const number = (v: unknown): string => (Array.isArray(v) ? `[${v.map(number).join(', ')}]` : Number.isInteger(v) ? `${v}.0` : String(v));
const struct = (name: string, of: object) => `    ${name} { ${Object.entries(of).map(([k, v]) => `${snake(k)}: ${number(v)}`).join(', ')} },\n`;

export function tablesOf(): string {
  const stops = (Object.keys(BOT_DIFFICULTY) as BotDifficulty[]).sort((a, b) => BOT_LEVEL[a] - BOT_LEVEL[b]);
  if (stops.map((d) => BOT_LEVEL[d]).join() !== '-1,0,0.5,1') throw new Error('the scale of the difficulties has changed: skill.rs');
  const looks = BOTS.map((b) => {
    const wears = Object.entries(b.looks).map(([slot, look]) => `("${slot}", "${look!.d}")`);
    return `    Look { name: "${b.name}", wears: &[${wears.join(', ')}] },\n`;
  });
  return [
    "//! Written by `tools/export/vectors-nav.ts` from the web game's own tables. Not by hand.\n\n",
    'use crate::looks::Look;\nuse crate::skill::{Moves, Skill};\n\n',
    `// ${stops.join(', ')}.\n`,
    `pub const SKILL: [Skill; 4] = [\n${stops.map((d) => struct('Skill', BOT_DIFFICULTY[d])).join('')}];\n\n`,
    `pub const MOVES: [Moves; 4] = [\n${stops.map((d) => struct('Moves', inside(d).mv)).join('')}];\n\n`,
    `pub const KIND_COST: [[f64; 5]; 4] = ${number(stops.map(kindCostOf))};\n\n`,
    `pub const BOTS: [Look; ${BOTS.length}] = [\n${looks.join('')}];\n\n`,
    '/// Seconds of the taunt every bot has.\n',
    `pub const TAUNT: f64 = ${number(Math.min(tauntSec(undefined), 2.6))};\n`,
  ].join('');
}
