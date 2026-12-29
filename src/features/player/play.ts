// SPDX-License-Identifier: GPL-3.0-or-later
// The one action behind every Play control. The resume question is the page's: it is asked
// here, before there is a session, and the host never asks (docs/02, Resume prompt).
import type { QueryClient } from '@tanstack/react-query';
import type { PlayerCommand } from '../../api/bindings/PlayerCommand';
import type { StartAt } from '../../api/bindings/StartAt';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { backendsQuery, settingsQuery } from '../../app/queries';
import { showToast } from '../../components/ui/toasts';
import { catalogQuery } from '../show/show';
import { usePlayerStore, type Wish } from './store';

/**
 * `resume` and `beginning` are for controls that say which they mean, such as "Continue
 * Ep 7". `saved` leaves it to the setting and, when that says so, to the user.
 */
export type Intent = 'saved' | 'resume' | 'beginning';

/** What a play is asked to do beyond its episode. */
export type How = Pick<Wish, 'backend' | 'queue' | 'file_id'>;

/** A command that never got as far as a session: the bar has nothing to show it in. */
function report(error: unknown): void {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}

export const sendPlayer = (command: PlayerCommand) => commands.player_command(command).catch(report);

export async function start(client: QueryClient, wish: Wish, at: StartAt): Promise<void> {
  usePlayerStore.setState({ question: null });
  try {
    const settings = await client.query({ ...settingsQuery, staleTime: 'static' });
    const session = await commands.player_play({
      show: wish.show,
      title: wish.title,
      episode: wish.episode,
      mode: wish.mode,
      quality: settings['playback.quality'],
      start: at,
      backend: wish.backend ?? null,
      queue: wish.queue ?? [],
      ...(wish.file_id !== undefined ? { file_id: wish.file_id } : {}),
    });
    usePlayerStore.setState({ asked: { session, wish } });
  } catch (error) {
    report(error);
  }
}

/** The custom command cannot be told where to start, so there would be nothing to ask. */
async function canResume(client: QueryClient, wish: Wish): Promise<boolean> {
  if (wish.backend) return wish.backend !== 'custom';
  const backends = await client.query(backendsQuery);
  return backends.find((one) => one.used)?.backend !== 'custom';
}

export async function play(client: QueryClient, wish: Wish, intent: Intent): Promise<void> {
  if (intent !== 'saved') return start(client, wish, intent);
  try {
    const policy = (await client.query({ ...settingsQuery, staleTime: 'static' }))['playback.resume'];
    if (policy !== 'ask') return start(client, wish, policy === 'always' ? 'resume' : 'beginning');
    const shown = await client.query(catalogQuery(wish.show));
    const position = shown.episodes.find((saved) => saved.episode === wish.episode)?.resume_at;
    if (position === null || position === undefined) return start(client, wish, 'beginning');
    if (!(await canResume(client, wish))) return start(client, wish, 'beginning');
    usePlayerStore.setState({ question: { ...wish, position } });
  } catch (error) {
    report(error);
  }
}
