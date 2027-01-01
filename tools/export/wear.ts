// What is worn on head, face and back: the meshes as the web game's kit builds them for each robot,
// how their loose parts move, how capes hang, and the shader of it all.
import { createCombatant } from '@web/game/character-anim';
import { prepareBody } from '@web/game/character/body';
import { REST_ABS, SOCKETS } from '@web/game/character/rig';
import { BODY_IDS, type BodyId } from '@web/game/character/robots/registry';
import { fxFlags } from '@web/game/fx/fx-settings';
import { BACK_SPECS } from '@web/game/wearables/backs';
import { FACE_SPECS } from '@web/game/wearables/faces';
import { AXIS_Z, blockOf, formOf, pressOf } from '@web/game/wearables/form';
import { HAT_SPECS } from '@web/game/wearables/hats';
import { WornGear, rimOf, type GearSlot } from '@web/game/wearables/index';
import { createWearMaterial } from '@web/game/wearables/material';
import type { SubAnim, WearSpec } from '@web/game/wearables/spec';
import { mkdirSync, writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { pieces } from './finishes';
import { translate, type Known } from './glsl';
import { Pack } from './pack';
import { GRID, variants, type Pieces } from './variants';

const SPECS: Record<GearSlot, Record<string, WearSpec>> = { hat: HAT_SPECS, face: FACE_SPECS, back: BACK_SPECS };
const SLOTS = ['hat', 'face', 'back'] as const;
const SOCKET = { hat: 'headTop', face: 'face', back: 'back' } as const;
// In a match, and looked at from near by. On a slow machine a match shows the same.
const DETAILS = [1, 2] as const;
const SAME_EDGE = 0.005; // m
const SAME_SIDE = 0.015;

// What the web game keeps to itself about something worn.
type Cape = {
  C: number; R: number; wall: Float32Array; restL: Float32Array; ru: Float32Array; rv: Float32Array; mesh: THREE.Mesh;
};
type Worn = {
  mesh: THREE.Mesh | null;
  festive: THREE.Mesh | null;
  subs: { mesh: THREE.Mesh; anim: SubAnim; base: THREE.Vector3 }[];
  cape: Cape | null;
  crown: number;
};
const wornIn = (g: WornGear, slot: GearSlot) => (g as unknown as { slots: Record<GearSlot, Worn | null> }).slots[slot];

const origin = (slot: GearSlot) => {
  const s = SOCKETS[SOCKET[slot]];
  return REST_ABS[s.bone].map((v, i) => v + s.pos[i]);
};

export const kind = (g: THREE.BufferGeometry, i: number) => {
  const c = g.attributes.color;
  const m = g.attributes.aMat;
  return [c.getX(i), c.getY(i), c.getZ(i), m.getX(i), m.getY(i), m.getZ(i), m.getW(i)];
};

// Dressed as the game does it, with `hat` on top when it is to be shaped for that.
async function dressed(body: BodyId, slot: GearSlot, id: string, detail: 0 | 1 | 2, hat?: string): Promise<Worn> {
  fxFlags.low = detail === 0;
  const { character } = createCombatant();
  await character.setBody(body);
  const gear = new WornGear(character, { close: detail === 2 });
  if (hat) gear.setLook('hat', { d: hat });
  gear.setLook(slot, { d: id, f: 1 });
  return wornIn(gear, slot)!;
}

// The corners of a hat behind the head that what hovers there has to give way to: the furthest of
// every 2 cm of height and 10 degrees around.
function nape(w: Worn): number[] {
  const far = new Map<number, number[]>();
  const o = origin('hat');
  for (const s of [{ mesh: w.mesh, base: null }, ...w.subs]) {
    const p = s.mesh?.geometry.attributes.position;
    for (let i = 0; p && i < p.count; i++) {
      const v = [p.getX(i) + (s.base?.x ?? 0), p.getY(i) + (s.base?.y ?? 0), p.getZ(i) + (s.base?.z ?? 0)];
      const z = v[2] + o[2] - AXIS_Z;
      if (z < 0.03) continue;
      const key = Math.round(v[1] / 0.02) * 100 + Math.round((Math.atan2(v[0], z) * 18) / Math.PI);
      const was = far.get(key);
      if (!was || v[2] > was[2]) far.set(key, v);
    }
  }
  return [...far.values()].flat();
}

// How a cape hangs on each robot.
function hung(list: Pack, capes: Cape[]) {
  const [{ C, R, ru, rv }] = capes;
  return { nodes: [C, R], columns: [...ru], rows: [...rv], walls: capes.map((c) => list.add(c.wall)), rest: capes.map((c) => list.add(c.restL)) };
}

// And what its corners are made of.
function cloth(pack: Pack, { mesh: { geometry: g } }: Cape) {
  const kinds = Array.from({ length: g.attributes.position.count }, (_, i) => [...kind(g, i), 0]).flat();
  return { kinds: pack.add(new Float32Array(kinds)), indices: pack.add(new Uint32Array(g.index!.array)) };
}

const KNOWN: Known = {
  vWMat: { t: 'vec4', as: 'made' }, vWObj: { t: 'vec3', as: 'rest' }, diffuseColor: { t: 'vec4', as: 'diffuseColor' },
  totalEmissiveRadiance: { t: 'vec3', as: 'glow' }, roughOut: { t: 'float', as: 'rough' }, metalOut: { t: 'float', as: 'metal' },
  uAccent: { t: 'vec3', as: 'worn[which].accent.rgb' }, uLift: { t: 'float', as: 'worn[which].accent.w' },
  uTint: { t: 'vec3', as: 'worn[which].tint.rgb' }, uHasTint: { t: 'float', as: 'worn[which].tint.w' },
  uEye: { t: 'vec3', as: 'worn[which].eye.rgb' }, uForce: { t: 'float', as: 'worn[which].eye.w' },
  uTime: { t: 'float', as: 'frame.eye.w' }, uCalm: { t: 'float', as: 'frame.forward.w' },
};

export async function exportWear(root: string): Promise<string> {
  const made = `${root}/crates/render/src/shaders/made`;
  mkdirSync(made, { recursive: true });
  const p = pieces(createWearMaterial().material, ['color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'emissivemap_fragment']);
  const lines = ['color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'emissivemap_fragment'].map((n) => p[`f:${n}`]).join('\n');
  const skin = translate(`void wearLooks() {\n${lines}\nroughOut = roughnessFactor;\nmetalOut = metalnessFactor;\n}`, { starts: ['wearLooks'], known: KNOWN });
  writeFileSync(`${made}/wear.wgsl`, `// What hats, masks and capes are made of.\n// Written by tools/export from wearables/material.ts of the web game. Change it there.\n\n${skin.text.join('\n\n')}\n`);

  for (const body of BODY_IDS) await prepareBody(body);
  // The edges of hats that a mask has to fit under. Most hats have one of their own, so those that
  // lie a little higher count as the same: the mask then ends that much deeper under them. Over the
  // ears, where only straps run, it may be more.
  const rims = DETAILS.map((detail) => BODY_IDS.map((body) => {
    const all = Object.keys(HAT_SPECS).flatMap((id) => { const r = rimOf(id, detail, body); return r ? [{ id, r }] : []; });
    const under = (a: readonly number[], b: readonly number[]) => a.every((y, k) => y <= b[k] && b[k] - y <= (k > 2 ? SAME_SIDE : SAME_EDGE));
    const edges: { id: string; r: readonly number[]; fits: Set<string> }[] = [];
    for (let left = all; left.length;) {
      const fits = (e: (typeof all)[number]) => left.filter((o) => under(e.r, o.r));
      const best = left.reduce((a, b) => (fits(b).length > fits(a).length ? b : a));
      const of = new Set(fits(best).map((o) => o.id));
      edges.push({ ...best, fits: of });
      left = left.filter((o) => !of.has(o.id));
    }
    return edges;
  }));

  let bytes = 0;
  const items: object[] = [];
  // What everybody's robot needs at once, for it moves without waiting for a file.
  const list = new Pack();
  for (const slot of SLOTS) {
    for (const [id, spec] of Object.entries(SPECS[slot])) {
      const pack = new Pack();
      const details = [];
      const first: Worn[] = [];
      for (const [d, detail] of DETAILS.entries()) {
        const shapes: { all: Pieces; loose?: Pieces }[] = [];
        // For every robot: bare-headed, then under each edge.
        const starts: number[] = [];
        for (const [b, body] of BODY_IDS.entries()) {
          starts.push(shapes.length);
          for (const hat of [undefined, ...(slot === 'face' && spec.tucks ? rims[d][b].map((e) => e.id) : [])]) {
            const w = await dressed(body, slot, id, detail, hat);
            if (d === 0 && !hat) first.push(w);
            shapes.push({
              all: [...(w.mesh ? [{ geometry: w.mesh.geometry, part: 0 }] : []), ...w.subs.map((s, i) => ({ geometry: s.mesh.geometry, part: i + 1 }))],
              loose: w.festive ? [{ geometry: w.festive.geometry, part: 0 }] : undefined,
            });
          }
        }
        details.push({ ...variants(pack, shapes, kind), starts });
      }
      // One after the other: how finely something is built is said in a place that all share.
      const capes = [];
      const cuts = [];
      for (const detail of spec.cape ? ([1, 0] as const) : []) {
        const hangs: Cape[] = [];
        for (const b of BODY_IDS) hangs.push((await dressed(b, slot, id, detail)).cape!);
        capes.push(cloth(pack, hangs[0]));
        cuts.push(hung(list, hangs));
      }
      bytes += pack.write(`${root}/assets/looks/wear/${id}.pack`, { details, capes: capes.length ? capes : null });
      const hat = slot === 'hat' && {
        // What is under it is pressed flat inside it.
        press: BODY_IDS.map((b) => spec.press?.(formOf(b)) ?? pressOf(formOf(b), spec.seat ?? 'on')),
        crown: first.map((w) => w.crown),
        crest: spec.keepCrest ?? false,
        nape: spec.nape ?? 0,
        behind: first.map((w) => list.add(new Uint8Array(new Int16Array(nape(w).map((v) => Math.round(v * GRID))).buffer))),
        // About which line it tips: height and depth, from the top of the head.
        edge: first.map((w, i) => {
          w.mesh?.geometry.computeBoundingBox();
          return [blockOf(formOf(BODY_IDS[i]), spec.seat ?? 'on').front - origin('hat')[1], w.mesh?.geometry.boundingBox?.min.z ?? 0];
        }),
        rims: DETAILS.map((_, d) => BODY_IDS.map((_, i) => rims[d][i].findIndex((e) => e.fits.has(id)) + 1)),
      };
      items.push({
        id,
        slot,
        cape: cuts.length ? cuts : null,
        tucks: !!spec.tucks,
        festive: !!spec.festive,
        moves: first[0].subs.map((s) => s.anim),
        pivots: first.map((w) => w.subs.map((s) => s.base.toArray())),
        ...(hat || {}),
      });
    }
  }
  const head = {
    bodies: BODY_IDS,
    origins: Object.fromEntries(SLOTS.map((s) => [s, origin(s)])),
    bones: Object.fromEntries(SLOTS.map((s) => [s, SOCKETS[SOCKET[s]].bone])),
    // How far back waist and seat stand, for capes.
    lower: BODY_IDS.map((b) => formOf(b).lower),
    items,
  };
  const own = list.write(`${root}/assets/looks/wear.pack`, head);
  return `${items.length} hats, masks and things for the back, ${((bytes + own) / 1e6).toFixed(2)} MB, of that ${(own / 1e3).toFixed(0)} kB the list`;
}
