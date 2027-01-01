// What the Drive-in is made of in numbers and words: its places, who lives there and what they do all
// day, how people stand, the rules of asking, trading and battling. `plazaContent` is its part of
// assets/content.json. What is drawn there comes from plaza.ts.
import { GAME_NAMES } from '@web/game/casino/names';
import { emoteClip, type AnyEmoteKind } from '@web/game/emotes';
import type { Clip } from '@web/game/character/clip';
import { CAR_KINDS, SHOW } from '@web/game/hub/car-bodies';
import { carShape } from '@web/game/hub/car-paint';
import { CARS, DEFAULT_CAR } from '@web/game/hub/cars';
import { Day, GREETING, WATCHING, type Motion } from '@web/game/hub/habits';
import { ARMS_UP, LETS_GO, SHAKE, SHRUGS } from '@web/game/hub/pair-poses';
import type { Habit } from '@web/game/hub/plan';
import type { HubSpot, Sign } from '@web/game/hub/places';
import * as hub from '@web/game/hub/protocol';
import { DROP_EFFECTS, DROP_KS_EFFECTS, KS_SHEENS } from '@web/game/items/types';
import { PLAZA, SPOTS } from '@web/game/maps/plaza';
import { MODES } from '@web/screens/match/modes';
import { MAPS } from '@web/game/map';
import type { AABB, Vec3 } from '@web/game/types';

const at = (p: Vec3) => [p.x, p.y, p.z];
const box = (b: AABB) => ({ min: at(b.min), max: at(b.max) });
const spot = (s: HubSpot) => ({ at: at(s), yaw: s.yaw });
const sign = (s: Sign) => ({ ...spot(s), w: s.w, h: s.h });

export const HABITS: readonly Habit[] = ['sweep', 'stroll', 'dance', 'tea', 'rail', 'wall', 'deal', 'sit'];
export const POSES = ['trade', 'handshake', 'won', 'lost', 'claps', 'even', 'seat', 'seat-play', 'seat-win', 'seat-cheer', 'board', 'board-play', 'board-win', 'board-cheer'];

// Every motion and every clip once, in the order they are first met: by number in both files.
export function folk() {
  const clips: Clip[] = [], motions: Motion[] = [];
  const numberOf = <T>(list: T[], one: T): number => {
    const i = list.indexOf(one);
    return i < 0 ? list.push(one) - 1 : i;
  };
  const motion = (m: Motion) => numberOf(motions, m);
  const days = PLAZA.hub!.residents.map((r) => (new Day(r) as unknown as { steps: { from: Vec3; to: Vec3; yaw: number; turn: number; sec: number; motion: Motion }[] }).steps
    .map((s) => ({ from: at(s.from), to: at(s.to), yaw: s.yaw, turn: s.turn, sec: s.sec, motion: motion(s.motion) })));
  const greeting = HABITS.map((h) => motion(GREETING[h]()));
  const watching = HABITS.map((h) => {
    const { go, stand, glad, clap } = WATCHING[h]();
    return { go: motion(go), stand: motion(stand), glad: motion(glad), clap: motion(clap) };
  });
  const told = motions.map((m) => ({
    legs: !!m.legs, always: m.always.map((c) => numberOf(clips, c)), once: m.once ? numberOf(clips, m.once) : null, look: !!m.look, broom: m.broom ?? null,
  }));
  return { clips, motions: told, days, greeting, watching };
}

const secs = Object.fromEntries(POSES.map((p) => [p, emoteClip(p as AnyEmoteKind).duration]));

export function plazaContent(): object {
  const { motions, days, greeting, watching } = folk();
  const h = PLAZA.hub!;
  const ms = ({ stalls: _, ...rest }: Record<string, unknown>) => rest;
  return {
    name: hub.HUB_NAME, map: hub.HUB_MAP, mode: hub.HUB_MODE,
    hub: ms(hub.HUB), ask: hub.HUB_ASK, trade: hub.HUB_TRADE, corner: hub.HUB_CORNER, battle: hub.HUB_BATTLE, cars: hub.HUB_CARS,
    phrases: hub.HUB_PHRASES, requests: hub.HUB_REQUESTS,
    garage: CARS, firstCar: DEFAULT_CAR,
    market: { spots: SPOTS.map(({ x, z, nose }) => ({ x, z, nose })), show: SHOW, signs: Object.fromEntries(CAR_KINDS.map((id) => [id, carShape(id, false).sign])) },
    called: { games: GAME_NAMES, modes: Object.fromEntries(Object.entries(MODES).map(([id, m]) => [id, m[1]])), maps: Object.fromEntries(MAPS.map((m) => [m.id, m.map.name])) },
    poses: { armsUpMs: ARMS_UP, letsGo: LETS_GO, shrugs: SHRUGS, shakeApart: SHAKE.apart, meet: SHAKE.meet, seconds: secs, loops: POSES.filter((p) => emoteClip(p as AnyEmoteKind).loop) },
    motions, greeting, watching,
    drops: { effects: DROP_EFFECTS.map((e) => e.id), taunts: DROP_EFFECTS.filter((e) => e.taunt).map((e) => e.id), sheens: KS_SHEENS.map((s) => s.id), streaks: DROP_KS_EFFECTS.map((e) => e.id) },
    places: {
      look: at(h.look!),
      stalls: h.stalls.map(spot),
      statues: { weekly: spot(h.statues.weekly), ranked: spot(h.statues.ranked), kills: spot(h.statues.kills) },
      board: sign(h.board),
      course: { start: box(h.course!.start), gates: h.course!.gates.map(box), finish: box(h.course!.finish), medals: h.course!.medals },
      secrets: h.secrets.map((s) => ({ id: s.id, area: box(s.box) })),
      seats: h.seats!.map((s) => ({ ...spot(s), game: s.game, stand: !!s.stand, screen: s.screen ? sign(s.screen) : null, lamp: s.lamp ? at(s.lamp) : null })),
      casino: {
        pots: h.casino!.pots.map((p) => ({ ...sign(p), game: p.game })), most: sign(h.casino!.most!), board: sign(h.casino!.board), fountain: at(h.casino!.fountain),
        room: box(h.casino!.room), shutters: h.casino!.shutters.map(box),
      },
      residents: h.residents.map((r, i) => ({ name: r.name, looks: r.looks, habit: r.habit, day: days[i] })),
    },
  };
}
