#!/usr/bin/env node
// What stands on the page of the cases until the game draws it itself: writes
// `crates/shop/pictures/street/*.webp` and where each belongs, `street.json`.
//
//   node crates/shop/tools/street.mjs <instagib-arena checkout>
//
// Taken on the web game's own stage (`src/screens/case/stage.ts`), in its light: the empty street,
// wide enough for every way its camera looks; each case as it waits; and the robot in the ten
// colours it has by its name, as it stands there and as it takes the ring into its sight.
// Needs a Chrome, as `tools/export` does: CHROME_BIN, else the installed one.
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
if (!process.argv[2]) {
  console.error('usage: node crates/shop/tools/street.mjs <instagib-arena checkout>');
  process.exit(2);
}
const web = resolve(process.argv[2]);
const esbuild = createRequire(join(web, 'package.json'))('esbuild');
const out = join(root, 'tools/export/out/website-street.mjs');
mkdirSync(dirname(out), { recursive: true });
await esbuild.build({ bundle: true, platform: 'node', format: 'esm', target: 'node22', entryPoints: [join(root, 'tools/export/website.ts')], outfile: out });
const { onWebsite, openLab } = await import(out);

// Where the picture of the street is taken from, and how wide it is open.
const EYE = { pos: [1.25, 1.4, 22.8], up: 2.2, fov: 54, w: 2400, h: 1350 };
const IN_PAGE = `(async (EYE) => {
  const THREE = await import('/node_modules/.vite/deps/three.js');
  const { prepareScenery } = await import('/src/game/world/prebaked.ts');
  const { Street } = await import('/src/juice/stage/street.ts');
  const { CaseStage } = await import('/src/screens/case/stage.ts');
  const { Crate, CrateShapes } = await import('/src/screens/case/crate.ts');
  const { decalWork } = await import('/src/game/decals.ts');
  const { inTurns } = await import('/src/game/warm.ts');
  const { SKIN_PALETTE } = await import('/src/game/character/skin.ts');
  const { getFxContext } = await import('/src/game/fx-pool.ts');
  const yes = () => true;
  await prepareScenery('nuketown', yes);
  const canvas = document.createElement('canvas');
  canvas.style.cssText = 'position:fixed;left:0;top:0;width:' + EYE.w + 'px;height:' + EYE.h + 'px';
  document.body.append(canvas);
  const street = new Street(canvas, false);
  await inTurns(decalWork(), yes);
  getFxContext(street.scene);
  const s = new CaseStage(street, { name: 'x', color: SKIN_PALETTE[0], looks: {} });
  await s.begin();
  s.stop();
  const cam = s.cam;
  const size = (w, h) => { canvas.style.width = w + 'px'; canvas.style.height = h + 'px'; street.resize(); };
  const look = (pos, at, fov) => { cam.position.set(...pos); cam.fov = fov; cam.lookAt(...at); cam.updateProjectionMatrix(); cam.updateMatrixWorld(); };
  const draw = () => { s.mood.update(0.016); street.render(); return canvas; };
  const paper = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d', { willReadFrequently: true });
  const webp = (c, q) => c.toDataURL('image/webp', q).split(',')[1];
  const all = [];
  s.me.root.visible = false;
  size(EYE.w, EYE.h);
  look(EYE.pos, [EYE.pos[0], EYE.pos[1] + Math.tan(EYE.up * Math.PI / 180), EYE.pos[2] - 1], EYE.fov);
  for (let i = 0; i < 3; i++) draw();
  all.push({ name: 'street', data: webp(draw(), 0.8), eye: EYE });

  // The cards of the ring: how their boards, frames and backs look in that light.
  const { CRATE_COLOR } = await import('/src/screens/case/crate.ts');
  const { TIER_META } = await import('/src/game/items/types.ts');
  size(1440, 810);
  look([1.05, 1.42, 22.7], [1.05, 2.03, 17], 30);
  const seen = (v) => { const p = v.clone().project(cam); return [Math.round((p.x * 0.5 + 0.5) * canvas.width), Math.round((0.5 - p.y * 0.5) * canvas.height)]; };
  const ring = (tier) => {
    const card = { key: 'hat.cap', tier, tex: null };
    s.reel.hand([card, card], []);
    s.reel.begin(0);
    s.reel.turn(9, 0.016, 0, 0, new THREE.Vector3(), 0);
    for (let i = 0; i < 2; i++) draw();
    const x = paper(canvas.width, canvas.height);
    x.drawImage(draw(), 0, 0);
    const { radius, size: wide } = s.reel;
    return (turn, along, up) => {
      const far = turn ? radius : radius * 1.066 + 0.03 * wide;
      const [px, py] = seen(new THREE.Vector3(Math.sin(turn) * far + Math.cos(turn) * along * wide, up * wide, Math.cos(turn) * far - Math.sin(turn) * along * wide).add(s.reel.at));
      const d = x.getImageData(px - 2, py - 2, 5, 5).data, sum = [0, 0, 0];
      for (let i = 0; i < d.length; i++) if (i % 4 < 3) sum[i % 4] += d[i] / 25;
      return '#' + sum.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
    };
  };
  const boards = {}, feet = {};
  s.mood.dim(0.6, true); // as it is while the ring turns
  for (const [id, { body }] of Object.entries(CRATE_COLOR)) {
    s.reel.paint(body);
    const at = ring('common');
    boards[id] = { board: at(0, 0, 0.05), rim: at(0, 0, 0.535), back: at(Math.PI * 0.75, 0.1, -0.42) };
  }
  for (const tier of Object.keys(TIER_META)) feet[tier] = ring(tier)(0, 0, -0.47);
  s.reel.hide();
  s.mood.dim(0, true);
  all.push({ name: 'boards', eye: boards }, { name: 'feet', eye: feet });

  // Something alone: what changes between a dark and a light ground is not it.
  const W = 1440, H = 810, K = 1.5;
  size(W * K, H * K);
  const hidden = [];
  const alone = (things) => {
    if (things) for (const o of street.scene.children) { if (!o.isLight && !things.includes(o)) { hidden.push([o, o.visible]); o.visible = false; } }
    else for (const [o, v] of hidden.splice(0)) o.visible = v;
  };
  const sky = street.scene.background, fog = street.scene.fog;
  const read = (ground) => {
    street.scene.background = new THREE.Color(ground);
    street.scene.fog = null;
    for (let i = 0; i < 2; i++) draw();
    const x = paper(canvas.width, canvas.height);
    x.drawImage(draw(), 0, 0);
    return x.getImageData(0, 0, canvas.width, canvas.height);
  };
  const cut = (name, things, foot, q) => {
    alone(things);
    const dark = read('#000000'), light = read('#ffffff');
    alone(null);
    street.scene.background = sky; street.scene.fog = fog;
    const d = dark.data, l = light.data, w = dark.width, h = dark.height;
    const b0 = [d[0], d[1], d[2]], w0 = [l[0], l[1], l[2]];
    if (w0[0] - b0[0] < 100) throw new Error('something is still behind ' + name);
    let [x0, y0, x1, y1] = [w, h, 0, 0];
    for (let i = 0; i < d.length; i += 4) {
      let a = 0;
      for (let c = 0; c < 3; c++) a += 1 - (l[i + c] - d[i + c]) / (w0[c] - b0[c]);
      a = Math.max(0, Math.min(1, a / 3));
      if (a < 0.04) a = 0;
      if (a > 0.96) a = 1;
      if (a) for (let c = 0; c < 3; c++) d[i + c] = Math.max(0, Math.min(255, (d[i + c] - b0[c] * (1 - a)) / a));
      d[i + 3] = Math.round(a * 255);
      if (a < 0.1) continue;
      const px = (i / 4) % w, py = Math.floor(i / 4 / w);
      [x0, y0, x1, y1] = [Math.min(x0, px), Math.min(y0, py), Math.max(x1, px), Math.max(y1, py)];
    }
    [x0, y0, x1, y1] = [Math.max(0, x0 - 3), Math.max(0, y0 - 3), Math.min(w, x1 + 4), Math.min(h, y1 + 4)];
    const x = paper(w, h);
    x.putImageData(dark, 0, 0);
    const y = paper(x1 - x0, y1 - y0);
    y.drawImage(x.canvas, -x0, -y0);
    // In metres around its foot, as if it were flat there.
    const at = new THREE.Vector3(...foot), up = at.clone().setY(at.y + 1);
    const on = (v) => { const p = v.clone().project(cam); return [(p.x * 0.5 + 0.5) * w, (0.5 - p.y * 0.5) * h]; };
    const [fx, fy] = on(at), metre = fy - on(up)[1];
    all.push({ name, data: webp(y.canvas, q), at: [(x0 - fx) / metre, (y0 - fy) / metre, (x1 - x0) / metre, (y1 - y0) / metre] });
  };
  const WAIT = [[1.4, 1.35, 22.4], [1.55, 1.12, 17], 34], TURNS = [[1.05, 1.28, 23.5], [1.05, 1.66, 17], 35];
  const AT = [2.85, 0, 17.6], ROBOT = [1.05, 0, 16.9];
  look(...WAIT);
  const shapes = new CrateShapes();
  // The case stands in the shadow of a house, which is not in its picture.
  const sun = [];
  street.scene.traverse((o) => { if (o.isDirectionalLight && o.visible) sun.push(o); });
  for (const o of sun) o.visible = false;
  for (const id of ['hat', 'weapon', 'accessory', 'taunt', 'vault']) {
    const c = new Crate(street.scene, id, new THREE.Vector3(...AT), shapes, { shadows: false, scale: 1.12, yaw: -0.32 });
    c.update(0.016);
    cut('case-' + id, [c.root], AT, 0.9);
    c.dispose();
  }
  for (const o of sun) o.visible = true;
  // The robot, twice. It takes a moment until it stands.
  const { Actor } = await import('/src/juice/stage/actor.ts');
  const mark = new THREE.Vector3(1.05, 2.1, 19.4);
  for (const color of SKIN_PALETTE) {
    const me = new Actor(street.scene, s.fx, { name: 'x', color, looks: {}, gun: true, pos: ROBOT, yaw: Math.PI, shadows: false });
    await Promise.race([me.ready, new Promise((r) => setTimeout(r, 800))]);
    const hex = color.slice(1).toLowerCase();
    me.face(Math.PI - 0.55); me.watch(new THREE.Vector3(2.85, 0.55, 17.6)); me.setPitch(-0.22);
    for (let i = 0; i < 150; i++) me.update(1 / 60);
    look(...WAIT);
    cut('waits-' + hex, [me.root], ROBOT, 0.86);
    me.face(Math.PI); me.setPitch(0.5); me.watch(mark);
    for (let i = 0; i < 150; i++) me.update(1 / 60);
    look(...TURNS);
    cut('aims-' + hex, [me.root], ROBOT, 0.86);
    me.dispose();
  }
  return all;
})(${JSON.stringify(EYE)})`;

await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  const all = await page.evaluate(IN_PAGE);
  const to = join(here, '../pictures/street');
  mkdirSync(to, { recursive: true });
  const where = {};
  let bytes = 0;
  for (const { name, data, at, eye } of all) {
    where[name] = eye ?? at.map((v) => Math.round(v * 1e4) / 1e4);
    if (!data) continue;
    const file = Buffer.from(data, 'base64');
    bytes += file.length;
    writeFileSync(join(to, `${name}.webp`), file);
  }
  writeFileSync(join(to, '../street.json'), `${JSON.stringify(where)}\n`);
  console.log(`${all.length} pictures, ${bytes} bytes`);
});
