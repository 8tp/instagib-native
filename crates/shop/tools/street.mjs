#!/usr/bin/env node
// The street behind the page of the cases: writes `assets/pictures/cases/street.webp`, and from where
// it was taken and how the cards look in its light, `crates/shop/pictures/street.json`.
//
//   node crates/shop/tools/street.mjs <instagib-arena checkout>
//
// Taken on the web game's own stage (`src/screens/case/stage.ts`), in its light: the empty street,
// wide enough for every way its camera looks.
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

  return all;
})(${JSON.stringify(EYE)})`;

await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  const all = await page.evaluate(IN_PAGE);
  const file = Buffer.from(all[0].data, 'base64');
  writeFileSync(join(root, 'assets/pictures/cases/street.webp'), file);
  const where = Object.fromEntries(all.map(({ name, eye }) => [name, eye]));
  writeFileSync(join(here, '../pictures/street.json'), `${JSON.stringify(where)}\n`);
  console.log(`${file.length} bytes`);
});
