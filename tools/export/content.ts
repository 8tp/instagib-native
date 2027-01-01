// What there is to own, earn and pay: every item, tier, price, chance, goal and achievement, as the
// web game and its server have them. One file of plain data, so that no number is written twice.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ACHIEVEMENTS, FEAT_CATS, FEAT_TIER_LABEL, PIN_MAX, RARITY_MIN_PLAYERS, TOUR, featCases, featCredits, needsHall, onBots } from '@web/game/achievements';
import { BODIES } from '@web/game/bodies';
import { CARD_PARTS, NAME_FONTS } from '@web/game/card-parts';
import { BOARD_FLOOR, CARD_STATS, DEFAULT_CARD_STATS, MAX_CARD_STATS, statName } from '@web/game/card-stats';
import { METER } from '@web/game/case-meter';
import { DAILY_CHALLENGES, WEEKLY_CHALLENGES } from '@web/game/challenges';
import { ALL_COSMETICS, ANNOUNCER_PACK_COSMETICS, sourceLabel } from '@web/game/cosmetics';
import { DYES, PATTERN_ANIMATED, dyeSwatchCss } from '@web/game/dyes';
import { EARNED_RANKS, MARKS, TRAILS } from '@web/game/earned-looks';
import { EVENT_KINDS } from '@web/game/events';
import * as economy from '@web/game/economy-numbers';
import { FREE_COLORS } from '@web/game/free-colors';
import { CARS } from '@web/game/hub/cars';
import { HUB_NAME } from '@web/game/hub/protocol';
import { DEFAULT_LOADOUT, ITEM_DEFS, casePoolFor, seasonOf } from '@web/game/items/catalog';
import { mapPoolForMode } from '@web/game/arena-data';
import * as types from '@web/game/items/types';
import { LETTER_GO, LETTER_PICS } from '@web/game/letters';
import { CAREER_ROAD, MAX_LEVEL, XP_LEVEL_BASE, XP_LEVEL_STEP, totalXpForLevel } from '@web/game/progression';
import { TOP_SHELF } from '@web/game/top-shelf';
import { WHATS_NEW, newsPage, type NewsEntry } from '@web/game/whats-new';
import { ORIGIN_LABEL, SLOT_LABEL, SLOT_SHORT, qualityTone } from '@web/economy/display';
import { casinoContent } from './casino';
import { plazaContent } from './plaza-words';
import { settingsContent } from './settings';
import { rankStep } from '@web/game/earned-looks';
import { SKIN_PALETTE } from '@web/game/character/skin';
import { vaultUnobtainables } from '@web/game/items/catalog';
import { CARD_SLOTS, cardOptions, howToGet } from '@web/profile/card-options';
import { CRATE_COLOR } from '@web/screens/case/crate';
import { PACE } from '@web/screens/case/deck';
import { LIP, TIER_WORD } from '@web/screens/locker-data';
import { priceOf, wayTo } from '@web/screens/live/shelves';
import { mapName } from '@web/screens/live/map-names';
import { diceName } from '@web/screens/live/names';
import { CHALLENGES } from '@web/screens/weekly-words';
import { NATIVE_MAPS } from './names';
import { PLACEMENT_GAMES, READY_SEC, REMATCH_SEC, SEASON_GAMES } from '@web/game/ranked';
import { RANKED_TIERS } from '@web/game/constants';
import { MEDALS as WEEKLY_MEDALS } from '@web/game/training/weekly';
import { WORTH } from '@web/screens/worth';
import { MEDAL_WORDS } from '@web/screens/weekly-words';
import { GLYPHS, featGlyph } from '@web/ui/card/glyphs';
import { BOTS } from '@web/game/bot-looks';
import type { AABB, Vec3 } from '@web/game/types';
import { COLOR as DRILL_COLOR, PLACE as RANGE_COLOR } from '@web/game/training/colors';
import * as drills from '@web/game/training/drills';
import { cells } from '@web/game/training/first-marks';
import { COURSE, DUEL, FIRST, HUB, RANGE, type Mark } from '@web/game/training/layout';
import { LIMITS as DRILL_LIMITS } from '@web/game/training/medals';
import { LEVELS, RANGE_BOX } from '@web/game/training/session';
import { Signs } from '@web/game/training/signs';
import { SECOND, SYMBOLS } from '@web/game/training/symbols';
import * as week from '@web/game/training/weekly';
import { PIT } from '@web/game/maps/training';
import { BODY, HEAD, WORD } from '@web/ui/training/MissPicture.tsx';
import { NAME as DRILL_NAME, PART } from '@web/ui/training/TrainingHud.tsx';

// What a drawing of each item needs besides its name. By id.
function looks(): Record<string, object> {
  const out: Record<string, object> = {};
  const put = (id: string, look: object) => (out[id] = { ...out[id], ...look });
  for (const c of ALL_COSMETICS) put(c.id, { ...('data' in c ? { data: c.data } : {}), ...c, source: undefined, where: sourceLabel(c.source) });
  for (const d of DYES) put(d.id, { ...d, animated: PATTERN_ANIMATED[d.pattern], swatch: dyeSwatchCss(d) });
  for (const c of FREE_COLORS) put(c.id, c);
  for (const f of NAME_FONTS) put(f.id, { face: f.face });
  for (const p of [...Object.values(CARD_PARTS).flat(), ...BODIES, ...TRAILS, ...MARKS]) put(p.id, { where: sourceLabel(p.source) });
  for (const c of CARS) put(c.id, c);
  return out;
}

// What the pages about people need besides the items: names of places, events and challenges, the free
// robots and colours, and what a letter can carry.
const PLACES = ['backrooms', 'causeway', 'containeryard', 'deepend', 'derrick', 'lounge', 'nuketown', 'reactor', 'library', 'training', 'plaza'];

// A picture is called what it is on the website: "/news/robots.webp" is "news/robots".
const pic = (src: string): string => src.replace(/^\//, '').replace(/\.\w+$/, '');

// What is only told while the games hall is open.
function hall(): string[] {
  const words = (v: NewsEntry) => [...(v.tiles ?? []).map((t) => t.name), ...(v.added ?? [])];
  const all = (open: boolean) => {
    const { now, since, before } = newsPage(open);
    return [now, ...since, ...before].flatMap(words);
  };
  const closed = new Set(all(false));
  return all(true).filter((w) => !closed.has(w));
}

// The words the dice beside a new name throws: it only gives whole names, so it is thrown until every
// word has come (a word is missed in one of 10^90 runs).
function dice(): string[][] {
  const [first, second] = [new Set<string>(), new Set<string>()];
  for (let i = 0; i < 4000; i++) {
    const [a, b] = diceName().replace(/\d+$/, '').split('_');
    first.add(a);
    second.add(b);
  }
  return [[...first].sort(), [...second].sort()];
}

const people = () => ({
  maps: Object.fromEntries(PLACES.map((id) => [id, mapName(id)])),
  playable: NATIVE_MAPS,
  plaza: HUB_NAME,
  colors: FREE_COLORS,
  bodies: BODIES.map(({ id, name }) => ({ id, name })),
  events: EVENT_KINDS,
  weekly: CHALLENGES,
  pics: Object.fromEntries(Object.entries(LETTER_PICS).map(([id, [name, src]]) => [id, { name, pic: pic(src) }])),
  hall: hall(),
  dice: dice(),
});

// What the pages of the shop add to the things: how each is got, in their words and in their order.
function shop() {
  const parts = CARD_SLOTS.map(({ slot, label }) => {
    const mine = cardOptions(slot, { entitlements: ITEM_DEFS.map((d) => d.id), items: [] });
    const others = cardOptions(slot, { entitlements: [], items: [] });
    const open = new Set(cardOptions(slot, { entitlements: [], items: [], hallShut: true }).map((o) => o.id));
    return {
      slot, label,
      // `shown`: to those who do not have it, too. `hall`: needs the casino, which not everybody may enter.
      all: mine.map(({ id }) => {
        const o = others.find((x) => x.id === id);
        return { id, shown: !!o, hall: !!o && !open.has(id), how: o && !o.price ? o.how : '', price: o?.price ?? null };
      }),
    };
  });
  const by = <T>(f: (d: (typeof ITEM_DEFS)[number]) => T | undefined) => Object.fromEntries(ITEM_DEFS.flatMap((d) => { const v = f(d); return v === undefined ? [] : [[d.id, v]]; }));
  return {
    lips: LIP, words: TIER_WORD, skins: SKIN_PALETTE, prices: by(priceOf), ways: by((d) => wayTo(d.id)), parts,
    bodies: BODIES.map((b) => ({ id: b.id, free: b.source.type === 'default', how: howToGet(b.source) })),
    grown: Object.fromEntries(Object.entries(EARNED_RANKS).map(([id, ranks]) => [id, ranks.map((r, i) => ({ ...r, how: rankStep(id, i + 1)?.how ?? '' }))])),
    crates: CRATE_COLOR, pace: PACE, unobtainables: vaultUnobtainables().map((d) => d.id),
    // What a number on a card says to somebody who plays ranked matches.
    ranked: RANKED_TIERS.map(({ name, min }) => ({ name, min })), placements: PLACEMENT_GAMES,
  };
}

// What the pages about what one has done need: ranks, the week's medals, and the small pictures of
// achievements and emblems. The client's drawings have no ellipses, so they are written as arcs.
const ELLIPSE = /<ellipse cx="([\d.]+)" cy="([\d.]+)" rx="([\d.]+)" ry="([\d.]+)"([^>]*)\/>/g;
const arcs = (_: string, cx: string, cy: string, rx: string, ry: string, rest: string): string =>
  `<path d="M${+cx - +rx} ${cy} A${rx} ${ry} 0 1 0 ${+cx + +rx} ${cy} A${rx} ${ry} 0 1 0 ${+cx - +rx} ${cy}Z"${rest}/>`;
const career = () => ({
  ranks: RANKED_TIERS, placement: PLACEMENT_GAMES, ready: READY_SEC, rematch: REMATCH_SEC, titleAt: SEASON_GAMES,
  worth: Object.entries(WORTH).map(([counts, words]) => ({ counts: +counts, words })),
  weekly: { limits: WEEKLY_MEDALS, medals: MEDAL_WORDS },
  // `var(--cut)` in them is what shows through.
  glyphs: Object.fromEntries(Object.entries(GLYPHS).map(([id, g]) => [id, g.replace(ELLIPSE, arcs)])),
  feats: Object.fromEntries(ACHIEVEMENTS.map((a) => [a.id, featGlyph(a.id)])),
});

// The training range: where everything is, who comes from where, what is painted on its signs, and the
// words and limits of its drills. A place is x, y, z; a box its two corners.
const at = (p: Vec3): number[] => [p.x, p.y, p.z];
const six = (b: AABB): number[] => [...at(b.min), ...at(b.max)];
const mark = (m: Mark) => ({ at: at(m.pos), yaw: m.yaw });

// A canvas that remembers what is painted on it: one picture after the other, each begun by its ground.
class Paper {
  readonly pictures: { color: string; shapes: object[] }[] = [];
  fillStyle = '';
  strokeStyle = '';
  lineWidth = 0;
  font = '';
  private spot = { x: 0, y: 0, k: 1 };
  private line: number[] = [];
  private readonly kept: { x: number; y: number; k: number }[] = [];
  getContext = () => this;
  save = () => void this.kept.push({ ...this.spot });
  restore = () => void (this.spot = this.kept.pop()!);
  translate(x: number, y: number) {
    this.spot = { ...this.spot, x: this.spot.x + x * this.spot.k, y: this.spot.y + y * this.spot.k };
  }
  scale = (k: number) => void (this.spot.k *= k);
  // The translation up to here is the picture's own place on the sheet.
  fillRect = () => void (this.pictures.push({ color: this.fillStyle, shapes: [] }), (this.spot = { x: 0, y: 0, k: 1 }));
  private add = (shape: object) => void this.pictures.at(-1)!.shapes.push(shape);
  fill = ({ d }: { d: string }) => void (d && this.add({ path: d, at: [this.spot.x, this.spot.y], scale: this.spot.k, color: this.fillStyle }));
  fillText = (words: string, x: number, y: number) => this.add({ words, at: [x, y], size: +/(\d+)px/.exec(this.font)![1], color: this.fillStyle });
  beginPath = () => void (this.line = []);
  moveTo = (...p: number[]) => void this.line.push(...p);
  lineTo = (...p: number[]) => void this.line.push(...p);
  stroke() {
    const [x, y, u, v] = this.line;
    const l = Math.hypot(u - x, v - y) / (this.lineWidth / 2);
    const [a, b] = [(v - y) / l, (x - u) / l];
    const r = (n: number) => Math.round(n * 100) / 100;
    this.add({ path: `M${r(x + a)} ${r(y + b)}L${r(u + a)} ${r(v + b)} ${r(u - a)} ${r(v - b)} ${r(x - a)} ${r(y - b)}z`, at: [0, 0], scale: 1, color: this.strokeStyle });
  }
}

function signs() {
  const sheets: Paper[] = [];
  Object.assign(globalThis, {
    document: { createElement: () => sheets[sheets.push(new Paper()) - 1] },
    Path2D: class { constructor(readonly d: string) {} },
  });
  const all = new Signs({ add() {} } as never, { robots: 3, moves: 'strafe', shoot: false, fast: false }) as unknown as Record<'gates' | 'signs', { id: string; at: Vec3; yaw: number; size: number; box: AABB }[]> & Pick<Signs, 'controls'>;
  const [painted, set] = sheets;
  const out = (list: (typeof all)['gates']) => list.map((s) => ({ id: s.id, at: at(s.at), yaw: s.yaw, size: s.size, box: six(s.box) }));
  const four = (moves: 'still' | 'strafe' | 'air' | 'mix', shoot: boolean, fast: boolean) => {
    all.controls({ robots: 0, moves, shoot, fast });
    return set.pictures.slice(-4);
  };
  const ids = [...new Set([...all.gates, ...all.signs].map((s) => s.id))];
  // (The fakes stay: this is the last of the content, and the process ends with it.)
  return {
    gates: out(all.gates), signs: out(all.signs),
    painted: Object.fromEntries(painted.pictures.map((p, i) => [ids[i], p])),
    // The words in `robots` are their number. `shoot` and `gun`: off and on.
    robots: four('still', false, false)[0],
    moves: Object.fromEntries((['still', 'strafe', 'air', 'mix'] as const).map((m) => [m, four(m, false, false)[1]])),
    shoot: [four('still', false, false)[2], four('still', true, false)[2]],
    gun: [four('still', false, false)[3], four('still', false, true)[3]],
  };
}

const training = () => {
  const zone = (z: { x0: number; x1: number; z0: number; z1: number; weight?: number; top?: number }) => ({ x0: z.x0, x1: z.x1, z0: z.z0, z1: z.z1, weight: z.weight ?? 0, top: z.top ?? 0 });
  const board = (b: { pos: Vec3; from: Vec3; size: number }) => ({ at: at(b.pos), from: at(b.from), size: b.size });
  const places = <T extends object, R>(list: T, f: (v: T[keyof T]) => R) => Object.fromEntries(Object.entries(list).map(([k, v]) => [k, f(v)]));
  // Each key of the first minute by the name of what it does.
  const named = new Proxy({} as never, { get: (_, name) => name });
  return {
    bots: BOTS.map((b) => b.name),
    levels: LEVELS,
    drills: drills.DRILLS.map((id) => ({ id, name: DRILL_NAME[id], limits: DRILL_LIMITS[id], color: DRILL_COLOR[id], symbol: SYMBOLS[id], second: SECOND[id] ?? '', seconds: drills.LENGTH[id as drills.AimDrill] ?? 0 })),
    warmup: drills.WARMUP,
    parts: PART, misses: WORD, robot: { head: HEAD, body: BODY },
    colors: RANGE_COLOR,
    bands: drills.BANDS,
    spots: drills.SPOTS.map((s) => ({ band: s.band, hide: at(s.hide), show: at(s.show), via: s.via ? at(s.via) : null, door: !!s.door })),
    ground: drills.GROUND.map(zone), sky: drills.SKY.map(zone), floors: drills.FLOORS.map(zone),
    ledges: drills.LEDGES.map((l) => ({ weight: l.weight, from: at(l.from), edge: at(l.edge), below: zone(l.below) })),
    low_walls: drills.LOW_WALLS.map((w) => ({ weight: w.weight, a: at(w.a), b: at(w.b) })),
    roam: { at: at(drills.ROAM_AT), zone: six(drills.ROAM_ZONE) },
    behind: { at: at(drills.BEHIND_AT), zone: six(drills.BEHIND_ZONE), ring: drills.RING.map(at) },
    hub: mark(HUB),
    range: { mark: mark(RANGE.mark), zone: six(RANGE.zone), cut: six(RANGE_BOX) },
    pit: [PIT.x0, PIT.z0, PIT.x1, PIT.z1],
    duel: { area: six(DUEL.area), spawns: DUEL.spawns.map(mark) },
    course: { start: mark(COURSE.start), line: six(COURSE.line), finish: six(COURSE.finish), gates: COURSE.gates.map((g) => ({ part: g.part, zone: six(g.box), back: at(g.back), low: g.low })) },
    first: {
      start: mark(FIRST.start), zone: six(FIRST.zone), robots: FIRST.robots.map(at), ring: at(FIRST.ring), goals: places(FIRST.goals, at), back: places(FIRST.back, at),
      boards: places(FIRST.boards, (b) => [b].flat().map(board)),
      cells: Object.fromEntries((['look', 'shoot', 'jump', 'boost', 'dash', 'go'] as const).map((s) => [s, cells(s, named).map((c) => ('path' in c ? { path: c.path } : { key: c.key }))])),
    },
    signs: signs(),
    weekly: { rules: week.TAPE_RULES, first: week.FIRST, passed: week.PASSED, turn: week.TURN.map((id, i) => { const w = week.weeklyOf(week.FIRST + i); return { id, drill: w.drill, rule: w.rule, level: w.level, limits: week.MEDALS[id] }; }) },
  };
};

export function exportContent(root: string): string {
  const look = looks();
  const content = {
    tiers: types.TIERS.map((id) => ({ id, ...types.TIER_META[id], buy: economy.BUY_PRICE[id] ?? null })),
    slots: types.ITEM_SLOTS.map((id) => ({
      id, label: SLOT_LABEL[id], short: SLOT_SHORT[id], entitled: types.ENTITLED_SLOTS.has(id), bare: DEFAULT_LOADOUT[id],
    })),
    items: ITEM_DEFS.map((d) => ({ ...d, season: seasonOf(d), look: look[d.id] ?? null })),
    qualities: Object.entries(types.QUALITY_LABEL).map(([id, label]) => ({ id, label, tone: qualityTone(id as types.Quality) })),
    effects: types.UNUSUAL_EFFECTS,
    sheens: types.KS_SHEENS,
    streakEffects: types.KS_EFFECTS,
    ranks: types.STRANGE_RANKS,
    origins: ORIGIN_LABEL,
    cases: types.CASES.map((c) => ({ ...c, pool: casePoolFor(c.slots).map((d) => d.id) })),
    seasons: types.SEASONS,
    season: types.CURRENT_SEASON,
    market: types.MARKET,
    trade: types.TRADE,
    // Every constant of economy-numbers.ts under its own name. Its functions are in `road` and `feats`.
    economy: Object.fromEntries(Object.entries(economy).filter(([, v]) => typeof v !== 'function')),
    meter: METER,
    levels: { max: MAX_LEVEL, base: XP_LEVEL_BASE, step: XP_LEVEL_STEP, total: Array.from({ length: MAX_LEVEL + 1 }, (_, n) => totalXpForLevel(n)) },
    road: CAREER_ROAD,
    feats: {
      cats: FEAT_CATS, tiers: FEAT_TIER_LABEL, pins: PIN_MAX, rarityFrom: RARITY_MIN_PLAYERS, tour: TOUR,
      all: ACHIEVEMENTS.map((a) => ({ ...a, credits: featCredits(a), cases: featCases(a), hall: needsHall(a), bots: onBots(a) })),
    },
    earnedRanks: EARNED_RANKS,
    challenges: { daily: DAILY_CHALLENGES, weekly: WEEKLY_CHALLENGES },
    shelf: TOP_SHELF,
    announcers: ANNOUNCER_PACK_COSMETICS,
    card: { stats: CARD_STATS.map((s) => ({ key: s.key, label: s.label, name: statName(s.label) })), most: MAX_CARD_STATS, first: DEFAULT_CARD_STATS, floor: BOARD_FLOOR },
    letters: LETTER_GO,
    news: WHATS_NEW,
    // For each mode the maps for 1 to 8 people.
    pools: Object.fromEntries(['ffa', 'tdm', 'hill', 'duel'].map((mode) => [mode, Array.from({ length: 8 }, (_, i) => mapPoolForMode(mode, i + 1))])),
    shop: shop(),
    people: people(),
    casino: casinoContent(),
    career: career(),
    settings: settingsContent(),
    training: training(),
    plaza: plazaContent(),
  };
  const text = JSON.stringify(content);
  writeFileSync(join(root, 'assets/content.json'), text);
  return `${content.items.length} items, ${content.feats.all.length} achievements, ${(text.length / 1e3).toFixed(0)} kB`;
}
