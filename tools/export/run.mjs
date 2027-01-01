#!/usr/bin/env node
// Exports the game's content from the web repo, which stays the one source of it.
//
//   node tools/export/run.mjs <instagib-arena checkout> [task ...]
//
// Tasks: maps (or map:<id>), items (or items:<slot>), content, env, character, gun, finishes, extras, clouds, wear, people, hands, things, fonts, seconds, sounds, pictures, portraits, casino, plaza, meetings, moments, handling, staged, intros (or intros:<id>), partings (or partings:<kind>), vectors, films, training, walls. All of them without one.
// The seconds, the sounds, the pictures, the portraits, the casino, the Drive-in, the partings, the intros and the items need a Chrome: CHROME_BIN, else the installed one.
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
  // What each wall is on a map in flat colours.
  'src/game/world/flat.ts': [[/(\n {4}for \(const \[key, faces\] of buckets\) \{)/, '\n    (globalThis as any).__flat = { buckets, role, lip, gain: u.uFlatGain.value };$1']],
  // What each map's walls and floors are made of.
  'src/game/fx/surfaces.ts': [[/^const MAPS: /m, 'export const MAPS: ']],
  // The lines of shader that make a custom gun its own.
  'src/game/gun/custom/kit.ts': [[/(m\.name = `customgun-\$\{o\.key\}`;)/, '$1\n  m.userData.snippets = o;']],
  // How a hand closes round what a taunt puts in it.
  'src/game/emote-props.ts': [[/^const HELD\b/m, 'export const HELD']],
  // The numbers of the unusual effects, and dice that a recording can load.
  'src/game/fx/unusuals.ts': ['LAYOUTS', 'FIRE_EMBERS', 'KIND_GAIN', 'FAR_FADE', 'KIND_LIFT', 'OCCLUDE', 'HEART_COLS', 'ORBIT_W', 'ORBIT_R'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/fx/taunt-aura.ts': [[/^const STYLES\b/m, 'export const STYLES']],
  'src/game/fx/unusual-core.ts': [[/^export const rnd = Math\.random;$/m, 'export const rnd = (): number => ((globalThis as any).__roll ?? Math.random)();']],
  'src/game/fx/ribbon.ts': [[/rand: \(\) => number = Math\.random,/, 'rand: () => number = (globalThis as any).__roll ?? Math.random,']],
  // The tables of the training range, and the words on its screen.
  'src/game/training/drills.ts': ['BANDS', 'LEDGES', 'LOW_WALLS', 'FLOORS', 'RING'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/training/session.ts': ['LEVELS', 'RANGE_BOX'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/training/first-marks.ts': [[/^const cells\b/m, 'export const cells']],
  'src/ui/training/TrainingHud.tsx': ['NAME', 'PART'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/ui/training/MissPicture.tsx': ['WORD', 'HEAD', 'BODY'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  // How robots fall apart, and the colours of what flies.
  'src/game/character/gibs.ts': ['MOTION', 'TEAR', 'CONFETTI', 'FLAME', 'BLACK_ASH'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/fx/finishers.ts': ['FIRE', 'SOOT', 'ASH', 'ICE', 'DEEP', 'CANDY', 'VOLT', 'HUES', 'PINS'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/effects.ts': [[/^const CARD\b/m, 'export const CARD']],
  'src/game/fx/rail-looks.ts': [[/^const CUTS\b/m, 'export const CUTS']],
  // The row of the results.
  'src/screens/results/rules.ts': ['BETWEEN_TEAMS', 'MINE_NEARER', 'HALF_W', 'widths'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/screens/results/row-stage.ts': ['TONES', 'BEST', 'CLAP_STEP', 'INK', 'REST_HEAD', 'HAND'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  // How somebody stands on the winner's card.
  'src/game/character/hero.ts': [[/^const CLIP\b/m, 'export const CLIP']],
  // The camera of an intro, without what shakes it.
  'src/game/intros/stage.ts': [[/^function sample\(/m, 'export function sample(']],
  'src/game/intros/set.ts': [[/^function noise\(/m, 'export function noise(']],
  // How our own gun moves, and the hands on it.
  'src/game/viewmodel-motion.ts': ['CLIP_OUT', 'CUT_OUT', 'INSPECT_TURN', 'FIDGET_FIRST', 'IN_HAND', 'MUZZLE', 'ZOOM_EXTRA'].map((name) => [new RegExp(`^const ${name}\\b`, 'm'), `export const ${name}`]),
  'src/game/gun/hands/clips.ts': [[/^const TOUCHES\b/m, 'export const TOUCHES']],
  'src/game/gun/hands/index.ts': [[/^const AWAY\b/m, 'export const AWAY']],
  // The numbers the bake was given, for our own baker.
  'src/game/world/lightmap.ts': [
    [
      /(export function bakeLightmap\([^)]*\): Lightmap \{)/,
      '$1\n  (globalThis as any).__bake = { boxes, bounds, drawn, cfg };',
    ],
    [/(const \{ width, height \} = pack\(faces\);)/, '$1\n  (globalThis as any).__faces = faces;'],
    // Finer texels than the browser's need more rays each, or its dice show on the walls: it
    // throws one for each light and blurs them over its own half metre, and so do we.
    [/(cosineDirs\()cfg\.aoRays\)/, '$1cfg.aoRays * 6)'],
    [/(cosineDirs\()cfg\.sky\.rays\)/, '$1cfg.sky.rays * 6)'],
    [/const jo = \(jb \+ q \* 9\) % \(JIT \* 3\);/, 'const Z = rad > 0 ? 32 : 1; for (let z = 0; z < Z; z++) { const jo = (jb + q * 9 + z * 6) % (JIT * 3);'],
    [/r \+= L\.color\[0\] \* fall;\s+g \+= L\.color\[1\] \* fall;\s+bb \+= L\.color\[2\] \* fall;/, 'r += (L.color[0] * fall) / Z; g += (L.color[1] * fall) / Z; bb += (L.color[2] * fall) / Z; }'],
    [/blurFace\(f, W, R, tmpR\);\s+blurFace\(f, W, G, tmpG\);\s+blurFace\(f, W, Bl, tmpB\);/, 'for (let z = 0; z < ((globalThis as any).__blurs ?? 1); z++) { blurFace(f, W, R, tmpR); blurFace(f, W, G, tmpG); blurFace(f, W, Bl, tmpB); }'],
  ],
};

const MAPS = /** @type {string[]} */ (readFileSync(join(here, 'names.ts'), 'utf8').match(/'[a-z]+'/g)).map((s) => s.slice(1, -1));
// Three browsers at once; one alone takes two minutes.
const ITEMS = ['hat,face,back,body,mark,car,case', 'dye,finish,beam,finisher,spawn,emote,intro,parting', 'card,cardBorder,cardFx,emblem,pin'].map((s) => `items:${s}`);
const PARTINGS = ['red,calm,shattered,denied', 'splat,bite,signal', 'frostbite,ducks', 'swallowed,curtains'].map((s) => `partings:${s}`);
const ALL = [...MAPS.map((m) => `map:${m}`), 'content', 'env', 'character', 'gun', 'finishes', 'extras', 'clouds', 'wear', 'people', 'hands', 'things', 'fonts', 'seconds', 'sounds', 'pictures', 'portraits', 'casino', 'plaza', 'meetings', 'moments', 'handling', 'staged', 'intros', ...PARTINGS, ...ITEMS, 'vectors', 'films', 'training', 'walls'];
const tasks = wanted.length ? wanted.flatMap((t) => (t === 'maps' ? MAPS.map((m) => `map:${m}`) : t === 'items' ? ITEMS : t === 'partings' ? PARTINGS : [t])) : ALL;

const used = new Set();
const out = join(here, 'out');
mkdirSync(out, { recursive: true });
const shared = {
  bundle: true,
  nodePaths: [join(web, 'node_modules')],
  define: { 'import.meta.env': '{}', 'import.meta.glob': 'viteGlob' },
  // Vite finds the custom gun models this way; finishes.ts names them itself.
  banner: { js: 'const viteGlob = () => ({});' },
  logLevel: 'warning',
  // Looks need no style sheets, and those name fonts only the site's own server can find.
  loader: { '.css': 'empty' },
  plugins: [
    {
      name: 'web',
      setup(b) {
        b.onResolve({ filter: /^@web\// }, (a) => ({ path: join(web, 'src', a.path.slice(5).replace(/(?<!\.tsx)$/, '.ts')) }));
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
            return { contents: text, loader: file.endsWith('x') ? 'tsx' : 'ts' };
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
  // And so does this.
  esbuild.build({ ...shared, format: 'iife', entryPoints: [join(here, 'intros.page.ts')], outfile: join(out, 'intros.js') }),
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
