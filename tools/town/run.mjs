// A server of our own with a whole town in it: 260 players with ninety days behind them, a market,
// and three accounts to play with. For everything that needs somebody to be there.
//
//   node tools/town/run.mjs WEB [FOLDER] [PORT]
//
// WEB is the web game's folder. FOLDER keeps the town; the same one again goes on where it was.
// Runs until it is stopped. Accounts, all with the password "tester-123":
//   tester   level 40, a million coins, one of everything; friends, offers, mail
//   pal      the same things; a friend of tester
//   rookie   has just signed up
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const [web, folder = join(tmpdir(), 'instagib-town'), port = '8788'] = process.argv.slice(2);
if (!web) {
  console.error('node tools/town/run.mjs WEB [FOLDER] [PORT]');
  process.exit(1);
}
const dir = resolve(folder);
const filled = join(dir, 'filled');
const fresh = !existsSync(filled);
if (fresh && existsSync(join(dir, 'instagib.sqlite'))) {
  console.error(`${dir} has a database that was not filled to the end. Take another folder, or delete it.`);
  process.exit(1);
}
mkdirSync(dir, { recursive: true });
const env = { ...process.env, PORT: port, HOST: '127.0.0.1', DATA_DIR: dir };
const tsx = (...args) => [process.execPath, ['--import', 'tsx', ...args], { cwd: resolve(web), env, stdio: 'inherit' }];
const serve = () => spawn(...tsx('server/index.ts'));
const stop = (server) => new Promise((done) => {
  server.once('exit', done);
  server.kill('SIGTERM');
});
const base = `http://127.0.0.1:${port}`;
const up = async () => {
  for (let i = 0; i < 120; i++) {
    const ok = await fetch(`${base}/api/health`).then((r) => r.ok, () => false);
    if (ok) return;
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error('the server did not start');
};
const fill = (...args) => {
  const { status } = spawnSync(...tsx(...args));
  if (status !== 0) throw new Error(`${args[0]}: ${status}`);
};

let server = serve();
process.on('SIGINT', () => server.kill('SIGTERM'));
process.on('SIGTERM', () => server.kill('SIGTERM'));
await up();
if (fresh) {
  for (const username of ['tester', 'pal', 'rookie']) {
    const r = await fetch(`${base}/api/auth/register`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', origin: base },
      body: JSON.stringify({ username, password: 'tester-123', email: `${username}@example.com` }),
    });
    if (!r.ok) throw new Error(`${username}: ${await r.text()}`);
  }
  // Nobody else writes while it is filled.
  await stop(server);
  fill('scripts/seed-admin-demo.ts', join(dir, 'instagib.sqlite'));
  fill(fileURLToPath(new URL('fill.mts', import.meta.url)));
  writeFileSync(filled, '');
  server = serve();
  await up();
}
console.log(`the town is open: ws://127.0.0.1:${port}/ws/instagib`);
server.once('exit', (code) => process.exit(code ?? 0));
