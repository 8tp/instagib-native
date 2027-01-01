// What a Parting Shot leaves on the screen (src/ui/kill-screen.tsx and .css): every layer of it as a
// picture, photographed in the browser while nothing moves, and where that picture is at every moment,
// asked of the browser's own animations. So the style sheet stays the one place that knows.
//
// A place is told as so much of the window's width and so much of its height, for the style sheet
// measures in both: two windows of different widths say how much of each.
import { join } from 'node:path';
import { PARTING_KINDS } from '@web/game/parting';
import { Pack } from './pack';
import { onWebsite, openLab } from './website';

const HIGH = 900;
const WIDE = [1600, 1440] as const;
/** Moments of the second that are asked for; between two of them it goes straight. */
const STEPS = 120;
/** Pixels for one of a window 900 high: sharp on a screen of 1080 lines, and less where nothing is sharp. */
const SHARP = 1.2;
// (Sizes that come out in whole pixels: two black halves meet without a gap.)
const SOFT: Record<string, number> = {
  'ks-red': 0.3, 'ks-beat': 0.2, 'ks-dark': 0.2, 'ks-cold': 0.2, 'ks-hole': 0.2, 'ks-dim': 0.1, 'ks-paper': 0.05, 'ks-shut': 0.1,
  'ks-swirl': 0.45, 'ks-film': 0.5, 'ks-ice': 1, 'ks-velvet': 0.9, 'ks-paint': 0.9, 'ks-glass': 1.1, 'ks-snow': 200 / 504,
};

const IN_PAGE = `
  window.__ks = async (kind, calm, wide) => {
    const React = (await import('/node_modules/.vite/deps/react.js')).default;
    const { createRoot } = (await import('/node_modules/.vite/deps/react-dom_client.js')).default;
    const { KillScreen, KILL_SCREEN_SEC } = await import('/src/ui/kill-screen.tsx');
    window.__sec = KILL_SCREEN_SEC;
    window.__root?.unmount();
    document.querySelectorAll('.__ks').forEach((e) => e.remove());
    const box = document.createElement('div');
    window.__root = createRoot(box);
    window.__root.render(React.createElement(KillScreen, { kind, calm, color: '#808080' }));
    await import('/src/kit/type.css');
    await new Promise((r) => setTimeout(r, 60));
    const frame = document.createElement('iframe');
    frame.className = '__ks';
    frame.style.cssText = 'position:fixed;left:0;top:0;border:0;z-index:99999;width:' + wide + 'px;height:${HIGH}px;color-scheme:normal;background:transparent';
    document.body.append(frame);
    for (const e of document.body.children) if (e !== frame) e.style.visibility = 'hidden';
    document.documentElement.style.background = document.body.style.background = 'transparent';
    const d = frame.contentDocument;
    d.head.innerHTML = '<base href="' + location.href + '">';
    for (const e of document.head.querySelectorAll('style,link[rel=stylesheet]')) d.head.append(e.cloneNode(true));
    const more = d.createElement('style');
    // The paint is grey here: whoever shot has a colour of their own. And what is mixed with the
    // picture is mixed where the picture is.
    more.textContent = 'html,body{margin:0;background:transparent!important;overflow:visible!important} .ks{overflow:visible!important}'
      + '.ks-paint b,.ks-film b{background:var(--art) 0 0/100% 100%!important;background-blend-mode:normal!important;mask:none!important}'
      + '.ks-film b{background-image:var(--film)!important} .ks-snow{mix-blend-mode:normal!important}';
    d.head.append(more);
    d.body.className = 'k'; // (whose letters it has)
    d.body.innerHTML = box.innerHTML;
    await d.fonts.load('900 100px "Sofia Sans Condensed"', 'DENIED');
    await d.fonts.ready;
    await new Promise((r) => setTimeout(r, 350));
    await Promise.all([...d.querySelectorAll('img')].map((i) => i.decode().catch(() => {})));
    window.__doc = d;
    window.__all = [...d.querySelector('.ks').children];
    return window.__all.map((e) => (e.getAttribute('class') ?? '').split(' ')[0]);
  };
  const BARE = ['animation', 'transform', 'translate', 'scale', 'rotate', 'opacity'];
  const bare = (e, on) => {
    for (const p of BARE) on ? e.style.setProperty(p, p === 'opacity' ? '1' : 'none', 'important') : e.style.removeProperty(p);
  };
  // Where it lies while nothing moves it, and where all of its ink is.
  window.__lie = (i) => {
    const e = window.__all[i];
    bare(e, true);
    const r = e.getBoundingClientRect();
    let ink = [r.left, r.top, r.right, r.bottom];
    for (const c of e.querySelectorAll('*')) {
      const q = c.getBoundingClientRect();
      if (q.width && q.height) ink = [Math.min(ink[0], q.left), Math.min(ink[1], q.top), Math.max(ink[2], q.right), Math.max(ink[3], q.bottom)];
    }
    bare(e, false);
    return { box: [r.left, r.top, r.width, r.height], ink };
  };
  // Its matrix and how much of it there is, at every moment.
  window.__go = (i) => {
    const e = window.__all[i], box = window.__lie(i).box, win = window.__doc.defaultView;
    const a = e.getAnimations()[0];
    const css = win.getComputedStyle(e);
    const px = (v, of) => (v.endsWith('%') ? (parseFloat(v) / 100) * of : parseFloat(v));
    const out = [];
    for (let k = 0; k <= ${STEPS}; k++) {
      if (a) { a.pause(); a.currentTime = (k / ${STEPS}) * window.__sec * 1000 - (k === ${STEPS} ? 0.01 : 0); }
      const [ox, oy] = css.transformOrigin.split(' ').map((v, n) => px(v, box[2 + n]));
      const t = css.translate === 'none' ? [0, 0] : css.translate.split(' ').map((v, n) => px(v, box[2 + n]));
      const s = css.scale === 'none' ? [1, 1] : css.scale.split(' ').map(Number);
      const m = new DOMMatrix().translate(box[0] + ox + t[0], box[1] + oy + (t[1] ?? 0)).scale(s[0], s[1] ?? s[0]);
      if (css.transform !== 'none') m.multiplySelf(new DOMMatrix(css.transform));
      m.translateSelf(-box[0] - ox, -box[1] - oy);
      out.push([m.a, m.b, m.c, m.d, m.e, m.f, Number(css.opacity)]);
    }
    return { moves: out, steps: css.animationTimingFunction.startsWith('steps'), hard: e.classList.contains('ks-snow'), paint: e.matches('.ks-paint,.ks-film') };
  };
  // Alone, and this part of it in the corner of the page, so large.
  window.__alone = (i, x, y, k) => {
    window.__all.forEach((e, n) => { e.style.display = n === i ? '' : 'none'; });
    const e = window.__all[i], box = window.__lie(i).box;
    bare(e, true);
    e.style.setProperty('transform-origin', (-box[0]) + 'px ' + (-box[1]) + 'px', 'important');
    e.style.setProperty('transform', 'scale(' + k + ') translate(' + (-x) + 'px,' + (-y) + 'px)', 'important');
  };
  window.__together = () => window.__all.forEach((e) => { bare(e, false); e.style.display = ''; e.style.removeProperty('transform-origin'); });
  // The picture without its empty edges: where that is in it, and its bytes, each taken from the one a
  // pixel before.
  window.__cut = async (png) => {
    const img = new Image();
    img.src = 'data:image/png;base64,' + png;
    await img.decode();
    const c = document.createElement('canvas');
    [c.width, c.height] = [img.naturalWidth, img.naturalHeight];
    const g = c.getContext('2d', { willReadFrequently: true });
    g.drawImage(img, 0, 0);
    const { data } = g.getImageData(0, 0, c.width, c.height);
    let [l, t, r, b] = [c.width, c.height, -1, -1];
    for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) if (data[(y * c.width + x) * 4 + 3] > 2) { l = Math.min(l, x); r = Math.max(r, x); t = Math.min(t, y); b = Math.max(b, y); }
    if (r < 0) return null;
    const [w, h] = [r - l + 1, b - t + 1];
    const out = new Uint8Array(w * h * 4);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const from = ((y + t) * c.width + x + l) * 4, to = (y * w + x) * 4, a = data[from + 3];
      for (let n = 0; n < 3; n++) out[to + n] = Math.round((data[from + n] * a) / 255);
      out[to + 3] = a;
    }
    for (let i = out.length - 1; i >= 4; i--) out[i] -= out[i - 4];
    let text = '';
    for (let i = 0; i < out.length; i += 32768) text += String.fromCharCode(...out.subarray(i, i + 32768));
    return { l, t, w, h, data: btoa(text) };
  };
`;

type Moves = { moves: number[][]; steps: boolean; hard: boolean; paint: boolean };
type Lies = { box: number[]; ink: number[] };

const through = (m: number[], [x, y]: number[]) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];

/** `only`: these kinds, with commas between. */
export async function exportPartings(only: string, root: string, web: string): Promise<string> {
  const wanted = [...PARTING_KINDS, 'calm'].filter((k) => !only || only.split(',').includes(k));
  let all = 0;
  await onWebsite(web, async (page, base) => {
    await openLab(page, base, 'parting');
    await page.evaluate(`{${IN_PAGE}}`);
    for (const kind of wanted) {
      const calm = kind === 'calm';
      const open = (wide: number): Promise<string[]> => page.evaluate(`__ks(${JSON.stringify(calm ? 'red' : kind)}, ${calm}, ${wide})`);
      const names = await open(WIDE[1]);
      const narrow: { lies: Lies; go: Moves }[] = [];
      for (let i = 0; i < names.length; i++) narrow.push({ lies: await page.evaluate(`__lie(${i})`), go: await page.evaluate(`__go(${i})`) });
      await open(WIDE[0]);
      const wide: { lies: Lies; go: Moves }[] = [];
      for (let i = 0; i < names.length; i++) wide.push({ lies: await page.evaluate(`__lie(${i})`), go: await page.evaluate(`__go(${i})`) });

      const pack = new Pack();
      const seen = new Map<string, { at: number; bytes: number }>();
      const layers = [];
      for (let i = 0; i < names.length; i++) {
        const { lies, go } = wide[i];
        if (go.moves.every((m) => m[6] < 0.004)) continue;
        // A shadow or an outline reaches over the edge of whatever has it.
        const full = lies.box[2] >= WIDE[0] && lies.box[3] >= HIGH;
        const more = full || names[i] === 'ks-swirl' ? 0 : 40;
        const from = [lies.ink[0] - more, lies.ink[1] - more];
        const size = [lies.ink[2] - lies.ink[0] + 2 * more, lies.ink[3] - lies.ink[1] + 2 * more];
        const k = SOFT[names[i]] ?? SHARP;
        await page.evaluate(`__alone(${i}, ${from[0]}, ${from[1]}, ${k / 2})`);
        const cut = await page.evaluate(`__cut(${JSON.stringify(await page.shoot(0, 0, Math.ceil((size[0] * k) / 2), Math.ceil((size[1] * k) / 2)))})`);
        await page.evaluate('__together()');
        if (!cut) continue;
        // Where the picture's corner, its right end and its foot are, in a window of either width.
        const corner = [from[0] + cut.l / k, from[1] + cut.t / k];
        const [w, h] = [cut.w / k, cut.h / k];
        // (In the narrower one the same spot of the thing is where the same share of its box is.)
        const there = narrow[i].lies.box;
        const share = (p: number[]) => [0, 1].map((n) => there[n] + ((p[n] - lies.box[n]) / (lies.box[2 + n] || 1)) * (lies.box[2 + n] ? there[2 + n] : 1));
        const spots = [corner, [corner[0] + w, corner[1]], [corner[0], corner[1] + h]];
        const numbers: number[] = [];
        go.moves.forEach((m, n) => {
          const [a, b] = [spots.map((p) => through(m, p)), spots.map((p) => through(narrow[i].go.moves[n], share(p)))];
          for (const [p, q] of [[a[0], b[0]], [sub(a[1], a[0]), sub(b[1], b[0])], [sub(a[2], a[0]), sub(b[2], b[0])]]) {
            for (const c of [0, 1]) {
              const ofWide = (p[c] - q[c]) / (WIDE[0] - WIDE[1]);
              numbers.push(ofWide, (p[c] - ofWide * WIDE[0]) / HIGH);
            }
          }
          numbers.push(m[6]);
        });
        const bytes = Buffer.from(cut.data, 'base64');
        const key = `${cut.w} ${cut.data}`;
        const pixels = seen.get(key) ?? pack.add(new Uint8Array(bytes));
        seen.set(key, pixels);
        all += bytes.length;
        layers.push({ name: names[i], size: [cut.w, cut.h], pixels, steps: go.steps, mix: go.hard ? 'hard' : go.paint ? 'paint' : 'over', moves: pack.add(new Float32Array(numbers)) });
      }
      const size = pack.write(join(root, `assets/moments/parting.${kind}.pack`), { seconds: await page.evaluate('__sec'), layers });
      console.log(`  ${kind}: ${layers.map((l) => `${l.name} ${l.size.join('x')}`).join(', ')}: ${(size / 1e3).toFixed(0)} kB`);
    }
  });
  return `${wanted.length} parting shots, ${(all / 1e6).toFixed(0)} MB of pixels`;
}

function sub(a: number[], b: number[]): number[] {
  return [a[0] - b[0], a[1] - b[1]];
}
