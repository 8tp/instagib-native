// What tester and pal have. Run by run.mjs in the web game's folder, with DATA_DIR set.
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const web = (file: string) => import(pathToFileURL(resolve(file)).href);
const db = await web('server/db.ts');
const { sqlite } = await web('server/sqlite.ts');
const economy = await web('server/economy.ts');
const { friendAction } = await web('server/friends.ts');
const { createOffer } = await web('server/trades.ts');
const { listItem } = await web('server/market.ts');
const { sendLetter } = await web('server/letters.ts');
const { ITEM_DEFS } = await web('src/game/items/catalog.ts');
const { UNUSUAL_EFFECTS, KS_SHEENS, KS_EFFECTS, slotAllows } = await web('src/game/items/types.ts');

const DAY = 86_400_000;
const now = Date.now();
const id = (name: string): string => db.findUserByName(name).id;
const defs: { id: string; slot: string }[] = ITEM_DEFS;

for (const name of ['tester', 'pal']) {
  const me = id(name);
  sqlite.prepare('UPDATE instagib_users SET created_at = ? WHERE id = ?').run(now - 60 * DAY, me);
  for (let n = 0; n < 24; n++) {
    db.recordMatch({
      playerId: me, userName: name, kills: 14 + (n % 9), deaths: 8 + (n % 5), wins: n % 3 === 0 ? 1 : 0, bestStreak: 3 + (n % 6),
      headshots: 4 + (n % 4), shotsFired: 60, shotsHit: 24 + (n % 9), accuracy: 0.4 + (n % 9) / 100, offline: false,
      now: now - (24 - n) * 8 * 3_600_000, place: 1 + (n % 4), players: 8, finished: true, presentMs: 300_000, matchMs: 300_000,
    });
  }
  sqlite.prepare('UPDATE instagib_stats SET total_xp = total_xp + 180000 WHERE player_id = ?').run(me);
  const granted = economy.adminGrant('town', me, 1_000_000, 50);
  if (!granted.ok) throw new Error(granted.error);
  let made = 0;
  defs.forEach((d, i) => {
    const quality: string[] = [], attrs: Record<string, unknown> = {};
    const may = (q: string): boolean => slotAllows(d.slot, q);
    if (i % 7 === 0 && may('unusual')) { quality.push('unusual'); attrs.effect = UNUSUAL_EFFECTS[i % UNUSUAL_EFFECTS.length].id; }
    if (i % 5 === 1 && may('strange')) { quality.push('strange'); attrs.kills = i * 37; }
    if (i % 11 === 2 && may('professional')) { quality.push('professional'); attrs.sheen = KS_SHEENS[i % KS_SHEENS.length].id; attrs.ksEffect = KS_EFFECTS[i % KS_EFFECTS.length].id; }
    if (i % 13 === 3 && may('festive')) { quality.push('festive'); attrs.festive = true; }
    const r = economy.adminMint('town', { player: me, def: d.id, quality, attrs });
    if (r.ok) made += r.items.length;
  });
  console.log(`${name}: ${made} things`);
}
const [tester, pal] = [id('tester'), id('pal')];
const say = (what: string, r: { ok: boolean; error?: string }) => { if (!r.ok) console.log(`${what}: ${r.error}`); };

say('friends', friendAction(tester, 'add', 'pal'));
say('friends', friendAction(pal, 'accept', 'tester'));
const others = sqlite.prepare(`SELECT id, username FROM instagib_users WHERE is_guest = 0 AND id NOT IN (?, ?) ORDER BY created_at LIMIT 12`).all(tester, pal) as { id: string; username: string }[];
others.forEach((o, i) => {
  if (i < 6) friendAction(tester, 'add', o.username);
  if (i < 3) friendAction(o.id, 'accept', 'tester');
  if (i >= 6 && i < 9) friendAction(o.id, 'add', 'tester');
});

const free = (who: string): string[] => economy.publicInventory(who).map((i: { uid: string }) => i.uid);
const [mine, theirs] = [free(tester), free(pal)];
say('offer', createOffer(pal, { to: 'tester', giveItems: theirs.slice(0, 2), giveCredits: 300, getItems: mine.slice(3, 4), getCredits: 0, note: 'my two for that one?' }));
say('offer', createOffer(pal, { to: 'tester', giveItems: theirs.slice(5, 6), giveCredits: 0, getItems: [], getCredits: 400, note: '' }));
say('offer', createOffer(tester, { to: 'pal', giveItems: mine.slice(10, 12), giveCredits: 0, getItems: theirs.slice(20, 21), getCredits: 0, note: 'deal?' }));
for (const i of [30, 31, 32]) say('listing', listItem(tester, mine[i], 5000 + i * 10));
for (let i = 40; i < 60; i++) say('listing', listItem(pal, theirs[i], 900 * (1 + (i % 9))));

say('letter', sendLetter('town', { to: 'one', playerId: tester, title: 'Welcome to the town', body: 'Everybody here is made up. The coins are, too.', reward: { credits: 250 } }));
say('letter', sendLetter('town', { to: 'one', playerId: tester, title: 'Nothing attached', body: 'Just a letter with several lines.\n\nThis is the second one, and it is long enough to need a second line on most screens, which is what it is for.' }));
process.exit(0);
