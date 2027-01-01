// What the web game's own code makes of sticks, codes and enemies, for tests/web.rs. Again after it has
// changed there:
//   cd <web game> && npx tsx <here>/crates/pads/tests/web.mts > <here>/crates/pads/tests/web.json
import { pathToFileURL } from 'node:url';
const at = (f: string) => import(pathToFileURL(`${process.cwd()}/src/${f}.ts`).href);
const { curveAt, stickLook, stickState, cleanStick } = await at('game/stick-look');
const { walk, Rest } = await at('pad/look');
const { Assist } = await at('pad/assist');
const { cleanPad, encodePad, savePad, padSettings, bindTo, DEFAULT_BINDS, lastKind } = await at('pad/settings');
const { encodePosTick } = await at('game/netcodec');

let seed = 7;
const roll = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const between = (a: number, b: number) => a + (b - a) * roll();
const short = (v: number) => Number(v.toPrecision(10));

const curves = [[0.3, 0.7], [0.11, 0.53], [0.03, 0.34], [0.17, 0.83], [0, 0], [0, 1], [1, 1], [0.5, 0.5]].map((c) => ({ c, at: Array.from({ length: 21 }, (_, i) => short(curveAt(c, i / 20))) }));

const sticks = [{}, { dead: 0, full: 1, curve: [0.3, 0.7], edgeWait: 0.1, edgeRise: 0 }, { turn: 60, tilt: 480, invert: true, edge: 300, edgeRise: 1, zoom: 0.2 }].map((saved) => {
  const s = cleanStick(saved);
  const st = stickState();
  const looks = Array.from({ length: 40 }, (_, i) => {
    const far = i % 20 < 10 ? 1 : between(0, 1);
    const way = between(0, 7);
    const [x, y, zoom, dt] = [Math.cos(way) * far, Math.sin(way) * far, i % 3 ? 0 : roll(), between(0.002, 0.03)].map(short);
    stickLook(st, x, y, s, zoom, dt);
    return [x, y, zoom, dt, st.yaw, st.pitch].map(short);
  });
  return { saved, looks };
});

const walks = Array.from({ length: 30 }, () => {
  const [x, y] = [short(between(-1, 1)), short(between(-1, 1))];
  const out = { x: 0, y: 0 };
  walk(x, y, 0.12, out);
  return [x, y, short(out.x), short(out.y)];
});

const rest = new Rest();
const rests = Array.from({ length: 130 }, (_, i) => {
  const [x, y] = [0.05 + between(-0.003, 0.003) + (i === 60 ? 0.5 : 0), -0.02 + between(-0.003, 0.003)].map(short);
  rest.see(x, y, 0.02);
  return [x, y, rest.x, rest.y];
});

// Three people run around in front of somebody who turns after them.
const helps = [{ pull: 0.2, slow: 0 }, { pull: 0.4, slow: 0.25 }].map((strength) => {
  const a = new Assist();
  const people = [0, 1, 2].map((i) => ({ id: `${i}`, x: between(-4, 4), y: 0, z: -between(6, 40), vx: between(-6, 6), vy: 0 }));
  let [yaw, pitch] = [0, 0];
  const frames = Array.from({ length: 180 }, (_, n) => {
    const dt = short(n % 50 === 49 ? 0.04 : between(0.004, 0.017));
    for (const p of people) {
      p.x = short(p.x + p.vx * dt);
      if (Math.abs(p.x) > 5) p.vx = -Math.sign(p.x) * Math.abs(p.vx);
      p.y = short(Math.max(0, 1.2 * Math.sin(n / 20 + Number(p.id))));
    }
    const gone = n % 90 > 80 ? 1 : -1;
    const marks = people.filter((p) => Number(p.id) !== gone).map(({ id, x, y, z }) => ({ id, x, y, z }));
    const close = people[Math.floor(n / 80)];
    yaw = short(Math.atan2(-close.x, -close.z) + (n % 30 < 20 ? 0 : 0.03) * Math.sin(n));
    pitch = short(-0.05 + 0.02 * Math.sin(n / 9));
    const hidden = n % 70 > 60 ? close.id : '';
    const [right, down, aim, walked] = [between(-0.01, 0.01), between(-0.01, 0.01), n % 25 < 5 ? 0 : roll(), n % 3 ? 0 : roll()].map(short);
    const near = { eye: { x: 0, y: 1.6, z: 0 }, yaw, pitch, marks, n: marks.length, strength, sees: (m: { id: string }) => m.id !== hidden };
    a.step(near, right, down, aim, walked, dt);
    return { dt, marks: marks.map((m) => [Number(m.id), m.x, m.y, m.z]), yaw, pitch, hidden: hidden === '' ? -1 : Number(hidden), stick: [right, down, aim, walked], out: [short(a.yaw), short(a.pitch)] };
  });
  return { strength, frames };
});

const setups = [
  {}, null, 5, { dead: -3, full: 9, turn: 'x', tilt: 1e9, curve: [0.9, 0.2], trigger: 0.5, symbols: 'nintendo', gyroWhen: 'hold', gyro: true },
  { binds: { fire: ['a', 'a'], jump: ['a', 'rt'], nope: ['x', ''], zoom: 'ls' }, rumble: false },
  { binds: { fire: ['home', ''], pause: ['', ''] }, curve: [0.2], deadMove: 0.2 },
].map((saved) => {
  const clean = cleanPad(saved);
  const code = encodePad(clean);
  return { saved, clean, less: JSON.parse(Buffer.from(code.slice(4), 'base64url').toString()), code };
});

const old = { turn: 300, binds: { ...DEFAULT_BINDS, fire: ['rb', ''], dash: ['rt', 'b'] } };
const saves = [
  { saved: null, kind: 'xbox', next: { turn: 300 } },
  { saved: null, kind: 'edge', next: null },
  { saved: old, kind: 'xbox', next: { turn: 200 } },
  { saved: old, kind: 'edge', next: null },
  { saved: { by: { xbox: { turn: 90 }, edge: { dead: 0.2 } }, last: 'edge' }, kind: 'xbox', next: null },
  { saved: { by: { xbox: { turn: 90 }, edge: { dead: 0.2 } }, last: 'edge' }, kind: 'nintendo', next: { rumble: false } },
].map(({ saved, kind, next }) => {
  const to = savePad(saved ?? undefined, kind, next && cleanPad(next)) ?? null;
  return { saved, kind, next, to, last: lastKind(saved), turn: padSettings(to ?? undefined, 'playstation').turn };
});

let binds = DEFAULT_BINDS;
const moves = ([['fire', 0, 'a'], ['jump', 1, 'x'], ['center', 0, ''], ['zoom', 1, 'ls'], ['pause', 0, 'rb']] as const).map(([does, slot, button]) => {
  const r = bindTo(binds, does, slot, button);
  binds = r.binds;
  return { does, slot, button, binds, moved: r.moved };
});

const samples = [[0.5, -0.25, 0.016, 0.3, false], [1, -1, 0.5, 1, true], [-0.00001, 0.33333, 0.01049, 0.5, false]].map(([x, y, took, zoom, level]) => {
  const bytes = encodePosTick(1, 2, 3, 0, 0, 9, 0, { x, y, took, zoom, level } as never);
  return { s: [x, y, took, zoom], level, bytes: [...bytes.slice(26)] };
});

console.log(JSON.stringify({ curves, sticks, walks, rests, helps, setups, saves, moves, samples }));
