// Runs in a headless Chrome: plays the web game's own sound code into memory, one sound at a time,
// dry and without the mixer. `sounds.ts` starts it and packs what it gives back.
import { NoiseBank, Voice, seedSfxRandom } from '@web/game/sfx/core';
import { AmbienceBed, MAP_AUDIO } from '@web/game/sfx/map-audio';
import { airJump, boost, dash, footstep, jump, land, wallKick } from '@web/game/sfx/movement-sfx';
import { deathHit, type Layer } from '@web/game/sfx/death-sfx';
import { robotBreak, wallHit } from '@web/game/sfx/hit-sfx';
import { SAMPLES } from '@web/game/sfx/samples';
import { standIn } from '@web/game/sfx/stand-ins';
import { multiSting, sting, streakSting, type StingName } from '@web/game/sfx/stings';
import { chargeHum, hitTick, railShot, readyCue } from '@web/game/sfx/weapon-sfx';
import { MAPS as STUFF } from '@web/game/fx/surfaces';
import { RAIL_COOLDOWN } from '@web/game/constants';
import { NATIVE_MAPS } from './names';

const RATE = 48000;
const BED_RATE = 24000;
const BED = 12;
const BLEND = 2;

export type Sound = { name: string; rate: number; channels: number; peak: number; data: string };
type Make = (v: Voice, bank: NoiseBank) => void;
// A recording by its name, its first take being 1.
type Layers = (name: 'rail' | 'kill' | 'death' | 'death-parts' | 'near-miss' | 'impact', take: number) => Layer;

// A sound is over once it stays below this share of its loudest moment (-66 dB).
const QUIET = 0.0005;

function pack(name: string, rate: number, parts: Float32Array[], cut: boolean): Sound {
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

async function one(name: string, seconds: number, channels: number, seed: number, make: Make): Promise<Sound> {
  const ctx = new OfflineAudioContext(channels, Math.round(RATE * seconds), RATE);
  seedSfxRandom(seed);
  const bank = new NoiseBank(ctx);
  const v = new Voice(ctx, 0, 1);
  make(v, bank);
  v.out.connect(ctx.destination);
  const got = await ctx.startRendering();
  return pack(name, RATE, Array.from({ length: channels }, (_, c) => got.getChannelData(c)), true);
}

// Twelve seconds that run into their own beginning.
async function bed(id: string): Promise<Sound> {
  const ctx = new OfflineAudioContext(1, BED_RATE * (BED + BLEND + 1), BED_RATE);
  seedSfxRandom(77);
  new AmbienceBed(ctx, new NoiseBank(ctx), MAP_AUDIO[id].bed, ctx.destination, 0.5);
  const got = (await ctx.startRendering()).getChannelData(0).subarray(BED_RATE);
  const out = got.slice(0, BED_RATE * BED);
  for (let i = 0; i < BED_RATE * BLEND; i++) {
    const k = ((i / (BED_RATE * BLEND)) * Math.PI) / 2;
    out[i] = got[i] * Math.sin(k) + got[i + BED_RATE * BED] * Math.cos(k);
  }
  return pack(`bed@${id}`, BED_RATE, [out], false);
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

// `words`: what the announcer says, `clips`: the recordings by the names of their files. Without
// those the sounds are what the web game plays until it has them.
async function all(words: Record<string, string[]>, clips: Record<string, string>) {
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
    for (let i = 0; i < takes; i++) list.push(one(name, seconds, channels, seed++, (v, b) => make(v, b, i)));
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
  const figures: StingName[] = ['first-blood', 'headshot', 'jump-shot', 'match-point', 'victory', 'defeat'];
  for (const name of figures) add(`sting.${name}`, 1, 3, 1, (v, b) => sting(v, b, name));
  for (const id of NATIVE_MAPS) {
    const s = MAP_AUDIO[id].surface;
    add(`step@${id}`, 6, 0.5, 1, (v, b) => footstep(v, b, s, 1));
    add(`jump@${id}`, 2, 0.7, 1, (v, b) => jump(v, b, s, false));
    add(`jump.hup@${id}`, 2, 0.7, 1, (v, b) => jump(v, b, s, true));
    add(`land.soft@${id}`, 2, 0.8, 1, (v, b) => land(v, b, s, 5));
    add(`land@${id}`, 2, 0.9, 1, (v, b) => land(v, b, s, 10));
    add(`land.hard@${id}`, 2, 1.1, 1, (v, b) => land(v, b, s, 20));
    add(`kick@${id}`, 2, 0.8, 1, (v, b) => wallKick(v, b, s));
    for (const slot of ['wall', 'floor'] as const) {
      add(`${slot}@${id}`, 3, 1.2, 1, (v, b, i) => {
        alone(v, layer('impact', i), 0.45);
        wallHit(v, b, STUFF[id][slot][0]);
      });
    }
    list.push(bed(id));
  }
  for (const [name, files] of Object.entries(words)) for (const file of files) list.push(word(`say.${name}`, file));
  const rooms = Object.fromEntries(NATIVE_MAPS.map((id) => [id, MAP_AUDIO[id].room]));
  return { rooms, sounds: await Promise.all(list) };
}

(globalThis as unknown as { __sounds: typeof all }).__sounds = all;
