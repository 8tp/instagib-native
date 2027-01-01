// How the web game's studio (`src/screens/stage/studio.ts`) takes each of its small pictures: where its
// camera stands, how whoever it shows is turned, and when. It is asked for one of each kind, and what it
// would have drawn is written down instead. And the podium, with the numbers on its blocks.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import * as THREE from 'three';
import { Pack } from './pack';
import { told } from './staged';
import { onWebsite, openLab } from './website';

/** The numbers are so many times as fine as the web game's. */
const FINER = 2;

const IN_PAGE = `
  window.__studio = async () => {
    const { Studio } = await import('/src/screens/stage/studio.ts');
    const { Robot } = await import('/src/screens/stage/robot.ts');
    const { EMOTES } = await import('/src/game/cosmetics.ts');
    const { WornGear } = await import('/src/game/wearables/index.ts');
    const studio = new Studio({}, null);
    let seen, seconds, poses, numbers, steps;
    studio.fx = { step(dt) { seconds += dt; }, warm() {}, clear() {}, dispose() {}, spawnInBurst() {} };
    studio.draw = async (v) => {
      studio.scene.updateMatrixWorld(true);
      const view = { fov: studio.cam.fov, steps: Math.max(0, ...steps.values()), ...v };
      delete view.over;
      // It is all taken away again after this.
      const last = studio.scene.children.at(-1);
      seen = { view, seconds, poses, numbers, yaw: last.rotation.y, inner: last.children[0]?.matrixWorld.toArray() };
      const meshes = [];
      studio.scene.traverse((o) => { if (o.geometry?.parameters) meshes.push(o); });
      seen.boxes = meshes.filter((m) => m.geometry.parameters.depth).map((m) => ({ middle: m.position.toArray(), size: ['width', 'height', 'depth'].map((k) => m.geometry.parameters[k]), color: m.material.color.toArray() }));
      seen.planes = meshes.filter((m) => m.geometry.type === 'PlaneGeometry').map((m) => [...m.position.toArray(), m.geometry.parameters.width]);
      return null;
    };
    const pose = Robot.prototype.pose;
    Robot.prototype.pose = function (kind, t) {
      poses.push({ kind, t, robot: this });
      return pose.call(this, kind, t);
    };
    // So many sixtieths of a second what they wear has swung by then.
    const swing = WornGear.prototype.update;
    WornGear.prototype.update = function (...a) {
      steps.set(this, (steps.get(this) ?? 0) + 1);
      return swing.apply(this, a);
    };
    const pen = CanvasRenderingContext2D.prototype, write = pen.fillText;
    pen.fillText = function (text, x, y) {
      const c = document.createElement('canvas');
      [c.width, c.height] = [this.canvas.width * ${FINER}, this.canvas.height * ${FINER}];
      const g = c.getContext('2d');
      g.scale(${FINER}, ${FINER});
      for (const k of ['fillStyle', 'textAlign', 'textBaseline', 'font']) g[k] = this[k];
      write.call(g, text, x, y);
      const all = g.getImageData(0, 0, c.width, c.height).data;
      const alpha = Array.from({ length: c.width * c.height }, (_, i) => String.fromCharCode(all[i * 4 + 3])).join('');
      numbers.push({ text, side: c.width, color: this.fillStyle, alpha: btoa(alpha) });
      return write.call(this, text, x, y);
    };
    // The font of the numbers is that of whatever has this class.
    document.body.append(Object.assign(document.createElement('div'), { className: 'k' }));
    const look = { color: '#c3ccda', items: {} };
    const take = async (spec) => {
      [seen, seconds, poses, numbers, steps] = [null, 0, [], [], new Map()];
      await studio.make(spec);
      if (!seen) throw new Error('nothing was drawn of ' + JSON.stringify(spec));
      return seen;
    };
    const item = (slot, d) => take({ kind: 'item', slot, look: { d }, color: look.color });
    const views = {};
    for (const kind of ['head', 'bust', 'robot']) views[kind] = (await take({ kind, look })).view;
    for (const [name, slot, d] of [['hat', 'hat', 'hat.cap'], ['face', 'face', 'face.visor'], ['back', 'back', 'back.katana'], ['back.windup', 'back', 'back.windup']]) views[name] = (await item(slot, d)).view;
    const spawn = await item('spawn', 'spawn.default');
    const mark = await item('mark', 'mark.coil');
    const car = await item('car', 'car.hatch');
    Object.assign(views, { spawn: spawn.view, mark: mark.view, car: car.view });
    const taunts = {};
    for (const e of EMOTES) {
      const shown = await item('emote', e.id);
      views.emote = shown.view;
      taunts[e.id] = shown.poses[0].t;
    }
    const podium = await take({ kind: 'podium', looks: [look, look, look] });
    views.podium = podium.view;
    const named = (kind) => EMOTES.find((e) => e.kind === kind).id;
    return {
      views, taunts, spawn: spawn.seconds,
      gun: mark.inner, car: car.yaw,
      podium: podium.poses.map(({ kind, t, robot }) => ({ at: robot.group.position.toArray(), yaw: robot.group.rotation.y, taunt: named(kind), t })),
      lamp: studio.key.position.toArray(), box: studio.key.shadow.camera.toJSON(), texels: studio.key.shadow.mapSize.x,
      boxes: podium.boxes, planes: podium.planes, numbers: podium.numbers,
    };
  };
`;

type Seen = {
  views: Record<string, object>;
  taunts: Record<string, number>;
  boxes: object[];
  planes: number[][];
  lamp: number[];
  box: { object: { right: number; top: number; near: number; far: number } };
  texels: number;
  numbers: { text: string; side: number; color: string; alpha: string }[];
};

export async function exportPortraits(root: string, web: string): Promise<string> {
  let seen!: Seen;
  await onWebsite(web, async (page, base) => {
    await openLab(page, base, 'kit');
    await page.evaluate(IN_PAGE);
    seen = await page.evaluate('__studio()');
  });
  const { numbers, lamp, box, texels, ...rest } = seen;
  if (numbers.map((n) => n.text).join('') !== '123') throw new Error('the blocks have other numbers');
  const pack = new Pack();
  const alpha = pack.add(Buffer.concat(numbers.map((n) => Buffer.from(n.alpha, 'base64'))));
  const size = pack.write(join(root, 'assets/looks/numbers.pack'), { side: numbers[0].side, alpha, lamp, throw: { half: [box.object.right, box.object.top], from: box.object.near, to: box.object.far, texels } });
  const said = {
    ...rest,
    ink: new THREE.Color(numbers[0].color).toArray(),
    // Metres to each side of a winner that a name may cover.
    name_half: told(join(web, 'src/screens/stage/studio.ts'), 'NAME_HALF'),
  };
  const short = (_: string, v: unknown) => (typeof v === 'number' ? Number(v.toFixed(5)) : v);
  writeFileSync(join(root, 'crates/app/src/portraits.json'), `${JSON.stringify(said, short, 1).replace(/\[[^[\]{}]*\]/g, (list) => list.replace(/\s+/g, ' '))}\n`);
  return `${Object.keys(seen.views).length} kinds, ${(size / 1e3).toFixed(0)} KB of numbers`;
}
