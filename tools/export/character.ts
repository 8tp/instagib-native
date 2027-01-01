// The player's body, and its motion sampled from the web game's own animator: a run in eight
// directions, standing, rising and falling, each at five heights of the aim. The client blends
// them, so the way players move stays written in one place.
import * as THREE from 'three';
import { getBodyGeometry } from '@web/game/character/body';
import { createCombatant } from '@web/game/character-anim';
import { attachRailgun } from '@web/game/character/gun';
import { B, BONE_COUNT, BONE_NAMES } from '@web/game/character/rig';
import { WALK_SPEED } from '@web/game/constants';
import { SKIN_PALETTE } from '@web/game/character/character';
import { Pack } from './pack';

const PITCHES = [-70, -35, 0, 35, 70].map((d) => (d * Math.PI) / 180);
const FRAMES = 32;
const DIRECTIONS = 8;
const DT = 1 / 256;

type Anim = ReturnType<typeof createCombatant>;

export function exportCharacter(root: string): string {
  // The animator starts at a random moment of its breathing.
  Math.random = () => 0.5;
  const g = getBodyGeometry().geometry;
  const n = g.attributes.position.count;
  const v = new Float32Array(n * 17);
  const put = (name: string, at: number, size: number) => {
    const a = g.attributes[name];
    for (let i = 0; i < n; i++) for (let k = 0; k < size; k++) v[i * 17 + at + k] = a.getComponent(i, k);
  };
  put('position', 0, 3);
  put('normal', 3, 3);
  put('color', 6, 3);
  put('aMat', 9, 4);
  put('aEdge', 13, 3);
  put('skinIndex', 16, 1);

  const skin = (a: Anim, out: Float32Array, at: number) => {
    const { rig, root: top } = a.character;
    top.position.set(0, 0, 0);
    top.updateMatrixWorld(true);
    const m = new THREE.Matrix4();
    for (let b = 0; b < BONE_COUNT; b++) {
      m.multiplyMatrices(rig.bones[b].matrixWorld, rig.skeleton.boneInverses[b]);
      // Three rows of four: the last row is always 0 0 0 1.
      for (let r = 0; r < 3; r++) for (let c = 0; c < 4; c++) out[at + b * 12 + r * 4 + c] = m.elements[c * 4 + r];
    }
  };
  const SIZE = BONE_COUNT * 12;
  const drive = (a: Anim, pos: THREE.Vector3, vel: THREE.Vector3, pitch: number) => {
    pos.addScaledVector(vel, DT);
    a.anim.update({ dt: DT, yaw: 0, pitch, pos });
  };

  let stride = 0;
  const run = new Float32Array(DIRECTIONS * PITCHES.length * FRAMES * SIZE);
  for (let d = 0; d < DIRECTIONS; d++) {
    const angle = (d / DIRECTIONS) * Math.PI * 2; // 0 forward, then to the left
    const vel = new THREE.Vector3(-Math.sin(angle), 0, -Math.cos(angle)).multiplyScalar(WALK_SPEED);
    PITCHES.forEach((pitch, p) => {
      const a = createCombatant();
      const pos = new THREE.Vector3();
      while (a.anim.footfalls < 12 || a.anim.footfalls % 2) drive(a, pos, vel, pitch);
      const first = a.anim.footfalls;
      const taken: Float32Array[] = [];
      while (a.anim.footfalls < first + 2) {
        const pose = new Float32Array(SIZE);
        skin(a, pose, 0);
        taken.push(pose);
        drive(a, pos, vel, pitch);
      }
      stride = Math.max(stride, taken.length * DT * WALK_SPEED);
      for (let f = 0; f < FRAMES; f++) {
        run.set(taken[Math.round((f / FRAMES) * taken.length)], ((d * PITCHES.length + p) * FRAMES + f) * SIZE);
      }
      a.anim.dispose();
    });
  }
  const still = (vel: THREE.Vector3, seconds: number) => {
    const out = new Float32Array(PITCHES.length * SIZE);
    PITCHES.forEach((pitch, p) => {
      const a = createCombatant();
      const pos = new THREE.Vector3(0, 50, 0);
      for (let t = 0; t < seconds; t += DT) drive(a, pos, vel, pitch);
      skin(a, out, p * SIZE);
      a.anim.dispose();
    });
    return out;
  };

  // Where the gun sits when the right hand is at rest.
  const c = createCombatant();
  const gun = attachRailgun(c.character);
  c.character.root.updateMatrixWorld(true);
  const hand = c.character.rig.bones[B.handR];
  const held = new THREE.Matrix4().multiplyMatrices(
    c.character.rig.skeleton.boneInverses[B.handR].clone().invert(),
    new THREE.Matrix4().multiplyMatrices(hand.matrixWorld.clone().invert(), gun.matrixWorld),
  );

  const pack = new Pack();
  const head = {
    vertices: pack.add(v),
    stride: 17,
    bones: BONE_NAMES,
    hand: B.handR,
    gun: held.elements,
    pitches: PITCHES,
    frames: FRAMES,
    directions: DIRECTIONS,
    cycle: stride, // metres of running for both feet
    speed: WALK_SPEED,
    run: pack.add(run),
    idle: pack.add(still(new THREE.Vector3(), 2)),
    rise: pack.add(still(new THREE.Vector3(0, 6, 0), 0.6)),
    fall: pack.add(still(new THREE.Vector3(0, -8, 0), 1)),
    skins: SKIN_PALETTE,
  };
  const size = pack.write(`${root}/assets/character.pack`, head);
  return `${n / 3} triangles, a stride of ${stride.toFixed(2)} m, ${(size / 1e6).toFixed(1)} MB`;
}
