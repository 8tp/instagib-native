// The robots: their meshes, their skeleton and how it holds every gun, the taunts with what they
// hold in their hands, the paints, and the shader of it all. Last, a few seconds of the web game's
// animator as it moved, which ours is tested against.
import { RAILGUN_FINISHES, EMOTES } from '@web/game/cosmetics';
import { createCharacterMaterial, getBodyGeometry, prepareBody } from '@web/game/character/body';
import { Character } from '@web/game/character/character';
import { FAR_EDGE_INK } from '@web/game/character/far-edge';
import { attachRailgun } from '@web/game/character/gun';
import { CLIP as HERO_CLIP, HERO } from '@web/game/character/hero';
import { STANCE, holdFor } from '@web/game/character/hold';
import { PoseSpec } from '@web/game/character/pose';
import { B, BONE_COUNT, BONE_NAMES, PARENT, REST_ABS, SOCKETS } from '@web/game/character/rig';
import { BODY_IDS, type BodyId } from '@web/game/character/robots/registry';
import { CharacterAnimator } from '@web/game/character-anim';
import { DYES } from '@web/game/dyes';
import { buildProp } from '@web/game/emote-props';
import { POSES } from './plaza-words';
import { emoteClip, emoteStance, type AnyEmoteKind } from '@web/game/emotes';
import { writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { pieces } from './finishes';
import { translate, type Known } from './glsl';
import { Pack } from './pack';
import { squeeze } from './squeeze';
import { variants } from './variants';
import { kind } from './wear';

export const PROPS = ['glyphL', 'ggSign', 'mic', 'teacup', 'saucer', 'broom'] as const;
export const MODELS = [null, ...RAILGUN_FINISHES.flatMap((f) => (f.data.model ? [f.data.model] : []))];

const PERSON = (name: string, t = 'vec3') => ({ t, as: `people[who].${name}` });
// What only a body that is falling apart has; ours falls apart in its own way.
const NEVER = (t: string, as = '0.0') => ({ t, as });
const KNOWN: Known = {
  vMat: { t: 'vec4', as: 'made' }, vEdge: { t: 'vec3', as: 'creases' }, vBary: { t: 'vec3', as: 'corner' }, vRest: { t: 'vec3', as: 'rest' },
  vViewPosition: { t: 'vec3', as: 'to_eye' }, normal: { t: 'vec3', as: 'seen_normal' }, diffuseColor: { t: 'vec4', as: 'diffuseColor' },
  totalEmissiveRadiance: { t: 'vec3', as: 'glow' }, roughOut: { t: 'float', as: 'rough' }, metalOut: { t: 'float', as: 'metal' },
  coatOut: { t: 'float', as: 'coat' }, clothOut: { t: 'float', as: 'cloth' },
  uPlayer: PERSON('color.rgb'), uVisorCore: PERSON('core.rgb'), uVisorEdge: PERSON('slits.rgb'), uRim: PERSON('rim.rgb'),
  uLift: PERSON('core.w', 'float'), uRimStr: PERSON('rim.w', 'float'),
  uOwn: { t: 'float', as: 'f32(OWN)' },
  uGlow: NEVER('float', '1.0'), uGlowCol: PERSON('fate.rgb'), uBurn: PERSON('fate.w', 'float'),
  uDyeP: PERSON('dye', 'vec4'), uDyeF: PERSON('finish.xy', 'vec2'), uDyeA: PERSON('dye_a.rgb'), uDyeB: PERSON('dye_b.rgb'), uDyeC: PERSON('dye_c.rgb'),
  uDyeTime: { t: 'float', as: 'frame.eye.w' }, uDyeCalm: { t: 'float', as: 'frame.forward.w' },
  uFxTime: NEVER('float'), uFxCalm: NEVER('float'), uDissolve: NEVER('float'), uDissolveH: NEVER('float'), uEdgeCol: NEVER('vec3', 'vec3f(0.0)'),
  uAsh: NEVER('float'), uCharLine: NEVER('float', '-2.0'), uCrystal: NEVER('float'), uCrystalCol: NEVER('vec3', 'vec3f(0.0)'), uBands: NEVER('vec2', 'vec2f(0.0)'),
  uArc: NEVER('float'), uArcCol: NEVER('vec3', 'vec3f(0.0)'), uRainbow: NEVER('float'), uFlash: NEVER('vec3', 'vec3f(0.0)'), uKneeY: NEVER('float', '-10000.0'),
  uDissolveDir: NEVER('vec4', 'vec4f(0.0)'), uFarEdge: { t: 'vec3', as: 'far' },
  inkOut: { t: 'vec4', as: 'ink' }, vBone: NEVER('float'), vIgWorldY: NEVER('float'),
};

// The parts of the web's text that only a dying body runs, which would leave nothing but noise here.
function alive(text: string): string {
  const out: string[] = [];
  let skip = 0;
  for (const line of text.split('\n')) {
    const opens = (line.match(/\{/g) ?? []).length - (line.match(/\}/g) ?? []).length;
    if (skip) { skip += opens; continue; }
    if (/^\s*if \((uDissolve|uBands\.x|uArc|uFxTime|uRainbow|uCharLine|uCrystal|igCut|igAsh)\b.*\{\s*$/.test(line)) { skip = opens; continue; }
    if (/^\s*if \((uBands\.x|igCut|uCrystal|uFxTime)\b.*;\s*$/.test(line)) continue;
    out.push(line);
  }
  return out.join('\n');
}

// On our own arms (`upClose` in gun/hands/index.ts): what is there to be seen across the arena is
// less, and a nebula has more night and less cloud.
function ownToo(text: string): string {
  const put = (t: string, a: string, b: string) => {
    if (t.split(a).length !== 2) throw new Error(`the body's shader no longer has ${a}`);
    return t.replace(a, b);
  };
  let t = put(text, 'float igFr2 =', 'igFres *= mix(1.0, 0.55, uOwn);\n  float igFr2 =');
  t = put(t, 'igEdge * 0.65', 'igEdge * mix(0.65, 0.3, uOwn)');
  return put(t, 'igDyeBody = 0.6;', 'igDyeBody = 0.6; igTint = mix(igTint, mix(uDyeA * 0.6, igTint, 0.45), uOwn);');
}

// The rim of robots far away comes over their light, which is not there yet: each `outgoingLight = mix(outgoingLight,
// ink, much)` is kept as what comes on top, and as how much of the light is left.
function ink(): string {
  const mix = /outgoingLight = mix\(outgoingLight, (.*)\);$/;
  let found = 0;
  const lines = FAR_EDGE_INK.filter((l) => !l.startsWith('#include')).map((l) => l.replace(mix, (_, both: string) => {
    let deep = 0;
    const comma = [...both].findLastIndex((c) => { deep += c === ')' ? 1 : c === '(' ? -1 : 0; return c === ',' && deep === 0; });
    found++;
    return `{ float igInk = ${both.slice(comma + 1)}; inkOut = vec4(mix(inkOut.rgb, ${both.slice(0, comma)}, igInk), inkOut.a * (1.0 - igInk)); }`;
  }));
  if (found !== 2 || lines.join('').includes('outgoingLight')) throw new Error('the rim of far robots is put on in another way now');
  return lines.join('\n');
}

function skinShader(): string {
  const names = ['common', 'color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'emissivemap_fragment'];
  const p = pieces(createCharacterMaterial().material, names);
  const common = p['f:common'].split('\n').filter((l) => !/^\s*(varying|uniform) /.test(l)).join('\n');
  const body = ownToo(alive(['color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'emissivemap_fragment'].map((n) => p[`f:${n}`]).join('\n')));
  const ends = `roughOut = roughnessFactor;\nmetalOut = metalnessFactor;
coatOut = vMat.x * (1.0 - uBurn) * (1.0 - step(0.7, igRough0) * igDyeW);
clothOut = (1.0 - vMat.x) * (1.0 - step(0.5, vMat.z)) * (1.0 - step(0.01, vMat.w)) * (1.0 - igDyeBody);`;
  return translate(`${common}\nvoid bodyLooks() {\n${body}\n${ends}\n${ink()}\n}`, { starts: ['bodyLooks'], known: KNOWN }).text.join('\n\n');
}

// A corner of a body: what it is made of, its bone, and which sides of its triangle are no edges.
export const corner = (g: THREE.BufferGeometry, i: number) => {
  const { color: c, aMat: m, aEdge: e } = g.attributes;
  const edges = [0, 1, 2].reduce((bits, k) => bits | (e.getComponent(i, k) > 0.5 ? 32 << k : 0), 0);
  return { row: [c.getX(i), c.getY(i), c.getZ(i), m.getX(i), m.getY(i), m.getZ(i), m.getW(i), 0], bits: g.attributes.skinIndex.getX(i) | edges };
};

const spec = (s: PoseSpec) => ({
  turns: [...s.r],
  root: s.root.toArray(),
  hips: s.hips.toArray(),
  hand: s.hand.map((v) => v.toArray()),
  elbow: s.elbow.map((v) => v.toArray()),
  foot: s.foot.map((v) => v.toArray()),
  knee: s.knee.map((v) => v.toArray()),
});

// The paint as the material has it once it is on. The plain colours are worked out on the way.
function paint(d: (typeof DYES)[number]) {
  const c = new Character();
  c.wearDye(d, d.a, '');
  const u = c.uniforms;
  const rgb = (v: { value: THREE.Color }) => v.value.toArray();
  return {
    id: d.id, color: rgb(u.uPlayer), core: rgb(u.uVisorCore), slits: rgb(u.uVisorEdge), rim: rgb(u.uRim), rim_strength: u.uRimStr.value,
    pattern: u.uDyeP.value.toArray().slice(0, 3), finish: u.uDyeF.value.toArray(), a: rgb(u.uDyeA), b: rgb(u.uDyeB), c: rgb(u.uDyeC),
  };
}

const short = (a: ArrayLike<number>) => Array.from(a, (x) => Number(x.toFixed(5)));
const seen = (c: Character) =>
  Array.from({ length: BONE_COUNT }, (_, b) => [...short(c.rig.mp.slice(b * 3, b * 3 + 3)), ...short(c.rig.mq.slice(b * 4, b * 4 + 4))]).flat();

// The bones of somebody on the winner's card, some seconds into it.
async function heroes() {
  const shown = [];
  for (const [body, model] of [['body.classic', null], ['body.chunk', 'dragon'], ['body.crumb', null], ['body.dart', 'dragon']] as const) {
    for (const t of [0.1, 0.5, HERO.still, 2.3]) {
      Math.random = () => 0.5;
      const c = new Character();
      await c.setBody(body);
      attachRailgun(c, RAILGUN_FINISHES.find((f) => (f.data.model ?? null) === model)!.data);
      const anim = new CharacterAnimator(c);
      anim.hero = t;
      const pos = new THREE.Vector3();
      for (let i = 0; i < 24; i++) anim.update({ dt: 1 / 30, yaw: 0, pitch: 0, pos });
      shown.push({ body, model, t, bones: seen(c) });
    }
  }
  return shown;
}

type Moment = { at: number[]; yaw: number; pitch: number; emote?: string | null };
// Somebody runs, turns, looks about, strafes, jumps, lands, dashes and taunts.
async function recorded(body: BodyId, model: string | null) {
  Math.random = () => 0.5;
  const c = new Character();
  await c.setBody(body);
  const gun = attachRailgun(c, RAILGUN_FINISHES.find((f) => (f.data.model ?? null) === model)!.data);
  const anim = new CharacterAnimator(c);
  const dt = 1 / 64;
  const pos = new THREE.Vector3(3, 1, -2);
  const ways: [seconds: number, v: [number, number, number], turn: number, pitch: number, emote?: string | null][] = [
    [0.5, [0, 0, 0], 0, 0], [0.7, [0, 0, -10], 0.4, 0.3], [0.5, [7, 0, 7], -1.5, -0.8], [0.25, [7, 6, 0], 0, -0.2], [0.35, [7, -8, 0], 0, 0.5],
    [0.4, [0, 0, 0], 2.5, 0], [0.3, [-16, 0, 0], 0, 0], [0.6, [0, 0, 0], 0, 0, 'flourish'], [0.9, [0, 0, 0], 0, 0], [0.5, [0, 0, 0], 0, 0, 'takethel'],
    [0.7, [0, 0, 0], 0, 0], [0.5, [0, 0, 0], 0, 0, null],
  ];
  const moments: Moment[] = [];
  const poses: { after: number; bones: number[]; gun: number[] }[] = [];
  let yaw = 0.3;
  for (const [seconds, v, turn, pitch, emote] of ways) {
    const n = Math.round(seconds / dt);
    for (let i = 0; i < n; i++) {
      if (i === 0 && emote !== undefined) anim.playEmote(emote as AnyEmoteKind | null, true);
      pos.x += v[0] * dt; pos.y += v[1] * dt; pos.z += v[2] * dt;
      yaw += turn * dt;
      moments.push({ at: pos.toArray(), yaw, pitch, ...(i === 0 && emote !== undefined ? { emote } : {}) });
      anim.update({ dt, yaw, pitch, pos });
      if (i !== n - 1 && i !== n >> 1) continue;
      c.root.updateMatrixWorld(true);
      const m = new THREE.Matrix4().copy(c.root.matrixWorld).multiply(c.rig.bones[B.handR].matrix).multiply(new THREE.Matrix4().makeTranslation(...SOCKETS.gun.pos)).multiply(gun.matrix);
      poses.push({ after: moments.length, bones: seen(c), gun: short(m.elements) });
    }
  }
  return { body, model, dt, moments: moments.map((m) => ({ ...m, at: m.at.map((x) => Number(x.toFixed(6))), yaw: Number(m.yaw.toFixed(6)) })), poses };
}

export async function exportPeople(root: string): Promise<string> {
  for (const body of BODY_IDS) await prepareBody(body);
  const shaders = `${root}/crates/render/src/shaders/made`;
  writeFileSync(`${shaders}/body_skin.wgsl`, `// What the robots are made of, with every paint.\n// Written by tools/export from character/body.ts of the web game. Change it there.\n\n${skinShader()}\n`);

  let bytes = 0;
  const sizes: number[] = [];
  // The middle of what hangs on each bone, and how far it reaches from there.
  const parts: number[] = [];
  for (const body of BODY_IDS) {
    const pack = new Pack();
    const mesh = squeeze(pack, getBodyGeometry(body).geometry, corner, true);
    const at = getBodyGeometry(body).geometry.attributes;
    const on = BONE_NAMES.map((_, b) => Array.from({ length: at.position.count }, (_, i) => i).filter((i) => at.skinIndex.getX(i) === b).map((i) => new THREE.Vector3().fromBufferAttribute(at.position as THREE.BufferAttribute, i)));
    for (const corners of on) {
      const middle = corners.reduce((a, v) => a.add(v), new THREE.Vector3()).divideScalar(Math.max(1, corners.length));
      parts.push(...middle.toArray(), corners.reduce((far, v) => Math.max(far, v.distanceTo(middle)), 0));
    }
    sizes.push(mesh.count / 3);
    // Classic is part of every match's own file (character.ts).
    if (body !== 'body.classic') bytes += pack.write(`${root}/assets/looks/${body}.pack`, { mesh });
  }

  const things = new Pack();
  const props = variants(things, PROPS.map((p) => ({ all: [{ geometry: (buildProp(p) as THREE.Mesh).geometry, part: 0 }] })), kind);
  bytes += things.write(`${root}/assets/looks/props.pack`, { names: PROPS, meshes: props.meshes });

  const pack = new Pack();
  const holds = MODELS.flatMap((m) => BODY_IDS.flatMap((b) => {
    const h = holdFor(m, b);
    return [...h.gunP.toArray(), ...h.gunQ.toArray(), ...h.gunAt.toArray(), ...h.wrist.flatMap((w) => w.toArray()), ...h.handQ.flatMap((q) => q.toArray())];
  }));
  const kinds: string[] = [...new Set([...EMOTES.map((e) => e.kind), ...POSES])];
  const clips = kinds.map((k) => emoteClip(k as AnyEmoteKind));
  const stand = new PoseSpec();
  const taunting = new PoseSpec();
  emoteStance(taunting);
  const relaxed = new PoseSpec();
  const idle = new CharacterAnimator(new Character(), { holdGun: false }) as unknown as { relaxedArms(s: PoseSpec): void };
  idle.relaxedArms(relaxed);
  const head = {
    bodies: BODY_IDS,
    bones: BONE_NAMES,
    parents: PARENT,
    rest: REST_ABS,
    sockets: Object.fromEntries(Object.entries(SOCKETS).map(([k, s]) => [k, { bone: s.bone, at: s.pos }])),
    stance: {
      twist: STANCE.twist,
      down: STANCE.down,
      pocket: BODY_IDS.map((b) => STANCE.pocket[b].toArray()),
      tip: BODY_IDS.map((b) => STANCE.tip[b]),
    },
    models: MODELS,
    holds: pack.add(new Float32Array(holds)),
    parts: pack.add(new Float32Array(parts)),
    poses: { stand: spec(stand), taunting: spec(taunting), relaxed: spec(relaxed) },
    emotes: [...EMOTES.map((e) => ({ id: e.id, clip: kinds.indexOf(e.kind) })), ...POSES.map((p) => ({ id: `pose.${p}`, clip: kinds.indexOf(p) }))],
    clips: pack.add(new TextEncoder().encode(JSON.stringify(clips))),
    paints: DYES.map(paint),
    hero: { ...HERO, clip: HERO_CLIP },
  };
  const list = pack.write(`${root}/assets/looks/people.pack`, head);

  const film = [await recorded('body.classic', null), await recorded('body.chunk', 'dragon')];
  writeFileSync(`${root}/crates/render/tests/steps.json`, JSON.stringify(film));
  writeFileSync(`${root}/crates/render/tests/hero.json`, JSON.stringify(await heroes()));
  return `robots of ${sizes.join(', ')} triangles, ${clips.length} taunts, ${DYES.length} paints, ${((bytes + list) / 1e6).toFixed(2)} MB, of that ${(list / 1e3).toFixed(0)} kB the list`;
}
