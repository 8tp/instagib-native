// How our own robots in the Drive-in move: the clips that content.json's motions are made of, by number.
// (How two stand who trade and how one sits at a machine is in people.pack, with the taunts.)
import { Pack } from './pack';
import { folk } from './plaza-words';

export function exportFolk(root: string): string {
  const { clips, motions } = folk();
  const pack = new Pack();
  const size = pack.write(`${root}/assets/plaza/folk.pack`, { clips: pack.add(new TextEncoder().encode(JSON.stringify(clips))) });
  return `${motions.length} motions of ${clips.length} clips, ${(size / 1e3).toFixed(0)} kB`;
}
