// One task per process: `export.mjs <task> <repo root> <web checkout>`.
import { exportContent } from './content';
import { exportMap } from './maps';
import { exportEnv } from './env';
import { exportCharacter } from './character';
import { exportGun } from './gun';
import { exportVectors } from './vectors';
import { exportFilms } from './vectors-films';
import { exportSounds } from './sounds';
import { exportPictures } from './pictures';
import { exportItems } from './items';
import { exportCasino } from './casino';

const [task, root, web] = process.argv.slice(2);
const started = performance.now();
const [kind, id] = task.split(':');
const run: Record<string, () => string | Promise<string>> = {
  map: () => exportMap(id, root),
  content: () => exportContent(root),
  env: () => exportEnv(root),
  character: () => exportCharacter(root),
  gun: () => exportGun(root),
  vectors: () => exportVectors(root),
  films: () => exportFilms(root),
  sounds: () => exportSounds(root, web),
  pictures: () => exportPictures(root, web),
  casino: () => exportCasino(root, web),
  items: () => exportItems(id ?? '', root, web),
};
if (!run[kind]) throw new Error(`no task ${task}`);
const said = await run[kind]();
console.log(`${task.padEnd(20)} ${said}, ${((performance.now() - started) / 1000).toFixed(1)} s`);
