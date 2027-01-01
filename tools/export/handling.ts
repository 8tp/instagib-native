// The web game's own gun in its hands as it moved through a small scene, which ours is tested against:
// shots, steps, jumps, a look at the gun high and low, what idle hands do, and where the arms were.
import { prepareBody } from '@web/game/character/body';
import type { BodyId } from '@web/game/character/robots/registry';
import { VIEWMODEL_BASE } from '@web/game/constants';
import { CoilDriver } from '@web/game/gun/coil-driver';
import { FIDGETS, FLOURISH, INSPECT, INSPECT_BARE, RAISE, touchOf, type Clip } from '@web/game/gun/hands/clips';
import { FirstPersonHands } from '@web/game/gun/hands/index';
import { beamFrom, holdOf } from '@web/game/gun/hold';
import { ViewmodelMotion } from '@web/game/viewmodel-motion';
import { writeFileSync } from 'node:fs';
import * as THREE from 'three';

const short = (a: ArrayLike<number>, n = 5) => Array.from(a, (x) => Number(x.toFixed(n)));
// Neither it nor the recharge is a round number, where it would be a matter of rounding what comes when.
const DT = 0.0167;
const COOLDOWN = 1.21;

type Part = {
  frames: number;
  // What happens before the first of them.
  does?: (string | number)[][];
  // From and to: yaw, pitch, speed, to the right, upward, zoom, water.
  way?: Partial<Record<'yaw' | 'pitch' | 'speed' | 'side' | 'up' | 'zoom' | 'water', [number, number]>>;
  air?: boolean;
  boosts?: boolean;
};

const SCENE: Part[] = [
  { frames: 80, does: [['raised']] },
  { frames: 12, does: [['fired']] },
  { frames: 50, way: { speed: [0, 11], side: [0, 6], yaw: [0, 0.8] } },
  { frames: 40, way: { speed: [11, 11], side: [6, -7], yaw: [0.8, 0.1], pitch: [0, 0.3] } },
  { frames: 40, does: [['jumped']], air: true, way: { speed: [11, 9], side: [-7, -7], yaw: [0.1, 0.1], pitch: [0.3, 0], up: [7, -8] } },
  { frames: 30, does: [['landed', 8]], way: { speed: [9, 0], side: [-7, 0], yaw: [0.1, 0.1] } },
  { frames: 70, does: [['inspect', 0]], way: { yaw: [0.1, 0.1] } },
  { frames: 60, way: { yaw: [0.1, 0.6], speed: [0, 5] } },
  { frames: 70, way: { yaw: [0.6, 0.6], speed: [5, 0] } },
  { frames: 30, does: [['fired'], ['several']], way: { yaw: [0.6, 0.6] } },
  { frames: 20, does: [['inspect', 1]], way: { yaw: [0.6, 0.6], speed: [9, 9] } },
  { frames: 70, does: [['fired']], way: { yaw: [0.6, 0.6], speed: [9, 9], water: [0, 1] } },
  { frames: 20, does: [['dashed', 0.6, 0.8]], way: { yaw: [0.6, 0.6], speed: [18, 12] } },
  { frames: 30, does: [['off_wall', -1], ['jumped']], air: true, way: { yaw: [0.6, 0.6], up: [8, 2] } },
  { frames: 40, does: [['boosted'], ['jumped']], air: true, boosts: true, way: { yaw: [0.6, 0.6], pitch: [-0.9, -0.9], up: [14, 3] } },
  { frames: 50, does: [['landed', 15]], way: { yaw: [0.6, 0.6], pitch: [-0.9, 0], zoom: [0, 1] } },
  { frames: 30, does: [['inspect', 0]], way: { yaw: [0.6, 0.6], zoom: [1, 0] } },
  { frames: 2300, way: { yaw: [0.6, 0.6] } },
  { frames: 20, does: [['fired']], way: { yaw: [0.6, 0.6] } },
];

async function armsOf(body: BodyId, model: string | null): Promise<FirstPersonHands> {
  const arms = new FirstPersonHands();
  arms.setGun(model);
  await arms.setBody(body);
  return arms;
}

async function played(body: BodyId, model: string | null, hands: boolean, lively: number, at: [number, number, number]) {
  const names = new Map<Clip | null, string>([[INSPECT, 'inspect'], [INSPECT_BARE, 'inspect_bare'], [RAISE, 'raise'], [FLOURISH, 'flourish'], [touchOf(model), 'touch']]);
  FIDGETS.forEach((f, i) => names.set(f, `fidget.${i}`));
  const motion = new ViewmodelMotion();
  const driver = new CoilDriver(null);
  motion.setGun(model);
  motion.setIntensity(lively);
  const gun = new THREE.Object3D();
  const offset = { x: at[0], y: at[1], z: at[2] };
  const does: Record<string, (...a: number[]) => void> = {
    raised: () => motion.onSpawn(false),
    jumped: () => motion.onJump(),
    landed: (v) => motion.onLand(v),
    inspect: (moving) => motion.startInspect(false, hands, moving > 0),
    several: () => motion.onMultiKill(false),
    dashed: (f, r) => motion.onDash(f, r),
    off_wall: (r) => motion.onWallJump(r),
    boosted: () => motion.onBoost(),
  };
  const seen: object[] = [];
  const moments: object[] = [];
  const poses: object[] = [];
  let arms: FirstPersonHands | null = null;
  let [n, now, shot] = [0, 1e6, -1e9];
  for (const part of SCENE) {
    for (const [name, ...args] of part.does ?? []) {
      if (name !== 'fired') does[name as string](...(args as number[]));
      else {
        motion.onFire();
        shot = now;
        driver.fire(now);
      }
    }
    for (let i = 0; i < part.frames; i++) {
      const way = (name: keyof NonNullable<Part['way']>) => {
        const [a, b] = part.way?.[name] ?? [0, 0];
        return a + ((b - a) * i) / part.frames;
      };
      now += DT * 1000;
      driver.external = true;
      driver.externalMs = now;
      driver.charge = Math.min(1, (now - shot) / 1000 / COOLDOWN);
      driver.sample(now, false);
      const action = { ...driver.action };
      const p = motion.update({
        dt: DT, yaw: way('yaw'), pitch: way('pitch'), groundSpeed: way('speed'), lateralSpeed: way('side'), verticalSpeed: way('up'),
        grounded: !part.air, zoom: way('zoom'), water: way('water'), boostReady: !!part.boosts, reducedEffects: false, hands, action,
      });
      gun.position.set(VIEWMODEL_BASE.x + offset.x + p.x, VIEWMODEL_BASE.y + offset.y + p.y, VIEWMODEL_BASE.z + offset.z + p.z);
      gun.rotation.set(p.rx, p.ry, p.rz);
      gun.scale.setScalar(p.scale);
      gun.updateMatrix();
      n++;
      const clip = motion.handClip;
      const plays = clip ? [names.get(clip.clip), ...short([clip.t, clip.weight])] : null;
      const b = motion.body;
      if (n % 17 === 0) seen.push({ after: n, gun: short(gun.matrix.elements), dip: short([p.camPitch, b.air, b.bob, b.quiet]), plays });
      // One run of the arms: two looks at the gun with a shot after each; or how this gun is touched.
      const on = model ? plays?.[0] === 'touch' && (arms || clip!.t < 0.1) : n > 245 && n < 560;
      if (!hands || !on) continue;
      arms ??= await armsOf(body, model);
      arms.update(DT, gun, action, motion, offset);
      moments.push({ gun: short(gun.matrix.elements, 6), action: short([Math.min(action.sinceFire, 1e3), Math.min(action.sinceReady, 1e3), action.left, action.work, action.pump]), now: short([b.quiet, b.air, b.bob, b.t]), plays });
      if (moments.length % 23 === 0) poses.push({ after: moments.length, bones: arms.mesh.skeleton.bones.map((o) => short(o.matrix.elements)).flat() });
    }
  }
  return { motion: { model, hands, lively, offset: at, seen }, arms: { body, model, motion: lively, offset: at, dt: DT, moments, poses } };
}

export async function exportHandling(root: string): Promise<string> {
  for (const body of ['body.classic', 'body.dart'] as const) await prepareBody(body);
  const all = [
    await played('body.classic', null, true, 1, [0, 0, 0]),
    await played('body.dart', 'dragon', true, 0.7, [0.06, -0.04, 0.05]),
    await played('body.classic', null, false, 1, [0, 0, 0]),
  ];
  const scene = SCENE.map(({ frames, does = [], way = {}, air = false, boosts = false }) => ({ frames, does, way, air, boosts }));
  // Larger, smaller and on the other sides, and where a beam is seen to leave from there.
  const holds = ([[1.3, 'right'], [0.7, 'left'], [1, 'left'], [1.1, 'middle']] as const).map(([size, side]) => {
    const hold = holdOf(size, side)!;
    return { size, side, hold: short(hold.elements, 6), beam: short(beamFrom(hold, { x: 0.05, y: -0.03 }), 6) };
  });
  const motion = JSON.stringify({ dt: DT, cooldown: COOLDOWN, scene, films: all.map((a) => a.motion), holds });
  const arms = JSON.stringify(all.slice(0, 2).map((a) => a.arms));
  writeFileSync(`${root}/crates/app/tests/handling.json`, motion);
  writeFileSync(`${root}/crates/render/tests/handling.json`, arms);
  return `${((motion.length + arms.length) / 1e3).toFixed(0)} kB`;
}
