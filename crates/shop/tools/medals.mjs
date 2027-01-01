#!/usr/bin/env node
// The badges and emblems of a player's card as pictures: writes `assets/pictures/medal/`, and for the
// emblems `crates/shop/pictures/emblems.bin` and where each is in it, `emblems.json`.
//
//   node crates/shop/tools/medals.mjs <instagib-arena checkout>
//
// The web game draws them from shapes (`src/ui/card/glyphs.ts`, `medal.tsx`, `medal.css`). A badge is
// there twice, earned and not, as WebP. An emblem is only how much of each texel it covers, a byte
// each, because every card has it in another colour.
// Needs a Chrome, as `tools/export` does: CHROME_BIN, else the installed one.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
if (!process.argv[2]) {
  console.error('usage: node crates/shop/tools/medals.mjs <instagib-arena checkout>');
  process.exit(2);
}
const web = resolve(process.argv[2]);
const esbuild = createRequire(join(web, 'package.json'))('esbuild');
const out = join(root, 'tools/export/out/website-medals.mjs');
mkdirSync(dirname(out), { recursive: true });
await esbuild.build({ bundle: true, platform: 'node', format: 'esm', target: 'node22', entryPoints: [join(root, 'tools/export/website.ts')], outfile: out });
const { onWebsite, openLab } = await import(out);

// Neither is exported: the four shapes, and the metals of the four tiers.
const code = readFileSync(join(web, 'src/ui/card/medal.tsx'), 'utf8');
const shapes = Object.fromEntries([...code.matchAll(/^ {2}(\d): '([^']+)'/gm)].map((m) => [m[1], m[2]]));
const css = readFileSync(join(web, 'src/ui/card/medal.css'), 'utf8');
const metals = Object.fromEntries([...css.matchAll(/\.medal-(\d) \{ --m: (\S+); --hi: (\S+); --g: (\S+); --cut: (\S+); \}/g)].map((m) => [m[1], m.slice(2)]));
if (Object.keys(shapes).length !== 4 || Object.keys(metals).length !== 4) throw new Error('medal.tsx or medal.css is written in another way now');

const WIDE = 126;
const SIDE = 72;
const IN_PAGE = `(async (shapes, metals) => {
  const { GLYPHS, featGlyph } = await import('/src/ui/card/glyphs.ts');
  const { ACHIEVEMENTS } = await import('/src/game/achievements.ts');
  const ink = '#24142e', cream = '#fbf0dc';
  const draw = (g, color, cut) => g.replaceAll('currentColor', color).replaceAll('var(--cut)', cut);
  const svg = (box, body) => '<svg xmlns="http://www.w3.org/2000/svg" width="420" viewBox="' + box + '">' + body + '</svg>';
  const all = [];
  for (const a of ACHIEVEMENTS) {
    const s = shapes[a.tier], [m, hi, g, cut] = metals[a.tier], glyph = GLYPHS[featGlyph(a.id)];
    const line = 'stroke="' + ink + '" stroke-width="2.2" stroke-linejoin="round"';
    const put = '<g transform="translate(9.2 9.2) scale(.9)"';
    const on = svg('-1 -1 42 45', '<path d="' + s + '" transform="translate(0 3)" fill="' + ink + '" ' + line + '/><path d="' + s + '" fill="' + m + '" ' + line + '/>'
      + '<path d="' + s + '" transform="translate(3 3) scale(.85)" fill="none" stroke="' + hi + '" stroke-width="1.8" stroke-linejoin="round"/>' + put + ' fill="' + g + '">' + draw(glyph, g, cut) + '</g>');
    const off = svg('-1 -1 42 45', '<path d="' + s + '" fill="' + cream + '" opacity=".13"/>' + put + ' fill="' + cream + '" opacity=".38">' + draw(glyph, cream, '#2b2438') + '</g>');
    all.push([a.id, await __webp(on, ${WIDE})], [a.id + '-off', await __webp(off, ${WIDE})]);
  }
  const { ITEM_DEFS } = await import('/src/game/items/catalog.ts');
  for (const d of ITEM_DEFS) {
    if (d.slot !== 'emblem' || d.id === 'emblem.none') continue;
    const glyph = GLYPHS[d.id.slice('emblem.'.length)];
    // What shows through is the dark of the pennant.
    const img = new Image();
    img.src = URL.createObjectURL(new Blob([svg('0 0 24 24', '<rect width="24" height="24"/><g fill="#fff">' + draw(glyph, '#fff', '#000') + '</g>')], { type: 'image/svg+xml' }));
    await img.decode();
    const c = document.createElement('canvas');
    c.width = c.height = ${SIDE};
    const x = c.getContext('2d');
    x.drawImage(img, 0, 0, ${SIDE}, ${SIDE});
    const px = x.getImageData(0, 0, ${SIDE}, ${SIDE}).data;
    let s = '';
    for (let i = 0; i < px.length; i += 4) s += String.fromCharCode(px[i]);
    all.push([d.id, btoa(s)]);
  }
  return all;
})(${JSON.stringify(shapes)}, ${JSON.stringify(metals)})`;

await onWebsite(web, async (page, base) => {
  await openLab(page, base, 'kit');
  const all = (await page.evaluate(IN_PAGE)).map(([id, data]) => [id, Buffer.from(data, 'base64')]);
  const medals = join(root, 'assets/pictures/medal');
  rmSync(medals, { recursive: true, force: true });
  mkdirSync(medals, { recursive: true });
  const where = {};
  const emblems = [];
  let at = 0;
  for (const [id, data] of all) {
    if (!id.startsWith('emblem.')) {
      writeFileSync(join(medals, `${id}.webp`), data);
      continue;
    }
    where[id] = [at, data.length];
    at += data.length;
    emblems.push(data);
  }
  const to = join(here, '../pictures');
  mkdirSync(to, { recursive: true });
  writeFileSync(join(to, 'emblems.bin'), Buffer.concat(emblems));
  writeFileSync(join(to, 'emblems.json'), `${JSON.stringify(where)}\n`);
  console.log(`${all.length} pictures`);
});
