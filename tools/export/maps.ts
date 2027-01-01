// A map: its boxes for the simulation, and what buildMapMesh() draws of it.
import * as THREE from 'three';
import { MAPS } from '@web/game/arena-map-data';
import { buildMapMesh, mapVisualTop } from '@web/game/map';
import { themeForMapId } from '@web/game/world/themes';
import { ARENA_TEXTURE_ANISOTROPY, getThemeTextures } from '@web/game/textures';
import { displayToScene } from '@web/game/world/sky';
import { MAPS as STUFF, surfaceAt } from '@web/game/fx/surfaces';
import { Pack, type Part } from './pack';
import { looksOf, rulesOf } from './rules';
import { facesOf } from './walls';

const KINDS = ['stone', 'tile', 'wood', 'metal', 'soft', 'grass'];

// The browser bakes when a map loads, at half a metre a texel. Ours is baked once, by tools/bake,
// so the layout is made for finer texels here. Lengths in metres.
const TEXEL = 0.125;
const MAX_TEXELS = 3_200_000;

const linear = (hex: number): number[] => new THREE.Color(hex).toArray();
// The sky works on display values.
const display = (hex: number): number[] => [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map((v) => v / 255);

// From now on the map is baked that finely in this process.
export function finely(id: string) {
  const entry = MAPS.find((m) => m.id === id);
  if (!entry) throw new Error(`no map ${id}`);
  const { map, label } = entry;
  const theme = themeForMapId(id);
  const webTexel = theme.bake.texel;
  theme.bake.texel = TEXEL;
  theme.bake.maxTexels = MAX_TEXELS;
  // Each pass blurs by the root of half a texel.
  (globalThis as any).__blurs = process.env.BLURS ? Number(process.env.BLURS) : Math.round((webTexel / TEXEL) ** 2);
  const looks = looksOf(map, theme);
  // It is painted on a canvas while one looks at it, and there is none here.
  delete theme.clock;
  return { map, label, theme, webTexel, looks };
}

export function exportMap(id: string, root: string): string {
  const { map, label, theme, webTexel, looks } = finely(id);
  const group = buildMapMesh(map);
  const { cfg, boxes: drawnBoxes, drawn } = (globalThis as any).__bake;

  const pack = new Pack();
  const textures: { size: [number, number]; srgb: boolean; mips: boolean; repeat: boolean; data: Part }[] = [];
  const known = new Map<THREE.Texture, number>();
  const texture = (t: THREE.Texture | null | undefined): number | null => {
    if (!t) return null;
    let at = known.get(t);
    if (at === undefined) {
      const image = t.image as { data: Uint8Array; width: number; height: number };
      at = textures.length;
      known.set(t, at);
      textures.push({
        size: [image.width, image.height],
        srgb: t.colorSpace === THREE.SRGBColorSpace,
        mips: t.generateMipmaps,
        repeat: t.wrapS === THREE.RepeatWrapping,
        data: pack.add(image.data),
      });
    }
    return at;
  };

  // Metres to the repeat: of the dressing, of paint, and of a wall by what it is made of.
  const recipes = getThemeTextures(theme.id, theme.textures) as unknown as Record<string, { tile: number }>;
  const tile = (name: string) => (name === 'dress' ? recipes[theme.dress.slot].tile : name === 'paint' || name === 'hazard' ? 1 : (recipes[name]?.tile ?? null));
  let triangles = 0;
  let lightmap: { texture: number | null; scale: number } | null = null;
  const written = (mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>): object => {
    const g = mesh.geometry;
    const n = g.attributes.position.count;
    const of = (name: string, size: number, or: number) => {
      // Colours may be there without being used: the hazard stripes have their own in the texture.
      const a = name === 'color' && !mesh.material.vertexColors ? undefined : g.attributes[name];
      return (v: number, k: number) => (a && k < size ? a.getComponent(v, k) : or);
    };
    const [p, nor, uv, uv1, col] = [of('position', 3, 0), of('normal', 3, 0), of('uv', 2, 0), of('uv1', 2, 0), of('color', 3, 1)];
    const v = new Float32Array(n * 13);
    for (let i = 0; i < n; i++) {
      const o = i * 13;
      for (let k = 0; k < 3; k++) [v[o + k], v[o + 3 + k], v[o + 10 + k]] = [p(i, k), nor(i, k), col(i, k)];
      for (let k = 0; k < 2; k++) [v[o + 6 + k], v[o + 8 + k]] = [uv(i, k), uv1(i, k)];
    }
    const index = g.index ? new Uint32Array(g.index.array) : Uint32Array.from({ length: n }, (_, i) => i);
    triangles += index.length / 3;
    const m = mesh.material;
    const unlit = (m as unknown as THREE.MeshBasicMaterial).isMeshBasicMaterial === true;
    if (m.lightMap) lightmap = { texture: texture(m.lightMap), scale: m.lightMapIntensity };
    const name = mesh.name.replace(/^map:/, '');
    return {
      name,
      // The browser keeps the world colour cap off these.
      paint: name === 'paint' || name === 'hazard',
      unlit,
      shadow: mesh.castShadow,
      lit: !!m.lightMap,
      vertices: pack.add(v),
      indices: pack.add(index),
      tile: tile(name),
      albedo: texture(m.map),
      normal: texture(m.normalMap),
      orm: texture(m.roughnessMap),
      normal_scale: m.normalScale?.x ?? 1,
      ao: m.aoMapIntensity ?? 0,
      metalness: m.metalness ?? 0,
      roughness: m.roughness ?? 1,
      color: m.color.toArray(),
      emissive: unlit ? [0, 0, 0] : m.emissive.clone().multiplyScalar(m.emissiveIntensity).toArray(),
      // The settings may tint it and let it shine (world/style.ts).
      styled: !!m.emissiveMap,
    };
  };
  const meshes: object[] = [];
  group.traverse((o) => {
    const mesh = o as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
    // Things with a shader of their own (the grid where a wall goes on unseen) are drawn by us.
    if (mesh.isMesh && !(mesh.material as THREE.Material as THREE.ShaderMaterial).isShaderMaterial) meshes.push(written(mesh));
  });
  if (!lightmap) throw new Error('no lightmap');

  const atm = group.userData.atmosphere;
  const sky = theme.sky;
  const box = (b: any) => [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
  const v3 = (p: any) => [p.x, p.y, p.z];
  const faces: any[] = (globalThis as any).__faces ?? [];
  const head = {
    id,
    name: map.name,
    label,
    boxes: map.boxes.map(box),
    // Above this nothing is drawn of a box, so a shot leaves no mark there.
    tops: map.boxes.map((_, i) => {
      const top = mapVisualTop(map, i);
      return Number.isFinite(top) ? top : top > 0 ? 1e9 : -1e9;
    }),
    // What flies off each face when it is hit, +x -x +y -y +z -z: what it is made of in the top
    // byte (as in KINDS), and its colour. `lit`: about how bright a pale thing looks there.
    surfaces: map.boxes.map((_, i) =>
      [0, 1, 2].flatMap((axis) =>
        [1, -1].map((sign) => {
          const n = { x: 0, y: 0, z: 0, ['xyz'[axis]]: sign };
          const s = surfaceAt(map, i, n);
          return KINDS.indexOf(s.stuff) * 0x1000000 + s.dust;
        }),
      ),
    ),
    lit: (STUFF as any)[id].lit,
    spawn: v3(map.spawn),
    spawns: map.spawns.map(v3),
    bounds: box(map.bounds),
    rules: rulesOf(id, map),
    looks,
    anisotropy: ARENA_TEXTURE_ANISOTROPY,
    textures,
    meshes,
    faces: facesOf(map, theme, group, pack, written),
    lightmap,
    shading: {
      sun: theme.sun.mapScale,
      fill: theme.fill.mapScale,
      hemi: theme.hemi.mapScale,
      ibl: theme.env.mapScale,
      saturation: theme.worldSaturation,
      chroma_cap: Math.min(0.95, theme.satCap ?? 0.6),
      shadow_lift: theme.shadowLift ?? (theme.openSky ? 0.3 : 0.55),
    },
    light: {
      exposure: atm.exposure,
      env: atm.envIntensity,
      sun: { dir: atm.sun.dir, color: linear(atm.sun.color), intensity: atm.sun.intensity },
      fill: { dir: atm.fill.dir, color: linear(atm.fill.color), intensity: atm.fill.intensity },
      hemi: { sky: linear(atm.hemi.sky), ground: linear(atm.hemi.ground), intensity: atm.hemi.intensity },
      fog: { color: linear(atm.fog.color), near: atm.fog.near, far: atm.fog.far },
      background: linear(atm.background),
      shadow_box: atm.shadowBox ?? 56,
    },
    sky: {
      mode: ['lab', 'dusk', 'space', 'night', 'interior'].indexOf(sky.mode),
      top: display(sky.top),
      horizon: display(sky.horizon),
      mid: display(sky.mid ?? sky.horizon),
      ground: display(sky.ground ?? sky.horizon),
      sun: display(sky.sunColor ?? 0xfff0d0),
      glow: display(sky.glow ?? sky.clouds ?? 0),
      clouds: sky.clouds !== undefined,
      nebula: (sky.nebula ?? [0, 0, 0]).map(display),
      sun_size: sky.sunSize ?? 0.035,
      sun_glow: sky.sunGlow ?? 1,
      band: sky.band ?? 0.22,
      stars: sky.stars ?? 0,
      // What the horizon is before the tone curve, to hold our inverse of the curve against.
      horizon_scene: displayToScene(sky.horizon, atm.exposure, new THREE.Color()).toArray(),
    },
    // What tools/bake needs to light the same layout again with more rays.
    bake: {
      boxes: drawnBoxes.map(box),
      drawn,
      sun_ignored: drawnBoxes.map((_: unknown, i: number) => cfg.sunIgnore(i)),
      ambient_up: cfg.ambientUp,
      ambient_down: cfg.ambientDown,
      ao_radius: cfg.aoRadius,
      ao_strength: cfg.aoStrength,
      sky: cfg.sky ? { color: cfg.sky.color, length: cfg.sky.length } : null,
      sun: cfg.sunDir,
      lights: cfg.lights.map((l: any) => ({
        at: l.p,
        color: l.color,
        range: l.range,
        radius: l.radius ?? 0,
        spot: l.spot ? { dir: l.spot.dir, outer: l.spot.cosOuter, inner: l.spot.cosInner } : null,
      })),
      faces: faces.map((f) => [f.box, f.axis, f.sign, f.plane, f.ua, f.va, f.u0, f.u1, f.v0, f.v1, f.ax, f.ay, f.nu, f.nv]),
    },
  };
  const size = pack.write(`${root}/assets/maps/${id}.map`, head);
  const lm = group.userData.lightmap;
  return `${meshes.length} meshes, ${triangles} triangles, light ${lm.width}x${lm.height} (texel ${webTexel} -> ${TEXEL} m), ${(size / 1e6).toFixed(1)} MB`;
}
