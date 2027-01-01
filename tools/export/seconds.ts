// The seconds over the next hill, 1 to 10 side by side, as `numbers` in the web's hill/marker.ts
// paints them. Its module makes no canvas outside a page, so its lines are run in one.
import { readFileSync } from 'node:fs';
import { inChrome } from './chrome';
import { Pack } from './pack';

export async function exportSeconds(root: string, web: string): Promise<string> {
  const source = readFileSync(`${web}/src/game/hill/marker.ts`, 'utf8');
  const take = (re: RegExp) => {
    const m = re.exec(source);
    if (!m) throw new Error(`marker.ts no longer has ${re}`);
    return m[1];
  };
  const [w, h] = JSON.parse(take(/^const CELL = (\[\d+, \d+\]) as const;/m)) as [number, number];
  const next = take(/^const NEXT = ('#\w+');/m);
  const size = take(/`(\d+ \d+px) \$\{getComputedStyle/);
  const paint = take(/(for \(let n = 1; n <= 10; n\+\+\) \{[\s\S]*?\n    \})\n/).replaceAll(/\bNEXT\b/g, next);
  const face = readFileSync(`${root}/assets/fonts/ArenaBig.ttf`).toString('base64');
  const pixels = await inChrome((page) =>
    page.evaluate(`(async () => {
      const face = await new FontFace('Big', 'url(data:font/ttf;base64,${face})').load();
      document.fonts.add(face);
      const canvas = document.createElement('canvas');
      const [w, h] = [${w}, ${h}];
      canvas.width = w * 10; canvas.height = h;
      const g = canvas.getContext('2d');
      Object.assign(g, { font: '${size} Big', textAlign: 'center' });
      ${paint}
      let text = '';
      for (const v of g.getImageData(0, 0, canvas.width, h).data) text += String.fromCharCode(v);
      return btoa(text);
    })()`),
  );
  const pack = new Pack();
  const data = pack.add(new Uint8Array(Buffer.from(pixels, 'base64')));
  const bytes = pack.write(`${root}/assets/looks/seconds.pack`, { digits: { size: [w * 10, h], srgb: true, mips: true, repeat: false, data } });
  return `${w * 10}x${h}, ${(bytes / 1e3).toFixed(0)} kB`;
}
