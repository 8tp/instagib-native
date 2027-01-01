#!/usr/bin/env node
// The pictures only the career's pages show: writes `assets/pictures/career/*` and where the parts
// of them are, `crates/career/src/pictures.json`.
//
//   node crates/career/tools/pictures.mjs <instagib-arena checkout>
//
// The players' cards, their borders and effects, the week's challenges and the empty podium are
// files of the web game. Its robots are drawn by its own studio, in the ten colours they have by
// their names: as they stand beside a page, and from the chest up for the
// results. They are there until the game has drawn somebody as they really are.
// Needs a Chrome, as `tools/export` does: CHROME_BIN, else the installed one.
import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
if (!process.argv[2]) {
  console.error('usage: node crates/career/tools/pictures.mjs <instagib-arena checkout>');
  process.exit(2);
}
const web = resolve(process.argv[2]);
const to = join(root, 'assets/pictures/career');
for (const sub of ['card', 'border', 'fx', 'window', 'weekly']) {
  mkdirSync(join(to, sub), { recursive: true });
  const from = join(web, 'src/assets', { card: 'cards', border: 'cards/border', fx: 'cards/fx', window: 'cards/window', weekly: 'weekly' }[sub]);
  for (const file of readdirSync(from).filter((f) => f.endsWith('.webp'))) copyFileSync(join(from, file), join(to, sub, file));
}
for (const [name, file] of [['crate', 'crate'], ['podium', 'podium-empty'], ['street', 'street']]) copyFileSync(join(web, `public/ui/${file}.webp`), join(to, `${name}.webp`));

const esbuild = createRequire(join(web, 'package.json'))('esbuild');
const out = join(root, 'tools/export/out/website-career.mjs');
mkdirSync(dirname(out), { recursive: true });
await esbuild.build({ bundle: true, platform: 'node', format: 'esm', target: 'node22', entryPoints: [join(root, 'tools/export/website.ts')], outfile: out });
const { onWebsite, openLab } = await import(out);

const IN_PAGE = `
  // A drawing of the web game as a picture, this large.
  window.__drawn = async (file, size) => {
    const img = new Image(size, size);
    img.src = file;
    await img.decode();
    const x = Object.assign(document.createElement('canvas'), { width: size, height: size }).getContext('2d');
    x.drawImage(img, 0, 0, size, size);
    return x.canvas.toDataURL('image/webp', 0.9).split(',')[1];
  };
  window.__ask = async (spec) => {
    const { askPicture } = await import('/src/screens/pictures.ts');
    const pic = await Promise.race([new Promise((got) => askPicture(spec, got)), new Promise((_, no) => setTimeout(() => no(new Error('no picture')), 20000))]);
    const img = new Image();
    img.src = pic.src;
    await img.decode();
    return { pic, img };
  };
  const paper = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d', { willReadFrequently: true });
  window.__plain = async (spec) => {
    const { pic, img } = await __ask(spec);
    const x = paper(img.naturalWidth, img.naturalHeight);
    x.drawImage(img, 0, 0);
    return { data: x.canvas.toDataURL('image/webp', 0.9).split(',')[1], w: pic.w, h: pic.h };
  };
`;

await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  await page.evaluate(IN_PAGE);
  await page.evaluate(`import('/src/admin/item-pictures.ts').then((m) => { m.lend(); })`);
  const skins = await page.evaluate(`import('/src/game/character/skin.ts').then((m) => [...m.SKIN_PALETTE])`);
  const save = (name, data) => writeFileSync(join(to, `${name}.webp`), Buffer.from(data, 'base64'));
  save('win', await page.evaluate(`__drawn('/ui/badges/win.svg', 264)`));
  const round = (v) => Math.round(v * 1e4) / 1e4;
  const where = { you: 0, them: 0, bust: [] };
  for (const color of skins) {
    const hex = color.slice(1).toLowerCase();
    const bust = await page.evaluate(`__plain(${JSON.stringify({ kind: 'bust', look: { color, items: {} } })})`);
    save(`bust-${hex}`, bust.data);
    where.bust = [round(bust.w), round(bust.h)];
    for (const [side, turn] of [['you', 1.1], ['them', -0.5]]) {
      const robot = await page.evaluate(`__plain(${JSON.stringify({ kind: 'robot', look: { color, items: {} }, turn, px: 900 })})`);
      save(`${side}-${hex}`, robot.data);
      where[side] = round(robot.h);
    }
  }
  writeFileSync(join(here, '../src/pictures.json'), `${JSON.stringify(where, null, 1)}\n`);
});
console.log(`${readdirSync(to, { recursive: true }).length} pictures`);
