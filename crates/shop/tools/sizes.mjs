#!/usr/bin/env node
// How large each thing stands on its tile in the web game's shop: writes `crates/shop/src/sizes.json`.
//
//   node crates/shop/tools/sizes.mjs <instagib-arena checkout>
//
// The pictures in `assets/pictures/items` are squares, and a cap is as large in one as a top hat.
// The studio of the web game knows better: what part of its frame each thing fills. Per item: that
// part of the frame's width and height, and the width of the picture for a height of 1.
// Needs a Chrome, as `tools/export` does: CHROME_BIN, else the installed one.
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
if (!process.argv[2]) {
  console.error('usage: node crates/shop/tools/sizes.mjs <instagib-arena checkout>');
  process.exit(2);
}
const web = resolve(process.argv[2]);
const esbuild = createRequire(join(web, 'package.json'))('esbuild');
const out = join(root, 'tools/export/out/website.mjs');
mkdirSync(dirname(out), { recursive: true });
await esbuild.build({ bundle: true, platform: 'node', format: 'esm', target: 'node22', entryPoints: [join(root, 'tools/export/website.ts')], outfile: out });
const { onWebsite, openLab } = await import(out);

const IN_PAGE = `(async () => {
  const { askPicture } = await import('/src/screens/pictures.ts');
  (await import('/src/admin/item-pictures.ts')).lend();
  const { ITEM_DEFS } = await import('/src/game/items/catalog.ts');
  const { stillOf } = await import('/src/game/intros/still.ts');
  const color = '#c3ccda';
  const flat = new Set(['nameFont', 'nameColor', 'title', 'card', 'cardBorder', 'cardFx', 'emblem', 'trail', 'mark']);
  const all = {};
  for (const d of ITEM_DEFS) {
    if (flat.has(d.slot) || stillOf(d.id)) continue;
    // As specOf in src/screens/locker-art.tsx.
    const spec = d.slot === 'body' ? { kind: 'robot', look: { color, body: d.id, items: {} } }
      : d.slot === 'dye' ? { kind: 'bust', look: { color, items: { dye: { d: d.id } } } }
      : { kind: 'item', slot: d.slot, look: { d: d.id }, color };
    const pic = await Promise.race([new Promise((got) => askPicture(spec, got)), new Promise((no) => setTimeout(no, 6000))]);
    if (!pic) continue;
    const img = new Image();
    img.src = pic.src;
    await img.decode();
    all[d.id] = [pic.w, pic.h, img.naturalWidth / img.naturalHeight].map((v) => Math.round(v * 1e4) / 1e4);
  }
  return all;
})()`;

await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  const all = await page.evaluate(IN_PAGE);
  const lines = Object.entries(all).map(([id, size]) => `${JSON.stringify(id)}:${JSON.stringify(size)}`);
  writeFileSync(join(here, '../src/sizes.json'), `{\n${lines.join(',\n')}\n}\n`);
  console.log(`${lines.length} things`);
});
