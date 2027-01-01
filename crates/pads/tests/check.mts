// Does the server believe our stick? It runs the web game's own check over matches that our hands played.
//   SAID=/tmp/said.json cargo test -p ig-pads --lib a_match_for -- --ignored
//   cd <web game> && SAID=/tmp/said.json npx tsx <here>/crates/pads/tests/check.mts
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const at = (f: string) => import(pathToFileURL(`${process.cwd()}/${f}.ts`).href);
const { StickCheck } = await at('server/stick-check');
const { PULL } = await at('src/game/pull');
for (const { fps, stick, looks } of JSON.parse(readFileSync(process.env.SAID!, 'utf8'))) {
  const check = new StickCheck();
  check.fresh(PULL);
  check.set(stick);
  for (const [tick, yaw, pitch, s, ticks] of looks) {
    const sample = s && { x: Math.round(s[0] * 32767) / 32767, y: Math.round(s[1] * 32767) / 32767, took: Math.round(s[2] * 1e5) / 1e5, zoom: Math.round(s[3] * 255) / 255, level: s[4] };
    check.look(tick, Math.atan2(Math.sin(yaw), Math.cos(yaw)), pitch, sample, (10 / 12), ticks > 1);
  }
  console.log(`${fps} frames: ${looks.length} looks, ${check.rounds} rounds, the worst had ${(check.worst * 100).toFixed(1)} % left over, ${check.out ? 'NOT BELIEVED' : 'believed'}, "${check.how}"`);
}
