// The market's cars with their trunks open: as one sees them from near by, and with fewer corners.
import * as THREE from 'three';
import { carShape } from '@web/game/hub/car-paint';
import { CAR_KINDS, SHOW } from '@web/game/hub/car-bodies';
import { Pack } from './pack';

// Position, normal, color, kind (1 its owner's paint, rough, metal, how it glows), and which sides of
// its triangle are edges: three corners each, for the shader counts them.
const LISTS: [string, number][] = [['position', 3], ['normal', 3], ['color', 3], ['aMat', 4], ['aEdge', 3]];

function corners(g: THREE.BufferGeometry): Float32Array {
  const n = g.attributes.position.count;
  if (g.index) throw new Error('a car with an index');
  return Float32Array.from({ length: n * 16 }, (_, i) => {
    let k = i % 16;
    for (const [name, size] of LISTS) {
      if (k < size) return g.attributes[name].getComponent(Math.floor(i / 16), k);
      k -= size;
    }
    return 0;
  });
}

export function exportCars(root: string): string {
  const pack = new Pack();
  let triangles = 0;
  const cars = CAR_KINDS.map((id) => {
    const [near, far] = [true, false].map((close) => {
      const vertices = corners(carShape(id, close).shape);
      if (close) triangles += vertices.length / 48;
      return pack.add(vertices);
    });
    return { id, sign: carShape(id, true).sign, near, far };
  });
  const size = pack.write(`${root}/assets/plaza/cars.pack`, { cars, show: SHOW });
  return `${cars.length} open cars of ${Math.round(triangles / cars.length)} triangles, ${(size / 1e3).toFixed(0)} kB`;
}
