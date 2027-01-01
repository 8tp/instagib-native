// What the web game's own code makes of settings, themes and the colours of maps, for the tests beside this.
// Again after it has changed there:
//   cd <web game> && npx tsx <here>/crates/app/src/settings/from-web.mts > <here>/crates/app/src/settings/from-web.json
import { pathToFileURL } from 'node:url';
(globalThis as { window?: unknown }).window = undefined;
const at = (f: string) => import(pathToFileURL(`${process.cwd()}/src/${f}.ts`).href);
const { decodeSettings, DEFAULT_SETTINGS } = await at('settings/codec');
const { encodeTheme, decodeTheme, hudVars, cleanName, HUD_READY } = await at('screens/match/theme');
const { fairOwn, FLAT_READY } = await at('game/world/flat-sets');
const { sidesOf } = await at('game/world/flat-mix');
const code = (v: unknown) => `IGS-${btoa(JSON.stringify(v)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')}`;

const own = { id: 'own-1', name: 'Mine', bg: '#123456', text: '#abcdef', mark: null, opacity: 55 };
const settings = [
  {},
  DEFAULT_SETTINGS,
  { sensitivity: 1.37, dpi: 1600, lookUp: 'down', names: 'near', killFeed: 'off', push: 'off', otherShots: 'less', killFx: 'less', hitSound: 'bell', hitMark: 'ring', hitColor: '#00e5ff', gunSide: 'left', gunSize: 9, beamGlow: 0.5, hideChat: true, lowSpec: true, showFps: true, showSpeed: true, killBadge: 'low' },
  { names: 'off', hudTheme: 'own-1', hudThemes: [own, { ...own, id: 'nope' }, { ...own, bg: 'red', id: 'own-2' }], mapStyle: 'flat', mapColors: 'own', mapOwn: { walls: '#112233', floor: '#445566', ceiling: '#778899', details: '#aabbcc' }, mapLight: 0.3, music: 'menu', musicVolume: 3 },
  { keybinds: { forward: 'ArrowUp', jump: 'KeyW', fire: 'KeyQ', fireAlt: 'Mouse0', restart: 'KeyT', taunt: '' }, crosshair: { style: 'circle', color: '#ffffff', gap: 9 }, viewmodelOffset: { x: 0.1 } },
  { gfxAuto: true, lowSpec: true, bloom: false, resolutionScale: 0.5, enemyOutline: false, enemyOutlineWidth: 2, pad: { by: { xbox: { turn: 300 } }, last: 'xbox' }, somethingNew: { from: 2030 } },
  { enemyOutline: false, outlineOffered: true, enemyOutlineWidth: 3.3, announcerPack: 'kuon', announcerEnabled: false },
].map((s) => ({ code: code(s), full: decodeSettings(code(s)) }));

const robots = ['#99df2c', '#241630', '#5a86b0'];
const themes = [...HUD_READY, { name: '  Ünder​ the  sea of stars ', bg: '#808080', text: '#818181', mark: '#ff0000', opacity: 50 }, { name: 'x', bg: '#ffffff', text: '#fafafa', mark: null, opacity: 3 }]
  .map((t) => ({ t, clean: cleanName(t.name), code: encodeTheme(t), back: decodeTheme(encodeTheme(t)), vars: robots.map((r) => [r, hudVars(t, r)]) }));

const flats = [
  [{ walls: '#00ff00', floor: '#00ee00', ceiling: '#000000', details: '#ffffff' }, {}],
  [{ walls: '#ffffff', floor: '#ffffff', ceiling: '#ffffff', details: '#123456' }, { enemyOutline: false }],
  [{ walls: '#0000ff', floor: '#101010', ceiling: '#ff0000', details: '#00ff00' }, { enemyOutlineColor: '#ffe100', enemyBright: true, enemyColor: '#00e5ff' }],
  ...FLAT_READY.map((f: object) => [f, {}]),
].map(([c, seen]: [never, never]) => ({ c, seen, fair: fairOwn(c, seen), sides: sidesOf(c) }));

console.log(JSON.stringify({ settings, themes, flats }));
