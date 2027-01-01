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
  };
  const text = JSON.stringify(content);
  writeFileSync(join(root, 'assets/content.json'), text);
  return `${content.items.length} items, ${content.feats.all.length} achievements, ${(text.length / 1e3).toFixed(0)} kB`;
}
