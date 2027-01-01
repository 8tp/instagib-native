#!/usr/bin/env node
// The pictures only the career's pages show: writes `assets/pictures/career/*` and where the parts
// of them are, `crates/career/src/pictures.json`.
//
//   node crates/career/tools/pictures.mjs <instagib-arena checkout>
//
// The players' cards, their borders and effects, the week's challenges and the empty podium are
// files of the web game. Its robots are drawn by its own studio, in the ten colours they have by
// their names and the two of the teams: as they stand beside a page, from the chest up for the
// results, and on each step of the podium. They stand there until the game draws them itself.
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
for (const sub of ['card', 'border', 'fx', 'weekly']) {
  mkdirSync(join(to, sub), { recursive: true });
  const from = join(web, 'src/assets', { card: 'cards', border: 'cards/border', fx: 'cards/fx', weekly: 'weekly' }[sub]);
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
  // Somebody on the podium without the podium: what is not as in the picture of the empty one. In
  // shares of the picture's width, from its left and its lower edge.
  let box = {};
  window.__winner = async (place, color) => {
    const looks = [null, null, null];
    looks[place] = { color, items: {} };
    const S = 820;
    const on = async (looks) => {
      const { pic, img } = await __ask({ kind: 'podium', looks });
      const x = paper(S, S);
      x.drawImage(img, 0, S - img.naturalHeight * (S / img.naturalWidth), S, img.naturalHeight * (S / img.naturalWidth));
      return { pic, x, d: x.getImageData(0, 0, S, S) };
    };
    const bare = (window.__bare ??= await on([null, null, null]));
    const { pic, x, d } = await on(looks);
    const mark = new Int32Array(S * S);
    for (let i = 0; i < d.data.length; i += 4) {
      const a = d.data, b = bare.d.data;
      const far = Math.abs(a[i] * a[i + 3] - b[i] * b[i + 3]) + Math.abs(a[i + 1] * a[i + 3] - b[i + 1] * b[i + 3]) + Math.abs(a[i + 2] * a[i + 3] - b[i + 2] * b[i + 3]) + Math.abs(a[i + 3] - b[i + 3]) * 255;
      if (far >= 9 * 255) mark[i / 4] = -1;
    }
    // The edges of the blocks differ a little too: only the largest piece is the robot.
    let [best, most, n] = [0, 0, 0];
    for (let start = 0; start < mark.length; start++) {
      if (mark[start] !== -1) continue;
      const todo = [start];
      let size = 0;
      mark[start] = ++n;
      while (todo.length) {
        const at = todo.pop();
        size++;
        for (const by of [-S - 1, -S, -S + 1, -1, 1, S - 1, S, S + 1]) if (mark[at + by] === -1) { mark[at + by] = n; todo.push(at + by); }
      }
      if (size > most) [best, most] = [n, size];
    }
    let [x0, y0, x1, y1] = [S, S, 0, 0];
    for (let i = 0; i < mark.length; i++) {
      if (mark[i] !== best) { d.data[i * 4 + 3] = 0; continue; }
      const [px, py] = [i % S, Math.floor(i / S)];
      [x0, y0, x1, y1] = [Math.min(x0, px), Math.min(y0, py), Math.max(x1, px), Math.max(y1, py)];
    }
    x.putImageData(d, 0, 0);
    // The same place for every colour.
    const at = (box[place] ??= [Math.max(0, x0 - 6), Math.max(0, y0 - 6), Math.min(S, x1 + 7), Math.min(S, y1 + 7)]);
    const [w, h] = [at[2] - at[0], at[3] - at[1]];
    const y = paper(w, h);
    y.drawImage(x.canvas, -at[0], -at[1]);
    const top = pic.tops[place];
    return { data: y.canvas.toDataURL('image/webp', 0.9).split(',')[1], at: [at[0] / S, (S - at[3]) / S, w / S, h / S], top: [top.x, top.y] };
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
  const where = { you: 0, them: 0, bust: [], winners: [] };
  for (const color of [...skins, '#cf4a3a', '#3f78b8']) {
    const hex = color.slice(1).toLowerCase();
    const team = !skins.includes(color);
    const bust = await page.evaluate(`__plain(${JSON.stringify({ kind: 'bust', look: { color, items: {} } })})`);
    save(`bust-${hex}`, bust.data);
    where.bust = [round(bust.w), round(bust.h)];
    if (team) continue;
    for (const [side, turn] of [['you', 1.1], ['them', -0.5]]) {
      const robot = await page.evaluate(`__plain(${JSON.stringify({ kind: 'robot', look: { color, items: {} }, turn, px: 900 })})`);
      save(`${side}-${hex}`, robot.data);
      where[side] = round(robot.h);
    }
    for (let place = 0; place < 3; place++) {
      const one = await page.evaluate(`__winner(${place}, '${color}')`);
      save(`winner-${place + 1}-${hex}`, one.data);
      where.winners[place] ??= { at: one.at.map(round), top: one.top.map(round) };
    }
  }
  writeFileSync(join(here, '../src/pictures.json'), `${JSON.stringify(where, null, 1)}\n`);
});
console.log(`${readdirSync(to, { recursive: true }).length} pictures`);
