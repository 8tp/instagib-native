// The web game in a browser, for the pictures only its own pages can draw: starts its dev server and
// opens one of its laboratories, which have a renderer to lend.
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { type Page, inChrome } from './chrome';

const freePort = () =>
  new Promise<number>((yes) => {
    const s = createServer().listen(0, '127.0.0.1', () => {
      const { port } = s.address() as { port: number };
      s.close(() => yes(port));
    });
  });

// Runs in the page: an SVG, or a picture the page made, as WebP of this width.
const IN_PAGE = `
  window.__webp = async (src, width) => {
    const img = new Image();
    img.src = src.startsWith('<svg') ? URL.createObjectURL(new Blob([src], { type: 'image/svg+xml' })) : src;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = width || img.naturalWidth;
    c.height = Math.round((c.width * img.naturalHeight) / img.naturalWidth);
    c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
    return c.toDataURL('image/webp', 0.92).split(',')[1];
  };
  window.__head = async (color) => {
    const { askPicture } = await import('/src/screens/pictures.ts');
    const pic = await new Promise((got) => askPicture({ kind: 'head', look: { color, items: {} } }, got));
    return { data: await window.__webp(pic.src), w: pic.w, h: pic.h };
  };
`;


/** `work` gets the page and the server's address, and opens what it needs. */
export async function onWebsite(web: string, work: (page: Page, base: string) => Promise<void>): Promise<void> {
  const port = await freePort();
  const server = spawn(process.execPath, [join(web, 'node_modules/vite/bin/vite.js'), '--port', `${port}`, '--strictPort', '--host', '127.0.0.1'], { cwd: web, stdio: 'ignore' });
  try {
    const base = `http://127.0.0.1:${port}`;
    for (let i = 0; i < 100; i++) {
      if (await fetch(base).then((r) => r.ok, () => false)) break;
      await new Promise((r) => setTimeout(r, 100));
    }
    await inChrome((page) => work(page, base));
  } finally {
    server.kill();
  }
}

/** A laboratory of the web game, with `__webp` and `__head` in it. */
export async function openLab(page: Page, base: string, lab: string): Promise<void> {
  await page.open(`${base}/?uilab=${lab}`);
  await page.evaluate(IN_PAGE);
}
