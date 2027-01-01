// The sounds are made by WebAudio, which only a browser has. This has a headless Chrome play them
// into memory, and packs them.
//
// The web game lays recordings over some of them, and its announcer is recordings altogether. They
// may be played in the game but not handed out, so they are in no repository: `npm run sounds --
// <folder>` there puts them into its sounds/. With them this makes assets/recorded.pack, which git
// ignores here as well. assets/sounds.pack is always made without: no such layer, and the free
// announcer of older versions.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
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
const SAID = [
  ...FREE, 'overload', 'meltdown', 'blackout', 'extinction', 'unstoppable',
  'jump-shot', 'match-point', 'overtime', 'victory', 'defeat',
];
const LAYERS = /^(rail|kill|death|death-parts|near-miss|impact)_\d+$/;

const read = (file: string) => readFileSync(file).toString('base64');

// The .mp3 files of a folder, by their names without the ending.
function folder(dir: string): Record<string, string> {
  const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith('.mp3')) : [];
  return Object.fromEntries(files.sort().map((f) => [f.slice(0, -4), join(dir, f)]));
}

type Words = Record<string, string[]>;

async function write(file: string, words: Words, clips: Record<string, string>): Promise<string> {
  const here = dirname(fileURLToPath(import.meta.url));
  const code = readFileSync(join(here, 'sounds.js'), 'utf8');
  const { rooms, sounds: made }: { rooms: object; sounds: Sound[] } = await inChrome(async (page) => {
    await page.evaluate(code);
    return page.evaluate(`__sounds(${JSON.stringify(words)}, ${JSON.stringify(clips)})`);
  });
  const pack = new Pack();
  let seconds = 0;
  const packed = made.map(({ data, ...rest }) => {
    const bytes = new Uint8Array(Buffer.from(data, 'base64'));
    seconds += bytes.length / 2 / rest.channels / rest.rate;
    return { ...rest, data: pack.add(bytes) };
  });
  const size = pack.write(file, { rooms, clips: packed });
  return `${packed.length} sounds, ${seconds.toFixed(0)} s, ${(size / 1e6).toFixed(1)} MB`;
}

export async function exportSounds(root: string, web: string): Promise<string> {
  const free: Words = Object.fromEntries(FREE.map((w) => [w, [read(join(web, 'public/sounds/instagib', `${w}.ogg`))]]));
  const voice = folder(join(web, 'sounds/voice/arena'));
  const jobs = [write(join(root, 'assets/sounds.pack'), free, {})];
  if (Object.keys(voice).length) {
    const clips = Object.entries(folder(join(web, 'sounds/sfx'))).filter(([n]) => LAYERS.test(n));
    const takes = (word: string) => Object.keys(voice).filter((n) => n.replace(/_\d+$/, '') === word);
    const words = Object.fromEntries(SAID.map((w) => [w, takes(w).map((n) => read(voice[n]))]));
    jobs.push(write(join(root, 'assets/recorded.pack'), words, Object.fromEntries(clips.map(([n, f]) => [n, read(f)]))));
  }
  const [made, recorded] = await Promise.all(jobs);
  return `${made}; ${recorded ? `with recordings ${recorded}` : 'no recordings there'}`;
}
