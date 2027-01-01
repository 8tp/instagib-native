// The games hall: the machines' pictures, what is printed on reels, cards and posters, and the words
// of their programs. Most of it lies baked in the web game's folder; what its pages paint for
// themselves with a canvas (film cells, cards, posters) is painted here by the same code, once.
//
// `casinoContent` is the part of assets/content.json that belongs to it: the rules' own tables.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { END_PAYS } from '@web/game/casino/blackjack';
import { pockets, RISKS, ROW_COUNTS } from '@web/game/casino/drop';
import { minePays, TILES } from '@web/game/casino/mines';
import { HAND_PAYS, HANDS } from '@web/game/casino/poker';
import { CASINO_PACE } from '@web/game/casino/protocol';
import { betsFor, GAME_NAMES, GAMES, mostPays } from '@web/game/casino/rules';
import { FILMS, MACHINES, ROWS, SLOT_MOST, TIMES_MOST } from '@web/game/casino/slots';
import { CORNER_FILES } from '@web/game/hub/corner-sounds';
import { HUB_CORNER } from '@web/game/hub/protocol';
import { PLAZA } from '@web/game/maps/plaza';
import * as diner from '@web/screens/casino/diner/layout';
import * as drop from '@web/screens/casino/drop/layout';
import * as jukebox from '@web/screens/casino/jukebox/layout';
import * as late from '@web/screens/casino/late-show/layout';
import * as lawn from '@web/screens/casino/lawn/layout';
import { HAND_ROWS, PICTURE } from '@web/screens/casino/tables';
import * as trio from '@web/screens/casino/trio/layout';
import { onWebsite, openLab } from './website';

const plain = (m: object) => Object.fromEntries(Object.entries(m).filter(([, v]) => typeof v !== 'function'));
const by = <K extends string | number, V>(keys: readonly K[], of: (k: K) => V) => Object.fromEntries(keys.map((k) => [k, of(k)]));

export function casinoContent(): object {
  const names = HANDS.filter((h) => HAND_PAYS[h]);
  return {
    games: GAMES.map((id) => ({ id, name: GAME_NAMES[id] })),
    // By choice where there is one: mines by how many, drop by risk and rows.
    bets: {
      ...by(['popcorn', 'double', 'overcharge', 'poker', 'blackjack'] as const, (g) => betsFor(g, {})),
      mines: Array.from({ length: TILES }, (_, mines) => (mines ? betsFor('mines', { mines }) : [])),
      drop: by(RISKS, (risk) => by(ROW_COUNTS, (rows) => betsFor('drop', { risk, rows }))),
    },
    pace: CASINO_PACE,
    machines: MACHINES, pictures: PICTURE, slotRows: ROWS, slotMost: SLOT_MOST, films: FILMS, timesMost: TIMES_MOST,
    hands: HANDS.map((id) => ({ id, pays: HAND_PAYS[id], name: HAND_ROWS[names.indexOf(id)]?.[0] ?? '' })),
    ends: END_PAYS,
    tiles: TILES,
    // [mines][open]: hundredths of the bet.
    minePays: Array.from({ length: TILES }, (_, mines) => Array.from({ length: mines ? TILES - mines + 1 : 0 }, (_, open) => minePays(mines, open))),
    pockets: by(RISKS, (risk) => by(ROW_COUNTS, (rows) => pockets(risk, rows))),
    dropMost: by(RISKS, (risk) => by(ROW_COUNTS, (rows) => mostPays('drop', { risk, rows }))),
    sounds: CORNER_FILES,
    corner: HUB_CORNER,
    seats: PLAZA.hub!.seats,
    layout: { diner: plain(diner), drop: plain(drop), jukebox: plain(jukebox), late: plain(late), lawn: plain(lawn), trio: plain(trio) },
  };
}

const ART = 'src/screens/casino/art';
// The renderer's atlas takes no picture wider than this: larger ones are cut in the middle.
const WIDEST = 2046;
const NIGHT = '#0c0620', WEST = '#4a1a10', WET = '#061030';
// The same picture in one colour lies over it when the light goes.
const FANS = [1, 2, 3, 4, 5].flatMap((i) => [`fan-${i}`, `car-${i}`]);
const SHADES: Record<string, string[]> = {
  '#8d6f55': ['popcorn'], // the edge of the paper it stands on
  [NIGHT]: ['crumb-0', 'crumb-1', 'crumb-2', 'pop-kettle', 'popcorn', 'cart', 'charge', 'late-show', 'late-sign', ...FANS],
  [WEST]: ['late-show', 'late-sign', ...FANS],
  [WET]: ['late-show', 'late-sign', ...FANS],
  '#0a1838': ['city'],
  '#0f3a52': ['rust-body', 'rust-head', 'rust-jaw', 'rust-arm', 'rust-grip'],
  '#5a1a30': ['mesas'],
};

// Runs in the page. Everything comes back as [name, box, webp].
const PAINT = `(async () => {
  const at = '/src/screens/casino/';
  const [art, film, strip, cards, posters, font, late, trio, pages] = await Promise.all(
    ['art.ts', 'late-show/film.ts', 'trio/strip.ts', 'cards.ts', 'late-show/posters.ts', '../../juice/kit-font.ts', 'late-show/layout.ts', 'trio/layout.ts', 'pages.tsx'].map((f) => import(at + f)));
  const ALL = (await import(at + 'art/art.json')).default;
  await art.loadArt(Object.keys(ALL));
  await font.kitFontReady('text', 'A23456789TJQK10 Every Wild stays win adds x1');
  await font.kitFontReady('big', 'THE LAST BOLT BIG RUST');
  const out = [];
  const webp = (c, q = 0.93) => c.toDataURL('image/webp', q).split(',')[1];
  const give = (name, box, canvas, q) => out.push([name, box, webp(canvas, q)]);
  const canvas = (w, h, draw) => { const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d')); return c; };

  for (const [id, looks] of Object.entries(strip.LOOKS)) {
    const s = strip.makeStrip(id, 2);
    for (const is of Object.keys(looks)) {
      give('reel-' + id + '-' + is, [0, 0, trio.CELL.w, trio.CELL.h], s.cell[is]);
      give('rush-' + id + '-' + is, [0, 0, trio.CELL.w, trio.CELL.h + strip.SMEAR], s.rush[is]);
      give('pic-' + id + '-' + is, [0, 0, strip.PIC.w, strip.PIC.h], s.picture[is]);
    }
  }
  for (const print of ['color', 'western', 'monster']) {
    const f = film.makeFilm(2, print);
    for (const s of film.SYMS) {
      give('reel-' + print + '-' + s, [0, 0, late.CELL.w, late.CELL.h], f.cell[s]);
      give('rush-' + print + '-' + s, [0, 0, late.CELL.w, late.CELL.h + film.SMEAR], f.rush[s]);
      if (print === 'color') give('pic-' + s, [0, 0, film.PIC.w, film.PIC.h], f.picture[s]);
    }
  }
  const { CARD_W: cw, CARD_H: ch } = cards;
  for (let c = 0; c < 52; c++) give('card-' + c, [-cw / 2, -ch / 2, cw, ch], cards.cardFace(cards.faceOf(c), 2.5), 0.95);
  give('card-back', [-cw / 2, -ch / 2, cw, ch], cards.cardFace('back', 2.5), 0.95);
  const two = new posters.Posters();
  two.paint(2 / 1.12);
  const { w, h } = posters.POSTER;
  for (const f of ['western', 'monster']) give('poster-' + f, [-w / 2, -h / 2, w, h], two.art[f]);

  for (const [color, names] of Object.entries(SHADES)) for (const name of names) {
    const { img, x, y, w, h } = art.art(name);
    const [pw, ph] = [Math.round(img.naturalWidth / 2), Math.round(img.naturalHeight / 2)];
    give('shade-' + color.slice(1) + '-' + name, [x, y, w, h], canvas(pw, ph, (g) => {
      g.imageSmoothingQuality = 'high';
      g.drawImage(img, 0, 0, pw, ph);
      g.globalCompositeOperation = 'source-in';
      g.fillStyle = color;
      g.fillRect(0, 0, pw, ph);
    }));
  }
  const cut = [];
  for (const [name, [x, y, w, h]] of Object.entries(ALL)) {
    const { img } = art.art(name);
    if (img.naturalWidth <= WIDEST) continue;
    cut.push(name);
    // One pixel more than half of it on either side: nothing shows between them.
    const [iw, ih] = [img.naturalWidth, img.naturalHeight];
    const half = Math.ceil(iw / 2) + 1;
    const wide = (half / iw) * w;
    for (const i of [0, 1]) give(name + '-' + i, [i ? x + w - wide : x, y, wide, h], canvas(half, ih, (g) => g.drawImage(img, i ? half - iw : 0, 0)), 0.95);
  }

  // The printed programs, as the pages are given them.
  const flat = (e) => (e === null || e === undefined || typeof e === 'boolean' ? '' : Array.isArray(e) ? e.map(flat).join('') : typeof e === 'object' ? (e.type === 'br' ? '\\n' : flat(e.props.children)) : String(e));
  const page = (game, bet) => {
    let e = pages.InfoPage({ game, bet });
    while (!e.props.title) e = e.type(e.props);
    const { title, by, rows, pics, wide, text, facts, check, pays, lines, rule, more } = e.props;
    return {
      title, rows: rows ?? [], pics: (pics ?? []).map((p) => 'pic-' + p.props.id + '-' + p.props.is), wide: !!wide, text: text ?? [], facts,
      check: check ?? 'Check a past roll', by: by ?? 'Program', pays: (pays ?? []).map(([s, name, v]) => ['pic-' + s, name, v]), lines: lines ?? [], rule: rule ?? '',
      more: (more ?? []).map((m) => ({ pic: 'pic-' + m.pic, name: m.name, text: flat(m.text) })),
    };
  };
  const words = Object.fromEntries(GAMES.map((g) => [g, Object.fromEntries(BETS.map((b) => [b, page(g, b)]))]));
  return { out, cut, words, boxes: ALL };
})()`;

export async function exportCasino(root: string, web: string): Promise<string> {
  const to = join(root, 'assets/pictures/casino');
  const { bets } = (casinoContent() as { bets: { blackjack: number[] } });
  let size = 0;
  await onWebsite(web, async (page, base) => {
    await openLab(page, base, 'casino&show=slots&film');
    const given = `const SHADES = ${JSON.stringify(SHADES)}, WIDEST = ${WIDEST}, GAMES = ${JSON.stringify(GAMES)}, BETS = ${JSON.stringify(bets.blackjack)};`;
    const { out, cut, words, boxes } = await page.evaluate(`(() => { ${given} return ${PAINT}; })()`);
    // Only now that there is something to put there.
    rmSync(to, { recursive: true, force: true });
    mkdirSync(to, { recursive: true });
    const save = (name: string, bytes: Uint8Array) => {
      writeFileSync(join(to, `${name}.webp`), bytes);
      size += bytes.length;
    };
    const all: Record<string, number[]> = {};
    for (const [name, box] of Object.entries<number[]>(boxes)) {
      all[name] = box;
      if (!cut.includes(name)) save(name, readFileSync(join(web, ART, `${name}.webp`)));
    }
    for (const [name, box, data] of out) {
      all[name] = box.map((v: number) => Math.round(v * 1000) / 1000);
      save(name, Buffer.from(data, 'base64'));
    }
    writeFileSync(join(to, 'book.json'), JSON.stringify({ boxes: all, cut, words }));
  });
  return `${readdirSync(to).length - 1} pictures, ${(size / 1e6).toFixed(1)} MB`;
}
