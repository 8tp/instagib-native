// A headless Chrome (named by CHROME_BIN, else the usual place), for what only a browser can do.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

function chrome(): string {
  const usual = [
    process.env.CHROME_BIN,
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
  ];
  const found = usual.find((p) => p && existsSync(p));
  if (!found) throw new Error('no Chrome: set CHROME_BIN');
  return found;
}

export type Page = {
  /** The value of an expression, or of the promise it is. */
  evaluate: (expression: string) => Promise<any>;
  open: (url: string) => Promise<void>;
  /** A PNG of this part of the page, twice as sharp, and clear where nothing is painted. */
  shoot: (x: number, y: number, width: number, height: number) => Promise<string>;
};

// Talks to Chrome over the two pipes it opens for that, so no port is taken.
export async function inChrome<T>(work: (page: Page) => Promise<T>): Promise<T> {
  const profile = mkdtempSync(join(tmpdir(), 'ig-export-'));
  const flags = ['--headless=new', '--remote-debugging-pipe', `--user-data-dir=${profile}`, '--mute-audio'];
  const child = spawn(chrome(), [...flags, '--no-first-run', '--no-default-browser-check', 'about:blank'], {
    stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'],
  });
  const gone = new Promise<never>((_, no) => child.on('exit', (c) => no(new Error(`Chrome ended (${c})`))));
  gone.catch(() => {});
  try {
    const waiting = new Map<number, (m: { result?: any; error?: { message: string } }) => void>();
    let parts: Buffer[] = [];
    (child.stdio[4] as NodeJS.ReadableStream).on('data', (chunk: Buffer) => {
      for (let end = chunk.indexOf(0); end >= 0; end = chunk.indexOf(0)) {
        parts.push(chunk.subarray(0, end));
        const said = JSON.parse(Buffer.concat(parts).toString());
        parts = [];
        chunk = chunk.subarray(end + 1);
        waiting.get(said.id)?.(said);
        waiting.delete(said.id);
      }
      if (chunk.length) parts.push(chunk);
    });
    let next = 1;
    const ask = (method: string, params: object, sessionId?: string): Promise<any> => {
      const id = next++;
      const answer = new Promise((yes, no) =>
        waiting.set(id, (m) => (m.error ? no(new Error(`${method}: ${m.error.message}`)) : yes(m.result))),
      );
      (child.stdio[3] as NodeJS.WritableStream).write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
      return Promise.race([answer, gone]);
    };
    const { targetInfos } = await ask('Target.getTargets', {});
    const page = targetInfos.find((t: { type: string }) => t.type === 'page');
    const { sessionId } = await ask('Target.attachToTarget', { targetId: page.targetId, flatten: true });
    const evaluate = async (expression: string) => {
      const got = await ask('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, sessionId);
      if (got.exceptionDetails) throw new Error(got.exceptionDetails.exception?.description ?? 'the page failed');
      return got.result.value;
    };
    const open = async (url: string) => {
      await ask('Page.navigate', { url }, sessionId);
      while (!(await evaluate(`location.href.startsWith(${JSON.stringify(url)}) && document.readyState === 'complete'`).catch(() => false))) {
        await new Promise((r) => setTimeout(r, 100));
      }
    };
    const shoot = async (x: number, y: number, width: number, height: number) => {
      await ask('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } }, sessionId);
      const got = await ask('Page.captureScreenshot', { format: 'png', clip: { x, y, width, height, scale: 2 }, captureBeyondViewport: true }, sessionId);
      return got.data;
    };
    return await work({ evaluate, open, shoot });
  } finally {
    const ended = new Promise((done) => child.once('exit', done));
    child.kill('SIGKILL');
    await ended;
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}
