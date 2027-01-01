// Runs in a headless Chrome: plays the web game's own sound code into memory, one sound at a time,
// dry and without the mixer. `sounds.ts` starts it and packs what it gives back.
import { NoiseBank, Voice, seedSfxRandom } from '@web/game/sfx/core';
import { AmbienceBed, MAP_AUDIO, mapAudio, type AmbLayer } from '@web/game/sfx/map-audio';
import { airJump, boost, dash, footstep, jump, land, wallKick, type SurfaceProfile } from '@web/game/sfx/movement-sfx';
import { camBurst, camZoom, deathHit, type Layer } from '@web/game/sfx/death-sfx';
import { partingShot, type PartingSound } from '@web/game/sfx/parting-sfx';
import { finisherAccent } from '@web/game/sfx/finisher-sfx';
import { FloorEars } from '@web/game/sfx/floor-ears';
import { FAR_ROOM, LIST, NEAR_ROOM, roomAt } from '@web/game/sfx/rooms-audio';
import { doorStir, doorThrough, lampsOn, lampsOut } from '@web/game/sfx/rooms-sfx';
import { playTitleSting } from '@web/game/replay-sting';
import { MAPS } from '@web/game/arena-map-data';
import { stepReach } from '@web/game/floors';
import type { Stuff } from '@web/game/fx/surfaces';
import { robotBreak, wallHit } from '@web/game/sfx/hit-sfx';
import { SAMPLES, SAMPLE_NAMES, sampleOf } from '@web/game/sfx/samples';
import { standIn } from '@web/game/sfx/stand-ins';
import { multiSting, sting, streakSting, type StingName } from '@web/game/sfx/stings';
import { chargeHum, gib, hitTick, railShot, readyCue } from '@web/game/sfx/weapon-sfx';
import { RAIL_COOLDOWN } from '@web/game/constants';
import { noiseBuffer, playUiCue, stampColour, UI_MIN_GAP, UI_SAMPLES, UI_SOUND_NAMES, type UiSoundName } from '@web/game/sfx/ui-sounds';
import { HALL } from '@web/game/hub/corner-ears';
import { battleHits, CORNER_FILES, mood, momentOf, setsOf, type BattleCue, type Hit, type Moment, type Mood } from '@web/game/hub/corner-sounds';
import { CAR_CUES, CASE_CUES } from '@web/game/sfx/case-at';
import { CLIP_RULES, CORE_CLIPS, LATE_SEC, MUST_LATE_SEC } from '@web/game/announcer/clips';
import { ANNOUNCER_PACKS, DEFAULT_ANNOUNCER_PACK } from '@web/game/announcer/packs';
import { SONGS, TUNES } from '@web/music/songs';
import type { GameId } from '@web/game/casino/rules';

const RATE = 48000;
const BED = 12;
const BLEND = 2;

export type Sound = { name: string; rate: number; channels: number; peak: number; data: string };
type Make = (v: Voice, bank: NoiseBank) => void;
// A recording by its name, its first take being 1.
type Layers = (name: 'rail' | 'kill' | 'death' | 'death-parts' | 'death-water' | 'cam-burst' | 'near-miss' | 'impact', take: number) => Layer;

// A sound is over once it stays below this share of its loudest moment (-66 dB).
const QUIET = 0.0005;

// A node that starts at a value of its own leaves a single sample far outside its curve. That is a
// click, and no part of the sound.
function unclick(p: Float32Array): void {
  for (let i = 2; i < p.length - 2; i++) {
    const around = Math.max(Math.abs(p[i - 2]), Math.abs(p[i - 1]), Math.abs(p[i + 1]), Math.abs(p[i + 2]));
    if (Math.abs(p[i]) > 0.01 && Math.abs(p[i]) > 12 * around) p[i] = (p[i - 1] + p[i + 1]) / 2;
  }
}

function pack(name: string, rate: number, parts: Float32Array[], cut: boolean): Sound {
  parts.forEach(unclick);
  let peak = 1e-6;
  for (const p of parts) for (const v of p) peak = Math.max(peak, Math.abs(v));
  let end = parts[0].length;
  if (cut) while (end > 1 && parts.every((p) => Math.abs(p[end - 1]) < peak * QUIET)) end--;
  const out = new Int16Array(end * parts.length);
  for (let i = 0; i < end; i++) {
    parts.forEach((p, c) => (out[i * parts.length + c] = Math.round((p[i] / peak) * 32767)));
  }
  const bytes = new Uint8Array(out.buffer);
  let text = '';
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return { name, rate, channels: parts.length, peak, data: btoa(text) };
}

async function render(seconds: number, channels: number, seed: number, make: Make): Promise<Float32Array[]> {
  const ctx = new OfflineAudioContext(channels, Math.round(RATE * seconds), RATE);
  seedSfxRandom(seed);
  const bank = new NoiseBank(ctx);
  const v = new Voice(ctx, 0, 1);
  make(v, bank);
  v.out.connect(ctx.destination);
  const got = await ctx.startRendering();
  return Array.from({ length: channels }, (_, c) => got.getChannelData(c));
}

async function one(name: string, seconds: number, channels: number, seed: number, make: Make): Promise<Sound> {
  return pack(name, RATE, await render(seconds, channels, seed, make), true);
}

// The web game rolls the dice for each shot anew, and some throws are twice as loud as others. We have
// only a few of them, so each is the most ordinary one of some.
const THROWS = 6;
async function ordinary(name: string, seconds: number, channels: number, seed: number, make: Make): Promise<Sound> {
  const all = await Promise.all(Array.from({ length: THROWS }, (_, i) => render(seconds, channels, seed + i * 1000, make)));
  const loud = all.map((parts) => parts.reduce((s, p) => s + p.reduce((s, v) => s + v * v, 0), 0));
  const mean = loud.reduce((a, b) => a + b, 0) / THROWS;
  const off = (v: number) => Math.abs(Math.log(Math.max(v, 1e-12) / Math.max(mean, 1e-12)));
  return pack(name, RATE, all[loud.reduce((best, v, i) => (off(v) < off(loud[best]) ? i : best), 0)], true);
}

// Every so many samples one, without what such a low rate has no room for.
function fewer(from: Float32Array, by: number): Float32Array {
  const half = 24 * by;
  const taps = Float64Array.from({ length: 2 * half + 1 }, (_, i) => {
    const x = (i - half) / by;
    const sinc = i === half ? 0.9 : Math.sin(Math.PI * 0.9 * x) / (Math.PI * x);
    return (sinc * (0.5 + 0.5 * Math.cos((Math.PI * (i - half)) / (half + 1)))) / by;
  });
  return Float32Array.from({ length: Math.floor(from.length / by) }, (_, n) => {
    let sum = 0;
    for (let i = -half; i <= half; i++) sum += (from[n * by + i] ?? 0) * taps[i + half];
    return sum;
  });
}

// Twelve seconds that run into their own beginning. Made at the full rate, for the web game's noise
// is as loud at any, and so louder in each octave the fewer there are. `by`: then so much lower.
async function bed(name: string, layers: AmbLayer[], by: number): Promise<Sound> {
  const ctx = new OfflineAudioContext(1, RATE * (BED + BLEND + 2), RATE);
  seedSfxRandom(77);
  new AmbienceBed(ctx, new NoiseBank(ctx), layers, ctx.destination, 0.5);
  const rate = RATE / by;
  const got = fewer((await ctx.startRendering()).getChannelData(0), by).subarray(rate);
  const out = got.slice(0, rate * BED);
  for (let i = 0; i < rate * BLEND; i++) {
    const k = ((i / (rate * BLEND)) * Math.PI) / 2;
    out[i] = got[i] * Math.sin(k) + got[i + rate * BED] * Math.cos(k);
  }
  return pack(`bed@${name}`, rate, [out], false);
}

// ── Floors and rooms ─────────────────────────────────────────────────────────
// What one walks on, by a name of its own, and where on a map it is which.
type Ground = { name: string; surface: SurfaceProfile };
type Place = {
  /** What one walks on here, the first where nothing else is said. */
  grounds: string[];
  bed: string;
  /** What is fetched with it. */
  set?: string;
  /** Floors by boxes: x and z from, to, their top, which ground, and how far a step carries. */
  floors?: number[][];
  /** Rooms by where three rows of walls cut the map, each room by its number: x, then z, then y. */
  rooms?: { cuts: number[][]; which: number[]; list: { ground: number; bed: string; far: number }[]; far: object };
};

// Where along an axis the room changes, to a hundredth of a metre.
function cuts(axis: 0 | 1 | 2, [min, max]: number[][]): number[] {
  const others = [0, 1, 2].filter((a) => a !== axis);
  const found = new Set<number>();
  for (let u = min[others[0]]; u <= max[others[0]]; u += 0.5) {
    for (let w = min[others[1]]; w <= max[others[1]]; w += 0.5) {
      const at = [0, 0, 0];
      [at[others[0]], at[others[1]]] = [u, w];
      let was = -1;
      for (let i = Math.round(min[axis] * 100); i <= max[axis] * 100; i++) {
        at[axis] = i / 100;
        const room = roomAt(at[0], at[1], at[2]);
        if (was >= 0 && room !== was) found.add(i / 100);
        was = room;
      }
    }
  }
  return [...found].sort((a, b) => a - b);
}

function rooms(grounds: Ground[], list: Map<string, AmbLayer[]>): Place {
  const own: Ground[] = [];
  const number = (surface: SurfaceProfile) => {
    let i = own.findIndex((g) => g.surface === surface);
    if (i < 0) i = own.push({ name: `backrooms.${own.length}`, surface }) - 1;
    return i;
  };
  const all = LIST.map(({ surface, bed, far }, i) => {
    list.set(`backrooms.${i}`, bed);
    return { ground: number(surface), bed: `backrooms.${i}`, far };
  });
  grounds.push(...own);
  const bounds = [[-26, 0, -21], [26, 20, 21]];
  const at = ([0, 2, 1] as const).map((axis) => cuts(axis, bounds));
  const inside = (c: number[], i: number) => (i === 0 ? c[0] - 1 : i === c.length ? c[i - 1] + 1 : (c[i - 1] + c[i]) / 2);
  const which: number[] = [];
  for (let x = 0; x <= at[0].length; x++) {
    for (let z = 0; z <= at[1].length; z++) {
      for (let y = 0; y <= at[2].length; y++) which.push(roomAt(inside(at[0], x), inside(at[2], y), inside(at[1], z)));
    }
  }
  return { grounds: own.map((g) => g.name), bed: all[0].bed, set: 'water', rooms: { cuts: at, which, list: all, far: FAR_ROOM } };
}

// Every map there is, and under no name what one without sounds of its own has.
function places() {
  const grounds: Ground[] = [];
  const beds = new Map<string, AmbLayer[]>();
  const maps: Record<string, Place> = {};
  for (const id of ['', ...Object.keys(MAP_AUDIO)]) {
    const { surface, bed, samples } = mapAudio(id);
    const name = id || 'any';
    beds.set(name, bed);
    const map = MAPS.find((m) => m.id === id)?.map;
    if (!map?.floors) {
      grounds.push({ name, surface });
      maps[id] = { grounds: [name], bed: name, set: samples };
      continue;
    }
    // Box by box what it is, asked of a map that has only that one.
    const nowhere = { ...map, boxes: [] };
    const own: Ground[] = [{ name: `${id}.0`, surface: new FloorEars(nowhere, id).floor(0, 0, 0) }];
    const floors = map.boxes.map((b) => {
      const one = { ...map, boxes: [b] };
      const at = { x: (b.min.x + b.max.x) / 2, y: b.max.y, z: (b.min.z + b.max.z) / 2 };
      const is = new FloorEars(one, id).floor(at.x, at.y, at.z);
      let i = own.findIndex((g) => g.surface === is);
      if (i < 0) i = own.push({ name: `${id}.${own.length}`, surface: is }) - 1;
      return [b.min.x, b.min.z, b.max.x, b.max.z, b.max.y, i, stepReach(one, at, 1, 0)];
    });
    grounds.push(...own);
    maps[id] = { grounds: own.map((g) => g.name), bed: name, set: samples, floors };
  }
  maps.backrooms = rooms(grounds, beds);
  return { grounds, beds, maps };
}

// As in the map's own file, where each side of a box says by a number what it is made of.
const STUFFS: Stuff[] = ['stone', 'tile', 'wood', 'metal', 'soft', 'grass'];

// What a page's sound depends on: the details that matter. One in between sounds like the nearest.
const upTo = (last: number, step = 1) => Array.from({ length: Math.round(last / step) + 1 }, (_, i) => i * step);
const DETAILS: Partial<Record<UiSoundName, number[]>> = {
  uiToggle: [0, 1],
  caseTick: upTo(1, 0.25),
  xpTick: upTo(12),
  coinIn: upTo(12),
  coinOut: upTo(12),
  pip: upTo(5),
  reelTick: upTo(1, 0.25),
  reveal: upTo(7),
  headLand: [0, 1],
  unlock: upTo(3),
  countdownTick: [1, 2],
  stamp: [-1, 0, 1],
};

// Each page sound as the web game makes it while its recording is not there, and how it plays that.
async function pages() {
  const sounds: Sound[] = [];
  const book: Record<string, object> = {};
  const known = new Map<string, string>();
  for (const name of UI_SOUND_NAMES) {
    const made: [number, string][] = [];
    for (const at of DETAILS[name] ?? [0]) {
      const ctx = new OfflineAudioContext(1, RATE * 2, RATE);
      randomFrom(name.length * 1000 + at * 4 + 7);
      playUiCue(ctx, ctx.destination, name, 0, at);
      const got = pack(`ui.${name}.${made.length}`, RATE, [(await ctx.startRendering()).getChannelData(0)], true);
      const same = known.get(got.data);
      if (!same) {
        known.set(got.data, got.name);
        sounds.push(got);
      }
      made.push([at, same ?? got.name]);
    }
    const s = UI_SAMPLES[name];
    const steps = s && (DETAILS[name] ?? [0]).map((at) => [at, s.st?.(at) ?? 0, s.vol?.(at) ?? 1, s.which?.(at) ?? 0]);
    book[name] = { gap: UI_MIN_GAP[name] ?? 0, made, file: s?.file, steps };
  }
  // The chord that a won or lost match lays over the recorded stamp.
  for (const [at, name] of [[1, 'won'], [-1, 'lost']] as const) {
    const ctx = new OfflineAudioContext(1, RATE * 2, RATE);
    randomFrom(at + 2);
    stampColour(ctx, ctx.destination, 0, at);
    sounds.push(pack(`ui.stamp.${name}`, RATE, [(await ctx.startRendering()).getChannelData(0)], true));
  }
  // What rises with a bar while its recording is not there: a second that runs into its beginning.
  const ctx = new OfflineAudioContext(1, RATE * 2, RATE);
  randomFrom(3);
  const src = ctx.createBufferSource();
  src.buffer = noiseBuffer(ctx);
  src.loop = true;
  const low = new BiquadFilterNode(ctx, { type: 'lowpass', frequency: 420 });
  src.connect(low).connect(new GainNode(ctx, { gain: 0.05 })).connect(ctx.destination);
  src.start();
  sounds.push(pack('ui.loop', RATE, [(await ctx.startRendering()).getChannelData(0).subarray(RATE)], false));
  return { sounds, book };
}

// The same noise each time, so that an export changes only with the web game.
function randomFrom(seed: number): void {
  let x = Math.imul(seed + 1, 0x9e3779b1) >>> 0 || 1;
  Math.random = () => {
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    x >>>= 0;
    return x / 4294967296;
  };
}

// What a recording stands in the web game with; `made` is its own stand-in, if it has one.
async function files() {
  const sounds: Sound[] = [];
  const book: Record<string, object> = {};
  for (const name of SAMPLE_NAMES) {
    const s = sampleOf(name);
    const made = await one(`made.${name}`, 3, 1, 5, (v, b) => standIn(v, b, name));
    const silent = made.peak <= 1e-6;
    if (!silent) sounds.push(made);
    const { ref, rolloff, max, send } = s.space;
    const space = [ref, rolloff, max, send];
    book[name] = { n: s.n, gain: s.gain, vary: s.vary, hud: s.bus === 'hud', set: s.set, cat: s.cat, space, loop: !!s.loop, from: s.from ?? 'sfx', made: !silent };
  }
  return { sounds, book };
}

// ── The ears ─────────────────────────────────────────────────────────────────
// What is somewhere in the world goes through Chrome's own head (`panningModel: 'HRTF'`). The mixer has
// a simpler one: for each ear a gain and two steps of a low pass, by the direction, and the same bend
// of the lows for all. Here the gains and the low passes are found that come nearest to the real one.
const BEND = { more: 2, hz: 400, cut: 90 };
const UP = [-60, -30, 0, 30, 60];
const ROUND = 24;

const pole = (hz: number, f: number): [number, number] => {
  const c = 1 - Math.exp((-2 * Math.PI * hz) / RATE), w = (2 * Math.PI * f) / RATE;
  const re = 1 - (1 - c) * Math.cos(w), im = (1 - c) * Math.sin(w), d = re * re + im * im;
  return [(c * re) / d, (-c * im) / d];
};
const level = ([re, im]: [number, number]) => 10 * Math.log10(re * re + im * im + 1e-9);

async function head() {
  // Chrome reads its head on a thread of its own, and whoever renders meanwhile may wait for ever.
  const first = new OfflineAudioContext(1, 128, RATE).createPanner();
  first.panningModel = 'HRTF';
  await new Promise((done) => setTimeout(done, 1000));
  // Most of what a shot or a blow is made of lies low.
  const bands = Array.from({ length: 16 }, (_, i) => 60 * 2 ** (i / 2)).map((hz) => ({ hz, counts: hz < 300 ? 3 : hz < 1500 ? 1.5 : hz < 5000 ? 0.7 : 0.2 }));
  const bend = bands.map(({ hz }) => {
    const [a, b] = [pole(BEND.hz, hz), pole(BEND.cut, hz)];
    return level([1 + BEND.more * a[0] - (1 + BEND.more) * b[0], BEND.more * a[1] - (1 + BEND.more) * b[1]]);
  });
  const lows = Array.from({ length: 66 }, (_, i) => 500 * 1.06 ** i).map((hz) => ({ hz, falls: bands.map((b) => 2 * level(pole(hz, b.hz))) }));
  const from = async (up: number, round: number) => {
    const ctx = new OfflineAudioContext(1, 1024, RATE);
    const pan = ctx.createPanner();
    pan.panningModel = 'HRTF';
    pan.positionX.value = Math.sin(round) * Math.cos(up);
    pan.positionY.value = Math.sin(up);
    pan.positionZ.value = -Math.cos(round) * Math.cos(up);
    const click = ctx.createBufferSource();
    click.buffer = ctx.createBuffer(1, 1, RATE);
    click.buffer.getChannelData(0)[0] = 1;
    const left = ctx.createChannelSplitter(2);
    click.connect(pan).connect(left).connect(ctx.destination);
    click.start();
    const heard = (await ctx.startRendering()).getChannelData(0);
    // The mean of a third of an octave, so that no single notch counts.
    const wants = bands.map(({ hz }, i) => {
      let sum = 0;
      for (let k = -4; k <= 4; k++) {
        const w = (2 * Math.PI * hz * 2 ** (k / 24)) / RATE;
        let re = 0, im = 0;
        heard.forEach((v, n) => { re += v * Math.cos(w * n); im -= v * Math.sin(w * n); });
        sum += (re * re + im * im) / 9;
      }
      return 10 * Math.log10(sum + 1e-9) - bend[i];
    });
    const all = bands.reduce((s, b) => s + b.counts, 0);
    const tried = lows.map(({ hz, falls }) => {
      const gain = bands.reduce((s, b, i) => s + b.counts * (wants[i] - falls[i]), 0) / all;
      return { hz, gain, off: bands.reduce((s, b, i) => s + b.counts * (wants[i] - falls[i] - gain) ** 2, 0) };
    });
    const { hz, gain } = tried.reduce((a, b) => (b.off < a.off ? b : a));
    return [+(10 ** (gain / 20)).toFixed(4), Math.round(hz)];
  };
  // The left ear; the right one is its mirror. Round to the right, beginning in front.
  const turn = Array.from({ length: ROUND }, (_, i) => (i * 2 * Math.PI) / ROUND);
  const left = await Promise.all(UP.map((up) => Promise.all(turn.map((round) => from((up * Math.PI) / 180, round)))));
  first.disconnect(); // (until now it had to stay)
  return { ...BEND, up: UP, left };
}

// ── The machines ─────────────────────────────────────────────────────────────
// The web game has rules there instead of a table. Each is asked everything it can be asked, and the
// answers are the table.
const GAMES: GameId[] = ['popcorn', 'double', 'overcharge', 'drop', 'blackjack', 'poker', 'mines'];
const WHOLE = Array.from({ length: 47 }, (_, i) => i - 16);
const PARTS = Array.from({ length: 19 }, (_, i) => (i + 1) / 20);
const ASKED = [...WHOLE, ...PARTS].sort((a, b) => a - b);

type Answer = { hits?: object[]; reels?: string; film?: string; room?: readonly number[]; hush?: true; pot?: true; paid?: true; now?: number; not?: number };

const bits = (m: Mood) => (m.show ? 1 : 0) | (m.pot ? 2 : 0) | (m.tallies ? 4 : 0);
const hit = ({ file, after, st, db, pan, take }: Hit) => ({ file, after, st, db, pan: pan ? Math.round(pan * 1000) / 1000 : undefined, take: take && Math.max(1, Math.floor(take)) });

function ask(game: GameId, from: number, name: string, d: number): Answer {
  const m = { ...mood(game), show: !!(from & 1), pot: !!(from & 2), tallies: !!(from & 4) };
  const is: Moment = momentOf(m, name, d);
  const to = bits(m);
  return {
    hits: is.hits?.length ? is.hits.map(hit) : undefined,
    reels: is.reels,
    film: is.film === null ? 'none' : is.film,
    room: is.room,
    hush: is.hush,
    pot: is.pot,
    paid: is.paid,
    // What is so from now on, and what no longer.
    now: to & ~from || undefined,
    not: from & ~to || undefined,
  };
}

// The notes are for whole steps only; between two of them the lower one is meant.
const finite = (a: Answer) => (a.hits ?? []).every((h) => Number.isFinite((h as Hit).st ?? 0));

// [moods it holds for, as bits of a byte; then from which detail on, and what]
type Rule = [number, [number, Answer][]];

function rules(game: GameId, name: string): Rule[] {
  const by = new Map<string, number>();
  for (let from = 0; from < 8; from++) {
    const runs: [number, Answer][] = [];
    for (const d of ASKED) {
      const is = [d, Math.floor(d * 5) / 5, Math.floor(d)].map((at) => ask(game, from, name, at)).find(finite);
      if (!is) throw new Error(`${game} says ${name} without a note`);
      if (!runs.length || JSON.stringify(runs[runs.length - 1][1]) !== JSON.stringify(is)) runs.push([d, is]);
    }
    const text = JSON.stringify(runs);
    by.set(text, (by.get(text) ?? 0) | (1 << from));
  }
  return [...by].map(([text, moods]) => [moods, JSON.parse(text)]);
}

function cornerBook(names: readonly string[], tunes: object) {
  const nothing = (r: Rule[]) => r.every(([, runs]) => runs.every(([, a]) => Object.values(a).every((v) => v === undefined)));
  const games = Object.fromEntries(
    GAMES.map((game) => {
      const says = names.map((n) => [n, rules(game, n)] as const).filter(([, r]) => !nothing(r));
      return [game, { sets: setsOf(game), says: Object.fromEntries(says) }];
    }),
  );
  const battle = Object.fromEntries(
    (['land', 'count', 'sweep', 'equal'] as BattleCue[]).map((cue) => {
      const all = cue === 'count' ? WHOLE : [0];
      return [cue, all.map((d) => [d, { hits: battleHits(cue, d).map(hit) }])];
    }),
  );
  const files = Object.fromEntries(Object.entries(CORNER_FILES).map(([f, [set, n, gain]]) => [f, { set, n, gain, from: set === 'coins' ? 'sfx' : 'corner' }]));
  // Others' cases and cars: which recording, and for each detail its take and how loud.
  const lot = Object.fromEntries(
    Object.entries({ ...CASE_CUES, ...CAR_CUES }).map(([cue, { file, which, level }]) => [
      cue,
      { file, battle: cue in CASE_CUES, by: [0, 0.25, 0.5, 0.75, 1, 2, 3, 4, 5, 6, 7].map((d) => [d, Math.floor(which?.(d) ?? 0), level?.(d) ?? 1]) },
    ]),
  );
  return { files, games, battle, lot, hall: HALL, tunes };
}

const decode = (file: string) => {
  const bytes = Uint8Array.from(atob(file), (c) => c.charCodeAt(0));
  return new OfflineAudioContext(1, 1, RATE).decodeAudioData(bytes.buffer);
};

async function word(name: string, file: string): Promise<Sound> {
  const got = await decode(file);
  const mono = new Float32Array(got.length);
  for (let c = 0; c < got.numberOfChannels; c++) {
    got.getChannelData(c).forEach((v, i) => (mono[i] += v / got.numberOfChannels));
  }
  return pack(name, RATE, [mono], true);
}

// Who matters more than whom, and the voices there are.
function announcer(voices: Record<string, object>, retired: object) {
  const packs = ANNOUNCER_PACKS.filter((p) => voices[p.id]).map(({ id, name }) => ({ id, name, lines: voices[id] }));
  return { rules: CLIP_RULES, late: LATE_SEC, must_late: MUST_LATE_SEC, core: CORE_CLIPS, packs, first: DEFAULT_ANNOUNCER_PACK, retired };
}

// `words`: what the free announcer says, `clips`: the recordings by the names of their files. Without
// those the sounds are what the web game plays until it has them.
async function all(words: Record<string, string[]>, clips: Record<string, string>, given: { moments: string[]; accents: string[]; zooms: number[]; tunes: object; voices: Record<string, object>; retired: object }) {
  const list: Promise<Sound>[] = [];
  const buffers = Object.fromEntries(await Promise.all(Object.entries(clips).map(async ([k, f]) => [k, await decode(f)] as const)));
  const layer: Layers = (name, take) => {
    const { n, gain } = SAMPLES[name];
    const buf: AudioBuffer | undefined = buffers[`${name}_${(take % n) + 1}`];
    return buf && { buf, gain, rate: 1 };
  };
  let seed = 1;
  // `takes` of it, so that it never sounds the same twice in a row.
  const add = (name: string, takes: number, seconds: number, channels: number, make: (v: Voice, b: NoiseBank, take: number) => void) => {
    for (let i = 0; i < takes; i++) list.push(ordinary(name, seconds, channels, seed++, (v, b) => make(v, b, i)));
  };
  const alone = (v: Voice, l: Layer, gain = 1) => {
    if (l) v.sample(l.buf, v.t, l.rate).connect(v.gain(l.gain * gain, v.out));
    return l !== undefined;
  };
  add('fire', 3, 1.8, 2, (v, b, i) => railShot(v, b, true, 1, layer('rail', i)));
  add('fire.far', 3, 1.6, 1, (v, b) => railShot(v, b, false, 0.5));
  add('hum', 1, RAIL_COOLDOWN + 0.3, 1, (v) => chargeHum(v, RAIL_COOLDOWN));
  add('ready', 1, 0.6, 1, readyCue);
  add('hit', 2, 0.6, 1, (v, b) => hitTick(v, b, false));
  add('hit.head', 2, 0.6, 1, (v, b) => hitTick(v, b, true));
  add('gib', 3, 1.6, 2, (v, b, i) => robotBreak(v, b, false, 1, layer('kill', i)));
  add('gib.head', 3, 1.6, 2, (v, b, i) => robotBreak(v, b, true, 1, layer('kill', i)));
  add('gib.far', 3, 1.6, 1, (v, b) => robotBreak(v, b, false, 0.5));
  add('death', 4, 3.0, 2, (v, b, i) => deathHit(v, b, false, layer('death', i), layer('death-parts', i)));
  add('whip', 3, 0.8, 1, (v, b, i) => void (alone(v, layer('near-miss', i)) || standIn(v, b, 'near-miss')));
  add('jump.air', 2, 0.8, 1, airJump);
  add('dash', 2, 1.0, 2, (v, b) => dash(v, b, 0, true));
  add('dash.far', 2, 1.0, 1, (v, b) => dash(v, b, 0, false));
  add('boost', 2, 1.6, 1, (v, b) => boost(v, b, 1));
  add('boost.far', 2, 1.6, 1, (v, b) => boost(v, b, 0.5));
  for (let n = 2; n <= 10; n++) add(`multi.${n}`, 1, 1.4, 1, (v, b) => multiSting(v, b, n));
  for (const n of [1, 2, 3, 4, 5]) add(`streak.${n}`, 1, 1.4, 1, (v) => streakSting(v, n));
  for (const kind of ['bell', 'knock'] as const) {
    add(`hit.${kind}`, 2, 0.8, 1, (v, b) => hitTick(v, b, false, kind));
    add(`hit.${kind}.head`, 2, 0.8, 1, (v, b) => hitTick(v, b, true, kind));
  }
  add('death.wet', 2, 3.0, 2, (v, b, i) => deathHit(v, b, true, layer('death', i), layer('death-parts', i), layer('death-water', i)));
  for (const sec of given.zooms) add(`zoom.${sec}`, 1, sec + 0.8, 2, (v, b) => camZoom(v, b, sec));
  add('burst', 3, 1.8, 2, (v, b, i) => camBurst(v, b, layer('cam-burst', i)));
  for (const kind of SAMPLE_NAMES.filter((n) => n.startsWith('parting-')).map((n) => n.slice(8) as PartingSound)) {
    add(`parting.${kind}`, 1, 2, 2, (v, b) => partingShot(v, b, kind));
  }
  for (const style of given.accents) add(`accent.${style}`, 2, 1, 1, (v, b) => finisherAccent(v, b, style));
  const doors = { through: doorThrough, stir: doorStir, out: lampsOut, strike: lampsOn };
  for (const [name, make] of Object.entries(doors)) add(`room.${name}`, 2, 1.5, 1, make);
  // What the settings let one hear of a kill.
  add('gib.taste', 1, 1.6, 2, (v, b) => gib(v, b, false, 1));
  add('title', 1, 2.5, 1, (v) => playTitleSting(v.ctx as AudioContext, v.out));
  const figures: StingName[] = ['first-blood', 'headshot', 'jump-shot', 'match-point', 'victory', 'defeat', 'comeback', 'objective', 'reward'];
  for (const name of figures) add(`sting.${name}`, 1, 3, 1, (v, b) => sting(v, b, name));
  const { grounds, beds, maps } = places();
  for (const { name: id, surface: s } of grounds) {
    add(`step@${id}`, 6, 0.5, 1, (v, b) => footstep(v, b, s, 1));
    add(`jump@${id}`, 2, 0.7, 1, (v, b) => jump(v, b, s, false));
    add(`jump.hup@${id}`, 2, 0.7, 1, (v, b) => jump(v, b, s, true));
    add(`land.soft@${id}`, 2, 0.8, 1, (v, b) => land(v, b, s, 5));
    add(`land@${id}`, 2, 0.9, 1, (v, b) => land(v, b, s, 10));
    add(`land.hard@${id}`, 2, 1.1, 1, (v, b) => land(v, b, s, 17));
    add(`kick@${id}`, 2, 0.8, 1, (v, b) => wallKick(v, b, s));
  }
  for (const stuff of STUFFS) {
    add(`wall.${stuff}`, 3, 1.2, 1, (v, b, i) => {
      alone(v, layer('impact', i), 0.45);
      wallHit(v, b, stuff);
    });
  }
  // Nothing in them is higher than a lower rate has room for, and least of all in the rooms.
  for (const [name, layers] of beds) list.push(bed(name, layers, name === 'any' || name.startsWith('backrooms') ? 4 : 3));
  for (const [name, files] of Object.entries(words)) for (const file of files) list.push(word(`say.${name}`, file));
  const echoes = Object.fromEntries(Object.keys(maps).map((id) => [id, id === 'backrooms' ? NEAR_ROOM : mapAudio(id).room]));
  // One finisher has nothing of its own.
  const sounds = (await Promise.all(list)).filter((s) => s.peak > 1e-6);
  const ui = await pages();
  const named = await files();
  sounds.push(...ui.sounds, ...named.sounds);
  return { rooms: echoes, sounds, book: { maps, skull: await head(), zooms: given.zooms, pages: ui.book, files: named.book, corner: cornerBook(given.moments, given.tunes), music: { songs: SONGS, tunes: TUNES }, announcer: announcer(given.voices, given.retired) } };
}

(globalThis as unknown as { __sounds: typeof all }).__sounds = all;
