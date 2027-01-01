// A picture of everything one can own, as the web game's shop shows it: `pictures/items/<id>.webp`,
// square, with the thing as large in it as it is there; cards, intros and Parting Shots keep their
// own shape. What is only a word (a title, a name's colour or its letters) has none. And the closed cases: `pictures/cases/<id>.webp`.
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { CASES } from '@web/game/items/types';
import { ITEM_DEFS } from '@web/game/items/catalog';
import { onWebsite, openLab } from './website';

const SIDE = 288;
/** What a dye, a hat or an emote is shown on. */
const ROBOT = '#c3ccda';
const WORDS = new Set(['nameFont', 'nameColor', 'title', 'announcer']);
const SHEETS = new Set(['card', 'cardBorder', 'cardFx', 'emblem', 'pin']);

const IN_PAGE = `
  window.__item = async (spec) => {
    const { askPicture } = await import('/src/screens/pictures.ts');
    const pic = await Promise.race([
      new Promise((got) => askPicture(spec, got)),
      new Promise((_, no) => setTimeout(() => no(new Error('no picture of ' + JSON.stringify(spec))), 6000)),
    ]);
    const img = new Image();
    img.src = pic.src;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = c.height = ${SIDE};
    const high = Math.max(0.7, pic.h) * ${SIDE};
    const k = Math.min(high / img.naturalHeight, ${SIDE} / img.naturalWidth);
    const [w, h] = [img.naturalWidth * k, img.naturalHeight * k];
    c.getContext('2d').drawImage(img, (c.width - w) / 2, (c.height - h) / 2, w, h);
    return c.toDataURL('image/webp', 0.9).split(',')[1];
  };
  window.__sheet = async (part, id) => {
    const React = (await import('/node_modules/.vite/deps/react.js')).default;
    const { createRoot } = (await import('/node_modules/.vite/deps/react-dom_client.js')).default;
    const { Sheet } = await import('/src/screens/live/ItemArt.tsx');
    window.__root?.unmount();
    document.querySelector('#art')?.remove();
    const box = document.createElement('div');
    box.id = 'art';
    const badge = part === 'emblem' || part === 'pin';
    box.className = 'x-sheet' + (badge ? ' is-badge' : '');
    box.style.cssText = 'position:fixed;left:8px;top:8px;z-index:99999;width:' + (badge ? 150 : 300) + 'px;--u:' + (badge ? 1.8 : 2) + 'px;color:#fbf0dc';
    document.body.append(box);
    for (const e of document.body.children) if (e !== box) e.style.visibility = 'hidden';
    document.documentElement.style.background = document.body.style.background = 'transparent';
    window.__root = createRoot(box);
    window.__root.render(React.createElement(Sheet, { part, id }));
    // Until its pictures are there and what comes in has come in.
    await new Promise((r) => setTimeout(r, 120));
    await Promise.all([...box.querySelectorAll('img')].map((i) => i.decode().catch(() => {})));
    await new Promise((r) => setTimeout(r, 120));
    const at = (box.firstElementChild ?? box).getBoundingClientRect();
    return [at.x, at.y, at.width, at.height];
  };
`;

/** `only`: these slots, and "case" for the cases, with commas between. */
export async function exportItems(only: string, root: string, web: string): Promise<string> {
  const wanted = (slot: string) => !only || only.split(',').includes(slot);
  const to = join(root, 'assets/pictures');
  for (const sub of ['items', 'cases']) mkdirSync(join(to, sub), { recursive: true });
  const save = (name: string, data: string) => writeFileSync(join(to, `${name}.webp`), Buffer.from(data, 'base64'));
  const missing: string[] = [];
  await onWebsite(web, async (page, base) => {
    await openLab(page, base, 'kit');
    await page.evaluate(IN_PAGE);
    // A renderer for nothing but this, as the staff's page has one.
    await page.evaluate(`import('/src/admin/item-pictures.ts').then((m) => { m.lend(); })`);
    for (const def of ITEM_DEFS) {
      if (!wanted(def.slot) || WORDS.has(def.slot) || SHEETS.has(def.slot) || def.id.endsWith('.none')) continue;
      // Made long ago: an intro and a Parting Shot are pictures already, as wide as a film.
      const still = await page.evaluate(`import('/src/game/intros/still.ts').then((m) => m.stillOf('${def.id}'))`);
      if (still) {
        save(`items/${def.id}`, await page.evaluate(`__webp(${JSON.stringify(still)}, 480)`));
        continue;
      }
      // As `specOf` in src/screens/locker-art.tsx.
      const spec =
        def.slot === 'body' ? { kind: 'robot', look: { color: ROBOT, body: def.id, items: {} } }
        : def.slot === 'dye' ? { kind: 'bust', look: { color: ROBOT, items: { dye: { d: def.id } } } }
        : { kind: 'item', slot: def.slot, look: { d: def.id }, color: ROBOT };
      await page.evaluate(`__item(${JSON.stringify(spec)})`).then((data) => save(`items/${def.id}`, data), () => missing.push(def.id));
    }
    for (const c of wanted('case') ? CASES : []) {
      await page.evaluate(`__item(${JSON.stringify({ kind: 'case', id: c.id })})`).then((data) => save(`cases/${c.id}`, data), () => missing.push(c.id));
    }
    for (const def of ITEM_DEFS) {
      if (!wanted(def.slot) || !SHEETS.has(def.slot)) continue;
      const [x, y, w, h] = await page.evaluate(`__sheet(${JSON.stringify(def.slot)}, ${JSON.stringify(def.id)})`);
      if (!w || !h) {
        missing.push(def.id);
        continue;
      }
      const png = await page.shoot(x, y, w, h);
      save(`items/${def.id}`, await page.evaluate(`__webp('data:image/png;base64,${png}', 0)`));
    }
  });
  if (missing.length) console.log(`no picture of ${missing.join(', ')}`);
  return `${readdirSync(join(to, 'items')).length} things, ${readdirSync(join(to, 'cases')).length} cases`;
}
