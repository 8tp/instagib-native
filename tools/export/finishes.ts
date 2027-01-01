// What guns and rails look like: the numbers of every finish, and the shaders of the patterns, of
// the custom guns and of the rails, each from the web game's own lines (`glsl.ts`).
import { BOTS } from '@web/game/bot-looks';
import { RAILGUN_FINISHES, RAIL_COLORS, type RailgunFinish } from '@web/game/cosmetics';
import '@web/game/gun/custom/index';
import { customGun } from '@web/game/gun/custom/registry';
import { NOISE_GLSL } from '@web/game/gun/custom/kit';
import { GunMaterial } from '@web/game/gun/gun-material';
import { RailBeams } from '@web/game/fx/rail-beam';
import { cutNumber } from '@web/game/fx/rail-looks';
import { Studio } from '@web/screens/stage/studio';
import { mkdirSync, writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { program, translate, type Known, type Program } from './glsl';
import { Pack } from './pack';
import { plain, squeeze, type Plain, type Squeezed } from './squeeze';

const rgb = (hex: number) => new THREE.Color(hex).toArray();

// The numbers every material of one custom gun shares (`Drive` in the web's kit.ts).
const DRIVE: Known = Object.fromEntries(
  [['uTime', 'float'], ['uCharge', 'float'], ['uFire', 'float'], ['uShot', 'float'], ['uStreak', 'float'], ['uPhase', 'float'], ['uCalm', 'float'], ['uDensity', 'float'], ['uPx', 'float'],
    ['uA', 'vec3'], ['uB', 'vec3'], ['uC', 'vec3'], ['uM', 'vec3'], ['uL', 'vec3']].map(([n, t]) => [n, { t, as: `drive.${n}` }]),
);

type Snippets = { key: string; vert?: string; vertPars?: string; frag: string; fragPars?: string; envIntensity?: number; side?: number };

// The two pieces that make a custom gun's body its own: how its parts move, and how they glow.
function hooks(o: Snippets, noise: string): string {
  const vert: Known = {
    ...DRIVE, position: { t: 'vec3', as: 'position' }, normal: { t: 'vec3', as: 'normal' }, surf: { t: 'vec4', as: 'surf' }, vZone: { t: 'int', as: 'vZone' },
    cgR: { t: 'mat3', as: 'cgR' }, cgPivot: { t: 'vec3', as: 'cgPivot' }, cgOff: { t: 'vec3', as: 'cgOff' },
  };
  const frag: Known = {
    ...DRIVE, vOP: { t: 'vec3', as: 'vOP' }, vON: { t: 'vec3', as: 'vON' }, vSurf: { t: 'vec4', as: 'vSurf' }, vColor: { t: 'vec3', as: 'vColor' }, zone: { t: 'int', as: 'zone' },
    gmask: { t: 'float', as: 'gmask' }, fres: { t: 'float', as: 'fres' }, normal: { t: 'vec3', as: 'seenNormal' }, vViewPosition: { t: 'vec3', as: 'vViewPosition' },
    diffuseColor: { t: 'vec4', as: 'diffuseColor' }, roughnessFactor: { t: 'float', as: 'roughnessFactor' }, metalnessFactor: { t: 'float', as: 'metalnessFactor' }, glow: { t: 'vec3', as: 'glow' },
    gl_FragCoord: { t: 'vec4', as: 'gl_FragCoord' },
  };
  const v = translate(`${noise}\n${o.vertPars ?? ''}\nvoid cgMoves() {\n${o.vert ?? ''}\n}`, { starts: ['cgMoves'], known: vert });
  const pars = `${noise}\n${o.fragPars ?? ''}\nvoid cgLooks() {\n${o.frag}\n}`;
  const starts = ['cgLooks', 'cgCap', 'cgNoise'];
  let f = translate(pars, { starts, known: frag });
  const clash = [...f.fns].filter(([k, t]) => v.fns.has(k) && v.fns.get(k) !== t).map(([k]) => k);
  if (clash.length) f = translate(pars, { starts, known: frag, rename: new Set(clash) });
  return [...new Set([...v.text, ...f.text])].join('\n');
}

// add: light, as much as its alpha says. glow: light. over: covers, its colour multiplied with its
// alpha already. normal: covers, and it is not. bare: as over, but the alpha beneath stays.
type Blend = 'add' | 'glow' | 'over' | 'normal' | 'bare';
function blend(m: THREE.Material): Blend {
  if (m.blending === THREE.AdditiveBlending) return m.premultipliedAlpha ? 'glow' : 'add';
  if (m.blending === THREE.NormalBlending) return m.premultipliedAlpha ? 'over' : 'normal';
  if (m.blending !== THREE.CustomBlending || m.blendSrc !== THREE.OneFactor) throw new Error(`${m.name} blends in a way of its own`);
  if (m.blendDst === THREE.OneFactor) return 'glow';
  return m.blendSrcAlpha === THREE.ZeroFactor ? 'bare' : 'over';
}

export type Effect = Program & { name: string; blend: Blend; side: 'front' | 'both'; depth: boolean; values: number[] };

// A whole effect, with the numbers it starts from.
export function effect(m: THREE.ShaderMaterial): Effect {
  const p = program(m.vertexShader, m.fragmentShader, m.defines as Record<string, string>);
  const values = new Float32Array(p.bytes / 4);
  for (const u of p.uniforms) {
    const v = m.uniforms[u.name]?.value as unknown;
    const list = typeof v === 'number' ? [v] : Array.isArray(v) ? v : ((v as { toArray?: () => number[] })?.toArray?.() ?? []);
    values.set(list as number[], u.at / 4);
  }
  return { ...p, name: m.name, blend: blend(m), side: m.side === THREE.DoubleSide ? 'both' : 'front', depth: m.depthWrite, values: [...values] };
}

function farBody(key: string, finish: RailgunFinish): { geometry: THREE.BufferGeometry; snippets: Snippets } {
  let mesh: THREE.Mesh | null = null;
  customGun(key)!({ lod: 'far', finish }).group.traverse((o) => { if ((o as THREE.Mesh).isMesh) mesh = o as THREE.Mesh; });
  return { geometry: mesh!.geometry, snippets: (mesh!.material as THREE.Material).userData.snippets as Snippets };
}

// A custom gun: its body near and far, the two pieces of shader that are its own, and its effects.
function exportGun(key: string, finish: RailgunFinish, root: string): number {
  const pack = new Pack();
  const effects: Effect[] = [];
  let body: { snippets: Snippets; both: boolean } | null = null;
  const squeezed = (geometry: THREE.BufferGeometry) => squeeze(pack, geometry, (g, i) => {
    const c = g.attributes.color;
    const f = g.attributes.surf;
    return { row: [c.getX(i), c.getY(i), c.getZ(i), f.getW(i), f.getX(i), f.getY(i), f.getZ(i), 0], bits: 0 };
  });
  let geometry: THREE.BufferGeometry | null = null;
  const lods = (['high', 'low'] as const).map((lod) => {
    const gun = customGun(key)!({ lod, finish });
    gun.update(0.016, { charge: 1, firing: 0, streak: 0, reduced: false, lowSpec: false });
    gun.group.updateMatrixWorld(true);
    let mesh: Squeezed | null = null;
    const pieces: { mesh: Plain; effect: number; place: number[]; order: number }[] = [];
    gun.group.traverse((o) => {
      const it = o as THREE.Mesh;
      if (!it.isMesh) return;
      const m = it.material as THREE.Material;
      if ((m as THREE.MeshStandardMaterial).isMeshStandardMaterial) {
        if (mesh) throw new Error(`${key} has two bodies`);
        body = { snippets: m.userData.snippets as Snippets, both: m.side === THREE.DoubleSide };
        geometry = it.geometry;
        mesh = squeezed(it.geometry);
        return;
      }
      const e = effect(m as THREE.ShaderMaterial);
      let at = effects.findIndex((p) => p.name === e.name);
      if (at < 0) at = effects.push(e) - 1;
      else if (effects[at].wgsl !== e.wgsl) throw new Error(`${e.name} is not the same near and far`);
      pieces.push({ mesh: plain(pack, it.geometry, effects[at].attributes), effect: at, place: it.matrixWorld.toArray(), order: it.renderOrder });
    });
    return { body: mesh!, pieces, mount: gun.trackerMount ?? null, muzzle: gun.muzzle.getWorldPosition(new THREE.Vector3()).toArray() };
  });
  // As the players of a match hold it. Most are the same shape as the low one.
  const far = farBody(key, finish);
  const same = (a: THREE.BufferGeometry, b: THREE.BufferGeometry) =>
    ['position', 'color', 'surf'].every((n) => Buffer.from(a.attributes[n].array.buffer).equals(Buffer.from(b.attributes[n].array.buffer)));
  const { snippets, both } = body!;
  const head = { hooks: hooks(snippets, NOISE_GLSL), both, high: lods[0], low: lods[1], far: same(far.geometry, geometry!) ? lods[1].body : squeezed(far.geometry), effects };
  return pack.write(`${root}/assets/looks/gun.${key}.pack`, head);
}

// three.js puts a material's own lines in place of its includes. This asks for them one by one.
export function pieces(m: THREE.Material, names: string[]): Record<string, string> {
  const mark = (n: string) => `#include <${n}>`;
  const text = names.map((n) => `//@${n}\n${mark(n)}\n`).join('');
  const shader = { uniforms: {}, vertexShader: text, fragmentShader: text };
  m.onBeforeCompile(shader as never, null as never);
  const out: Record<string, string> = {};
  for (const [side, src] of [['v', shader.vertexShader], ['f', shader.fragmentShader]] as const) {
    for (const part of src.split('//@').slice(1)) {
      const at = part.indexOf('\n');
      out[`${side}:${part.slice(0, at)}`] = part.slice(at + 1).replace(/#include <[^>]*>/g, '');
    }
  }
  return out;
}

// What the standard gun's shader reads, and where ours keeps it.
const GUN: Known = {
  uPartCol: { t: 'vec3[9]', as: (i) => `finishes[wears].colors[${i}].rgb` },
  uPartRM: { t: 'vec2[9]', as: (i) => `finishes[wears].surfaces[${i}].xy` },
  uEdgeCol: { t: 'vec3', as: 'finishes[wears].edge.rgb' },
  uAccent: { t: 'vec3', as: 'finishes[wears].accent.rgb' },
  uAccentHot: { t: 'vec3', as: 'finishes[wears].accent_hot.rgb' },
  uPatA: { t: 'vec3', as: 'finishes[wears].pattern_a.rgb' },
  uPatB: { t: 'vec3', as: 'finishes[wears].pattern_b.rgb' },
  uPattern: { t: 'float', as: 'finishes[wears].accent.w' },
  uStain: { t: 'vec3[2]', as: (i) => `finishes[wears].stains[${i}].rgb` },
  uStainKeep: { t: 'float', as: 'finishes[wears].edge.w' },
  uCoil: { t: 'vec3[4]', as: (i) => `guns[which].coils[${i}].rgb` },
  uCap: { t: 'vec3', as: 'guns[which].cap.rgb' },
  uWin: { t: 'vec4', as: 'guns[which].window' },
  uCore: { t: 'vec3', as: 'guns[which].core.rgb' },
  uFlash: { t: 'vec3', as: 'guns[which].flash.rgb' },
  uHeat: { t: 'vec3', as: 'guns[which].heat.rgb' },
  uTime: { t: 'float', as: 'guns[which].info.x' },
  uCalm: { t: 'float', as: 'frame.forward.w' },
  uMarks: { t: 'float', as: 'guns[which].info.y' },
};

const say = (what: string, from: string, text: string[]) => `// ${what}\n// Written by tools/export from ${from} of the web game. Change it there.\n\n${text.join('\n\n')}\n`;

// The lamps that everything is shown under on a page.
function studio() {
  const { scene } = new Studio({} as THREE.WebGLRenderer, null) as unknown as { scene: THREE.Scene };
  const lamps = scene.children.filter((l) => (l as THREE.DirectionalLight).isDirectionalLight) as THREE.DirectionalLight[];
  const sky = scene.children.find((l) => (l as THREE.HemisphereLight).isHemisphereLight) as THREE.HemisphereLight;
  const lamp = (l: THREE.DirectionalLight) => ({ dir: l.position.clone().normalize().toArray(), color: l.color.clone().multiplyScalar(l.intensity).toArray() });
  const [key, rim, fill] = lamps.map(lamp);
  const soft = (c: THREE.Color) => c.clone().multiplyScalar(sky.intensity).toArray();
  return { key, rim, fill, env: scene.environmentIntensity, sky: soft(sky.color), ground: soft(sky.groundColor) };
}

export function exportFinishes(root: string): string {
  const made = `${root}/crates/render/src/shaders/made`;
  mkdirSync(made, { recursive: true });

  const common = pieces(new GunMaterial(undefined, { lod: 'high' }), ['common'])['f:common'];
  const skin = translate(common, { starts: ['gunSurface', 'gunHeight', 'gunBounce', 'gunPerturb'], known: GUN, defines: { GUN_HI: '1' } });
  writeFileSync(`${made}/gun_skin.wgsl`, say('What the standard gun is made of: its parts, its patterns, its wear.', 'gun-material.ts', skin.text));

  const models = RAILGUN_FINISHES.filter((f) => f.data.model);
  const far = hooks(farBody(models[0].data.model!, models[0].data).snippets, NOISE_GLSL);
  writeFileSync(`${made}/gun_far.wgsl`, say('How every custom gun glows in the hands of others.', 'gun/custom/kit.ts', [far]));

  const rails = new RailBeams(1);
  const beams = ['core', 'spiral'].map((_, i) => effect((rails.group.children[i] as THREE.Mesh).material as THREE.ShaderMaterial));

  const finishes = RAILGUN_FINISHES.map((f) => {
    const u = new GunMaterial(f.data, { lod: 'high' }).gun;
    return {
      id: f.id,
      model: f.data.model ?? null,
      pattern: u.uPattern.value,
      colors: u.uPartCol.value.map((c) => c.toArray()),
      surfaces: u.uPartRM.value.map((r) => r.toArray()),
      edge: u.uEdgeCol.value.toArray(),
      accent: u.uAccent.value.toArray(),
      accent_hot: u.uAccentHot.value.toArray(),
      pattern_a: u.uPatA.value.toArray(),
      pattern_b: u.uPatB.value.toArray(),
      stains: u.uStain.value.map((c) => c.toArray()),
      stain_keep: u.uStainKeep.value,
      coil_white: u.coilWhite.value,
      // Body, metal and light metal as the finish names them: what a custom gun is painted with.
      paints: [rgb(f.data.body), rgb(f.data.metal), rgb(f.data.metalLt)],
    };
  });
  const colors = RAIL_COLORS.map((c) => ({ id: c.id, core: rgb(c.data.core), glow: rgb(c.data.helix), cut: cutNumber(c.mode) }));
  const size = new Pack().write(`${root}/assets/looks/guns.pack`, { finishes, rails: colors, beams, studio: studio() });

  // Who the bots are that one plays with alone.
  writeFileSync(`${root}/assets/looks/bots.json`, `${JSON.stringify(Object.fromEntries(BOTS.map((b) => [b.name, b.looks])), null, 1)}\n`);

  const sizes = models.map((f) => exportGun(f.data.model!, f.data, root));
  const all = sizes.reduce((a, b) => a + b, size);
  return `${finishes.length} finishes, ${models.length} guns of their own, ${colors.length} rails, ${(all / 1e6).toFixed(2)} MB`;
}
