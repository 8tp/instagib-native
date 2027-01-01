// What the web game's own code answers, for the tests of `crates/sim`, `crates/bots` and `crates/net`.
import { writeFileSync, mkdirSync } from 'node:fs';
import { decodeState, encodePosTick, encodeState, encodeStateSeats, toView } from '@web/game/netcodec';
import { matchesOf } from './vectors-bots';
import { dice } from './vectors-kit';
import { movesOf } from './vectors-moves';
import { navOf, tablesOf } from './vectors-nav';

export function exportVectors(root: string): string {
  const moves = movesOf();
  const hex = (b: Uint8Array) => Buffer.from(b).toString('hex');
  const roll = dice(7);
  const wide = (k: number) => (roll() - 0.5) * k;
  const codec = {
    states: Array.from({ length: 80 }, (_, i) => {
      const players = Array.from({ length: i % 9 }, (_, k) => ({
        id: `p${k}${Math.floor(roll() * 1e9).toString(36)}`,
        x: wide(90), y: roll() * 20, z: wide(90), yaw: wide(20), pitch: wide(3),
        frags: Math.floor(roll() * 40), deaths: Math.floor(roll() * 40),
        invulnMs: Math.floor(roll() * 1500), ping: Math.floor(roll() * 200), seat: k * 31 + (i % 7),
      }));
      const long = i < 40;
      const bytes = (long ? encodeState : encodeStateSeats)(1.7e12 + i * 15.625, players, i % 3 ? 0 : 1.7e12);
      // One of them has no name yet.
      const seats = new Map(players.filter((_, k) => k !== 5).map((p) => [p.seat, p.id]));
      return { hex: hex(bytes), seats: long ? [] : [...seats], is: decodeState(toView(bytes), seats) };
    }),
    uploads: Array.from({ length: 40 }, (_, i) => {
      const v = [wide(90), roll() * 20, wide(90), wide(20), wide(3), Math.floor(roll() * 4e9), i % 2];
      return { is: v, hex: hex(encodePosTick(v[0], v[1], v[2], v[3], v[4], v[5], v[6])) };
    }),
  };
  mkdirSync(`${root}/crates/sim/tests`, { recursive: true });
  mkdirSync(`${root}/crates/net/tests`, { recursive: true });
  writeFileSync(`${root}/crates/sim/tests/moves.json`, JSON.stringify(moves.maps));
  writeFileSync(`${root}/crates/net/tests/codec.json`, JSON.stringify(codec));
  mkdirSync(`${root}/crates/bots/tests`, { recursive: true });
  writeFileSync(`${root}/crates/bots/src/tables.rs`, tablesOf());
  writeFileSync(`${root}/crates/bots/tests/nav.json`, JSON.stringify(navOf()));
  const matches = matchesOf();
  writeFileSync(`${root}/crates/bots/tests/matches.json`, JSON.stringify(matches));
  const fought = matches.reduce((n, m) => n + m.ticks, 0);
  return `${moves.maps.length} maps, ${moves.ticks} ticks walked, ${moves.stepped} ledges, ${matches.length} matches of ${fought} ticks`;
}
