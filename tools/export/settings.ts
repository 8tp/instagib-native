// What the settings page picks from and how far each thing goes: the sets of colours, the sensitivity of
// other games, the three looks, the announcer's voices, and the robots that run on the Controller tab.
import { ANNOUNCER_PACKS } from '@web/game/announcer/packs';
import * as constants from '@web/game/constants';
import { FLAT_LIGHT, FLAT_READY, OWN_LIGHT, OWN_STRONG } from '@web/game/world/flat-sets';
import { EYE, TRACKS } from '@web/pad/tryout';
import { HUD_READY, NAME_MOST, OWN_MOST } from '@web/screens/match/theme';
import { DEFAULT_SETTINGS, ENEMY_OUTLINE_MAX, ENEMY_OUTLINE_MIN } from '@web/settings/codec';
import { LOOK_IDS, withLook } from '@web/settings/looks';
import { GAMES } from '@web/settings/other-games';
import { PLAY, rangeOf } from '@web/settings/play';

// What a look changes, all of it: from how the game comes to one that differs everywhere.
const LOOK_KEYS = ['lowSpec', 'plainWater', 'mapStyle', 'bloom', 'bloomIntensity', 'shadows', 'antialias', 'vignette', 'beamWidth', 'push', 'otherShots', 'killFx'] as const;

export function settingsContent() {
  const first: Record<string, unknown> = { ...DEFAULT_SETTINGS };
  // What belongs to an account, a browser or the page that makes a match is no setting here.
  for (const k of ['playerName', 'serverUrl', 'botsEnabled', 'multiplayer', 'mapId', 'difficulty', 'killEffect', 'railColor', 'railgunFinish', 'hat', 'unusual', 'card', 'cardStats', 'emote', 'nameColor', 'spawnEffect', 'title']) delete first[k];
  return {
    first, play: PLAY,
    ranges: {
      ...Object.fromEntries((['gunSize', 'killVolume', 'beamWidth', 'beamGlow', 'beamTime'] as const).map((k) => [k, rangeOf(k).slice(1)])),
      sensitivity: [constants.MIN_SENSITIVITY, constants.MAX_SENSITIVITY], dpi: [constants.MIN_DPI, constants.MAX_DPI],
      vertScale: [constants.MIN_VERT_SCALE, constants.MAX_VERT_SCALE], fov: [constants.MIN_FOV, constants.MAX_FOV],
      zoomFov: [constants.MIN_ZOOM_FOV, constants.MAX_ZOOM_FOV], viewmodelOffset: [constants.MIN_VIEWMODEL_OFFSET, constants.MAX_VIEWMODEL_OFFSET],
      enemyOutlineWidth: [ENEMY_OUTLINE_MIN, ENEMY_OUTLINE_MAX],
    },
    voices: ANNOUNCER_PACKS, games: GAMES,
    looks: LOOK_IDS.map((id) => {
      const s: Record<string, unknown> = withLook(DEFAULT_SETTINGS, id);
      return { id, ...Object.fromEntries(LOOK_KEYS.map((k) => [k, s[k] ?? (PLAY as Record<string, unknown>)[k] ?? null])), least: withLook({ ...DEFAULT_SETTINGS, resolutionScale: 0 }, id).resolutionScale, most: withLook({ ...DEFAULT_SETTINGS, resolutionScale: 9 }, id).resolutionScale };
    }),
    flat: { sets: FLAT_READY, light: FLAT_LIGHT, strong: OWN_STRONG, range: OWN_LIGHT },
    themes: { sets: HUD_READY, own: OWN_MOST, name: NAME_MOST },
    tryout: { eye: EYE, tracks: TRACKS },
  };
}
