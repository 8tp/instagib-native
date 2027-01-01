// What a kill, a spawn and a parting shot are made of: the shader of a robot that burns, freezes or
// is cut into slices, how the parts of one fly for every finisher, where on its armour the sparks
// and splinters leave it, and the colours of them all.
import { BLACK_ASH, CONFETTI, FLAME, MOTION, PALE_ASH, TEAR } from '@web/game/character/gibs';
import { createCharacterMaterial, getBodySamples, prepareBody } from '@web/game/character/body';
import { BODY_IDS } from '@web/game/character/robots/registry';
import { CARD } from '@web/game/effects';
import * as finishers from '@web/game/fx/finishers';
import { FINISHER_TIMING } from '@web/game/fx/fx-settings';
import { CUTS } from '@web/game/fx/rail-looks';
import { VIEWMODEL_BASE, VIEWMODEL_MOTION, WALK_SPEED } from '@web/game/constants';
import { FIDGETS, FLOURISH, INSPECT, INSPECT_BARE, RAISE, TOUCHES, type Clip, type HandKey } from '@web/game/gun/hands/clips';
import { STRANGE_RANKS } from '@web/game/items/types';
import { gripOf } from '@web/game/gun/hands/grips';
import { AWAY } from '@web/game/gun/hands/index';
import { POSES } from '@web/game/gun/hands/poses';
import { handQuat } from '@web/game/gun/hands/rig';
import * as viewmodel from '@web/game/viewmodel-motion';
import { mkdirSync, writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { pieces } from './finishes';
import { translate, type Known } from './glsl';
import { Pack } from './pack';
import { MODELS } from './people';

const PERSON = (name: string, t = 'vec3') => ({ t, as: `people[who].${name}` });
const FATE = (name: string, t = 'float') => ({ t, as: `dying[who].${name}` });
// As in people.ts, but for what only a dying one has.
const KNOWN: Known = {
  vMat: { t: 'vec4', as: 'made' }, vEdge: { t: 'vec3', as: 'creases' }, vBary: { t: 'vec3', as: 'corner' }, vRest: { t: 'vec3', as: 'rest' },
  vViewPosition: { t: 'vec3', as: 'to_eye' }, normal: { t: 'vec3', as: 'seen_normal' }, diffuseColor: { t: 'vec4', as: 'diffuseColor' },
  totalEmissiveRadiance: { t: 'vec3', as: 'glow' }, roughOut: { t: 'float', as: 'rough' }, metalOut: { t: 'float', as: 'metal' },
  coatOut: { t: 'float', as: 'coat' }, clothOut: { t: 'float', as: 'cloth' },
  uPlayer: PERSON('color.rgb'), uVisorCore: PERSON('core.rgb'), uVisorEdge: PERSON('slits.rgb'), uRim: PERSON('rim.rgb'),
  uLift: PERSON('core.w', 'float'), uRimStr: PERSON('rim.w', 'float'),
  uGlow: { t: 'float', as: 'select(1.0, dying[who].aside.w, dying[who].since.w > 0.0)' }, uGlowCol: PERSON('fate.rgb'), uBurn: PERSON('fate.w', 'float'),
  uDyeP: PERSON('dye', 'vec4'), uDyeF: PERSON('finish.xy', 'vec2'), uDyeA: PERSON('dye_a.rgb'), uDyeB: PERSON('dye_b.rgb'), uDyeC: PERSON('dye_c.rgb'),
  uDyeTime: { t: 'float', as: 'frame.eye.w' }, uDyeCalm: { t: 'float', as: 'frame.forward.w' },
  uFxTime: FATE('since.x'), uFxCalm: FATE('since.y'), uKneeY: FATE('since.z'), uRainbow: FATE('since.w'),
  uEdgeCol: FATE('edge.rgb', 'vec3'), uAsh: FATE('edge.w'),
  uCrystalCol: FATE('crystal.rgb', 'vec3'), uCrystal: FATE('crystal.w'),
  uArcCol: FATE('arc.rgb', 'vec3'), uArc: FATE('arc.w'),
  uDissolveDir: FATE('way', 'vec4'), uDissolve: FATE('cut.x'), uDissolveH: { t: 'float', as: '0.0' }, uCharLine: FATE('cut.y'), uBands: FATE('cut.zw', 'vec2'),
  uBandT: { t: 'float[8]', as: (i) => `dying[who].bands[${i}].x` },
  uFlash: { t: 'vec3', as: 'vec3f(0.0)' }, uFarEdge: { t: 'vec3', as: 'vec3f(0.0)' }, vBone: { t: 'float', as: 'bone_of' }, vIgWorldY: { t: 'float', as: 'height' },
};

function skinShader(): string {
  const names = ['common', 'color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'emissivemap_fragment'];
  const p = pieces(createCharacterMaterial().material, names);
  const common = p['f:common'].split('\n').filter((l) => !/^\s*(varying|uniform) /.test(l)).join('\n');
  // Ours are as many bands as are cut, not as many as there is room for.
  const body = names.slice(1).map((n) => p[`f:${n}`]).join('\n').replaceAll('0, 23)', '0, 7)');
  const ends = `roughOut = roughnessFactor;\nmetalOut = metalnessFactor;
coatOut = max(vMat.x * (1.0 - uBurn) * (1.0 - igAsh) * (1.0 - step(0.7, igRough0) * igDyeW), uCrystal);
clothOut = (1.0 - vMat.x) * (1.0 - step(0.5, vMat.z)) * (1.0 - step(0.01, vMat.w)) * (1.0 - igDyeBody) * (1.0 - igAsh);`;
  return translate(`${common}\nvoid bodyLooks() {\n${body}\n${ends}\n}`, { starts: ['bodyLooks'], known: KNOWN }).text.join('\n\n');
}

const rgb = (c: THREE.Color | readonly number[] | number) => (typeof c === 'number' ? new THREE.Color(c) : c instanceof THREE.Color ? c : new THREE.Color(...(c as [number, number, number]))).toArray().map((v) => Number(v.toFixed(5)));

// The moves of the gun and of the hands on it (gun/hands/clips.ts), with every hand turned already.
const fixed = (a: ArrayLike<number>) => Array.from(a, (v) => Number(v.toFixed(6)));
const hand = (k: HandKey) =>
  k.on === 'grip' ? { on: k.on } : { on: k.on, at: k.p, turn: fixed(handQuat(-1, k.f, k.n, new THREE.Quaternion()).toArray()), bend: fixed(POSES[k.pose]) };
const clip = (c: Clip) => ({
  seconds: c.sec,
  idle: !!c.idle,
  gun: c.gun.map(([t, d, e]) => [t, d, e ?? 'both']),
  low: (c.low ?? []).map(([t, d, e]) => [t, d, e ?? 'both']),
  left: c.left.map(([t, k, e]) => [t, hand(k), e ?? 'both']),
  // How far the finger is off the trigger.
  right: (c.right ?? []).map(([t, pose, e]) => [t, pose === 'rest' ? 1 : 0, e ?? 'both']),
});

// How our own gun moves (viewmodel-motion.ts).
function held() {
  const { CARRY_BARE, CARRY_HANDS, CLIP_OUT, CUT_OUT, INSPECT_TURN, FIDGET_FIRST, IN_HAND, MUZZLE, ZOOM_EXTRA } = viewmodel;
  return {
    motion: VIEWMODEL_MOTION,
    base: [VIEWMODEL_BASE.x, VIEWMODEL_BASE.y, VIEWMODEL_BASE.z],
    walk: WALK_SPEED,
    bare: CARRY_BARE,
    hands: CARRY_HANDS,
    zoom_extra: [ZOOM_EXTRA.x, ZOOM_EXTRA.y],
    muzzle: [0, MUZZLE.y, MUZZLE.z],
    clip_out: CLIP_OUT,
    cut_out: CUT_OUT,
    inspect_turn: INSPECT_TURN,
    fidget_first: FIDGET_FIRST,
    in_hand: IN_HAND,
    away: [AWAY.x, AWAY.y],
    clips: { raise: clip(RAISE), inspect: clip(INSPECT), inspect_bare: clip(INSPECT_BARE), flourish: clip(FLOURISH) },
    fidgets: FIDGETS.map(clip),
    touches: Object.fromEntries(Object.entries(TOUCHES).map(([k, c]) => [k, clip(c as Clip)])),
    // In the order of the guns in hands.pack: how far out a hand lies on its side.
    flanks: MODELS.map((m) => gripOf(m).flank),
    slaps: MODELS.map((m) => gripOf(m).reload === 'slap'),
  };
}

export async function exportMoments(root: string): Promise<string> {
  for (const body of BODY_IDS) await prepareBody(body);
  const made = `${root}/crates/render/src/moments/made`;
  mkdirSync(made, { recursive: true });
  writeFileSync(`${made}/dying_skin.wgsl`, `// What a robot is made of while it burns, freezes, dissolves or is cut into slices.\n// Written by tools/export from character/body.ts of the web game. Change it there.\n\n${skinShader()}\n`);

  const pack = new Pack();
  const samples = BODY_IDS.map((b) => {
    const s = getBodySamples(b);
    return Array.from({ length: s.count }, (_, i) => [s.pos[i * 3], s.pos[i * 3 + 1], s.pos[i * 3 + 2], s.bone[i] + s.kind[i] * 64]);
  });
  const f = finishers as unknown as Record<string, readonly THREE.Color[]>;
  const sets = ['FIRE', 'SOOT', 'ASH', 'ICE', 'DEEP', 'CANDY', 'VOLT', 'HUES', 'PINS'] as const;
  // (Those that have the robot's own colours in them too are short: the last one is that.)
  const own = { ICE: 3, PINS: 1 } as Record<string, number>;
  const bytes = pack.write(`${root}/assets/moments/moments.pack`, {
    motions: Object.fromEntries(Object.entries(MOTION).map(([k, m]) => [k, { ...m, hold: Number.isFinite(m.hold) ? m.hold : 1e9 }])),
    tear: TEAR,
    timing: FINISHER_TIMING,
    sets: Object.fromEntries(sets.map((s) => [s.toLowerCase(), f[s].slice(0, own[s] ?? f[s].length).map(rgb)])),
    confetti: CONFETTI.map(rgb),
    flames: FLAME.map(rgb),
    ashes: [BLACK_ASH, PALE_ASH].map(rgb),
    card: CARD.map(rgb),
    cuts: CUTS,
    held: held(),
    ranks: STRANGE_RANKS.map((r) => r.kills),
    samples: pack.add(new Float32Array(samples.flat(2))),
  });
  return `${Object.keys(MOTION).length} ways to fall apart, ${(bytes / 1e3).toFixed(0)} kB`;
}
