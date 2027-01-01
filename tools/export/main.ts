// One task per process: `export.mjs <task> <repo root> <web checkout>`.
import { exportContent } from './content';
import { exportMap } from './maps';
import { exportEnv } from './env';
import { exportCharacter } from './character';
import { exportGun } from './gun';
import { exportFinishes } from './finishes';
import { exportExtras } from './extras';
import { exportClouds } from './clouds';
import { exportFonts } from './fonts';
import { exportWear } from './wear';
import { exportPeople } from './people';
import { exportHands } from './hands';
import { exportThings } from './things';
import { exportVectors } from './vectors';
import { exportFilms } from './vectors-films';
import { exportTraining } from './vectors-training';
import { exportSeconds } from './seconds';
import { exportSounds } from './sounds';
import { exportPictures } from './pictures';
import { exportPortraits } from './portraits';
import { exportItems } from './items';
import { exportCasino } from './casino';
import { exportHandling } from './handling';
import { exportIntros } from './intros';
import { exportMoments } from './moments';
import { exportPartings } from './partings';
import { exportWalls } from './vectors-walls';
import { exportStaged } from './staged';
import { exportPlaza } from './plaza';
import { exportPlazaVectors } from './plaza-vectors';

const [task, root, web] = process.argv.slice(2);
const started = performance.now();
const [kind, id] = task.split(':');
const run: Record<string, () => string | Promise<string>> = {
  map: () => exportMap(id, root),
  content: () => exportContent(root),
  env: () => exportEnv(root),
  character: () => exportCharacter(root),
  gun: () => exportGun(root),
  finishes: () => exportFinishes(root),
  extras: () => exportExtras(root),
  clouds: () => exportClouds(root, web),
  fonts: () => exportFonts(root, web),
  wear: () => exportWear(root),
  people: () => exportPeople(root),
  hands: () => exportHands(root),
  things: () => exportThings(root),
  vectors: () => exportVectors(root),
  films: () => exportFilms(root),
  training: () => exportTraining(root, web),
  seconds: () => exportSeconds(root, web),
  sounds: () => exportSounds(root, web),
  pictures: () => exportPictures(root, web),
  portraits: () => exportPortraits(root, web),
  items: () => exportItems(id ?? '', root, web),
  casino: () => exportCasino(root, web),
  moments: () => exportMoments(root),
  handling: () => exportHandling(root),
  staged: () => exportStaged(root, web),
  intros: () => exportIntros(id ?? '', root),
  partings: () => exportPartings(id ?? '', root, web),
  walls: () => exportWalls(root),
  plaza: () => exportPlaza(root, web),
  meetings: () => exportPlazaVectors(root),
};
if (!run[kind]) throw new Error(`no task ${task}`);
const said = await run[kind]();
console.log(`${task.padEnd(20)} ${said}, ${((performance.now() - started) / 1000).toFixed(1)} s`);
