// The sounds are made by WebAudio, which only a browser has. This has a headless Chrome play them
// into memory, and packs them.
//
// The web game lays recordings over some of them, and its announcers are recordings altogether. They
// may be played in the game but not handed out, so they are in no repository: `npm run sounds --
// <folder>` there puts them into its sounds/. With them this makes assets/recorded.pack, which git
// ignores here as well. assets/sounds.pack is always made without such a layer. What is played as it
// was recorded, voices and songs too, goes to assets/recorded/ file by file, ignored as well; the
// tables of how it is played are in both packs, and so is the free announcer of older versions.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inChrome } from './chrome';
import { Pack } from './pack';
import type { Sound } from './sounds.page';

// `unstoppable` and `humiliation` are the system's own voice and may not be passed on.
const FREE = [
  'first-blood', 'double-kill', 'triple-kill', 'quad-kill', 'penta-kill',
  'killing-spree', 'rampage', 'dominating', 'godlike', 'headshot',
];
const LAYERS = /^(rail|kill|death|death-parts|death-water|cam-burst|near-miss|impact)_\d+$/;

const read = (file: string) => readFileSync(file).toString('base64');

// The .mp3 files of a folder, by their names without the ending.
function folder(dir: string): Record<string, string> {
  const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith('.mp3')) : [];
  return Object.fromEntries(files.sort().map((f) => [f.slice(0, -4), join(dir, f)]));
}

type Words = Record<string, string[]>;

// Some of the web game's tables are not exported there, so they are read from its text.
function unexported(web: string) {
  const machines = readFileSync(join(web, 'src/game/hub/corner-sounds.ts'), 'utf8');
  const moments = [...new Set([...machines.matchAll(/^ +'([a-z-]+)': \(/gm)].map((m) => m[1]))];
  const near = readFileSync(join(web, 'src/juice/sound.ts'), 'utf8').match(/^const NEAR[^=]*= (\{[\s\S]*?\n\});/m);
  const ears = readFileSync(join(web, 'src/game/hub/corner-ears.ts'), 'utf8').match(/^const TUNES[^=]*= (\{[\s\S]*?\n\});/m);
  const old = readFileSync(join(web, 'src/game/announcer/packs.ts'), 'utf8').match(/^const RETIRED[^=]*= (\{.*\});/m);
  // The finishers with something of their own over the burst.
  const accents = [...readFileSync(join(web, 'src/game/sfx/finisher-sfx.ts'), 'utf8').matchAll(/^ +case '([a-z]+)':/gm)].map((m) => m[1]);
  // How long the camera flies to whoever got us: as always, and with reduced effects.
  const chase = readFileSync(join(web, 'src/game/replay-chase.ts'), 'utf8');
  const [hit, there, calm] = ['HIT_SEC', 'THERE_SEC', 'CALM_THERE_SEC'].map((n) => Number(chase.match(new RegExp(`const ${n} = ([\\d.]+);`))?.[1]));
  const zooms = [there, calm].map((s) => Math.round((s - hit) * 100) / 100);
  // Which recording the water plays, and how loud; and how far doors and lamps are heard.
  const pool = readFileSync(join(web, 'src/game/water/sounds.ts'), 'utf8');
  const [files, loud] = ['SAMPLE', 'LEVEL'].map((n) => pool.match(new RegExp(`^const ${n} = (\\{[\\s\\S]*?\\}) as const;`, 'm'))?.[1]);
  const drain = Number(pool.match(/^const DRAIN_LEVEL = ([\d.]+);/m)?.[1]);
  const house = readFileSync(join(web, 'src/game/sfx/rooms.ts'), 'utf8');
  const [lamp, sounds] = [/^const LAMP[^=]*= (\{.*\});/m, /^const SOUNDS = (\{[\s\S]*?\n\}) as const/m].map((r) => house.match(r)?.[1]);
  if (!files || !loud || !drain || !lamp || !sounds) throw new Error('the web game keeps its water and its doors in another way now');
  const [file, level]: Record<string, unknown>[] = new Function(`return [${files}, ${loud}]`)();
  const water = { drain, splashes: Object.fromEntries(Object.keys(file).map((n) => [n, [file[n], level[n]]])) };
  const carries: Record<string, { cat: string; space: { ref: number; rolloff: number; max: number; send: number } }> =
    new Function('LAMP', 'doorThrough', 'doorStir', 'lampsOut', 'lampsOn', `return ${sounds}`)(new Function(`return ${lamp}`)());
  const doors = Object.fromEntries(Object.entries(carries).map(([n, { cat, space: s }]) => [n, { cat, space: [s.ref, s.rolloff, s.max, s.send] }]));
  if (moments.length < 40 || !near || !ears || !old || accents.length < 10 || !zooms.every((s) => s > 0)) throw new Error('the web game keeps its tables of sounds in another way now');
  // Names of its animations for a sound of another name: at a few details, which and with what detail.
  const rules: Record<string, (d: number) => [string, number?]> = new Function(`return ${near[1]}`)();
  const aliases = Object.fromEntries(
    Object.entries(rules).map(([name, rule]) => [name, [0, 1, 2, 3, 4, 5, 6, 7].map((d) => [d, ...rule(d), 0].slice(0, 3))]),
  );
  // How long the tunes of the games hall are: each goes round.
  const long: Record<string, { long: number }> = new Function(`return ${ears[1]}`)();
  const tunes = Object.fromEntries(Object.entries(long).map(([name, t]) => [name, t.long]));
  // Announcers there are no more, and who speaks for them.
  const retired: Record<string, string> = new Function(`return ${old[1]}`)();
  return { moments, aliases, tunes, retired, accents, zooms, water, doors };
}

// The announcers: for each word its takes, and of each how long it is and where in it a word ends.
function voices(web: string): Record<string, object> {
  const dir = join(web, 'sounds/voice');
  const all = existsSync(dir) ? readdirSync(dir).filter((id) => existsSync(join(dir, id, 'pack.json'))) : [];
  return Object.fromEntries(all.map((id) => [id, JSON.parse(readFileSync(join(dir, id, 'pack.json'), 'utf8')).clips]));
}

async function write(file: string, web: string, words: Words, clips: Record<string, string>): Promise<string> {
  const here = dirname(fileURLToPath(import.meta.url));
  const code = readFileSync(join(here, 'sounds.js'), 'utf8');
  const { aliases, water, doors, ...read } = unexported(web);
  const { rooms, sounds: made, book }: { rooms: object; sounds: Sound[]; book: object } = await inChrome(async (page) => {
    await page.evaluate(code);
    return page.evaluate(`__sounds(${[words, clips, { ...read, voices: voices(web) }].map((v) => JSON.stringify(v)).join()})`);
  });
  const pack = new Pack();
  let seconds = 0;
  const packed = made.map(({ data, ...rest }) => {
    const bytes = new Uint8Array(Buffer.from(data, 'base64'));
    seconds += bytes.length / 2 / rest.channels / rest.rate;
    return { ...rest, data: pack.add(bytes) };
  });
  const text = pack.add(new Uint8Array(Buffer.from(JSON.stringify({ ...book, aliases, water, doors }))));
  const size = pack.write(file, { rooms, clips: packed, book: text });
  return `${packed.length} sounds, ${seconds.toFixed(0)} s, ${(size / 1e6).toFixed(1)} MB`;
}

// The recordings that are played as they are.
function copy(root: string, web: string): string {
  let bytes = 0;
  for (const dir of ['sfx', 'intro', 'corner', 'corner/music', 'music', ...Object.keys(voices(web)).map((id) => `voice/${id}`)]) {
    const to = join(root, 'assets/recorded', dir);
    rmSync(to, { recursive: true, force: true });
    const files = Object.entries(folder(join(web, 'sounds', dir)));
    if (files.length) mkdirSync(to, { recursive: true });
    for (const [name, from] of files) {
      copyFileSync(from, join(to, `${name}.mp3`));
      bytes += readFileSync(from).length;
    }
  }
  return `${(bytes / 1e6).toFixed(1)} MB copied`;
}

export async function exportSounds(root: string, web: string): Promise<string> {
  const free: Words = Object.fromEntries(FREE.map((w) => [w, [read(join(web, 'public/sounds/instagib', `${w}.ogg`))]]));
  const jobs = [write(join(root, 'assets/sounds.pack'), web, free, {})];
  const clips = Object.entries(folder(join(web, 'sounds/sfx'))).filter(([n]) => LAYERS.test(n));
  if (clips.length) {
    jobs.push(write(join(root, 'assets/recorded.pack'), web, free, Object.fromEntries(clips.map(([n, f]) => [n, read(f)]))));
  }
  const [made, recorded] = await Promise.all(jobs);
  return `${made}; ${recorded ? `with recordings ${recorded}, ${copy(root, web)}` : 'no recordings there'}`;
}
