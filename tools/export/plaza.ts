// The Drive-in as it stands there: what is no box of its map, the cars of the market, what moves
// in the games hall, and the film on the big screen. Who is there and what they do is the game's.
import { exportCars } from './plaza-cars';
import { drawn, filmed } from './plaza-drawn';
import { exportFolk } from './plaza-folk';
import { exportScenery } from './plaza-scenery';
import { exportSmall } from './plaza-small';
import { exportThings } from './plaza-things';
import { Pack } from './pack';
import { onWebsite } from './website';

export async function exportPlaza(root: string, web: string): Promise<string> {
  const said: string[] = [exportCars(root), exportSmall(root), exportFolk(root)];
  const only = process.env.PLAZA_ONLY?.split(',');
  const wants = (what: string) => !only || only.includes(what);
  if (!['scenery', 'things', 'film'].some(wants)) return said.join(', ');
  await onWebsite(web, async (page, base) => {
    await page.open(`${base}/?uilab=kit`);
    if (wants('scenery')) said.push(await exportScenery(root, await drawn(page)));
    if (wants('things')) said.push(await exportThings(root, page));
    if (!wants('film')) return;
    const { frames, still, rate, size } = await filmed(page);
    const pack = new Pack();
    const head = { rate, size, still: pack.add(still), frames: frames.map((f) => pack.add(f)) };
    said.push(`film of ${frames.length} pictures, ${(pack.write(`${root}/assets/plaza/film.pack`, head) / 1e6).toFixed(1)} MB`);
  });
  return said.join(', ');
}
