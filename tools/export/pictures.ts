// The flat art of the screens: the logo, the maps' pictures, the badges, the robots' heads, and the
// symbols, which become Rust. The web game draws most of it in its own page, so this starts its
// dev server and asks that page.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { NATIVE_MAPS } from './names';
import { onWebsite, openLab } from './website';

// The panels' colour in a match (`--k-plum` of the black theme) and in the menu.
const MIDDLES = { hud: ['#0c0c0e', '#050506'], menu: ['#432d57', '#2c1a3e'] };
const BADGES = [
  'double', 'triple', 'quad', 'penta', 'overload', 'meltdown', 'blackout', 'extinction',
  'spree', 'rampage', 'dominating', 'unstoppable', 'godlike', 'first', 'head', 'air', 'comeback',
];

export async function exportPictures(root: string, web: string): Promise<string> {
  const to = join(root, 'assets/pictures');
  mkdirSync(to, { recursive: true });
  for (const name of ['logo', 'room']) copyFileSync(join(web, `public/ui/${name}.webp`), join(to, `${name}.webp`));
  for (const map of NATIVE_MAPS) {
    copyFileSync(join(web, `src/assets/maps/${map}.webp`), join(to, `${map}.webp`));
    copyFileSync(join(web, `src/assets/maps/${map}.card.webp`), join(to, `${map}.card.webp`));
  }

  await onWebsite(web, async (page, base) => {
    const save = (name: string, data: string) => writeFileSync(join(to, `${name}.webp`), Buffer.from(data, 'base64'));
    // This page has a renderer to draw heads with.
    await openLab(page, base, 'home');
    const skins: string[] = await page.evaluate(`import('/src/game/character/skin.ts').then((m) => [...m.SKIN_PALETTE])`);
    // And in a team match everybody wears their team's colour (TEAM_SLABS in live/hud-state.ts).
    for (const skin of [...skins, '#cf4a3a', '#3f78b8']) {
      const { data } = await page.evaluate(`__head('${skin}')`);
      save(`head-${skin.slice(1).toLowerCase()}`, data);
    }
    const art = `import('/src/juice/hud/badge-art.ts')`;
    for (const [where, mid] of Object.entries(MIDDLES)) {
      for (let n = 1; n <= 4; n++) {
        // A flat colour gets a shade inside its edge that a match's black does without.
        save(`place-${n}-${where}`, await page.evaluate(`${art}.then((m) => __webp(m.placeSvg(${n}, ${JSON.stringify(mid)}), 384))`));
      }
    }
    for (const id of BADGES) save(`badge-${id}`, await page.evaluate(`${art}.then((m) => __webp(m.badgeSvg('${id}'), 384))`));
    save('headshot', await page.evaluate(`${art}.then((m) => __webp(m.headSvg(), 88))`));

    await page.open(`${base}/?uilab=kit`);
    const symbols: [string, string][] = await page.evaluate(`new Promise((done) => {
      const look = () => {
        const all = new Map([...document.querySelectorAll('svg[data-sym]')].map((s) => [s.dataset.sym, s.innerHTML]));
        all.size > 60 ? done([...all]) : setTimeout(look, 100);
      };
      look();
    })`);
    writeFileSync(join(root, 'crates/shell/src/kit/symbols.rs'), rust(symbols));
    execFileSync('rustfmt', ['--edition', '2024', join(root, 'crates/shell/src/kit/symbols.rs')]);
  });
  return `${readdirSync(to).length} pictures`;
}

// One icon for each colour its second part has: on plum, on yellow, on paper.
function rust(symbols: [string, string][]): string {
  const upper = (s: string) => s.replace(/([A-Z])/g, '_$1').toUpperCase();
  const lines = symbols
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([name, inner]) => {
      if (inner.includes('"#')) throw new Error(`${name} ends the string`);
      const tidy = inner.replace(/ class="y"/g, ' fill="ACCENT"').replace(/fill-rule/g, 'fill-rule');
      const icon = (accent: string, on: string) => {
        const svg = `<svg viewBox="0 0 26 26" fill="currentColor">${tidy.replaceAll('ACCENT', accent)}</svg>`;
        return `Icon::new("${name}-${on}", r##"${svg}"##)`;
      };
      return `pub const ${upper(name)}: Symbol = Symbol([${icon('#ffc71f', 'plum')}, ${icon('#fbf0dc', 'yellow')}, ${icon('#e39a00', 'paper')}, ${icon('currentColor', 'plain')}]);`;
    });
  return `//! The symbols of the web game: solid shapes in the label's colour with one accent.
//! Written by tools/export (pictures) from \`src/kit/symbols.tsx\`.

use aim_ui::prelude::Icon;

/// One drawing for each accent: on plum, on yellow, on paper, and without one.
#[derive(Clone, Copy)]
pub struct Symbol(pub [Icon; 4]);

${lines.join('\n')}
`;
}
