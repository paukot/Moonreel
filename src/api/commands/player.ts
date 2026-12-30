// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { BackendInfo } from '../bindings/BackendInfo';
import type { PlaybackRequest } from '../bindings/PlaybackRequest';
import type { PlayerCommand } from '../bindings/PlayerCommand';
import type { PlayerSnapshot } from '../bindings/PlayerSnapshot';
import type { ShowPlayback } from '../bindings/ShowPlayback';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const playerCommands = {
  /** Resolves with the session's ID at once. How it goes is told by `moonreel://player/state`. */
  player_play: (request: PlaybackRequest) => invoke<number>('player_play', { request }),
  /** One that means nothing in the present state does nothing. */
  player_command: (command: PlayerCommand) => invoke<null>('player_command', { command }),
  /** Null before the first session. */
  player_state: () => invoke<PlayerSnapshot | null>('player_state'),
  player_list_backends: () => invoke<BackendInfo[]>('player_list_backends'),
  player_pick_subtitle: () => invoke<boolean>('player_pick_subtitle'),
  /** How the user plays the show. Null while nothing was chosen for it. */
  player_show_playback: (anilistId: AnilistId) => invoke<ShowPlayback | null>('player_show_playback', { anilistId }),
  player_forget_playback: (anilistId: AnilistId) => invoke<null>('player_forget_playback', { anilistId }),
} satisfies Partial<Record<CommandName, unknown>>;
