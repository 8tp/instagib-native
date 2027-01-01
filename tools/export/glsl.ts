// The web game's effects are written in GLSL. This turns them into WGSL, so that a flame here burns
// by the very lines it burns by there. It knows the GLSL those effects use, with its types, and
// stops at whatever it does not know.

export type Type = string;
type Node =
  | { k: 'num'; v: string; t: Type }
  | { k: 'id'; n: string }
  | { k: 'call'; f: string; size?: Node | null; a: Node[] }
  | { k: 'un'; o: string; e: Node }
  | { k: 'post'; o: string; e: Node }
  | { k: 'bin'; o: string; l: Node; r: Node }
  | { k: 'set'; o: string; l: Node; r: Node }
  | { k: 'if'; c: Node; a: Node; b: Node }
  | { k: 'dot'; e: Node; f: string }
  | { k: 'at'; e: Node; i: Node };
type Decl = { n: string; t: Type; v: Node | null };
type Stmt =
  | { k: 'decl'; d: Decl[]; fixed: boolean }
  | { k: 'expr'; e: Node }
  | { k: 'block'; s: Stmt[] }
  | { k: 'if'; c: Node; a: Stmt; b: Stmt | null }
  | { k: 'for'; i: Stmt | null; c: Node | null; n: Node | null; b: Stmt }
  | { k: 'ret'; e: Node | null }
  | { k: 'word'; w: string };
type Param = { n: string; t: Type; out: boolean };
type Fn = { n: string; t: Type; p: Param[]; b: Stmt; key: string };
type Struct = { n: string; f: Param[] };
type Global = { n: string; t: Type; how: 'uniform' | 'attribute' | 'varying' | 'const' | 'private'; v: Node | null };

// A name the shader around it provides: its type, and what it is called in WGSL.
export type Known = Record<string, { t: Type; as: string | ((i: string) => string) }>;

const TYPES = new Set(['void', 'bool', 'int', 'uint', 'float', 'vec2', 'vec3', 'vec4', 'ivec2', 'ivec3', 'ivec4', 'bvec2', 'bvec3', 'bvec4', 'mat2', 'mat3', 'mat4', 'sampler2D']);
const WGSL: Record<string, string> = {
  bool: 'bool', int: 'i32', uint: 'u32', float: 'f32', vec2: 'vec2f', vec3: 'vec3f', vec4: 'vec4f', ivec2: 'vec2i', ivec3: 'vec3i', ivec4: 'vec4i',
  bvec2: 'vec2<bool>', bvec3: 'vec3<bool>', bvec4: 'vec4<bool>', mat2: 'mat2x2f', mat3: 'mat3x3f', mat4: 'mat4x4f',
};
const STRUCTS = new Map<string, Struct>();
export const wgslType = (t: Type): string => {
  if (STRUCTS.has(t)) return t;
  const a = /^(.*)\[(\d+)\]$/.exec(t);
  if (a) return `array<${wgslType(a[1])}, ${a[2]}>`;
  if (!WGSL[t]) throw new Error(`no type ${t}`);
  return WGSL[t];
};
const TAKEN = new Set(['u', 'ref', 'target', 'of', 'mod', 'loop', 'fn', 'let', 'var', 'from', 'move', 'match', 'self', 'type', 'use', 'where', 'final', 'box', 'set', 'get', 'self', 'sample', 'texture', 'smooth', 'filter', 'shared', 'active', 'common', 'extern', 'pass', 'require', 'package', 'line', 'cast', 'class', 'step', 'mix', 'meta', 'up', 'premerge', 'regardless', 'auto', 'new', 'null', 'default', 'with', 'frame', 'studio', 'lamp', 'spot', 'surface', 'fogged', 'grain', 'dfg', 'ambient', 'ggx', 'pulses']);

// ── Words ────────────────────────────────────────────────────────────────────
type Word = { s: string; k: 'num' | 'id' | 'op' };
const MATCH = /\s+|(\d+\.\d*(?:[eE][+-]?\d+)?|\.\d+(?:[eE][+-]?\d+)?|\d+[eE][+-]?\d+|\d+u?)|([A-Za-z_]\w*)|(<<=|>>=|&&|\|\||\^\^|<=|>=|==|!=|\+\+|--|\+=|-=|\*=|\/=|%=|<<|>>|[-+*/%<>=!?:;,.(){}[\]&|^~])/y;

function words(text: string): Word[] {
  const out: Word[] = [];
  MATCH.lastIndex = 0;
  while (MATCH.lastIndex < text.length) {
    const at = MATCH.lastIndex;
    const m = MATCH.exec(text);
    if (!m) throw new Error(`what is ${JSON.stringify(text.slice(at, at + 30))}?`);
    if (m[1]) out.push({ s: m[1], k: 'num' });
    else if (m[2]) out.push({ s: m[2], k: 'id' });
    else if (m[3]) out.push({ s: m[3], k: 'op' });
  }
  return out;
}

// Comments, #define, #ifdef. Includes of three.js are left out: what they did is the caller's.
function read(text: string, defined: Record<string, string>): Word[] {
  const macros = new Map<string, Word[]>();
  for (const [n, v] of Object.entries(defined)) macros.set(n, words(v));
  const out: Word[] = [];
  const on: boolean[] = [];
  const clean = text.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/\/\/[^\n]*/g, '');
  const expand = (ws: Word[]): Word[] => ws.flatMap((w) => (w.k === 'id' && macros.has(w.s) ? expand(macros.get(w.s)!) : [w]));
  for (const line of clean.split('\n')) {
    const d = /^\s*#\s*(\w+)\s*(.*)$/.exec(line);
    if (d) {
      const [, what, rest] = d;
      if (what === 'ifdef') on.push(macros.has(rest.trim()));
      else if (what === 'ifndef') on.push(!macros.has(rest.trim()));
      else if (what === 'else') on.push(!on.pop());
      else if (what === 'endif') on.pop();
      else if (on.every(Boolean) && what === 'define') {
        const m = /^(\w+)(\(?)\s*(.*)$/.exec(rest)!;
        if (/^\w+\(/.test(rest)) throw new Error(`a macro with arguments: ${rest}`);
        macros.set(m[1], words(rest.slice(m[1].length)));
      } else if (on.every(Boolean) && what !== 'include') throw new Error(`#${what}`);
      continue;
    }
    if (on.every(Boolean)) out.push(...expand(words(line)));
  }
  return out;
}

// ── Sentences ────────────────────────────────────────────────────────────────
const LEVEL: Record<string, number> = { '||': 1, '^^': 2, '&&': 3, '|': 4, '^': 5, '&': 6, '==': 7, '!=': 7, '<': 8, '>': 8, '<=': 8, '>=': 8, '<<': 9, '>>': 9, '+': 10, '-': 10, '*': 11, '/': 11, '%': 11 };

class Reader {
  at = 0;
  readonly structs: Struct[] = [];
  constructor(readonly w: Word[]) {}
  known(n: string) { return TYPES.has(n) || this.structs.some((s) => s.n === n); }
  get s() { return this.w[this.at]?.s ?? ''; }
  is(s: string, o = 0) { return this.w[this.at + o]?.s === s; }
  eat(s: string) { if (this.is(s)) { this.at++; return true; } return false; }
  need(s: string) { if (!this.eat(s)) throw new Error(`${s} expected at: ${this.w.slice(Math.max(0, this.at - 8), this.at + 8).map((x) => x.s).join(' ')}`); }
  name() { const w = this.w[this.at++]; if (w?.k !== 'id') throw new Error(`a name expected, not ${w?.s}`); return w.s; }

  type(): Type {
    for (const q of ['highp', 'mediump', 'lowp']) this.eat(q);
    const t = this.name();
    if (!this.known(t)) throw new Error(`no type ${t}`);
    return t + this.size();
  }
  size(): string {
    if (!this.is('[')) return '';
    this.need('[');
    const n = this.w[this.at++].s;
    this.need(']');
    return `[${n}]`;
  }
  typed() { return this.w[this.at]?.k === 'id' && (this.known(this.s) || ['const', 'highp', 'mediump', 'lowp'].includes(this.s)) && !this.is('(', 1) && !(this.is('[', 1) && this.is('(', 4)); }

  expr(): Node {
    const l = this.cond();
    if (/^(=|\+=|-=|\*=|\/=)$/.test(this.s) && this.w[this.at].k === 'op') {
      const o = this.w[this.at++].s;
      return { k: 'set', o, l, r: this.expr() };
    }
    return l;
  }
  cond(): Node {
    const c = this.bin(1);
    if (!this.eat('?')) return c;
    const a = this.expr();
    this.need(':');
    return { k: 'if', c, a, b: this.cond() };
  }
  bin(low: number): Node {
    let l = this.unary();
    for (;;) {
      const o = this.s;
      const p = this.w[this.at]?.k === 'op' ? LEVEL[o] : undefined;
      if (!p || p < low) return l;
      this.at++;
      l = { k: 'bin', o, l, r: this.bin(p + 1) };
    }
  }
  unary(): Node {
    if (this.w[this.at]?.k === 'op' && /^(-|\+|!|~|\+\+|--)$/.test(this.s)) {
      const o = this.w[this.at++].s;
      return { k: 'un', o, e: this.unary() };
    }
    let e = this.atom();
    for (;;) {
      if (this.eat('.')) e = { k: 'dot', e, f: this.name() };
      else if (this.eat('[')) { const i = this.expr(); this.need(']'); e = { k: 'at', e, i }; }
      else if (this.is('++') || this.is('--')) e = { k: 'post', o: this.w[this.at++].s, e };
      else return e;
    }
  }
  atom(): Node {
    const w = this.w[this.at++];
    if (!w) throw new Error('it ends too soon');
    if (w.s === '(') { const e = this.expr(); this.need(')'); return e; }
    if (w.k === 'num') return { k: 'num', v: w.s, t: /u$/.test(w.s) ? 'uint' : /^\d+$/.test(w.s) ? 'int' : 'float' };
    if (w.k !== 'id') throw new Error(`${w.s} where a value should be, near ${this.w.slice(Math.max(0, this.at - 8), this.at + 6).map((x) => x.s).join(' ')}`);
    let f = w.s;
    if (TYPES.has(f) && this.is('[')) f += this.size();
    if (!this.eat('(')) return { k: 'id', n: f };
    const a: Node[] = [];
    while (!this.eat(')')) { a.push(this.expr()); this.eat(','); }
    return { k: 'call', f, a };
  }

  stmt(): Stmt {
    if (this.eat('{')) { const s: Stmt[] = []; while (!this.eat('}')) s.push(this.stmt()); return { k: 'block', s }; }
    if (this.eat(';')) return { k: 'block', s: [] };
    if (this.eat('if')) {
      this.need('('); const c = this.expr(); this.need(')');
      const a = this.stmt();
      return { k: 'if', c, a, b: this.eat('else') ? this.stmt() : null };
    }
    if (this.eat('for')) {
      this.need('(');
      const i = this.is(';') ? (this.at++, null) : this.simple();
      const c = this.is(';') ? null : this.expr(); this.need(';');
      const n = this.is(')') ? null : this.expr(); this.need(')');
      return { k: 'for', i, c, n, b: this.stmt() };
    }
    if (this.eat('return')) { const e = this.is(';') ? null : this.expr(); this.need(';'); return { k: 'ret', e }; }
    for (const w of ['discard', 'break', 'continue']) if (this.eat(w)) { this.need(';'); return { k: 'word', w }; }
    return this.simple();
  }
  simple(): Stmt {
    if (this.typed()) {
      const fixed = this.eat('const');
      const t = this.type();
      const d: Decl[] = [];
      do { const n = this.name(); const more = this.size(); d.push({ n, t: t + more, v: this.eat('=') ? this.expr() : null }); } while (this.eat(','));
      this.need(';');
      return { k: 'decl', d, fixed };
    }
    const e = this.expr();
    // `a = 1, b = 2;`
    if (this.is(',')) { const s: Stmt[] = [{ k: 'expr', e }]; while (this.eat(',')) s.push({ k: 'expr', e: this.expr() }); this.need(';'); return { k: 'block', s }; }
    this.need(';');
    return { k: 'expr', e };
  }

  file(): { globals: Global[]; fns: Fn[] } {
    const globals: Global[] = [];
    const fns: Fn[] = [];
    while (this.at < this.w.length) {
      if (this.eat(';')) continue;
      if (this.eat('precision')) { while (!this.eat(';')) this.at++; continue; }
      if (this.eat('struct')) {
        const n = this.name();
        const f: Param[] = [];
        this.need('{');
        while (!this.eat('}')) { const t = this.type(); f.push({ n: this.name(), t, out: false }); this.need(';'); }
        this.need(';');
        this.structs.push({ n, f });
        continue;
      }
      let how: Global['how'] = 'private';
      for (;;) {
        if (this.eat('flat') || this.eat('smooth')) continue;
        if (this.eat('uniform')) how = 'uniform';
        else if (this.eat('attribute')) how = 'attribute';
        else if (this.eat('varying')) how = 'varying';
        else if (this.eat('const')) how = 'const';
        else break;
      }
      const t = this.type();
      const n = this.name();
      if (how === 'private' && this.eat('(')) {
        const p: Param[] = [];
        while (!this.eat(')')) {
          if (this.eat('void')) continue;
          this.eat('const');
          const out = this.eat('out') || this.eat('inout');
          this.eat('in');
          const pt = this.type();
          const pn = this.name();
          p.push({ n: pn, t: pt + this.size(), out });
          this.eat(',');
        }
        if (this.eat(';')) continue;
        fns.push({ n, t, p, b: this.stmt(), key: `${n}(${p.map((x) => x.t)})` });
        continue;
      }
      let name = n;
      do {
        if (name === '') name = this.name();
        globals.push({ n: name, t: t + this.size(), how, v: this.eat('=') ? this.expr() : null });
        name = '';
      } while (this.eat(','));
      this.need(';');
    }
    return { globals, fns };
  }
}

// ── The other language ───────────────────────────────────────────────────────
const width = (t: Type) => (/^(?:b|i)?vec([234])$/.exec(t) ? Number(t.at(-1)) : 1);
const vec = (n: number, base = 'float') => (n === 1 ? base : `${base === 'int' ? 'i' : base === 'bool' ? 'b' : ''}vec${n}`);
const base = (t: Type) => (/^i/.test(t) ? 'int' : /^b/.test(t) ? 'bool' : t === 'uint' ? 'uint' : 'float');
const SAME = ['abs', 'sign', 'floor', 'ceil', 'fract', 'sin', 'cos', 'tan', 'asin', 'acos', 'exp', 'log', 'exp2', 'log2', 'sqrt', 'normalize', 'sinh', 'cosh', 'tanh', 'round', 'trunc', 'radians', 'degrees'];
const WIDE = ['min', 'max', 'clamp', 'mix', 'step', 'pow', 'smoothstep', 'mod'];
// Names of our own that it may write, see `HELP`.
const HELPERS: Record<string, (n: number) => string> = {
  ss: (n) => { const t = wgslType(vec(n)); return `fn ss${n}(a: ${t}, b: ${t}, x: ${t}) -> ${t} { let t = clamp((x - a) / (b - a), ${t}(0.0), ${t}(1.0)); return t * t * (3.0 - 2.0 * t); }`; },
  md: (n) => { const t = wgslType(vec(n)); return `fn md${n}(x: ${t}, y: ${t}) -> ${t} { return x - y * floor(x / y); }`; },
  pk: (n) => { const t = wgslType(`mat${n}`); return `fn pk${n}(yes: bool, a: ${t}, b: ${t}) -> ${t} { if yes { return a; } return b; }`; },
};

export type Written = { fns: Map<string, string>; globals: Global[]; uses: Set<string>; helpers: Set<string> };

class Writer {
  scopes: Map<string, { t: Type; as: string; ptr?: boolean }>[] = [new Map()];
  uses = new Set<string>();
  helpers = new Set<string>();
  calls = new Map<string, Set<string>>();
  now = '';
  temp = 0;
  constructor(readonly fns: Fn[], readonly globals: Map<string, Global>, readonly known: Known, readonly rename: Set<string>) {}

  called(fn: Fn): string {
    const many = this.fns.filter((f) => f.n === fn.n).length > 1;
    const n = TAKEN.has(fn.n) ? `${fn.n}_` : fn.n;
    return n + (many ? `_${fn.p.map((p) => p.t).join('_')}` : '') + (this.rename.has(fn.key) ? '_f' : '');
  }
  find(n: string): { t: Type; as: string | ((i: string) => string); ptr?: boolean } {
    for (let i = this.scopes.length - 1; i >= 0; i--) { const v = this.scopes[i].get(n); if (v) return v; }
    if (this.known[n]) { this.uses.add(n); return this.known[n]; }
    const g = this.globals.get(n);
    if (g) { this.uses.add(n); return { t: g.t, as: g.how === 'uniform' ? `u.${n}` : TAKEN.has(n) ? `${n}_` : n }; }
    throw new Error(`nobody knows ${n} (in ${this.now})`);
  }
  help(k: string, n: number) { this.helpers.add(`${k}${n}`); return `${k}${n}`; }

  type(e: Node): Type {
    switch (e.k) {
      case 'num': return e.t;
      case 'id': return e.n === 'true' || e.n === 'false' ? 'bool' : this.find(e.n).t;
      case 'un': case 'post': return this.type(e.e);
      case 'set': return this.type(e.l);
      case 'if': return this.type(e.a);
      case 'at': {
        const t = this.type(e.e);
        const a = /^(.*)\[\d+\]$/.exec(t);
        return a ? a[1] : t.startsWith('mat') ? `vec${t[3]}` : base(t);
      }
      case 'dot': {
        const s = STRUCTS.get(this.type(e.e));
        return s ? s.f.find((x) => x.n === e.f)!.t : vec(e.f.length, base(this.type(e.e)));
      }
      case 'bin': {
        if (/^(\|\||&&|\^\^|==|!=|<|>|<=|>=)$/.test(e.o)) return 'bool';
        const [l, r] = [this.type(e.l), this.type(e.r)];
        if (l.startsWith('mat') && r.startsWith('vec')) return r;
        if (r.startsWith('mat') && l.startsWith('vec')) return l;
        if (l.startsWith('mat')) return l;
        return width(l) >= width(r) && !r.startsWith('mat') ? l : r;
      }
      case 'call': {
        if (TYPES.has(e.f.replace(/\[.*/, ''))) return e.f;
        const f = this.fn(e);
        if (f) return f.t;
        if (SAME.includes(e.f) || /^(dFdx|dFdy|fwidth|inversesqrt|atan|reflect|refract|faceforward|not)$/.test(e.f)) return this.type(e.a[0]);
        if (WIDE.includes(e.f)) return e.a.map((a) => this.type(a)).reduce((m, t) => (width(t) > width(m) ? t : m));
        if (/^(length|distance|dot|determinant)$/.test(e.f)) return 'float';
        if (e.f === 'cross') return 'vec3';
        if (/^(any|all)$/.test(e.f)) return 'bool';
        if (/^(lessThan|greaterThan|lessThanEqual|greaterThanEqual|equal|notEqual|isnan|isinf)$/.test(e.f)) return vec(width(this.type(e.a[0])), 'bool');
        if (/^(texture2D|texture|textureLod|texelFetch)$/.test(e.f)) return 'vec4';
        if (/^(transpose|inverse)$/.test(e.f)) return this.type(e.a[0]);
        throw new Error(`nobody knows ${e.f}() (in ${this.now})`);
      }
    }
  }
  fn(e: Node & { k: 'call' }): Fn | undefined {
    const those = this.fns.filter((f) => f.n === e.f);
    if (those.length < 2) return those[0];
    const t = e.a.map((a) => this.type(a)).join();
    return those.find((f) => f.p.map((p) => p.t).join() === t);
  }

  // `low`: how tightly what is around it binds.
  ex(e: Node, low = 0): string {
    switch (e.k) {
      case 'num': {
        if (e.t !== 'float') return e.v;
        let v = e.v;
        if (v.startsWith('.')) v = `0${v}`;
        return v.replace(/\.(?=$|[eE])/, '.0');
      }
      case 'id': {
        if (e.n === 'true' || e.n === 'false') return e.n;
        const v = this.find(e.n);
        if (typeof v.as !== 'string') throw new Error(`${e.n} can only be read one at a time`);
        return v.ptr ? `(*${v.as})` : v.as;
      }
      case 'un': {
        if (e.o === '+') return this.ex(e.e, low);
        if (e.o === '++' || e.o === '--') return `${this.ex(e.e, 20)}${e.o}`;
        const s = `${e.o}${this.ex(e.e, 20)}`;
        return low > 11 || (low >= 10 && e.o === '-') ? `(${s})` : s;
      }
      case 'post': return `${this.ex(e.e, 20)}${e.o}`;
      case 'bin': {
        if (e.o === '^^') return `(${this.ex(e.l, 8)} != ${this.ex(e.r, 8)})`;
        const p = LEVEL[e.o];
        // WGSL wants the order spelled out where others know it by heart.
        const odd = (c: Node) => (c.k === 'bin' && c.o !== e.o && p <= 9 && LEVEL[c.o] <= 9 && !(p <= 3 && LEVEL[c.o] >= 7) ? 20 : 0);
        const [lt, rt] = [this.type(e.l), this.type(e.r)];
        let l = this.ex(e.l, Math.max(p, odd(e.l)));
        let r = this.ex(e.r, Math.max(p + 1, odd(e.r)));
        if (/^(<<|>>)$/.test(e.o)) r = `u32(${this.ex(e.r)})`;
        if (/^(==|!=)$/.test(e.o) && width(lt) > 1) return `${e.o === '==' ? 'all' : 'any'}(${l} ${e.o} ${r})`;
        if (e.o === '/' && lt.startsWith('mat')) { l = `(1.0 / ${this.ex(e.r, 12)})`; r = this.ex(e.l, 12); return low > 11 ? `(${l} * ${r})` : `${l} * ${r}`; }
        void rt;
        const s = `${l} ${e.o} ${r}`;
        return p < low ? `(${s})` : s;
      }
      case 'if': {
        const t = this.type(e.a);
        // `select` is not for matrices.
        if (t.startsWith('mat')) return `${this.help('pk', Number(t[3]))}(${this.ex(e.c)}, ${this.ex(e.a)}, ${this.ex(e.b)})`;
        return `select(${this.ex(e.b)}, ${this.ex(e.a)}, ${this.ex(e.c)})`;
      }
      case 'dot': {
        if (STRUCTS.has(this.type(e.e))) return `${this.ex(e.e, 20)}.${e.f}`;
        const f = e.f.replace(/[stpq]/g, (c) => 'xyzw'['stpq'.indexOf(c)]);
        return width(this.type(e.e)) === 1 ? this.ex(e.e, 20) : `${this.ex(e.e, 20)}.${f}`;
      }
      case 'at': {
        const i = this.ex(e.i);
        if (e.e.k === 'id') { const v = this.find(e.e.n); if (typeof v.as === 'function') return v.as(i); }
        return `${this.ex(e.e, 20)}[${i}]`;
      }
      case 'set': throw new Error(`a value set within a sentence (in ${this.now})`);
      case 'call': return this.call(e);
    }
  }
  wide(e: Node, n: number): string {
    return width(this.type(e)) < n ? `${wgslType(vec(n))}(${this.ex(e)})` : this.ex(e);
  }
  call(e: Node & { k: 'call' }): string {
    const plain = e.f.replace(/\[.*/, '');
    const a = e.a;
    if (TYPES.has(plain)) {
      if (e.f !== plain) return `${wgslType(e.f)}(${a.map((x) => this.ex(x)).join(', ')})`;
      const t = a.length === 1 ? this.type(a[0]) : '';
      const n = width(plain);
      if (a.length === 1 && width(t) > n) return `${n === 1 ? wgslType(plain) : ''}(${this.ex(a[0], 20)}.${'xyzw'.slice(0, n)})`;
      if (plain === 'mat3' && t === 'mat4') { const m = this.ex(a[0], 20); return `mat3x3f(${m}[0].xyz, ${m}[1].xyz, ${m}[2].xyz)`; }
      if (plain === 'mat2' && a.length === 1 && t === 'vec4') { const m = this.ex(a[0], 20); return `mat2x2f(${m}.xy, ${m}.zw)`; }
      if (/^mat/.test(plain) && a.length === 1 && t === 'float') {
        const s = this.ex(a[0]);
        const k = Number(plain[3]);
        return `${wgslType(plain)}(${Array.from({ length: k * k }, (_, i) => (i % (k + 1) === 0 ? s : '0.0')).join(', ')})`;
      }
      return `${wgslType(plain)}(${a.map((x) => this.ex(x)).join(', ')})`;
    }
    const f = this.fn(e);
    if (f) {
      this.calls.get(this.now)?.add(f.key);
      return `${this.called(f)}(${a.map((x, i) => (f.p[i].out ? this.pointer(x) : this.ex(x))).join(', ')})`;
    }
    const n = Math.max(...a.map((x) => width(this.type(x))));
    const all = () => a.map((x) => this.wide(x, n)).join(', ');
    switch (e.f) {
      case 'mix': return base(this.type(a[2])) === 'bool' ? `select(${this.wide(a[0], n)}, ${this.wide(a[1], n)}, ${this.ex(a[2])})` : `mix(${this.wide(a[0], n)}, ${this.wide(a[1], n)}, ${width(this.type(a[2])) > 1 || n === 1 ? this.ex(a[2]) : this.ex(a[2])})`;
      case 'smoothstep': return `${this.help('ss', n)}(${all()})`;
      case 'mod': return `${this.help('md', n)}(${all()})`;
      case 'min': case 'max': case 'clamp': case 'step': case 'pow': return `${e.f}(${all()})`;
      case 'atan': return a.length === 2 ? `atan2(${all()})` : `atan(${this.ex(a[0])})`;
      case 'inversesqrt': return `inverseSqrt(${this.ex(a[0])})`;
      case 'dFdx': return `dpdx(${this.ex(a[0])})`;
      case 'dFdy': return `dpdy(${this.ex(a[0])})`;
      case 'not': return `!(${this.ex(a[0])})`;
      case 'lessThan': return `(${this.ex(a[0], 20)} < ${this.ex(a[1], 20)})`;
      case 'greaterThan': return `(${this.ex(a[0], 20)} > ${this.ex(a[1], 20)})`;
      case 'lessThanEqual': return `(${this.ex(a[0], 20)} <= ${this.ex(a[1], 20)})`;
      case 'greaterThanEqual': return `(${this.ex(a[0], 20)} >= ${this.ex(a[1], 20)})`;
      case 'equal': return `(${this.ex(a[0], 20)} == ${this.ex(a[1], 20)})`;
      case 'notEqual': return `(${this.ex(a[0], 20)} != ${this.ex(a[1], 20)})`;
      // Nothing here is ever not a number.
      case 'isnan': case 'isinf': return n === 1 ? 'false' : `vec${n}<bool>(false)`;
      case 'texture2D': case 'texture': return `textureSample(${this.ex(a[0])}, smooth_clamp, ${this.ex(a[1])})`;
      case 'textureLod': return `textureSampleLevel(${this.ex(a[0])}, smooth_clamp, ${this.ex(a[1])}, ${this.ex(a[2])})`;
    }
    if (SAME.includes(e.f) || /^(length|distance|dot|cross|reflect|refract|faceforward|fwidth|any|all|determinant|transpose)$/.test(e.f)) return `${e.f === 'faceforward' ? 'faceForward' : e.f}(${a.map((x) => this.ex(x)).join(', ')})`;
    throw new Error(`no ${e.f}() (in ${this.now})`);
  }
  pointer(e: Node): string {
    if (e.k === 'id') { const v = this.find(e.n); if (v.ptr) return String(v.as); }
    return `&${this.ex(e, 20)}`;
  }

  put(e: Node, pad: string): string {
    if (e.k === 'set') {
      const many = e.l.k === 'dot' && e.l.f.length > 1 && !STRUCTS.has(this.type(e.l.e));
      if (many && e.l.k === 'dot') {
        const to = this.ex(e.l.e, 20);
        const t = `swap${this.temp++}`;
        const v = e.o === '=' ? this.ex(e.r) : `${this.ex(e.l)} ${e.o[0]} ${this.ex(e.r, 12)}`;
        const n = e.l.f.length;
        const wide = e.o === '=' && width(this.type(e.r)) < n ? `${wgslType(vec(n))}(${v})` : v;
        const f = e.l.f.replace(/[stpq]/g, (c) => 'xyzw'['stpq'.indexOf(c)]);
        return `${pad}let ${t} = ${wide};\n${[...f].map((c, i) => `${pad}${to}.${c} = ${t}.${'xyzw'[i]};\n`).join('')}`;
      }
      const lt = this.type(e.l);
      if (lt.startsWith('mat') && e.o !== '=') return `${pad}${this.ex(e.l)} = ${this.ex(e.l)} ${e.o[0]} ${this.ex(e.r, 12)};\n`;
      return `${pad}${this.ex(e.l)} ${e.o} ${this.ex(e.r)};\n`;
    }
    if (e.k === 'post' || (e.k === 'un' && /^(\+\+|--)$/.test(e.o))) return `${pad}${this.ex(e)};\n`;
    if (e.k === 'call') { const f = this.fn(e); return f && f.t === 'void' ? `${pad}${this.ex(e)};\n` : `${pad}_ = ${this.ex(e)};\n`; }
    throw new Error(`a sentence that does nothing (in ${this.now})`);
  }
  local(n: string, t: Type): string {
    let as = TAKEN.has(n) || this.fns.some((f) => f.n === n) ? `${n}_` : n;
    // A name may be used again further in, but not for what its own start is read from.
    while (this.scopes.slice(0, -1).some((s) => [...s.values()].some((v) => v.as === as))) as += '_';
    this.scopes.at(-1)!.set(n, { t, as });
    return as;
  }
  st(s: Stmt, pad: string): string {
    switch (s.k) {
      case 'decl': return s.d.map((d) => {
        const v = d.v ? this.value(d.v, d.t) : null;
        return `${pad}var ${this.local(d.n, d.t)}: ${wgslType(d.t)}${v === null ? '' : ` = ${v}`};\n`;
      }).join('');
      case 'expr': return this.put(s.e, pad);
      case 'block': { this.scopes.push(new Map()); const r = `${pad}{\n${s.s.map((x) => this.st(x, `${pad}  `)).join('')}${pad}}\n`; this.scopes.pop(); return s.s.length ? r : ''; }
      case 'if': return `${pad}if (${this.ex(s.c)}) ${this.body(s.a, pad)}${s.b ? ` else ${s.b.k === 'if' ? this.st(s.b, pad).trim() : this.body(s.b, pad)}` : ''}\n`;
      case 'for': {
        this.scopes.push(new Map());
        const i = s.i ? this.st(s.i, '').trim() : ';';
        const n = s.n ? this.put(s.n, '').trim().replace(/;$/, '') : '';
        const r = `${pad}for (${i} ${s.c ? this.ex(s.c) : ''}; ${n}) ${this.body(s.b, pad)}\n`;
        this.scopes.pop();
        return r;
      }
      case 'ret': return s.e ? `${pad}return ${this.ex(s.e)};\n` : `${pad}return;\n`;
      case 'word': return `${pad}${s.w};\n`;
    }
  }
  value(e: Node, t: Type): string {
    void t;
    return this.ex(e);
  }
  body(s: Stmt, pad: string): string {
    const r = s.k === 'block' ? this.st(s, pad).trim() : `{\n${this.inner(s, `${pad}  `)}${pad}}`;
    return r || '{}';
  }
  inner(s: Stmt, pad: string): string { this.scopes.push(new Map()); const r = this.st(s, pad); this.scopes.pop(); return r; }

  write(f: Fn): string {
    this.now = f.key;
    this.calls.set(f.key, new Set());
    this.temp = 0;
    this.scopes = [new Map(), new Map()];
    const set = new Set<string>();
    touched(f.b, set);
    let head = '';
    const p = f.p.map((x) => {
      const n = TAKEN.has(x.n) ? `${x.n}_` : x.n;
      if (x.out) { this.scopes[1].set(x.n, { t: x.t, as: n, ptr: true }); return `${n}: ptr<function, ${wgslType(x.t)}>`; }
      this.scopes[1].set(x.n, { t: x.t, as: n });
      if (!set.has(x.n)) return `${n}: ${wgslType(x.t)}`;
      head += `  var ${n} = ${n}_in;\n`;
      return `${n}_in: ${wgslType(x.t)}`;
    });
    const b = f.b.k === 'block' ? f.b.s.map((s) => this.st(s, '  ')).join('') : this.st(f.b, '  ');
    return `fn ${this.called(f)}(${p.join(', ')})${f.t === 'void' ? '' : ` -> ${wgslType(f.t)}`} {\n${head}${b}}`;
  }
}

// What a function writes to.
function touched(s: Stmt, out: Set<string>): void {
  const e = (n: Node | null): void => {
    if (!n) return;
    if (n.k === 'set' || n.k === 'post' || (n.k === 'un' && /^(\+\+|--)$/.test(n.o))) {
      let t: Node = n.k === 'set' ? n.l : n.e;
      while (t.k === 'dot' || t.k === 'at') t = t.e;
      if (t.k === 'id') out.add(t.n);
    }
    if (n.k === 'set' || n.k === 'bin') { e(n.l); e(n.r); } else if (n.k === 'call') {
      // It may be handed on to be written to.
      for (const a of n.a) { if (a.k === 'id') out.add(a.n); e(a); }
    }
  };
  if (s.k === 'expr') e(s.e);
  else if (s.k === 'block') s.s.forEach((x) => touched(x, out));
  else if (s.k === 'if') { touched(s.a, out); if (s.b) touched(s.b, out); } else if (s.k === 'for') { if (s.i) touched(s.i, out); e(s.n); touched(s.b, out); } else if (s.k === 'decl') s.d.forEach((d) => e(d.v));
}

export type Result = {
  // In an order in which the eye can follow them; only what `starts` need.
  text: string[];
  fns: Map<string, string>;
  globals: Global[];
  uses: Set<string>;
  helpers: Set<string>;
};

// All of a shader, or a piece of one with what it may expect to be there.
export function translate(source: string, o: { starts: string[]; known?: Known; defines?: Record<string, string>; rename?: Set<string> }): Result {
  const reader = new Reader(read(source, o.defines ?? {}));
  const { globals, fns } = reader.file();
  for (const s of reader.structs) STRUCTS.set(s.n, s);
  // The same thing may be pasted in more than once.
  const by = new Map(globals.map((g) => [g.n, g]));
  const known = o.known ?? {};
  for (const n of Object.keys(known)) by.delete(n);
  const w = new Writer([...new Map(fns.map((f) => [f.key, f])).values()], by, known, o.rename ?? new Set());
  const all = new Map<string, string>();
  const visit = (key: string) => {
    if (all.has(key)) return;
    const f = w.fns.find((x) => x.key === key)!;
    all.set(key, '');
    const text = w.write(f);
    for (const c of w.calls.get(key)!) visit(c);
    all.delete(key);
    all.set(key, text);
  };
  for (const s of o.starts) for (const f of w.fns.filter((x) => x.n === s)) visit(f.key);
  const text = reader.structs.map((s) => `struct ${s.n} {\n${s.f.map((f) => `  ${f.n}: ${wgslType(f.t)},\n`).join('')}}`);
  const consts = [...by.values()].filter((g) => (g.how === 'const' || g.how === 'private') && w.uses.has(g.n));
  for (const c of consts) {
    w.scopes = [new Map()];
    w.now = c.n;
    const n = TAKEN.has(c.n) ? `${c.n}_` : c.n;
    text.push(c.how === 'const' ? `const ${n}: ${wgslType(c.t)} = ${w.ex(c.v!)};` : `var<private> ${n}: ${wgslType(c.t)}${c.v ? ` = ${w.ex(c.v)}` : ''};`);
  }
  for (const h of w.helpers) text.push(HELPERS[h.slice(0, 2)](Number(h[2])));
  text.push(...all.values());
  return { text, fns: all, globals: [...by.values()], uses: w.uses, helpers: w.helpers };
}

// ── A whole effect ───────────────────────────────────────────────────────────
export type Number = { name: string; type: Type; at: number };
export type Program = { wgsl: string; attributes: { name: string; type: Type }[]; uniforms: Number[]; bytes: number; textures: string[] };

const SIZE: Record<string, [size: number, align: number]> = { float: [4, 4], int: [4, 4], vec2: [8, 8], vec3: [12, 16], vec4: [16, 16], mat3: [48, 16], mat4: [64, 16] };

// Group 1: its numbers, then its pictures. `model` is the first of the numbers: where it stands.
export function program(vert: string, frag: string, defines: Record<string, string> = {}): Program {
  const given: Known = {
    modelMatrix: { t: 'mat4', as: 'u.model' },
    viewMatrix: { t: 'mat4', as: 'frame.view' },
    projectionMatrix: { t: 'mat4', as: 'frame.proj' },
    modelViewMatrix: { t: 'mat4', as: 'modelViewMatrix' },
    normalMatrix: { t: 'mat3', as: 'normalMatrix' },
    cameraPosition: { t: 'vec3', as: 'frame.eye.xyz' },
    gl_Position: { t: 'vec4', as: 'gl_Position' },
    gl_VertexID: { t: 'int', as: 'gl_VertexID' },
    gl_FragColor: { t: 'vec4', as: 'gl_FragColor' },
    gl_FragCoord: { t: 'vec4', as: 'gl_FragCoord' },
    gl_FrontFacing: { t: 'bool', as: 'gl_FrontFacing' },
    position: { t: 'vec3', as: 'position' },
    normal: { t: 'vec3', as: 'normal' },
    uv: { t: 'vec2', as: 'uv' },
    color: { t: 'vec3', as: 'color' },
  };
  const only = (src: string, k: Known): Known => {
    // A name the shader declares itself is its own, unless it is one of three's.
    const out: Known = { ...k };
    for (const n of ['normal', 'color', 'uv', 'position']) if (new RegExp(`varying\\s+\\w+\\s+${n}\\b`).test(src)) delete out[n];
    return out;
  };
  const v = translate(vert, { starts: ['main'], known: only(vert, given), defines });
  let rename = new Set<string>();
  let f = translate(frag, { starts: ['main'], known: only(frag, given), defines });
  for (;;) {
    const more = [...f.fns].filter(([k, t]) => !rename.has(k) && v.fns.has(k) && v.fns.get(k) !== t).map(([k]) => k);
    if (!more.length) break;
    rename = new Set([...rename, ...more]);
    f = translate(frag, { starts: ['main'], known: only(frag, given), defines, rename });
  }
  const every = [...v.globals, ...f.globals];
  const pick = (how: Global['how']) => [...new Map(every.filter((g) => g.how === how && (v.uses.has(g.n) || f.uses.has(g.n))).map((g) => [g.n, g])).values()];
  const uniforms: Number[] = [{ name: 'model', type: 'mat4', at: 0 }];
  let bytes = 64;
  const textures: string[] = [];
  for (const g of pick('uniform')) {
    if (g.t === 'sampler2D') { textures.push(g.n); continue; }
    const a = /^(.*)\[(\d+)\]$/.exec(g.t);
    if (a && a[1] !== 'vec4') throw new Error(`${g.n}: ${g.t} has no place in a uniform`);
    const [size, align] = a ? [16 * Number(a[2]), 16] : SIZE[g.t];
    bytes = Math.ceil(bytes / align) * align;
    uniforms.push({ name: g.n, type: g.t, at: bytes });
    bytes += size;
  }
  bytes = Math.ceil(bytes / 16) * 16;
  const attributes = pick('attribute').map((g) => ({ name: g.n, type: g.t }));
  for (const [n, t] of [['position', 'vec3'], ['normal', 'vec3'], ['uv', 'vec2'], ['color', 'vec3']] as const) {
    if (v.uses.has(n) && given[n] && !attributes.some((a) => a.name === n)) attributes.push({ name: n, type: t });
  }
  // Only what the other side reads is handed on.
  const varyings = pick('varying').filter((g) => f.uses.has(g.n));
  const lone = pick('varying').filter((g) => !f.uses.has(g.n));
  const safe = (n: string) => (TAKEN.has(n) ? `${n}_` : n);
  const text = (s: string) => s.replace(/\bu\.(\w+)/g, (m, n) => (textures.includes(n) ? n : m));
  const builtins: string[] = [];
  const priv = (n: string, t: string) => builtins.push(`var<private> ${n}: ${t};`);
  if (v.uses.has('modelViewMatrix') || v.uses.has('normalMatrix')) priv('modelViewMatrix', 'mat4x4f');
  if (v.uses.has('normalMatrix')) priv('normalMatrix', 'mat3x3f');
  priv('gl_Position', 'vec4f');
  priv('gl_FragColor', 'vec4f');
  if (v.uses.has('gl_VertexID')) priv('gl_VertexID', 'i32');
  if (f.uses.has('gl_FragCoord')) priv('gl_FragCoord', 'vec4f');
  if (f.uses.has('gl_FrontFacing')) priv('gl_FrontFacing', 'bool');
  for (const g of [...varyings, ...lone]) priv(safe(g.n), wgslType(g.t));
  for (const a of attributes) priv(safe(a.name), wgslType(a.type));
  const shared = [...new Set([...v.text, ...f.text])].filter((t) => !/^fn main(_f)?\(/.test(t));
  const main = (r: Result, as: string) => [...r.fns].find(([k]) => k === 'main()')![1].replace(/^fn main(_f)?\(/, `fn ${as}(`);
  const wgsl = [
    `struct Numbers {\n${uniforms.map((x) => `  ${x.name}: ${wgslType(x.type)},`).join('\n')}\n}`,
    '@group(1) @binding(0) var<uniform> u: Numbers;',
    ...textures.map((t, i) => `@group(1) @binding(${i + 1}) var ${t}: texture_2d<f32>;`),
    ...builtins,
    ...shared.map(text),
    text(main(v, 'vertex_main')),
    text(main(f, 'fragment_main')),
    `struct Across {\n  @builtin(position) at: vec4f,\n${varyings.map((g, i) => `  @location(${i}) v${i}: ${wgslType(g.t)},`).join('\n')}\n}`,
    `@vertex\nfn vertex(${[...(v.uses.has('gl_VertexID') ? ['@builtin(vertex_index) i: u32'] : []), ...attributes.map((a, i) => `@location(${i}) a${i}: ${wgslType(a.type)}`)].join(', ')}) -> Across {\n${[
      ...(v.uses.has('gl_VertexID') ? ['  gl_VertexID = i32(i);'] : []),
      ...attributes.map((a, i) => `  ${safe(a.name)} = a${i};`),
      ...(v.uses.has('modelViewMatrix') || v.uses.has('normalMatrix') ? ['  modelViewMatrix = frame.view * u.model;'] : []),
      ...(v.uses.has('normalMatrix') ? ['  normalMatrix = mat3x3f(modelViewMatrix[0].xyz, modelViewMatrix[1].xyz, modelViewMatrix[2].xyz);'] : []),
      '  vertex_main();',
      `  return Across(${['gl_Position', ...varyings.map((g) => safe(g.n))].join(', ')});`,
    ].join('\n')}\n}`,
    `@fragment\nfn fragment(v: Across${f.uses.has('gl_FrontFacing') ? ', @builtin(front_facing) front: bool' : ''}) -> @location(0) vec4f {\n${[
      ...varyings.map((g, i) => `  ${safe(g.n)} = v.v${i};`),
      ...(f.uses.has('gl_FragCoord') ? ['  gl_FragCoord = v.at;'] : []),
      ...(f.uses.has('gl_FrontFacing') ? ['  gl_FrontFacing = front;'] : []),
      '  fragment_main();',
      '  return gl_FragColor;',
    ].join('\n')}\n}`,
  ].join('\n');
  return { wgsl, attributes, uniforms, bytes, textures };
}
