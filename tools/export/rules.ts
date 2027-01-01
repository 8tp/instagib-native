// What a map's rules need besides its boxes: water, doors, belts, hills … and the few numbers that
// drawing the water and the doors takes. `crates/pack/src/rules.rs` reads it.
import * as THREE from 'three';
import type { ArenaMap } from '@web/game/arena-map-data';
import { DOOR, doorWays, outward, type DoorSpec } from '@web/game/doors/doors';
import { hillsOf } from '@web/game/hill/hills';
import { CAUSTIC_RANGE, CAUSTIC_TILE, LOOP_SEC, SLOPE_RANGE, WAVE_HEIGHT, WAVE_TILE } from '@web/game/water/loops';
import { createPoolShade, MIRROR, ROOF, SURFACE_COVER } from '@web/game/water/shade';
import { SHORE_DIST, SHORE_TOP } from '@web/game/water/shore';
import { FOAM_COVER, FOAM_COVER_UNDER } from '@web/game/water/surface';
import { FACE_NORMAL, type WorldTheme } from '@web/game/world/theme-kit';

const v3 = (p: any) => [p.x, p.y, p.z];
const linear = (hex: number): number[] => new THREE.Color(hex).toArray();

export function rulesOf(id: string, map: ArenaMap): object {
  const names = [...new Set(map.boxes.map((b) => b.tag ?? ''))];
  const door = (d: DoorSpec) => ({ id: d.id, at: v3(d), out: [outward(d).x, outward(d).z] });
  const w = map.water;
  return {
    tag_names: names,
    tags: map.boxes.map((b) => names.indexOf(b.tag ?? '')),
    belts: map.boxes.flatMap((b, i) => (b.carry ? [{ index: i, by: [b.carry.x, b.carry.z] }] : [])),
    doors: (map.doors ?? []).map(({ a, b }) => [door(a), door(b)]),
    water: w
      ? {
          area: [w.x0, w.z0, w.x1, w.z1],
          well: [w.well.x, w.well.z],
          tide: {
            low: w.tide.low, high: w.tide.high, high_hold: w.tide.highHold, drain: w.tide.drain,
            low_hold: w.tide.lowHold, rise: w.tide.rise, warn: w.tide.warn,
          },
        }
      : null,
    floors: map.floors ?? {},
    stairs: (map.stairs ?? []).map((line) => line.map(v3)),
    duel: map.duel ? map.duel.map(v3) : null,
    look: map.hub?.look ? v3(map.hub.look) : null,
    hills: hillsOf(id).map((h) => ({ id: h.id, at: v3(h), size: [h.w, h.d] })),
  };
}

export function looksOf(map: ArenaMap, theme: WorldTheme): object {
  const wall = map.bounds.max;
  const floor = map.bounds.min;
  const water = () => {
    const s = createPoolShade(map.water!, theme.sun.dir, theme.rooms);
    return {
      haze: s.uPoolHaze.value.toArray(),
      sun: s.uPoolSunK.value.toArray(),
      // As buildMapMesh tells the surface.
      hall: [wall.x - 1, wall.z - 1, wall.y - 1, theme.wainscot?.y ?? 0],
      tiled_to: theme.wainscot ? { y: theme.wainscot.y, color: linear(theme.wainscot.color) } : null,
      roof: theme.rooms ? null : { y: ROOF.y, bays: ROOF.bays, half: ROOF.half, x: ROOF.x, pane: ROOF.pane },
      rooms: theme.rooms ?? null,
      cover: SURFACE_COVER,
      mirror: MIRROR,
      foam: [FOAM_COVER, FOAM_COVER_UNDER],
      wave: { tile: WAVE_TILE, height: WAVE_HEIGHT, slope: SLOPE_RANGE, seconds: LOOP_SEC },
      net: { tile: CAUSTIC_TILE, range: CAUSTIC_RANGE },
      shore: { dist: SHORE_DIST, top: SHORE_TOP },
    };
  };
  return {
    water: map.water ? water() : null,
    doors: map.doors
      ? {
          half: DOOR.half, height: DOOR.height, depth: DOOR.depth, black: DOOR.black,
          // Of the light in the room each way leads to, in the order of the ways.
          glow: doorWays(map).map(({ to }) => linear((theme.doorGlow ?? (() => 0xffffff))(to.x, to.y, to.z))),
        }
      : null,
    // As buildMapMesh hangs it.
    edge: theme.perimeterTop === undefined ? null : { area: [floor.x + 1, floor.z + 1, wall.x - 1, wall.z - 1], from: theme.perimeterTop, to: wall.y - 1 },
    clock: theme.clock ? { at: theme.clock.at, out: FACE_NORMAL[theme.clock.face], r: theme.clock.r } : null,
  };
}
