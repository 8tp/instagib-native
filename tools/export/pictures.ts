// The flat art of the screens: the logo, the maps' pictures, the badges, the robots' heads, and the
// symbols, which become Rust. The web game draws most of it in its own page, so this starts its
// dev server and asks that page.
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { inChrome } from './chrome';
import { NATIVE_MAPS } from './names';

// The panels' colour in a match (`--k-plum` of the black theme) and in the menu.
const MIDDLES = { hud: ['#0c0c0e', '#050506'], menu: ['#432d57', '#2c1a3e'] };
const BADGES = [
  'double', 'triple', 'quad', 'penta', 'overload', 'meltdown', 'blackout', 'extinction',
  'spree', 'rampage', 'dominating', 'unstoppable', 'godlike', 'first', 'head', 'air', 'comeback',
];

const freePort = () =>
  new Promise<number>((yes) => {
    const s = createServer().listen(0, '127.0.0.1', () => {
      const { port } = s.address() as { port: number };
      s.close(() => yes(port));
    });
  });

// Runs in the page: an SVG, or a picture the page made, as WebP of this width.
const IN_PAGE = `
  window.__webp = async (src, width) => {
    const img = new Image();
    img.src = src.startsWith('<svg') ? URL.createObjectURL(new Blob([src], { type: 'image/svg+xml' })) : src;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = width || img.naturalWidth;
    c.height = Math.round((c.width * img.naturalHeight) / img.naturalWidth);
    c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
    return c.toDataURL('image/webp', 0.92).split(',')[1];
  };
  window.__head = async (color) => {
    const { askPicture } = await import('/src/screens/pictures.ts');
    const pic = await new Promise((got) => askPicture({ kind: 'head', look: { color, items: {} } }, got));
    return { data: await window.__webp(pic.src), w: pic.w, h: pic.h };
  };
`;

export async function exportPictures(root: string, web: string): Promise<string> {
  const to = join(root, 'assets/pictures');
  mkdirSync(to, { recursive: true });
  for (const name of ['logo', 'room']) copyFileSync(join(web, `public/ui/${name}.webp`), join(to, `${name}.webp`));
  for (const map of NATIVE_MAPS) {
    copyFileSync(join(web, `src/assets/maps/${map}.webp`), join(to, `${map}.webp`));
    copyFileSync(join(web, `src/assets/maps/${map}.card.webp`), join(to, `${map}.card.webp`));
  }

  const port = await freePort();
  const server = spawn(process.execPath, [join(web, 'node_modules/vite/bin/vite.js'), '--port', `${port}`, '--strictPort', '--host', '127.0.0.1'], { cwd: web, stdio: 'ignore' });
  try {
    const base = `http://127.0.0.1:${port}`;
    for (let i = 0; i < 100; i++) {
      if (await fetch(base).then((r) => r.ok, () => false)) break;
      await new Promise((r) => setTimeout(r, 100));
    }
    await inChrome(async (page) => {
      const save = (name: string, data: string) => writeFileSync(join(to, `${name}.webp`), Buffer.from(data, 'base64'));
      // This page has a renderer to draw heads with.
      await page.open(`${base}/?uilab=home`);
      await page.evaluate(IN_PAGE);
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
      writeFileSync(join(root, 'crates/app/src/kit/symbols.rs'), rust(symbols));
      execFileSync('rustfmt', ['--edition', '2024', join(root, 'crates/app/src/kit/symbols.rs')]);
    });
  } finally {
    server.kill();
  }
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
