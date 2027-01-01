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
import * as economy from '@web/game/economy-numbers';
import { FREE_COLORS } from '@web/game/free-colors';
import { CARS } from '@web/game/hub/cars';
import { DEFAULT_LOADOUT, ITEM_DEFS, casePoolFor, seasonOf } from '@web/game/items/catalog';
import { mapPoolForMode } from '@web/game/arena-data';
import * as types from '@web/game/items/types';
import { LETTER_GO } from '@web/game/letters';
import { CAREER_ROAD, MAX_LEVEL, XP_LEVEL_BASE, XP_LEVEL_STEP, totalXpForLevel } from '@web/game/progression';
import { TOP_SHELF } from '@web/game/top-shelf';
import { WHATS_NEW } from '@web/game/whats-new';
import { ORIGIN_LABEL, SLOT_LABEL, SLOT_SHORT, qualityTone } from '@web/economy/display';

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
  };
  const text = JSON.stringify(content);
  writeFileSync(join(root, 'assets/content.json'), text);
  return `${content.items.length} items, ${content.feats.all.length} achievements, ${(text.length / 1e3).toFixed(0)} kB`;
}
