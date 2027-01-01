// Everything the web's PlazaScenery draws that stands still, out of its own hands: it is built once,
// with the light laid out as tools/export/maps.ts has it, and taken apart.
import * as THREE from 'three';
import { MAPS } from '@web/game/arena-map-data';
import { buildMapMesh } from '@web/game/map';
import { SCREEN } from '@web/game/maps/plaza';
import { themeForMapId } from '@web/game/world/themes';
import { PLAZA_LOOK } from '@web/game/world/looks/plaza';
import { Pack } from './pack';
import type { Painted } from './plaza-drawn';

// Of maps.ts: the texels of the light there are these.
const TEXEL = 0.125;
const MAX_TEXELS = 3_200_000;

// Every corner of a mesh after the other, as these of its lists.
function corners(g: THREE.BufferGeometry, lists: [name: string, size: number][], range?: [number, number]): Float32Array {
  const index = g.index;
  const [from, count] = range ?? [0, index ? index.count : g.attributes.position.count];
  const wide = lists.reduce((n, [, s]) => n + s, 0);
  const out = new Float32Array(count * wide);
  for (let i = 0; i < count; i++) {
    const v = index ? index.getX(from + i) : from + i;
    let at = i * wide;
    for (const [name, size] of lists) for (let k = 0; k < size; k++) out[at++] = g.attributes[name].getComponent(v, k);
  }
  return out;
}

// A canvas nobody looks at: only the shapes are wanted in here, the pictures come from a browser.
function blind(): void {
  const nothing: any = new Proxy(() => nothing, { get: (_, k) => (k === Symbol.toPrimitive ? () => 0 : nothing), set: () => true, apply: () => nothing });
  const element = () => ({ width: 0, height: 0, style: {}, getContext: () => nothing, addEventListener() {}, removeEventListener() {}, play: async () => {}, pause() {}, setAttribute() {}, removeAttribute() {}, load() {} });
  (globalThis as any).document = { createElement: element, createElementNS: element, addEventListener() {}, removeEventListener() {} };
}

export async function exportScenery(root: string, painted: Record<'words' | 'marks' | 'corner', Painted>): Promise<string> {
  const entry = MAPS.find((m) => m.id === 'plaza');
  if (!entry) throw new Error('no plaza');
  const theme = themeForMapId('plaza');
  Object.assign(theme.bake, { texel: TEXEL, maxTexels: MAX_TEXELS });
  const group = buildMapMesh(entry.map);
  blind();
  await group.userData.plaza.ready;
  const view = group.userData.plaza.view;
  if (!view) throw new Error('the scenery was not built');
  const { width, height } = group.userData.lightmap;
  const pack = new Pack();
  const floats = (...of: Parameters<typeof corners>) => pack.add(corners(...of));
  const [slopes, shapes, hall] = view.solid as THREE.Mesh[];
  const lit = (m: THREE.Mesh) => {
    const g = m.geometry, n = g.attributes.position.count;
    // As the corners of the map: two places in a texture come between the normal and the color.
    g.setAttribute('uv', new THREE.Float32BufferAttribute(new Float32Array(n * 2), 2));
    const seen = g.drawRange.count;
    (m.onBeforeShadow as any)();
    const casts = m.castShadow ? [g.drawRange.start, g.drawRange.start + g.drawRange.count] : [0, 0];
    return { vertices: floats(g, [['position', 3], ['normal', 3], ['uv', 2], ['uv1', 2], ['color', 3]], [0, n]), seen: [0, seen], casts };
  };
  const glow = (m: THREE.Mesh) => floats(m.geometry, [['position', 3], ['color', 3]]);
  const words = view.words.mesh as THREE.Mesh;
  view.words.setCasino(true);
  const open = [words.geometry.drawRange.start, words.geometry.drawRange.start + words.geometry.drawRange.count];
  view.words.setCasino(false);
  const shut = [words.geometry.drawRange.start, words.geometry.drawRange.start + words.geometry.drawRange.count];
  const ground = Object.fromEntries((view.ground.group.children as THREE.Mesh[]).map((m) => [m.name.replace('plaza:', ''), m]));
  const puddles = ground.puddles.material as THREE.ShaderMaterial;
  const rows = puddles.uniforms.uFrom.value.map((v: THREE.Vector4, i: number) => [v.toArray(), puddles.uniforms.uTo.value[i].toArray()]);
  const color = (name: string) => puddles.uniforms[name].value.toArray();
  const beam = (view.screen.group.children as THREE.Mesh[]).find((m) => m.name === 'big-screen-beam')!;
  const beamLook = beam.material as THREE.MeshBasicMaterial;
  const picture = (p: Painted, channels = 4) => ({ size: p.size, pixels: pack.add(channels === 4 ? p.pixels : p.pixels.filter((_, i) => i % 4 < channels)) });
  const head = {
    lightmap: [width, height],
    slopes: floats(slopes.geometry, [['position', 3], ['normal', 3], ['color', 3]]),
    shapes: lit(shapes),
    hall: lit(hall),
    glows: glow(view.glows),
    neon: glow(view.neon),
    wires: floats(view.wires.geometry, [['position', 3]]),
    wire: (view.wires.material as THREE.LineBasicMaterial).color.toArray(),
    words: { vertices: floats(words.geometry, [['position', 3], ['uv', 2]]), open, shut, bright: (words.material as THREE.MeshBasicMaterial).color.r, picture: picture(painted.words) },
    marks: { vertices: floats(ground.marks.geometry, [['position', 3], ['uv', 2], ['k', 1]]), picture: picture(painted.marks) },
    net: floats(ground['film light'].geometry, [['position', 3], ['normal2', 3]]),
    puddles: { vertices: floats(ground.puddles.geometry, [['position', 3], ['of', 4]]), rows, top: color('uTop'), mid: color('uMid'), low: color('uLow'), neon: color('uNeon') },
    screen: { at: Object.values(SCREEN.at), yaw: SCREEN.yaw, size: [SCREEN.w, SCREEN.h], lens: Object.values(SCREEN.lens) },
    beam: { vertices: floats(beam.geometry, [['position', 3], ['color', 3]]), color: beamLook.color.toArray(), bright: beamLook.opacity },
    corner: picture(painted.corner),
    // Lambert and a flat grey hold on low graphics what shines there on others.
    dim: 0.42,
  };
  if (PLAZA_LOOK.sky.mid === undefined) throw new Error('the sky has no middle');
  const size = pack.write(`${root}/assets/plaza/scenery.pack`, head);
  const triangles = (m: THREE.Mesh) => Math.round(m.geometry.attributes.position.count / 3);
  return `scenery of ${[slopes, shapes, hall, view.glows, view.neon].map(triangles).join(' + ')} triangles, light ${width}x${height}, ${(size / 1e6).toFixed(1)} MB`;
}
