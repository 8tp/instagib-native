// What all recordings share: dice that fall alike here and in Rust, and a running hash of numbers.
// A recording holds the hash at every n-th step, and now and then the whole state, so that the first
// wrong step can be found in a small file. `crates/sim/tests/kit/mod.rs` is its other half.

// mulberry32: the same numbers every time.
export function dice(seed: number): () => number {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const f = new Float64Array(1);
const u = new Uint32Array(f.buffer);

// Every bit of every number counts, but not the sign of a zero.
export class Hash {
  private h = 0x811c9dc5 | 0;
  add(...numbers: number[]): this {
    for (const v of numbers) {
      f[0] = v === 0 ? 0 : v;
      this.h = Math.imul(this.h ^ u[0], 16777619);
      this.h = Math.imul(this.h ^ (this.h >>> 15) ^ u[1], 16777619);
    }
    return this;
  }
  get hex(): string {
    return ((this.h ^ (this.h >>> 13)) >>> 0).toString(16).padStart(8, '0');
  }
}

// Steps of numbers as they come. `every`: how many steps between two hashes, `whole`: between two states.
export class Tape {
  private readonly hash = new Hash();
  private n = 0;
  hashes = '';
  readonly states: number[][] = [];
  constructor(readonly every: number, readonly whole: number) {}
  step(numbers: number[]): void {
    this.hash.add(...numbers);
    if (this.n % this.whole === 0) this.states.push([this.n, ...numbers]);
    this.n++;
    if (this.n % this.every === 0) this.hashes += this.hash.hex;
  }
  get end() {
    return { steps: this.n, every: this.every, hashes: this.hashes, last: this.hash.hex, states: this.states };
  }
}

// The web game asks the clock where its spawns are concerned.
export function atTime<T>(ms: () => number, run: () => T): T {
  const real = performance.now;
  performance.now = ms;
  try {
    return run();
  } finally {
    performance.now = real;
  }
}
