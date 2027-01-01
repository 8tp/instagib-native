// What the web paints on canvases for the Drive-in, and the pictures of its film. A browser's work.
import type { Page } from './chrome';

export type Painted = { size: [number, number]; pixels: Uint8Array };

const PIXELS = `
  window.__pixels = (c) => {
    const { data } = c.getContext('2d').getImageData(0, 0, c.width, c.height);
    let s = '';
    for (let i = 0; i < data.length; i += 8192) s += String.fromCharCode(...data.subarray(i, i + 8192));
    return { size: [c.width, c.height], data: btoa(s) };
  };
`;
const bytes = (s: string) => new Uint8Array(Buffer.from(s, 'base64'));

/** The words, the marks on the ground, and the machines' digits and pictures. */
export async function drawn(page: Page): Promise<Record<'words' | 'marks' | 'corner', Painted>> {
  await page.evaluate(PIXELS);
  const got = await page.evaluate(`(async () => {
    await document.fonts.load("100px 'Arena Big'");
    const { Words } = await import('/src/game/hub/words.ts');
    const { Ground } = await import('/src/game/hub/ground.ts');
    const { cornerSheet } = await import('/src/game/hub/corner-sheet.ts');
    const words = new Words(false).texture, marks = new Ground(false, { value: null }).marks, corner = cornerSheet();
    await new Promise((r) => setTimeout(r, 300));
    return { words: window.__pixels(words.image), marks: window.__pixels(marks.image), corner: window.__pixels(corner.image) };
  })()`);
  const of = (k: string): Painted => ({ size: got[k].size, pixels: bytes(got[k].data) });
  return { words: of('words'), marks: of('marks'), corner: of('corner') };
}

/** Every picture of the film as a WebP. Ours has no player of films, and needs none for this one. */
export async function filmed(page: Page): Promise<{ frames: Uint8Array[]; still: Uint8Array; rate: number; size: [number, number] }> {
  const rate = Number(process.env.FILM_RATE ?? 24), good = Number(process.env.FILM_GOOD ?? 0.6);
  const head = await page.evaluate(`(async () => {
    const { FILM } = await import('/src/game/hub/film.ts');
    const v = (window.__film = document.createElement('video'));
    v.muted = true;
    v.src = URL.createObjectURL(await (await fetch(FILM.film)).blob());
    await new Promise((yes, no) => { v.onloadeddata = yes; v.onerror = () => no(new Error('the film does not play')); });
    const c = (window.__to = document.createElement('canvas'));
    [c.width, c.height] = [v.videoWidth, v.videoHeight];
    window.__shot = async (sec) => {
      v.currentTime = sec;
      await new Promise((r) => (v.onseeked = r));
      c.getContext('2d').drawImage(v, 0, 0);
      return c.toDataURL('image/webp', ${good}).split(',')[1];
    };
    const still = await (await fetch(FILM.still)).arrayBuffer();
    return { sec: v.duration, size: [c.width, c.height], still: btoa(String.fromCharCode(...new Uint8Array(still))) };
  })()`).catch((e) => { throw new Error(`the film: ${e}`); });
  const n = Math.round(head.sec * rate);
  const frames: Uint8Array[] = [];
  const many = 24;
  for (let i = 0; i < n; i += many) {
    const got: string[] = await page.evaluate(`(async () => { const out = []; for (let i = ${i}; i < ${Math.min(n, i + many)}; i++) out.push(await window.__shot((i + 0.5) / ${rate})); return out; })()`);
    frames.push(...got.map(bytes));
  }
  return { frames, still: bytes(head.still), rate: n / head.sec, size: head.size };
}
