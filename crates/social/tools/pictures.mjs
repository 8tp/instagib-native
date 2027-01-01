#!/usr/bin/env node
// The pictures only these pages show: writes `assets/pictures/{people,ui,news,maps}/*`.
//
//   node crates/social/tools/pictures.mjs <instagib-arena checkout> [folder of the pictures]
//
// What is on the letters, in the news and on Home's doors are files of the web game, named by
// `assets/content.json`. The robots one can have for nothing are drawn by its own studio, in the ten
// colours: they stand on the first visit until the game draws them itself.
// Needs a Chrome, as `tools/export` does: CHROME_BIN, else the installed one.
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
if (!process.argv[2]) {
  console.error('usage: node crates/social/tools/pictures.mjs <instagib-arena checkout> [folder]');
  process.exit(2);
}
const web = resolve(process.argv[2]);
const to = process.argv[3] ? resolve(process.argv[3]) : join(root, 'assets/pictures');
const { people, news } = JSON.parse(readFileSync(join(root, 'assets/content.json'), 'utf8'));

const files = new Set(['crate', 'podium-empty', 'chef', 'street'].map((n) => `ui/${n}.webp`));
for (const { pic } of Object.values(people.pics)) files.add(`${pic}.webp`);
for (const { tiles = [] } of news) for (const { pic } of tiles) files.add(pic.src.replace(/^\//, ''));
let copied = 0;
for (const file of files) {
  const from = join(web, 'public', file);
  if (!existsSync(from)) {
    if (!existsSync(join(to, file))) console.error(`not in the web game's public folder: ${file}`);
    continue;
  }
  mkdirSync(dirname(join(to, file)), { recursive: true });
  copyFileSync(from, join(to, file));
  copied++;
}

const esbuild = createRequire(join(web, 'package.json'))('esbuild');
const work = mkdtempSync(join(tmpdir(), 'ig-people-'));
const out = join(work, 'website.mjs');
await esbuild.build({ bundle: true, platform: 'node', format: 'esm', target: 'node22', entryPoints: [join(root, 'tools/export/website.ts')], outfile: out });
const { onWebsite, openLab } = await import(pathToFileURL(out));
mkdirSync(join(to, 'people'), { recursive: true });
let drawn = 0;
await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  await page.evaluate(`import('/src/admin/item-pictures.ts').then((m) => { m.lend(); })`);
  await page.evaluate(`window.__robot = async (look) => {
    const { askPicture } = await import('/src/screens/pictures.ts');
    const late = new Promise((_, no) => setTimeout(() => no(new Error('no picture')), 20000));
    const pic = await Promise.race([new Promise((got) => askPicture({ kind: 'robot', look, px: 900 }, got)), late]);
    return window.__webp(pic.src);
  }`);
  for (const { id } of people.bodies) {
    for (const { hex } of people.colors) {
      const data = await page.evaluate(`__robot(${JSON.stringify({ color: hex, body: id, items: {} })})`);
      writeFileSync(join(to, `people/${id}-${hex.slice(1)}.webp`), Buffer.from(data, 'base64'));
      drawn++;
    }
  }
});
rmSync(work, { recursive: true });
console.log(`${copied} copied, ${drawn} drawn`);
