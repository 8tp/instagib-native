#!/usr/bin/env node
// Exports the game's content from the web repo, which stays the one source of it.
//
//   node tools/export/run.mjs <instagib-arena checkout> [task ...]
//
// Tasks: maps (or map:<id>), items (or items:<slot>), content, env, character, gun, sounds, pictures, casino, vectors, films. All of them without one.
// The sounds, the pictures, the casino and the items need a Chrome: CHROME_BIN, else the installed one.
// The web code is bundled with the esbuild it already has, so nothing is installed here. A few
// lines of it are changed while bundling (see PATCHES): each must match, or the export stops.
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { cpus } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../..');
const [webArg, ...wanted] = process.argv.slice(2);
if (!webArg) {
  console.error('usage: node tools/export/run.mjs <instagib-arena checkout> [task ...]');
  process.exit(2);
}
const web = resolve(webArg);
const esbuild = createRequire(join(web, 'package.json'))('esbuild');

const PATCHES = {
  // What each map's walls and floors are made of.
  'src/game/fx/surfaces.ts': [[/^const MAPS: /m, 'export const MAPS: ']],
  // The numbers the bake was given, for our own baker.
  'src/game/world/lightmap.ts': [
    [
      /(export function bakeLightmap\([^)]*\): Lightmap \{)/,
      '$1\n  (globalThis as any).__bake = { boxes, bounds, drawn, cfg };',
    ],
    [/(const \{ width, height \} = pack\(faces\);)/, '$1\n  (globalThis as any).__faces = faces;'],
  ],
};

const MAPS = /** @type {string[]} */ (readFileSync(join(here, 'names.ts'), 'utf8').match(/'[a-z]+'/g)).map((s) => s.slice(1, -1));
// Three browsers at once; one alone takes two minutes.
const ITEMS = ['hat,face,back,body,mark,car,case', 'dye,finish,beam,finisher,spawn,emote,intro,parting', 'card,cardBorder,cardFx,emblem,pin'].map((s) => `items:${s}`);
const ALL = [...MAPS.map((m) => `map:${m}`), 'content', 'env', 'character', 'gun', 'sounds', 'pictures', 'casino', ...ITEMS, 'vectors', 'films'];
const tasks = wanted.length ? wanted.flatMap((t) => (t === 'maps' ? MAPS.map((m) => `map:${m}`) : t === 'items' ? ITEMS : [t])) : ALL;

const used = new Set();
const out = join(here, 'out');
mkdirSync(out, { recursive: true });
const shared = {
  bundle: true,
  nodePaths: [join(web, 'node_modules')],
  define: { 'import.meta.env': '{}', 'import.meta.glob': 'viteGlob' },
  // Vite finds the custom gun models this way. None of them is exported yet.
  banner: { js: 'const viteGlob = () => ({});' },
  logLevel: 'warning',
  plugins: [
    {
      name: 'web',
      setup(b) {
        b.onResolve({ filter: /^@web\// }, (a) => ({ path: join(web, 'src', `${a.path.slice(5)}.ts`) }));
        for (const [file, edits] of Object.entries(PATCHES)) {
          const path = join(web, file);
          b.onLoad({ filter: new RegExp(`${file.replace(/[.]/g, '[.]')}$`) }, (a) => {
            if (a.path !== path) return undefined;
            let text = readFileSync(path, 'utf8');
            for (const [find, put] of edits) {
              if (!find.test(text)) throw new Error(`${file} no longer has ${find}`);
              text = text.replace(find, put);
              used.add(find);
            }
            return { contents: text, loader: 'ts' };
          });
        }
      },
    },
  ],
};
const node = { platform: 'node', format: 'esm', target: 'node22' };
await Promise.all([
  esbuild.build({ ...shared, ...node, entryPoints: [join(here, 'main.ts')], outfile: join(out, 'export.mjs') }),
  // This one runs in a browser.
  esbuild.build({ ...shared, format: 'iife', entryPoints: [join(here, 'sounds.page.ts')], outfile: join(out, 'sounds.js') }),
]);

const queue = [...tasks];
let failed = 0;
const one = async () => {
  for (let task = queue.shift(); task; task = queue.shift()) {
    const code = await new Promise((done) => {
      const child = spawn(process.execPath, [join(out, 'export.mjs'), task, root, web], { stdio: 'inherit' });
      child.on('close', done);
    });
    if (code !== 0) failed++;
  }
};
await Promise.all(Array.from({ length: Math.max(1, Math.min(tasks.length, cpus().length >> 1)) }, one));
process.exit(failed ? 1 : 0);
