// What pages and the game show together, and both have to know: where the row of the results stands on
// each map, how wide and how high, and how long what the Locker plays over the window goes on.
import { readFileSync, writeFileSync } from 'node:fs';
import * as THREE from 'three';
import { createCombatant } from '@web/game/character-anim';
import { prepareBody } from '@web/game/character/body';
import { BODY_IDS } from '@web/game/character/robots/registry';
import { EMOTES } from '@web/game/cosmetics';
import { emoteClip } from '@web/game/emotes';
import { HAT_SPECS } from '@web/game/wearables/hats';
import { WornGear } from '@web/game/wearables/index';
import { SPOTS } from '@web/screens/results/spots';
import * as row from '@web/screens/results/row-stage';
import * as rules from '@web/screens/results/rules';

const five = (v: number) => Number(v.toFixed(5));
const stage = row as unknown as { TONES: Record<string, string>; BEST: Record<string, number>; CLAP_STEP: number; INK: string; REST_HEAD: number; HAND: number };
const own = rules as unknown as { BETWEEN_TEAMS: number; MINE_NEARER: number; HALF_W: number; widths(n: number): [number, number] };

// What the row stands in, as its stage makes it. Nobody is on it.
function lamps() {
  const host = { world: new THREE.Scene(), camera: new THREE.PerspectiveCamera(), effects: { warm() {}, dispose() {} }, low: true, bloom: 0.1, overlay() {}, warm: async () => {}, hold() {} };
  host.world.environmentIntensity = 0;
  const made = new row.RowStage(host as unknown as row.RowHost, SPOTS.containeryard, { kind: 'ffa', spots: [], best: 1, won: null, sides: null });
  const light = <T extends THREE.Light>(kind: new () => T, nth = 0) => made.scene.children.filter((c) => c instanceof kind)[nth] as T;
  const color = (c: THREE.Color, k: number) => [c.r, c.g, c.b].map((v) => five(v * k));
  const hemi = light(THREE.HemisphereLight);
  const [key, rim] = [light(THREE.DirectionalLight), light(THREE.DirectionalLight, 1)];
  const at = (o: THREE.Object3D) => o.position.clone().sub(new THREE.Vector3(...SPOTS.containeryard.at));
  return {
    sky: color(hemi.color, hemi.intensity), ground: color(hemi.groundColor, hemi.intensity), around: made.scene.environmentIntensity,
    key: color(key.color, key.intensity), key_to: at(key.target).toArray().map(five),
    rim: color(rim.color, rim.intensity), rim_way: at(rim).sub(at(rim.target)).toArray().map(five),
  };
}

// How high each hat is over the floor, on each robot that stands.
async function tops() {
  for (const body of BODY_IDS) await prepareBody(body);
  const all: [string, number[]][] = [];
  for (const id of Object.keys(HAT_SPECS)) {
    const four: number[] = [];
    for (const body of BODY_IDS) {
      const { character } = createCombatant();
      await character.setBody(body);
      const gear = new WornGear(character, { close: true });
      gear.setLook('hat', { d: id });
      four.push(Number(gear.headTopY().toFixed(3)));
    }
    all.push([id, four]);
  }
  return Object.fromEntries(all);
}

const who = (i: number, teams: boolean) => ({ id: `p${i}`, name: `p${i}`, me: i === 1, bot: false, side: teams ? i % 2 : null, kills: 20 - i, deaths: 0, look: { color: '#fff', items: {} } }) as unknown as rules.Who;

/** A number that only a file with a page in it has. */
export function told(file: string, name: string): number {
  const found = readFileSync(file, 'utf8').match(new RegExp(`const ${name} = ([\\d.]+);`));
  if (!found) throw new Error(`${file} no longer has ${name}`);
  return Number(found[1]);
}

export async function exportStaged(root: string, web: string): Promise<string> {
  const said = {
    // Seconds.
    films: { parting: told(`${web}/src/ui/kill-screen.tsx`, 'KILL_SCREEN_SEC') + told(`${web}/src/screens/PartingFilm.tsx`, 'AFTER_SEC') },
    row: {
      eye: rules.EYE,
      look_up: five(rules.LOOK_UP),
      half: [five(Math.tan((21 * Math.PI) / 180)), five(own.HALF_W)],
      dist: rules.DIST,
      mine_nearer: own.MINE_NEARER,
      between_teams: own.BETWEEN_TEAMS,
      widths: Array.from({ length: rules.MAX }, (_, i) => own.widths(i + 1)),
      foot: rules.FOOT,
      rise: rules.RISE,
      lamps: lamps(),
      tones: stage.TONES,
      ink: stage.INK,
      clap_step: stage.CLAP_STEP,
      rest_head: stage.REST_HEAD,
      hand: stage.HAND,
      tops: await tops(),
      // When a taunt looks most like itself.
      best: Object.fromEntries(EMOTES.map((e) => [e.id, five(stage.BEST[e.kind] ?? emoteClip(e.kind).duration * 0.4)])),
      spots: Object.fromEntries(Object.entries(SPOTS).map(([id, s]) => [id, { at: s.at, yaw: five(s.yaw), exposure: s.exposure ?? 0.72, key: s.key ?? [-4.2, 7, 7.5] }])),
    },
  };
  const rows = [1, 2, 3, 5, 8].flatMap((n) => [false, true].map((teams) => {
    const r = rules.rowOf({ kind: teams ? 'teams' : 'ffa', players: Array.from({ length: n }, (_, i) => who(i, teams)) });
    return { teams, spots: r.spots.map((s) => ({ me: s.who.me, side: s.who.side, x: five(s.x), d: five(s.d), w: s.w })) };
  }));
  const seen = [16 / 9, 1.6, 1.25, 2.4].map((aspect) => ({
    aspect, fov: five(rules.lensFov(aspect)),
    points: ([[0, 0, 7.7], [-4.1, 1.44, 7.7], [3.3, 2.9, 7.42]] as const).map(([x, y, d]) => { const p = rules.project(x, y, d, aspect); return [x, y, d, five(p.x), five(p.y)]; }),
  }));
  writeFileSync(`${root}/crates/shell/src/staged.json`, `${JSON.stringify(said, null, 1).replace(/\[[^[\]{}]*\]/g, (list) => list.replace(/\s+/g, ' '))}\n`);
  writeFileSync(`${root}/crates/shell/tests/staged.json`, JSON.stringify({ rows, seen }));
  return `${Object.keys(SPOTS).length} maps`;
}
