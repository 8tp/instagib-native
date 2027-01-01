// Runs in a headless Chrome: plays the web game's own intros (`game/intros/`), a sixtieth of a second
// at a time, and writes down what there is on the stage and how it moves. `intros.ts` starts it, and
// packs what it gives back. Nothing is drawn here.
import * as THREE from 'three';
import { INTROS } from '@web/game/intros/index';
import { Bits, IntroSet, Smoke } from '@web/game/intros/set';
import { IntroStage, sample } from '@web/game/intros/stage';
import type { IntroDef } from '@web/game/intros/types';
import { compileClip } from '@web/game/character/clip';
import { Robot } from '@web/screens/stage/robot';

const STEP = 1 / 60;
const AFTER = 0.15; // it goes on a little: whoever shows it may cut late

type Any = any;
export type Thing = {
  kind: string; back: boolean; order: number; geometry: number; from: number; count: number; cast: boolean; receive: boolean; hide: boolean;
  at: number; seen: number; color: number; extra: number; n: number; shape: string; made: Record<string, unknown>; slabs?: string; tints?: string; how?: object;
};
export type Take = {
  id: string; sec: number; name: number; words: string; gun: boolean; light: Any; grade: Any; clip: object; frames: number; channels: number; fog: number[] | null; backdrop: number[];
  reel: string; comps: number[]; holds: number[]; where: Record<string, number>; things: Thing[]; shapes: { corners: string; indices: string }[]; pictures: { w: number; h: number; styles: string[]; pixels: string }[];
  thrown: string; puffs: string; photos: { w: number; h: number; takes: number[][] }[]; coat: { color: number[]; rough: number } | null; shadow: number[];
};

const pack = (a: ArrayBufferView): string => {
  const bytes = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
  let text = '';
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
};

// What the patched parts tell.
// (`from`: when what is thrown now begins to fly. In a step that is before anything moves.)
const now = { t: -1, from: 0, thrown: [] as number[][], puffs: [] as number[][], photos: [] as Take['photos'], coat: null as null | { m: Any; on: boolean }, eyes: 1, coils: 1, own: 1, loose: false, pictures: [] as { w: number; h: number; styles: string[]; canvas: HTMLCanvasElement }[] };
let bitsOf = new Map<object, number>();
let smokesOf = new Map<object, number>();
// Of these pictures, by their number, the first color is black and the second white.
let masks = new Set<number>();

const set = IntroSet.prototype as Any;
const one = (Bits.prototype as Any).one;
(Bits.prototype as Any).one = function (...a: Any[]) {
  const i = one.apply(this, a);
  const [q, c] = [this.q[i], this.tint[i]];
  now.thrown.push([now.from, bitsOf.get(this)!, i, ...a[0], ...a[1], ...a[2], ...a[3], a[4], q.x, q.y, q.z, q.w, c.r, c.g, c.b]);
  return i;
};
const puff = (Smoke.prototype as Any).puff;
(Smoke.prototype as Any).puff = function (p: Any) {
  puff.call(this, p);
  const l = this.list[this.list.length - 1];
  now.puffs.push([now.from, smokesOf.get(this)!, ...l.at, ...l.v, ...l.s, l.t, l.life, l.k, ...l.where]);
};
const bits = set.bits;
set.bits = function (...a: Any[]) {
  const b = bits.apply(this, a);
  bitsOf.set(b, bitsOf.size);
  b.mesh.userData.bits = b;
  return b;
};
const smoke = set.smoke;
set.smoke = function (...a: Any[]) {
  const s = smoke.apply(this, a);
  smokesOf.set(s, smokesOf.size);
  (a[2] ?? this.front).children.at(-1).userData.smoke = s;
  return s;
};
const step = set.step;
set.step = function (t: number, dt: number) {
  now.t = t;
  now.from = Math.max(0, t - dt);
  step.call(this, t, dt);
  now.from = t;
};
set.photo = function (w: number, h: number) {
  const map = new THREE.Texture();
  const takes: number[][] = [];
  map.userData.photo = now.photos.length;
  now.photos.push({ w, h, takes });
  return { map, take: (pos: number[], look: number[], fov: number, roll = 0) => takes.push([now.t, ...pos, ...look, fov, roll]) };
};
set.paint = function (draw: Any, w = 512, h = w) {
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const x = canvas.getContext('2d')!;
  const styles: string[] = [];
  const which = now.pictures.length;
  const told = new Proxy(x, {
    get: (o: Any, k) => (typeof o[k] === 'function' ? o[k].bind(o) : o[k]),
    set: (o: Any, k, v) => {
      if (k === 'fillStyle' && !styles.includes(v)) styles.push(v);
      o[k] = k === 'fillStyle' && masks.has(which) ? (v === styles[0] ? '#000' : '#fff') : v;
      return true;
    },
  });
  draw(told, w, h);
  now.pictures.push({ w, h, styles, canvas });
  const t = this.keep(new THREE.CanvasTexture(canvas));
  t.userData.picture = which;
  return t;
};
const coat = set.coat;
set.coat = function (m: Any) {
  const c = coat.call(this, m);
  now.coat = { m, on: true };
  return { on: (yes: boolean) => { now.coat!.on = yes; c.on(yes); } };
};
for (const k of ['eyes', 'coils', 'own'] as const) {
  const was = set[k];
  set[k] = function (v: number) { now[k] = v; was.call(this, v); };
}
(IntroStage.prototype as Any).panels = () => ({ texture: null, dispose() {} });

// A material's own uniforms, as its shader would get them.
const asked = (m: Any): Record<string, { value: Any }> => {
  if (m.type === 'ShaderMaterial') return m.uniforms;
  const s = { uniforms: {} as Any, vertexShader: '', fragmentShader: '' };
  m.onBeforeCompile?.(s);
  return s.uniforms;
};
const rgb = (c: THREE.Color): number[] => [c.r, c.g, c.b];

async function play(def: IntroDef, own: string | THREE.Color, beam: string | THREE.Color, only = false): Promise<Take | string[][]> {
  Object.assign(now, { t: -1, from: 0, thrown: [], puffs: [], photos: [], coat: null, eyes: 1, coils: 1, own: 1, loose: false, pictures: [] });
  bitsOf = new Map();
  smokesOf = new Map();
  const r = new Robot({ color: '#ffffff', body: 'body.classic', items: { hat: { d: 'hat.tophat' } } } as Any, { gun: true, hands: false });
  await r.dressed;
  const lose = r.ch.loseHat;
  r.ch.loseHat = (gone: boolean) => { now.loose = gone; lose.call(r.ch, gone); };
  r.ch.getColor = (out?: Any) => (out ?? new THREE.Color()).set(own);
  const size = new THREE.Vector2(1600, 900);
  const renderer = { getSize: (v: THREE.Vector2) => v.copy(size), getDrawingBufferSize: (v: THREE.Vector2) => v.copy(size) } as unknown as THREE.WebGLRenderer;
  const stage = new IntroStage(renderer) as Any;
  stage.mirrors.dispose = () => {};
  stage.begin(def, { root: r.group, ch: r.ch, gun: r.gun, anim: r.anim, gear: r.gear }, beam);
  if (only) return now.pictures.map((p) => p.styles);
  const s = stage.set as Any;

  // ── What is there ───────────────────────────────────────────────────────
  const reads: (() => number)[] = []; // one for each channel
  const comps: number[] = []; // red, green or blue, where it is a color
  const holds: number[] = []; // these don't pass through what is between
  const say = (n: number, read: () => ArrayLike<number>, o: { color?: boolean; hold?: boolean } = {}) => {
    const first = reads.length;
    let all: ArrayLike<number> = [];
    for (let i = 0; i < n; i++) {
      if (o.color) comps[first + i] = i % 3;
      if (o.hold) holds.push(first + i);
      reads.push(() => (i === 0 ? (all = read()) : all)[i]);
    }
    return first;
  };
  const shapes: Take['shapes'] = [];
  const shapeOf = new Map<string, number>();
  const shape = (g: THREE.BufferGeometry, flat: boolean): number => {
    let from = g;
    if (flat) {
      from = g.index ? g.toNonIndexed() : g.clone();
      from.deleteAttribute('normal');
      from.computeVertexNormals();
    }
    const [p, n, uv] = ['position', 'normal', 'uv'].map((k) => from.getAttribute(k));
    const corners = new Float32Array(p.count * 8);
    for (let i = 0; i < p.count; i++) {
      corners.set([p.getX(i), p.getY(i), p.getZ(i), n?.getX(i) ?? 0, n?.getY(i) ?? 1, n?.getZ(i) ?? 0, uv?.getX(i) ?? 0, uv?.getY(i) ?? 0].map((v) => Math.round(v * 1e5) / 1e5), i * 8);
    }
    const indices = Uint32Array.from(from.index?.array ?? Array.from({ length: p.count }, (_, i) => i));
    const all = { corners: pack(corners), indices: pack(indices) };
    const key = all.corners + all.indices;
    if (!shapeOf.has(key)) shapeOf.set(key, shapes.push(all) - 1);
    return shapeOf.get(key)!;
  };
  const shown = (o: THREE.Object3D): boolean => {
    for (let at: THREE.Object3D | null = o; at; at = at.parent) if (!at.visible) return false;
    return true;
  };
  const rows = (m: THREE.Matrix4) => { const e = m.elements; return [e[0], e[4], e[8], e[12], e[1], e[5], e[9], e[13], e[2], e[6], e[10], e[14]]; };

  const things: Thing[] = [];
  const slabs: { o: THREE.InstancedMesh; to: Thing; frames: number[] }[] = [];
  const show = (o: THREE.Mesh, back: boolean) => {
    const whole = [o.material].flat();
    const groups = Array.isArray(o.material) ? o.geometry.groups : [{ start: 0, count: -1, materialIndex: 0 }];
    for (const g of groups) {
      const m = whole[g.materialIndex ?? 0] as Any;
      const u = asked(m);
      const pieces = o.userData.bits as Any;
      const clouds = o.userData.smoke as Any;
      const dots = o.geometry.getAttribute('iAt') && !clouds;
      const kind = pieces ? 'bits' : clouds ? 'smoke' : dots ? 'dots' : (o as Any).isInstancedMesh ? 'slabs' : u.bend ? 'sky' : u.L ? 'shaft' : u.c && u.t ? 'ring' : u.a && u.b ? 'column' : 'mesh';
      const t: Thing = {
        kind, back, order: o.renderOrder, geometry: dots || clouds ? -1 : shape(o.geometry, !!m.flatShading), from: g.start, count: g.count, cast: o.castShadow, receive: o.receiveShadow, hide: s.mirror.hide.includes(o),
        at: say(12, () => rows(o.matrixWorld)), seen: say(1, () => [Number(shown(o))], { hold: true }), color: m.color ? say(3, () => rgb(m.color), { color: true }) : -1,
        extra: -1, n: 1, shape: '', made: {},
      };
      if (m.type === 'MeshStandardMaterial') t.made = { lit: true, rough: m.roughness, metal: m.metalness, glow: rgb(m.emissive).map((v) => v * m.emissiveIntensity) };
      if (m.type === 'MeshBasicMaterial') t.made = { lit: false, rough: 1, metal: 0, glow: [0, 0, 0] };
      if (t.color >= 0) {
        Object.assign(t.made, { adds: m.blending === THREE.AdditiveBlending, clear: !!m.transparent, opacity: m.opacity, fog: m.fog !== false, both: m.side === THREE.DoubleSide, picture: m.map?.userData.picture ?? -1, photo: m.map?.userData.photo ?? -1 });
        if (u.uWetK) Object.assign(t.made, { wet: u.uWetK.value.toArray(), end: u.uWetEnd.value.toArray() });
      }
      if (kind === 'sky') {
        t.made = { top: rgb(u.top.value), mid: rgb(u.mid.value), low_sky: rgb(u.low.value), bend: u.bend.value, sun: u.sun.value.toArray(), size: u.size.value, light: rgb(u.light.value), halo: rgb(u.halo.value) };
      } else if (kind === 'shaft') {
        t.made = { long: u.L.value };
        t.color = say(3, () => rgb(u.c.value), { color: true });
        t.extra = say(1, () => [u.k.value]);
      } else if (kind === 'ring') {
        t.color = say(3, () => rgb(u.c.value), { color: true });
        t.extra = say(1, () => [u.t.value]);
      } else if (kind === 'column') {
        t.color = say(3, () => rgb(u.a.value), { color: true });
        t.extra = say(3, () => rgb(u.b.value), { color: true });
      } else if (kind === 'smoke') {
        t.n = clouds.uniforms ? (o.geometry.getAttribute('iAt') as Any).count : 0;
        t.made = { thick: u.thick.value, soft: u.soft.value, tones: u.tones.value, low: u.low.value, la: u.la.value.toArray(), lb: u.lb.value.toArray(), which: smokesOf.get(clouds) };
        t.color = say(3, () => rgb(u.dark.value), { color: true });
        t.extra = say(3, () => rgb(u.ca.value), { color: true });
        say(3, () => rgb(u.cb.value), { color: true });
      } else if (kind === 'dots') {
        const [at, size, c] = ['iAt', 'iSize', 'iCol'].map((k) => o.geometry.getAttribute(k).array as Float32Array);
        const f = m.fragmentShader as string;
        t.shape = f.includes('fwidth') ? 'disc' : f.includes('exp(-a.y') ? 'star' : 'soft';
        t.n = at.length / 3;
        for (let i = 0; i < t.n; i++) {
          const first = say(6, () => [at[i * 3], at[i * 3 + 1], at[i * 3 + 2], size[i * 3], size[i * 3 + 1], size[i * 3 + 2]]);
          say(3, () => [c[i * 4], c[i * 4 + 1], c[i * 4 + 2]], { color: true });
          say(1, () => [c[i * 4 + 3]]);
          if (i === 0) t.extra = first;
        }
      } else if (kind === 'bits') {
        t.n = pieces.n;
        t.how = { ...pieces.how, which: bitsOf.get(pieces) };
      } else if (kind === 'slabs') {
        const many = o as THREE.InstancedMesh;
        t.n = many.count;
        t.tints = pack(Float32Array.from(many.instanceColor!.array as Float32Array));
        slabs.push({ o: many, to: t, frames: [] });
      }
      things.push(t);
    }
  };
  s.front.updateMatrixWorld(true);
  s.back.updateMatrixWorld(true);
  for (const [scene, back] of [[s.back, true], [s.front, false]] as const) {
    const go = (o: THREE.Object3D) => {
      if (o === r.group || o === r.gun) return;
      if ((o as THREE.Mesh).isMesh) show(o as THREE.Mesh, back);
      o.children.forEach(go);
    };
    go(scene);
  }

  const { hemi, key, rim } = s.light as { hemi: THREE.HemisphereLight; key: THREE.DirectionalLight; rim: THREE.DirectionalLight };
  const times = (c: THREE.Color, k: number) => rgb(c).map((v) => v * k);
  const keyed = (part: 'pos' | 'look' | 'fov' | 'roll', plain: number[]) => () => { const v = sample(def.camera, part, stage.t); return v === undefined ? plain : [v].flat() as number[]; };
  const spot = r.ch.sockets.headTop;
  const go = now.coat ? asked((now.coat as Any).m) : null;
  const where = {
    pos: say(3, keyed('pos', [0, 1.2, 5])), look: say(3, keyed('look', [0, 1.1, 0])), fov: say(1, keyed('fov', [30])), roll: say(1, keyed('roll', [0])),
    shake: say(1, () => [s.shaking]), flash: say(3, () => rgb(s.flash), { color: true }), fade: say(1, () => [s.fade]), rate: say(1, () => [s.rate]), wind: say(3, () => s.wind.toArray()),
    sky: say(3, () => times(hemi.color, hemi.intensity), { color: true }), ground: say(3, () => times(hemi.groundColor, hemi.intensity), { color: true }),
    key: say(3, () => times(key.color, key.intensity), { color: true }), rim: say(3, () => times(rim.color, rim.intensity), { color: true }), around: say(1, () => [s.front.environmentIntensity]),
    eyes: say(1, () => [now.eyes]), coils: say(1, () => [now.coils]), own: say(1, () => [now.own]),
    body: say(1, () => [Number(r.group.visible)], { hold: true }), size: say(1, () => [r.group.scale.x]), feet: say(3, () => r.group.position.toArray()),
    // The hat on its own, and the gun where it leans.
    loose: say(1, () => [Number(now.loose)], { hold: true }), hat: say(12, () => (r.group.updateMatrixWorld(true), rows(spot.matrixWorld))),
    leans: say(1, () => [Number(!!r.gun && r.gun.parent === s.front)], { hold: true }), gun: say(12, () => (r.gun!.updateWorldMatrix(true, false), rows(r.gun!.matrixWorld))),
    coat: say(1, () => [Number(!!now.coat?.on)], { hold: true }), go: say(1, () => [go?.uGo.value ?? 0]), hot: say(3, () => (go ? rgb(go.uHot.value) : [0, 0, 0])),
  };

  // ── How it goes on ──────────────────────────────────────────────────────
  const frames = Math.ceil((def.sec + AFTER) / STEP);
  const reel = new Float32Array(frames * reads.length);
  const [m, p, q, k] = [new THREE.Matrix4(), new THREE.Vector3(), new THREE.Quaternion(), new THREE.Vector3()];
  for (let f = 0; f < frames; f++) {
    if (f) stage.step(STEP);
    s.front.updateMatrixWorld(true);
    s.back.updateMatrixWorld(true);
    for (let c = 0; c < reads.length; c++) reel[c * frames + f] = reads[c]();
    for (const l of slabs)
      for (let i = 0; i < l.o.count; i++) {
        l.o.getMatrixAt(i, m);
        m.decompose(p, q, k);
        if (q.w < 0) q.set(-q.x, -q.y, -q.z, -q.w);
        l.frames.push(p.x, p.y, p.z, q.x, q.y, q.z);
      }
  }
  for (const l of slabs) l.to.slabs = pack(Float32Array.from(l.frames));
  const shade = key.shadow.camera;
  const { light } = def;
  return {
    id: def.id, sec: def.sec, name: def.name, words: def.words, gun: def.gun !== false, light: { ...light, keyAt: light.key[2], rimAt: light.rim[2] }, grade: stage.grade, clip: compileClip({ duration: def.sec + 4, loop: false, gun: def.gun !== false, ...def.body }),
    frames, channels: reads.length, fog: s.front.fog ? [...rgb(s.front.fog.color), s.front.fog.near, s.front.fog.far] : null, backdrop: rgb(s.back.background),
    reel: pack(reel), comps: Array.from({ length: reads.length }, (_, i) => comps[i] ?? -1), holds, where, things, shapes,
    pictures: now.pictures.map(({ w, h, styles, canvas }) => ({ w, h, styles, pixels: pack(canvas.getContext('2d')!.getImageData(0, 0, w, h).data) })),
    thrown: pack(Float32Array.from(now.thrown.flat())), puffs: pack(Float32Array.from(now.puffs.flat())), photos: now.photos,
    coat: now.coat ? { color: rgb((now.coat as Any).m.color), rough: (now.coat as Any).m.roughness } : null, shadow: [shade.left, shade.right, shade.top, shade.bottom, shade.near, shade.far],
  };
}

(globalThis as Any).playIntro = async (id: string, own: number[], beam: number[], masked: number[] = [], only = false) => {
  masks = new Set(masked);
  const color = (c: number[]) => new THREE.Color().setRGB(c[0], c[1], c[2]);
  return play(await INTROS[id](), color(own), color(beam), only);
};
(globalThis as Any).introIds = Object.keys(INTROS);
