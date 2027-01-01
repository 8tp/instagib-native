// A web font as the plain font it was made of (W3C: WOFF File Format 2.0). The tables are packed in
// one brotli stream; the outlines and the widths are also written in a shorter way of their own.
import { brotliDecompressSync } from 'node:zlib';

const TAGS = ('cmap head hhea hmtx maxp name OS/2 post cvt  fpgm glyf loca prep CFF  VORG EBDT EBLC gasp hdmx kern LTSH PCLT VDMX vhea vmtx BASE GDEF GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG  sbix acnt avar bdat bloc bsln cvar fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop trak Zapf Silf Glat Gloc Feat Sill')
  .match(/.{4}(?: |$)/g)!.map((t) => t.slice(0, 4));

class Reader {
  at = 0;
  constructor(readonly b: Buffer) {}
  u8() { return this.b[this.at++]; }
  u16() { this.at += 2; return this.b.readUInt16BE(this.at - 2); }
  i16() { this.at += 2; return this.b.readInt16BE(this.at - 2); }
  u32() { this.at += 4; return this.b.readUInt32BE(this.at - 4); }
  bytes(n: number) { this.at += n; return this.b.subarray(this.at - n, this.at); }
  // Seven bits a byte.
  long() { let v = 0; for (let i = 0; i < 5; i++) { const b = this.u8(); v = v * 128 + (b & 127); if (!(b & 128)) return v; } throw new Error('woff2: number too long'); }
  // One byte for what is small.
  short() { const c = this.u8(); return c === 253 ? this.u16() : c === 255 ? this.u8() + 253 : c === 254 ? this.u8() + 506 : c; }
}

const words = (v: number[]) => { const b = Buffer.alloc(v.length * 2); v.forEach((x, i) => b.writeUInt16BE(x & 0xffff, i * 2)); return b; };
const signed = (flag: number, v: number) => (flag & 1 ? v : -v);

function step(flag: number, r: Reader): [number, number] {
  if (flag < 10) return [0, signed(flag, ((flag & 14) << 7) + r.u8())];
  if (flag < 20) return [signed(flag, (((flag - 10) & 14) << 7) + r.u8()), 0];
  if (flag < 84) { const f = flag - 20, b = r.u8(); return [signed(flag, 1 + (f & 0x30) + (b >> 4)), signed(flag >> 1, 1 + ((f & 0x0c) << 2) + (b & 15))]; }
  if (flag < 120) { const f = flag - 84, a = r.u8(), b = r.u8(); return [signed(flag, 1 + (Math.floor(f / 12) << 8) + a), signed(flag >> 1, 1 + (((f % 12) >> 2) << 8) + b)]; }
  if (flag < 124) { const a = r.u8(), b = r.u8(), c = r.u8(); return [signed(flag, (a << 4) + (b >> 4)), signed(flag >> 1, ((b & 15) << 8) + c)]; }
  const a = r.u16(), b = r.u16();
  return [signed(flag, a), signed(flag >> 1, b)];
}

type Outlines = { glyf: Buffer; loca: Buffer; left: number[] };
function outlines(table: Buffer): Outlines {
  const h = new Reader(table);
  h.u16();
  const overlaps = h.u16() & 1;
  const count = h.u16();
  h.u16();
  const sizes = Array.from({ length: 7 }, () => h.u32());
  const [contours, points, flags, glyphs, parts, boxes, code] = sizes.map((n) => new Reader(h.bytes(n)));
  const marked = overlaps ? h.bytes((count + 7) >> 3) : null;
  const boxed = boxes.bytes(((count + 31) >> 5) << 2);
  const bit = (b: Buffer, i: number) => (b[i >> 3] >> (7 - (i & 7))) & 1;
  const out: Buffer[] = [];
  const loca = [0];
  const left: number[] = [];
  for (let g = 0; g < count; g++) {
    const n = contours.i16();
    const box = bit(boxed, g) ? [boxes.i16(), boxes.i16(), boxes.i16(), boxes.i16()] : null;
    let made = Buffer.alloc(0);
    if (n < 0) {
      const from = parts.at;
      let more = true, coded = false;
      while (more) {
        const f = parts.u16();
        parts.u16();
        parts.bytes((f & 1 ? 4 : 2) + (f & 8 ? 2 : f & 0x40 ? 4 : f & 0x80 ? 8 : 0));
        more = !!(f & 0x20);
        coded ||= !!(f & 0x100);
      }
      const body = parts.b.subarray(from, parts.at);
      const length = coded ? glyphs.short() : 0;
      made = Buffer.concat([words([n, ...box!]), body, ...(coded ? [words([length]), code.bytes(length)] : [])]);
    } else if (n > 0) {
      let total = 0;
      const ends = Array.from({ length: n }, () => (total += points.short()) - 1);
      let x = 0, y = 0;
      const low = [Infinity, Infinity], high = [-Infinity, -Infinity];
      const kinds: number[] = [];
      // As short as they can be written.
      const xs: Buffer[] = [], ys: Buffer[] = [];
      const put = (to: Buffer[], d: number, short: number, same: number) => {
        if (d === 0) return same;
        to.push(Math.abs(d) < 256 ? Buffer.from([Math.abs(d)]) : words([d]));
        return Math.abs(d) < 256 ? short | (d > 0 ? same : 0) : 0;
      };
      for (let i = 0; i < total; i++) {
        const f = flags.u8();
        const [dx, dy] = step(f & 127, glyphs);
        x += dx;
        y += dy;
        [x, y].forEach((v, k) => { low[k] = Math.min(low[k], v); high[k] = Math.max(high[k], v); });
        kinds.push((f & 128 ? 0 : 1) | (i === 0 && marked && bit(marked, g) ? 0x40 : 0) | put(xs, dx, 2, 16) | put(ys, dy, 4, 32));
      }
      const length = glyphs.short();
      made = Buffer.concat([words([n, ...(box ?? [...low, ...high]), ...ends, length]), code.bytes(length), Buffer.from(kinds), ...xs, ...ys]);
    }
    left.push(made.length ? made.readInt16BE(2) : 0);
    out.push(made, Buffer.alloc((4 - (made.length & 3)) & 3));
    loca.push(loca.at(-1)! + ((made.length + 3) & ~3));
  }
  const index = Buffer.alloc(loca.length * 4);
  loca.forEach((v, i) => index.writeUInt32BE(v, i * 4));
  return { glyf: Buffer.concat(out), loca: index, left };
}

function widths(table: Buffer, long: number, left: number[]): Buffer {
  const r = new Reader(table);
  const f = r.u8();
  const wide = Array.from({ length: long }, () => r.u16());
  const a = f & 1 ? left.slice(0, long) : wide.map(() => r.i16());
  const b = left.slice(long).map((v) => (f & 2 ? v : r.i16()));
  return words([...wide.flatMap((w, i) => [w, a[i]]), ...b]);
}

export type Tables = Map<string, Buffer>;
export function tablesOf(file: Buffer): { flavor: number; tables: Tables } {
  const r = new Reader(file);
  if (r.u32() !== 0x774f4632) throw new Error('not a woff2');
  const flavor = r.u32();
  r.u32();
  const n = r.u16();
  r.at = 20;
  const packed = r.u32();
  r.at = 48;
  const list = Array.from({ length: n }, () => {
    const f = r.u8();
    const tag = (f & 63) === 63 ? r.bytes(4).toString('latin1') : TAGS[f & 63];
    const size = r.long();
    const own = tag === 'glyf' || tag === 'loca' ? f >> 6 === 0 : f >> 6 !== 0;
    return { tag, own, size: own ? r.long() : size };
  });
  const all = new Reader(brotliDecompressSync(r.bytes(packed)));
  const raw = new Map(list.map((t) => [t.tag, { ...t, data: all.bytes(t.size) }]));
  const tables: Tables = new Map([...raw].map(([tag, t]) => [tag, t.data]));
  let left: number[] = [];
  if (raw.get('glyf')?.own) {
    const made = outlines(raw.get('glyf')!.data);
    // Where each outline is, in four bytes.
    const head = Buffer.from(tables.get('head')!);
    head.writeInt16BE(1, 50);
    tables.set('glyf', made.glyf).set('loca', made.loca).set('head', head);
    left = made.left;
  }
  if (raw.get('hmtx')?.own) tables.set('hmtx', widths(raw.get('hmtx')!.data, tables.get('hhea')!.readUInt16BE(34), left));
  return { flavor, tables };
}

export function plainFont({ flavor, tables }: { flavor: number; tables: Tables }): Buffer {
  const list = [...tables].sort(([a], [b]) => (a < b ? -1 : 1));
  const n = list.length;
  const fits = Math.floor(Math.log2(n));
  const head = Buffer.alloc(12 + n * 16);
  head.writeUInt32BE(flavor, 0);
  [n, 16 << fits, fits, n * 16 - (16 << fits)].forEach((v, i) => head.writeUInt16BE(v, 4 + i * 2));
  const sum = (b: Buffer) => { let s = 0; for (let i = 0; i < b.length; i += 4) s = (s + b.readUInt32BE(i)) >>> 0; return s; };
  const padded = (b: Buffer) => Buffer.concat([b, Buffer.alloc((4 - (b.length & 3)) & 3)]);
  const main = Buffer.from(tables.get('head')!);
  main.writeUInt32BE(0, 8);
  let at = head.length;
  const bodies = list.map(([tag, data], i) => {
    const body = padded(tag === 'head' ? main : data);
    head.write(tag, 12 + i * 16, 'latin1');
    [sum(body), at, data.length].forEach((v, k) => head.writeUInt32BE(v, 16 + i * 16 + k * 4));
    at += body.length;
    return { tag, body };
  });
  const whole = (0xb1b0afba - sum(Buffer.concat([head, ...bodies.map((b) => b.body)]))) >>> 0;
  bodies.find((b) => b.tag === 'head')!.body.writeUInt32BE(whole, 8);
  return Buffer.concat([head, ...bodies.map((b) => b.body)]);
}

// From the lowest to the highest point of these letters, in em.
export function reach(tables: Tables, text: string): [number, number] {
  const cmap = new Reader(tables.get('cmap')!);
  cmap.u16();
  const maps = Array.from({ length: cmap.u16() }, () => { cmap.u32(); return cmap.u32(); });
  const at = maps.find((o) => cmap.b.readUInt16BE(o) === 4)!;
  const u = (o: number) => cmap.b.readUInt16BE(at + o);
  const segments = u(6);
  const glyph = (c: number) => {
    for (let i = 0; i < segments; i += 2) {
      if (c > u(14 + i)) continue;
      const [start, delta, off] = [u(16 + segments + i), u(16 + segments * 2 + i), u(16 + segments * 3 + i)];
      if (c < start) return 0;
      const g = off ? u(16 + segments * 3 + i + off + (c - start) * 2) : c;
      return off && !g ? 0 : (g + delta) & 0xffff;
    }
    return 0;
  };
  const head = tables.get('head')!;
  const loca = tables.get('loca')!;
  const glyf = tables.get('glyf')!;
  const em = head.readUInt16BE(18);
  const where = (g: number) => (head.readInt16BE(50) ? loca.readUInt32BE(g * 4) : loca.readUInt16BE(g * 2) * 2);
  const all = [...text].map((c) => where(glyph(c.codePointAt(0)!)));
  return [Math.min(...all.map((o) => glyf.readInt16BE(o + 4))) / em, Math.max(...all.map((o) => glyf.readInt16BE(o + 8))) / em];
}
