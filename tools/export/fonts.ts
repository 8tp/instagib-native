// The fonts a name can be written in, and how large each is drawn beside the usual one
// (`heightAdj` in src/ui/name-font.ts, whose numbers are not for everybody).
import { NAME_FONTS } from '@web/game/card-parts';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { plainFont, reach, tablesOf } from './woff';

export function exportFonts(root: string, web: string): string {
  const source = readFileSync(`${web}/src/ui/name-font.ts`, 'utf8');
  const number = (re: RegExp) => { const m = re.exec(source); if (!m) throw new Error(`name-font.ts no longer has ${re}`); return Number(m[1]); };
  const [cap, most] = [number(/^const CAP = ([\d.]+);/m), number(/REACH \/ Math\.max\(0\.3, reach\), ([\d.]+)\)/)];
  const whole = number(/^const REACH = ([\d.]+);/m);
  const taller = Object.fromEntries([.../^const TALLER[^{]*\{([^}]*)\}/m.exec(source)![1].matchAll(/(\w+): ([\d.]+)/g)].map((m) => [m[1], Number(m[2])]));
  mkdirSync(`${root}/assets/fonts/names`, { recursive: true });
  let size = 0;
  const fonts = NAME_FONTS.filter((f) => f.face).map((f) => {
    const font = tablesOf(readFileSync(`${web}/src/assets/name-fonts/${f.face}.woff2`));
    const file = plainFont(font);
    size += file.length;
    writeFileSync(`${root}/assets/fonts/names/${f.face}.ttf`, file);
    const caps = reach(font.tables, 'HEXN')[1];
    const [low, high] = reach(font.tables, 'Hgjpqybdlf');
    const tall = Math.min((cap * (taller[f.face] ?? 1)) / Math.max(0.3, caps), whole / Math.max(0.3, high - low), most);
    return { id: f.id, face: f.face, tall: Math.round(tall * 1e4) / 1e4 };
  });
  writeFileSync(`${root}/assets/fonts/names/LICENSES.md`, readFileSync(`${web}/src/assets/name-fonts/LICENSES.md`));
  writeFileSync(`${root}/assets/looks/names.json`, `${JSON.stringify(fonts)}\n`);
  return `${fonts.length} fonts, ${(size / 1e3).toFixed(0)} kB`;
}
