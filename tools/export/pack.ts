// The container every exported file has: "IGPK", a version, the length of a JSON head, the head,
// then all the numbers in one zlib stream. `crates/pack` reads it.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { deflateSync } from 'node:zlib';

export type Part = { at: number; bytes: number };
const VERSION = 1;

export class Pack {
  private chunks: Uint8Array[] = [];
  private at = 0;

  // Where the bytes will be found, for the head.
  add(data: Float32Array | Uint32Array | Uint16Array | Uint8Array): Part {
    const bytes = new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    const part = { at: this.at, bytes: bytes.length };
    this.chunks.push(bytes);
    const rest = (4 - (bytes.length % 4)) % 4;
    if (rest) this.chunks.push(new Uint8Array(rest));
    this.at += bytes.length + rest;
    return part;
  }

  write(path: string, head: object): number {
    const json = Buffer.from(JSON.stringify(head));
    const start = Buffer.alloc(16);
    start.write('IGPK', 0, 'ascii');
    start.writeUInt32LE(VERSION, 4);
    start.writeUInt32LE(json.length, 8);
    start.writeUInt32LE(this.at, 12);
    const body = deflateSync(Buffer.concat(this.chunks), { level: 9 });
    const file = Buffer.concat([start, json, body]);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, file);
    return file.length;
  }
}
