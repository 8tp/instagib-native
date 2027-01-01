// What a gun can have on it: the counter of somebody's kills, gold studs for the marks where a gun
// has no coils to stain, and a string of lights.
import { TRACKER_MOUNT } from '@web/game/gun/gun-geometry';
import { GunMaterial, STOCK_FINISH } from '@web/game/gun/gun-material';
import { MarkStuds } from '@web/game/gun/coil-marks';
import { TrackedCounter, TRACKER_TOP } from '@web/game/gun/tracker';
import { festiveKit } from '@web/game/gun/gun-extras';
import * as THREE from 'three';
import { Pack } from './pack';
import { plain } from './squeeze';

const MOST_STUDS = 4;

export function exportExtras(root: string): string {
  const pack = new Pack();
  const material = new GunMaterial(STOCK_FINISH, { lod: 'high' });
  // Position, normal, (part, edge, axis) and what moves it, as the gun itself (`gun.ts`).
  const own = [['position', 'vec3'], ['normal', 'vec3'], ['gun', 'vec3'], ['move', 'float']].map(([name, type]) => ({ name, type }));
  const counter = (hook: boolean) => new TrackedCounter({ material, ownsMaterial: false, hook }).group.children as THREE.Mesh[];
  const [housing, glass] = counter(true);
  const [flat] = counter(false);
  glass.geometry.computeBoundingBox();
  const box = glass.geometry.boundingBox!;
  const studs = new MarkStuds();
  studs.set(MOST_STUDS, false);
  const stud = studs.group.children[0] as THREE.Mesh;
  const gold = stud.material as THREE.MeshStandardMaterial;
  studs.set(MOST_STUDS, true);
  const lights = festiveKit().geometry;
  const size = pack.write(`${root}/assets/looks/extras.pack`, {
    housing: plain(pack, housing.geometry, own),
    housing_flat: plain(pack, flat.geometry, own),
    // The glass: where it is, how high and how long.
    glass: [box.min.x, box.max.y - box.min.y, box.max.z - box.min.z],
    mount: TRACKER_MOUNT,
    // The first n of them are n marks.
    studs: plain(pack, stud.geometry, own.slice(0, 2)),
    stud: { color: gold.color.toArray(), rough: gold.roughness, metal: gold.metalness },
    // On top of the counter, when there is one.
    on_top: { at: [TRACKER_TOP.x, TRACKER_TOP.y, 0], roll: stud.rotation.z, scale: stud.scale.x },
    lights: plain(pack, lights, [...own.slice(0, 2), { name: 'aCol', type: 'vec3' }, { name: 'aPhase', type: 'float' }]),
  });
  return `${(size / 1e3).toFixed(0)} kB`;
}
