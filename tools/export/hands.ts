// Hands with fingers: our own arms on the gun we hold, and the hands of a robot that is shown
// large. Their meshes, how they hold every gun and what a taunt puts in them, and a few seconds of
// the web game's own arms as they moved, which ours are tested against.
import { RAILGUN_FINISHES } from '@web/game/cosmetics';
import { prepareBody } from '@web/game/character/body';
import { holdFor } from '@web/game/character/hold';
import { FORE_ARM_LEN, UPPER_ARM_LEN } from '@web/game/character/rig';
import { BODY_IDS, type BodyId } from '@web/game/character/robots/registry';
import { VIEWMODEL_BASE } from '@web/game/constants';
import { HELD } from '@web/game/emote-props';
import { TRAVEL } from '@web/game/gun/gun-geometry';
import { FirstPersonHands } from '@web/game/gun/hands/index';
import { PALM_AT, REST, THUMB_DIR, WRIST, armsGeometry, palmX } from '@web/game/gun/hands/geometry';
import { fitted, gripOf } from '@web/game/gun/hands/grips';
import { POSES } from '@web/game/gun/hands/poses';
import { handQuat } from '@web/game/gun/hands/rig';
import { CARRY_HANDS } from '@web/game/viewmodel-motion';
import { writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { Pack } from './pack';
import { MODELS, PROPS, corner } from './people';
import { squeeze } from './squeeze';

const short = (a: ArrayLike<number>, n = 5) => Array.from(a, (x) => Number(x.toFixed(n)));

// The gun as it kicks, lifts and comes back; a hand that works it; then a while of nothing.
async function recorded(body: BodyId, model: string | null) {
  const hands = new FirstPersonHands();
  hands.setGun(model);
  await hands.setBody(body);
  const dt = 1 / 60;
  const gun = new THREE.Object3D();
  const moments: object[] = [];
  const poses: object[] = [];
  const cooldown = 1.2;
  for (let i = 0; i < 260; i++) {
    const t = i * dt;
    const since = i < 20 ? 1e3 : t - 20 * dt;
    const charge = Math.min(1, since / cooldown);
    const left = (1 - charge) * cooldown;
    // Any way to and fro does here: how the gun itself works is not tested.
    const work = charge < 1 ? Math.max(0, 1 - left / 0.5) : 0;
    const pump = Math.sin(work * Math.PI);
    const action = { charge, sinceFire: since, sinceReady: charge < 1 || i < 20 ? 1e3 : since - cooldown, left, work, breech: 0, pump };
    const kick = since < 1 ? Math.exp(-since * 9) : 0;
    const raised = i > 200 ? Math.min(1, (i - 200) / 30) : 0;
    gun.position.set(VIEWMODEL_BASE.x + CARRY_HANDS.x + 0.01 * Math.sin(t * 5), VIEWMODEL_BASE.y + CARRY_HANDS.y + 0.02 * kick + 0.12 * raised, VIEWMODEL_BASE.z + CARRY_HANDS.z + 0.08 * kick);
    gun.rotation.set(CARRY_HANDS.pitch + 0.2 * kick, CARRY_HANDS.yaw + 0.03 * Math.sin(t * 3), 0.02 * Math.cos(t * 4));
    gun.scale.setScalar(CARRY_HANDS.scale);
    gun.updateMatrix();
    const now = { quiet: i > 120 ? t : 0, air: i > 90 && i < 110 ? 0.6 : 0, bob: 0.3 * Math.sin(t * 6), motion: 1, t, life: 1 };
    hands.update(dt, gun, action, { body: now, handClip: null } as never);
    moments.push({ gun: short(gun.matrix.elements, 7), action: short([Math.min(since, 1e3), action.sinceReady, work, pump]), now: short([now.quiet, now.air, now.bob, t], 6) });
    if (i % 26 !== 5) continue;
    poses.push({ after: moments.length, bones: hands.mesh.skeleton.bones.map((b) => short(b.matrix.elements)).flat() });
  }
  return { body, model, dt, moments, poses };
}

export async function exportHands(root: string): Promise<string> {
  for (const body of BODY_IDS) await prepareBody(body);
  let bytes = 0;
  const sizes: number[] = [];
  for (const body of BODY_IDS) {
    const pack = new Pack();
    const mesh = squeeze(pack, armsGeometry(body), corner, true);
    sizes.push(mesh.count / 3);
    bytes += pack.write(`${root}/assets/looks/hands.${body.slice(5)}.pack`, { mesh });
  }

  const pack = new Pack();
  // For every gun and every robot: both grips (where the palm is, how the hand is turned, how its
  // fingers are bent), and how a robot shown large holds it.
  const grips: number[] = [];
  const holds: number[] = [];
  for (const model of MODELS) {
    const g = gripOf(model);
    for (const body of BODY_IDS) {
      for (const [side, hand] of [[-1, g.left], [1, g.right]] as const) grips.push(...hand.p, ...handQuat(side, hand.f, hand.n, new THREE.Quaternion()).toArray(), ...fitted(hand, side, body));
      const h = holdFor(model, body, WRIST[0] - palmX(body));
      holds.push(...h.gunP.toArray(), ...h.gunQ.toArray(), ...h.gunAt.toArray(), ...h.wrist.flatMap((w) => w.toArray()), ...h.handQ.flatMap((q) => q.toArray()));
    }
  }
  const { rest, open, flat, loose } = POSES;
  const head = {
    rest: REST,
    thumb: THUMB_DIR.toArray(),
    palm_at: PALM_AT,
    palms: BODY_IDS.map((b) => palmX(b)),
    arm: [UPPER_ARM_LEN, FORE_ARM_LEN],
    base: [VIEWMODEL_BASE.x + CARRY_HANDS.x, VIEWMODEL_BASE.y + CARRY_HANDS.y, VIEWMODEL_BASE.z + CARRY_HANDS.z],
    pitch: CARRY_HANDS.pitch,
    yaw: CARRY_HANDS.yaw,
    scale: CARRY_HANDS.scale,
    pump: TRAVEL.pump,
    slaps: MODELS.map((m) => gripOf(m).reload === 'slap'),
    poses: { rest: [...rest], open: [...open], flat: [...flat], loose: [...loose] },
    held: PROPS.filter((p) => HELD[p]).map((p) => ({ hand: [...HELD[p]!.hand], out: HELD[p]!.out ?? 0, on: HELD[p]!.on ?? 0 })),
    grips: pack.add(new Float32Array(grips)),
    holds: pack.add(new Float32Array(holds)),
  };
  const list = pack.write(`${root}/assets/looks/hands.pack`, head);

  const film = [await recorded('body.classic', null), await recorded('body.chunk', 'dragon')];
  writeFileSync(`${root}/crates/render/tests/hands.json`, JSON.stringify(film));
  return `arms of ${sizes.join(', ')} triangles, ${((bytes + list) / 1e3).toFixed(0)} kB, of that ${(list / 1e3).toFixed(1)} kB the list`;
}
