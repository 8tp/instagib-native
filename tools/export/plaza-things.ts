// What one sees of a thing in an open trunk from afar: the web game's own small still of it, a hat on a
// head, a taunt in the middle of it. `pictures/plaza/things/<id>.webp`; what is only a word has none.
import { mkdirSync, writeFileSync } from 'node:fs';
import { ITEM_DEFS } from '@web/game/items/catalog';
import type { Page } from './chrome';

/** As many pixels as its place on a sign has (`hub/boards.ts`). */
const SIDE = 170;

const IN_PAGE = `
  window.__thumb = async (id) => {
    const { getThumbnail } = await import('/src/game/thumbs.ts');
    const src = await getThumbnail(id);
    if (!src) return null;
    const img = new Image();
    img.src = src;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = c.height = ${SIDE};
    const g = c.getContext('2d');
    g.imageSmoothingQuality = 'high';
    g.drawImage(img, 0, 0, c.width, c.height);
    return c.toDataURL('image/webp', 0.88).split(',')[1];
  };
`;

export async function exportThings(root: string, page: Page): Promise<string> {
  const to = `${root}/assets/pictures/plaza/things`;
  mkdirSync(to, { recursive: true });
  await page.evaluate(IN_PAGE);
  let size = 0, count = 0;
  for (const { id } of ITEM_DEFS) {
    if (id.endsWith('.none')) continue;
    const data: string | null = await page.evaluate(`__thumb(${JSON.stringify(id)})`);
    if (!data) continue;
    const bytes = Buffer.from(data, 'base64');
    writeFileSync(`${to}/${id}.webp`, bytes);
    size += bytes.length;
    count++;
  }
  return `${count} things in a trunk, ${(size / 1e6).toFixed(1)} MB`;
}
