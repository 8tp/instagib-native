// The two made-up people of the web's own lab (?uilab=plaza), their things and their battles: for the
// pictures and the tests of crates/plaza.
import { writeFileSync } from 'node:fs';
import { HUB_MAP, HUB_TRADE } from '@web/game/hub/protocol';
import { HUB_BATTLE, type HubServerMessage } from '@web/game/hub/protocol';
import type { HubBattle } from '@web/game/hub/battle-talk';
import { mapById } from '@web/game/arena-map-data';
import { madeUpBattle } from '@web/screens/lab/battle-sample';
import { MANY, MINE, THEIRS, THEM, YOU, YOUR_CARD } from '@web/screens/lab/plaza-sample';
import { factsOf } from '@web/screens/plaza/facts';

const START = 1_767_200_000_000; // ms: the clock of every battle here

// What the made-up server of a battle says, from its first word on; `say` is what we do about it.
function battle(want: string, still: number | null, say: object[] = []): { at: number; said: HubServerMessage }[] {
  let now = START;
  const queue: { at: number; f: () => void }[] = [];
  const g = globalThis as unknown as { window: object; Date: { now: () => number } };
  const [win, clock] = [g.window, Date.now];
  g.window = { setTimeout: (f: () => void, ms: number) => queue.push({ at: now + ms, f }), clearTimeout: () => {} };
  Date.now = () => now;
  const said: { at: number; said: HubServerMessage }[] = [];
  let take: (m: object) => void = () => {};
  const line = { plug: (f: (m: object) => void) => { take = f; }, hear: (m: HubServerMessage) => said.push({ at: now - START, said: m }), unplug: () => {} };
  madeUpBattle(want, line as unknown as HubBattle, still);
  say.forEach((m) => take(m));
  for (let next = queue.sort((a, b) => a.at - b.at).shift(); next; next = queue.sort((a, b) => a.at - b.at).shift()) {
    now = next.at;
    next.f();
  }
  [g.window, Date.now] = [win, clock];
  return said;
}

export async function exportSample(root: string): Promise<string> {
  const all = [...Object.values(MINE), ...Object.values(THEIRS), ...MANY];
  const facts = Object.fromEntries(await Promise.all(all.map(async (i) => [i.uid, await factsOf(i.uid)])));
  const battles = {
    battle: battle('battle', null), in: battle('battle-in', null), no: battle('battle-no', null), new: battle('battle-new', null),
    agreed: battle('battle-in', null, [{ type: 'hub-battle-agree' }]),
    show: battle('battle-show', null), won: battle('battle-won', null), lost: battle('battle-lost', null), even: battle('battle-even', null), long: battle('battle-show-5-long', null),
  };
  const sample = {
    start: START, trade: HUB_TRADE, battle: HUB_BATTLE, mine: MINE, theirs: THEIRS, many: MANY, facts, you: { name: YOU.name, looks: YOU.look.items, card: YOUR_CARD },
    them: { id: THEM.id, name: THEM.name, looks: THEM.looks, card: THEM.card }, battles, locals: (mapById(HUB_MAP).hub?.residents ?? []).length,
  };
  const text = JSON.stringify(sample);
  writeFileSync(`${root}/crates/plaza/examples/show/sample.json`, text);
  return `${(text.length / 1e3).toFixed(0)} kB of made-up trades`;
}
